//! Playback data generation engine
//!
//! Converts a Gen score into MIDI playback data with precise timing for both
//! audio playback and visual note highlighting.

use crate::ast::*;
use crate::error::GenError;
use crate::musicxml::DIVISIONS;
use crate::parser::parse;
use super::chord_parser::parse_chord_symbol;
use super::types::{PlaybackData, PlaybackNote, PlaybackChord, SwingType, TempoChange};
use std::collections::HashMap;

/// Calculate the OSMD duration for an element (quantized to MusicXML divisions).
///
/// This handles the tuplet adjustment that MusicXML requires - tuplet notes are stored
/// with their adjusted duration for proper beam grouping.
fn element_osmd_duration(element: &Element, ts: &TimeSignature) -> f64 {
    match element {
        Element::Note(note) => {
            let base = note.duration.as_beats(ts);
            let with_dot = if note.dotted { base * 1.5 } else { base };
            if let Some(tuplet) = &note.tuplet {
                let divisions = DIVISIONS as f64;
                let musicxml_dur = ((tuplet.normal_notes as f64 * with_dot * divisions) / tuplet.actual_notes as f64).floor();
                musicxml_dur / divisions
            } else {
                with_dot
            }
        }
        Element::Rest { duration, dotted, tuplet, .. } |
        Element::Chord { duration, dotted, tuplet, .. } => {
            let base = duration.as_beats(ts);
            let with_dot = if *dotted { base * 1.5 } else { base };
            if let Some(t) = tuplet {
                let divisions = DIVISIONS as f64;
                let musicxml_dur = ((t.normal_notes as f64 * with_dot * divisions) / t.actual_notes as f64).floor();
                musicxml_dur / divisions
            } else {
                with_dot
            }
        }
    }
}

/// Process a chord annotation and add it to the chords vector.
fn process_chord_annotation(
    chord_ann: &ChordAnnotation,
    current_time: f64,
    osmd_quarter_time: f64,
    ts: &TimeSignature,
    chords: &mut Vec<PlaybackChord>,
) {
    let chord_notes = parse_chord_symbol(&chord_ann.symbol);
    if !chord_notes.is_empty() {
        let chord_duration = chord_ann.duration_beats(ts);
        chords.push(PlaybackChord {
            midi_notes: chord_notes,
            start_time: current_time,
            duration: chord_duration,
            osmd_timestamp: osmd_quarter_time,
        });
    }
}

/// Update sticky accidental state for a note.
///
/// Accidentals persist within a measure for notes of the same pitch (name + octave).
fn update_accidental_state(
    note: &Note,
    state: &mut HashMap<(NoteName, Octave), Accidental>,
) {
    let pitch_key = (note.name, note.octave);
    match note.accidental {
        Accidental::Sharp | Accidental::Flat | Accidental::DoubleSharp | Accidental::DoubleFlat => {
            state.insert(pitch_key, note.accidental);
        }
        Accidental::ForceNatural => {
            state.insert(pitch_key, Accidental::Natural);
        }
        Accidental::Natural => {}
    }
}

/// Context for processing a note, bundling the many parameters needed.
struct NoteContext<'a> {
    current_key: &'a KeySignature,
    accidental_state: &'a HashMap<(NoteName, Octave), Accidental>,
    /// Octave shift passed to to_midi_note (in octaves, not semitones)
    base_octave_shift: i8,
    /// Additional semitone offset for playback MIDI (written notation transposition)
    playback_semitone_offset: i16,
    /// Additional semitone offset for display MIDI
    display_semitone_offset: i16,
    current_time: f64,
    measure_start_time: f64,
    measure_number: usize,
    osmd_quarter_time: f64,
    duration: f64,
    velocity: u8,
    swing: Option<SwingType>,
    part_idx: usize,
    /// Staff index within the part (0 for single-staff or treble, 1 for bass)
    staff_idx: usize,
    instrument: Option<String>,
    /// Source position for editor highlighting during playback
    source_span: Option<SourceSpan>,
}

/// Process a note and handle tie logic.
///
/// This function handles all four tie cases:
/// - tie_start && !tie_stop: Start of tied group - create note and track
/// - tie_stop && tie_start: Middle of tied group - extend duration
/// - tie_stop && !tie_start: End of tied group - extend and remove tracking
/// - neither: Regular note - create normally
/// Key for tracking pending ties: (part_idx, staff_idx, midi_note)
/// This allows ties to be tracked separately per staff, so a rest in one staff
/// doesn't clear ties from another staff (important for grand staff instruments).
type TieKey = (usize, usize, u8);

/// Clear pending ties for a specific part and staff.
/// This is called when a rest is encountered, which breaks any pending ties on that staff.
fn clear_ties_for_staff(pending_ties: &mut HashMap<TieKey, (usize, f64)>, part_idx: usize, staff_idx: usize) {
    pending_ties.retain(|&(p, s, _), _| p != part_idx || s != staff_idx);
}

fn process_note_with_ties(
    note: &Note,
    ctx: &NoteContext,
    note_index: &mut usize,
    notes: &mut Vec<PlaybackNote>,
    pending_ties: &mut HashMap<TieKey, (usize, f64)>,
) {
    // Calculate MIDI notes
    let base_midi = note.to_midi_note(ctx.current_key, ctx.base_octave_shift, ctx.accidental_state);
    let midi_note = (base_midi as i16 + ctx.playback_semitone_offset).clamp(0, 127) as u8;
    let display_midi = (base_midi as i16 + ctx.display_semitone_offset).clamp(0, 127) as u8;

    let swung_start_time = apply_swing(ctx.current_time, ctx.swing);
    let beat_in_measure = ctx.current_time - ctx.measure_start_time;
    // Key format: partIdx_staffIdx_midiNote_timestamp
    let osmd_match_key = format!("{}_{}_{:.3}_{:.3}", ctx.part_idx, ctx.staff_idx, display_midi, ctx.osmd_quarter_time);

    // Tie key includes part and staff to prevent cross-staff interference
    let tie_key: TieKey = (ctx.part_idx, ctx.staff_idx, midi_note);

    if note.tie_start && !note.tie_stop {
        // Start of a tied group - create note and track it for duration extension
        let note_idx = notes.len();
        notes.push(PlaybackNote {
            midi_note,
            display_midi_note: display_midi,
            start_time: ctx.current_time,
            swung_start_time,
            duration: ctx.duration,
            audio_duration: ctx.duration, // Will be extended as we process tied notes
            velocity: ctx.velocity,
            note_index: *note_index,
            measure_number: ctx.measure_number,
            beat_in_measure,
            osmd_timestamp: ctx.osmd_quarter_time,
            osmd_match_key,
            instrument: ctx.instrument.clone(),
            source_span: ctx.source_span,
        });
        *note_index += 1;
        pending_ties.insert(tie_key, (note_idx, ctx.duration));
    } else if note.tie_stop && note.tie_start {
        // Middle of a tied group - create visual-only note and extend first note's audio_duration
        notes.push(PlaybackNote {
            midi_note,
            display_midi_note: display_midi,
            start_time: ctx.current_time,
            swung_start_time,
            duration: ctx.duration,
            audio_duration: 0.0, // No audio - first note plays the combined duration
            velocity: ctx.velocity,
            note_index: *note_index,
            measure_number: ctx.measure_number,
            beat_in_measure,
            osmd_timestamp: ctx.osmd_quarter_time,
            osmd_match_key,
            instrument: ctx.instrument.clone(),
            source_span: ctx.source_span,
        });
        *note_index += 1;
        // Extend first note's audio_duration
        if let Some((idx, accumulated)) = pending_ties.get(&tie_key).copied() {
            notes[idx].audio_duration = accumulated + ctx.duration;
            pending_ties.insert(tie_key, (idx, accumulated + ctx.duration));
        }
    } else if note.tie_stop && !note.tie_start {
        // End of a tied group - create visual-only note and extend first note's audio_duration
        notes.push(PlaybackNote {
            midi_note,
            display_midi_note: display_midi,
            start_time: ctx.current_time,
            swung_start_time,
            duration: ctx.duration,
            audio_duration: 0.0, // No audio - first note plays the combined duration
            velocity: ctx.velocity,
            note_index: *note_index,
            measure_number: ctx.measure_number,
            beat_in_measure,
            osmd_timestamp: ctx.osmd_quarter_time,
            osmd_match_key,
            instrument: ctx.instrument.clone(),
            source_span: ctx.source_span,
        });
        *note_index += 1;
        // Extend first note's audio_duration
        if let Some((idx, accumulated)) = pending_ties.remove(&tie_key) {
            notes[idx].audio_duration = accumulated + ctx.duration;
        }
    } else {
        // Regular note (not tied)
        notes.push(PlaybackNote {
            midi_note,
            display_midi_note: display_midi,
            start_time: ctx.current_time,
            swung_start_time,
            duration: ctx.duration,
            audio_duration: ctx.duration, // Same as visual duration
            velocity: ctx.velocity,
            note_index: *note_index,
            measure_number: ctx.measure_number,
            beat_in_measure,
            osmd_timestamp: ctx.osmd_quarter_time,
            osmd_match_key,
            instrument: ctx.instrument.clone(),
            source_span: ctx.source_span,
        });
        *note_index += 1;
        pending_ties.remove(&tie_key);
    }
}

/// Pending two-note tremolo information
/// Stores the first note of a two-note tremolo pair while waiting for the second note
struct PendingTremolo {
    midi_note: u8,
    display_midi: u8,
    start_time: f64,
    duration: f64,
    strokes: u8,
    velocity: u8,
    measure_number: usize,
    beat_in_measure: f64,
    osmd_quarter_time: f64,
    instrument: Option<String>,
    source_span: Option<SourceSpan>,
}

/// Generate playback notes for a two-note tremolo (rapid alternation between two pitches)
///
/// The tremolo stroke count determines the subdivision:
/// - 1 stroke = eighth note alternations
/// - 2 strokes = sixteenth note alternations
/// - 3 strokes = 32nd note alternations
fn generate_tremolo_notes(
    first: &PendingTremolo,
    second_midi: u8,
    second_display_midi: u8,
    total_duration: f64,
    note_index: &mut usize,
    notes: &mut Vec<PlaybackNote>,
    swing: Option<SwingType>,
    part_idx: usize,
    staff_idx: usize,
) {
    // Calculate alternation duration based on stroke count
    // Strokes: 1 = eighths (0.5 beats), 2 = sixteenths (0.25 beats), 3 = 32nds (0.125 beats)
    let alternation_duration = match first.strokes {
        1 => 0.5,
        2 => 0.25,
        3 => 0.125,
        _ => 0.25, // Default to sixteenths
    };

    // Calculate number of alternations that fit in the total duration
    let num_alternations = (total_duration / alternation_duration).round() as usize;
    let num_alternations = num_alternations.max(2); // At least 2 notes

    // Adjust duration to evenly divide
    let actual_duration = total_duration / num_alternations as f64;

    let mut current_time = first.start_time;

    for i in 0..num_alternations {
        let is_first_pitch = i % 2 == 0;
        let (midi, display_midi) = if is_first_pitch {
            (first.midi_note, first.display_midi)
        } else {
            (second_midi, second_display_midi)
        };

        let swung_start_time = apply_swing(current_time, swing);
        let beat_in_measure = first.beat_in_measure + (i as f64 * actual_duration);
        let osmd_match_key = format!("{}_{}_{:.3}_{:.3}", part_idx, staff_idx, display_midi, first.osmd_quarter_time);

        notes.push(PlaybackNote {
            midi_note: midi,
            display_midi_note: display_midi,
            start_time: current_time,
            swung_start_time,
            duration: actual_duration,
            audio_duration: actual_duration,
            velocity: first.velocity,
            note_index: *note_index,
            measure_number: first.measure_number,
            beat_in_measure,
            osmd_timestamp: first.osmd_quarter_time,
            osmd_match_key,
            instrument: first.instrument.clone(),
            source_span: first.source_span,
        });

        *note_index += 1;
        current_time += actual_duration;
    }
}

/// Check if a note has TremoloStart ornament and return stroke count if so
fn get_tremolo_start(note: &Note) -> Option<u8> {
    note.ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStart(strokes) = o { Some(*strokes) } else { None }
    })
}

/// Check if a note has TremoloStop ornament and return stroke count if so
fn get_tremolo_stop(note: &Note) -> Option<u8> {
    note.ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStop(strokes) = o { Some(*strokes) } else { None }
    })
}

/// Check if ornaments slice has TremoloStart and return stroke count if so
fn get_ornament_tremolo_start(ornaments: &[Ornament]) -> Option<u8> {
    ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStart(strokes) = o { Some(*strokes) } else { None }
    })
}

/// Check if ornaments slice has TremoloStop and return stroke count if so
fn get_ornament_tremolo_stop(ornaments: &[Ornament]) -> Option<u8> {
    ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStop(strokes) = o { Some(*strokes) } else { None }
    })
}

/// Apply swing timing to a note's start time.
///
/// Swing delays off-beat notes to create a triplet feel. Standard jazz swing uses
/// a 2:1 ratio where on-beat notes stay in place and off-beat notes are delayed.
///
/// For eighth note swing (/): affects notes starting at 0.5, 1.5, 2.5, etc. (the "and" beats)
/// For sixteenth note swing (//): affects notes starting at 0.25, 0.75, 1.25, etc.
///
/// Triplets naturally don't fall on these positions, so they won't be affected.
fn apply_swing(start_time: f64, swing: Option<SwingType>) -> f64 {
    let swing_type = match swing {
        Some(s) => s,
        None => return start_time,
    };

    // Swing ratio: 2:1 triplet feel (downbeat gets 2/3, upbeat gets 1/3)
    let swing_ratio = 2.0 / 3.0;

    // Determine the swing grid based on swing type
    // For eighth note swing: off-beats are at 0.5, 1.5, 2.5... (the "and" of each beat)
    // For sixteenth note swing: off-beats are at 0.25, 0.75, 1.25, 1.75...
    let swing_grid = match swing_type {
        SwingType::Eighth => 0.5,
        SwingType::Sixteenth => 0.25,
    };

    // Find position within the swing pair (0 to swing_grid*2)
    let pair_length = swing_grid * 2.0; // One beat for eighths, half beat for sixteenths
    let position_in_pair = start_time % pair_length;

    // Check if this note is on the off-beat (second half of the pair)
    // Use epsilon for floating point comparison
    let epsilon = 0.01;
    let is_off_beat = (position_in_pair - swing_grid).abs() < epsilon;

    if is_off_beat {
        // This is an off-beat - delay it to 2/3 of the pair
        let pair_start = (start_time / pair_length).floor() * pair_length;
        return pair_start + (pair_length * swing_ratio);
    }

    // On-beat or non-grid position (like triplets) - no adjustment
    start_time
}

/// Build an expanded sequence of measure indices that respects repeats and volta endings.
///
/// This function handles:
/// - Simple repeats: <repeat> ... </repeat> plays the section twice
/// - Volta endings: <end:1> and <end:2> endings for first/second time through
/// - Nested structure: repeat sections with different endings
///
/// Returns a Vec of (original_measure_index, osmd_measure_index) pairs.
/// - original_measure_index: index into score.measures for getting the notes
/// - osmd_measure_index: index for OSMD visual matching (always linear 0, 1, 2...)
fn build_playback_sequence(measures: &[Measure]) -> Vec<(usize, usize)> {
    let mut sequence = Vec::new();
    let mut i = 0;
    let mut osmd_idx = 0;

    while i < measures.len() {
        // Check if this measure starts a repeat section
        if measures[i].repeat_start {
            // Find the matching repeat end and endings
            let repeat_start_idx = i;
            let mut repeat_end_idx = i;
            let mut first_ending_start: Option<usize> = None;
            let mut second_ending_start: Option<usize> = None;

            // Scan forward to find repeat end and endings (within or after the repeat)
            let mut j = i;
            while j < measures.len() {
                if let Some(Ending::First) = measures[j].ending {
                    if first_ending_start.is_none() {
                        first_ending_start = Some(j);
                    }
                }
                if let Some(Ending::Second) = measures[j].ending {
                    if second_ending_start.is_none() {
                        second_ending_start = Some(j);
                    }
                }
                if measures[j].repeat_end {
                    repeat_end_idx = j;
                    // If we have a second ending, keep scanning for it past the repeat_end
                    if second_ending_start.is_none() {
                        // Check if there's a second ending right after
                        if j + 1 < measures.len() {
                            if let Some(Ending::Second) = measures[j + 1].ending {
                                second_ending_start = Some(j + 1);
                            }
                        }
                    }
                    break;
                }
                j += 1;
            }

            // If we didn't find a repeat end, treat as no repeat
            if repeat_end_idx == i && !measures[i].repeat_end {
                sequence.push((i, osmd_idx));
                osmd_idx += 1;
                i += 1;
                continue;
            }

            // Determine the end of main section (before any volta endings)
            let main_section_end = first_ending_start.unwrap_or(repeat_end_idx + 1);

            // First pass through the repeated section
            if first_ending_start.is_some() {
                // Play main section (up to first ending)
                for k in repeat_start_idx..main_section_end {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
                // Play first ending (up to repeat_end inclusive)
                for k in main_section_end..=repeat_end_idx {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
            } else {
                // No volta endings - just play through
                for k in repeat_start_idx..=repeat_end_idx {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
            }

            // Second pass through the repeated section
            if let Some(second_start) = second_ending_start {
                // Play main section again
                for k in repeat_start_idx..main_section_end {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
                // Play second ending (one measure typically)
                // Find where second ending ends (until next repeat_start, repeat_end, or end of score)
                let mut second_ending_end = second_start;
                for k in (second_start + 1)..measures.len() {
                    if measures[k].repeat_start || measures[k].ending.is_some() {
                        break;
                    }
                    second_ending_end = k;
                }
                for k in second_start..=second_ending_end {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
                i = second_ending_end + 1;
            } else if first_ending_start.is_some() {
                // Has first ending but no second - still repeat main section and skip first ending
                for k in repeat_start_idx..main_section_end {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
                i = repeat_end_idx + 1;
            } else {
                // No volta endings - just repeat the section
                for k in repeat_start_idx..=repeat_end_idx {
                    sequence.push((k, osmd_idx));
                    osmd_idx += 1;
                }
                i = repeat_end_idx + 1;
            }
        } else if measures[i].repeat_end && !measures[i].repeat_start {
            // Repeat end without a start - find implicit start (beginning or after previous repeat)
            // For now, treat as start of score for simple cases
            sequence.push((i, osmd_idx));
            osmd_idx += 1;

            // Replay from beginning to here
            for k in 0..=i {
                sequence.push((k, osmd_idx));
                osmd_idx += 1;
            }
            i += 1;
        } else {
            // Regular measure - just add it
            sequence.push((i, osmd_idx));
            osmd_idx += 1;
            i += 1;
        }
    }

    sequence
}

/// Generate playback data from a Gen source string
///
/// Returns timing and MIDI note information for audio playback and visual highlighting.
///
/// # Parameters
/// - `source`: Gen source code string
/// - `clef`: "treble" or "bass" - affects display MIDI notes
/// - `octave_shift`: Shift playback pitch by N octaves (-2 to +2 typical)
/// - `instrument_group`: Reserved for future mod point support (currently unused)
///
/// # Returns
/// `PlaybackData` containing:
/// - MIDI notes with timing (for audio playback)
/// - Display MIDI notes (for visual note matching with OSMD)
/// - Chord accompaniment
/// - Tempo in BPM
///
/// # Timing System
/// This function maintains **two separate timing tracks**:
///
/// ## 1. Playback Time (current_time)
/// - Used for actual audio playback
/// - Correctly calculates triplet durations
/// - Example: Quarter note triplet = 0.667 beats per note
///
/// ## 2. OSMD Time (osmd_time)
/// - Used for visual note matching with OpenSheetMusicDisplay
/// - Uses MusicXML quantized durations
/// - Example: Quarter note triplet = 0.5 beats per note (MusicXML quantization)
///
/// This dual-timing system ensures:
/// - Audio plays back at correct speed (using playback time)
/// - Visual highlighting matches the rendered sheet music (using OSMD time)
///
/// # MIDI Note System
/// Each `PlaybackNote` contains two MIDI values:
///
/// ## Concert Pitch (midi_note)
/// - Used for audio playback
/// - Unaffected by clef setting
/// - Example: Treble C4 = 60, Bass C4 = 60 (same pitch)
///
/// ## Display MIDI (display_midi_note)
/// - Used for matching visual notes on the staff
/// - Includes clef offset
/// - Example: Treble C4 = 60, Bass C4 = 36 (shows 2 octaves lower on staff)
///
/// # Tie Handling
/// Tied notes are handled specially:
/// - Tie start: Creates first note with full duration accumulation
/// - Tie middle: Extends first note's duration (no new note created for audio)
/// - Tie end: Finalizes the total duration
/// - Only the first note in a tied group produces audio
///
/// # Example
/// ```rust
/// use gen::playback::generate_playback_data;
///
/// let source = "C D E F";
/// let data = generate_playback_data(source, "treble", 0, None, None, None).unwrap();
///
/// assert_eq!(data.notes.len(), 4);
/// assert_eq!(data.tempo, 120); // Default tempo
/// assert_eq!(data.notes[0].midi_note, 60); // C4
/// ```
pub fn generate_playback_data(
    source: &str,
    clef: &str,
    octave_shift: i8,
    instrument_group: Option<&str>,
    transpose_key: Option<&str>,
    additional_transpose: Option<i8>,
) -> Result<PlaybackData, GenError> {
    let score = parse(source)?;

    // Handle multi-part scores
    if score.is_multi_part() {
        return generate_multi_part_playback_data(&score);
    }

    // Calculate clef offset for display MIDI note calculation
    // Bass clef displays 2 octaves lower than treble
    let clef_offset = match clef {
        "bass" => -2,  // Bass clef is 2 octaves lower
        _ => 0,        // Treble clef is the base
    };

    // Calculate transposition offset for display MIDI (in semitones)
    // For transposing instruments, the written pitch is transposed UP from concert pitch
    // E.g., Eb instrument: concert C (60) appears as D (62) on the page, so chromatic = +2 semitones
    let transposition_chromatic: i8 = if let Some(key) = transpose_key {
        crate::musicxml::Transposition::for_key(key)
            .map(|t| t.chromatic)
            .unwrap_or(0)
    } else {
        0
    };

    // Additional chromatic transposition affects both playback and display
    let additional_chromatic = additional_transpose.unwrap_or(0);

    // Total chromatic offset for display MIDI (includes instrument transposition + additional)
    let total_chromatic_offset = transposition_chromatic + additional_chromatic;

    let _group = instrument_group.and_then(InstrumentGroup::from_str); // Reserved for future mod point support

    // Extract swing setting early so we can use it while building notes
    let swing = score.metadata.swing.map(|s| match s {
        crate::ast::Swing::Eighth => SwingType::Eighth,
        crate::ast::Swing::Sixteenth => SwingType::Sixteenth,
    });

    let mut current_time = 0.0;      // Playback time (triplet-adjusted)
    let mut notes = Vec::new();
    let mut chords = Vec::new();
    let mut tempo_changes = Vec::new();
    let mut current_key = score.metadata.key_signature.clone();
    // Track pending ties by (part_idx, staff_idx, midi_note) -> (note index in notes vec, accumulated duration)
    let mut pending_ties: std::collections::HashMap<TieKey, (usize, f64)> = std::collections::HashMap::new();
    let mut note_index = 0usize;
    // Track current velocity (persists until next dynamic marking)
    let mut current_velocity: u8 = 80; // Default to mf
    // Track pending two-note tremolo (first note waiting for second)
    let mut pending_tremolo: Option<PendingTremolo> = None;

    // Calculate conversion factor from time-signature beats to quarter-note beats for OSMD matching
    // For 12/8 (beat_type=8): eighth note = 1 TS beat = 0.5 quarter notes, so multiply by 0.5
    // For 4/4 (beat_type=4): quarter note = 1 TS beat = 1.0 quarter note, so multiply by 1.0
    let osmd_to_quarter_multiplier = 4.0 / score.metadata.time_signature.beat_type as f64;

    // Pre-calculate OSMD timestamps for each measure (linear, ignoring repeats)
    // OSMD renders the sheet music linearly, so we need to use the original timestamps
    // when we repeat back to an earlier measure for highlighting to match.
    let mut measure_osmd_times: Vec<f64> = Vec::with_capacity(score.measures.len());
    let mut osmd_time = 0.0;
    for measure in &score.measures {
        measure_osmd_times.push(osmd_time);
        for element in &measure.elements {
            osmd_time += element_osmd_duration(element, &score.metadata.time_signature);
        }
    }

    // Build expanded sequence that respects repeats
    let playback_sequence = build_playback_sequence(&score.measures);

    for (measure_idx, _osmd_measure_idx) in &playback_sequence {
        let measure = &score.measures[*measure_idx];
        let measure_number = measure_idx + 1; // 1-indexed (original measure number)
        let measure_start_time = current_time;

        // Get OSMD time for this measure from pre-calculated values
        // This ensures repeated measures use their original OSMD timestamps for highlighting
        let measure_osmd_start = measure_osmd_times[*measure_idx];
        let mut element_osmd_offset = 0.0;

        // Check for key changes
        if let Some(new_key) = &measure.key_change {
            current_key = new_key.clone();
        }

        // Check for tempo changes
        if let Some(new_tempo) = &measure.tempo_change {
            tempo_changes.push(TempoChange {
                beat: current_time,
                tempo: new_tempo.to_quarter_note_bpm() as u16,
            });
        }

        // Track sticky accidentals within this measure
        // An accidental on a note applies to all subsequent notes of the same pitch in the measure
        let mut accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();

        for element in &measure.elements {
            // Convert duration to quarter-note beats to match the quarter-note BPM we return
            let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
            let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);

            // Calculate the OSMD timestamp for this element using pre-calculated measure start
            let element_osmd_time = measure_osmd_start + element_osmd_offset;
            let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;

            match element {
                Element::Note(note) => {
                    // Handle chord symbol if present
                    if let Some(chord_ann) = &note.chord {
                        process_chord_annotation(chord_ann, current_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                    }

                    // Update velocity if this note has a dynamic marking
                    if let Some(vel) = note.dynamic.to_velocity() {
                        current_velocity = vel;
                    }

                    update_accidental_state(note, &mut accidental_state);

                    // Calculate MIDI notes for this note
                    let base_midi = note.to_midi_note(&current_key, octave_shift, &accidental_state);
                    let midi_note = (base_midi as i16 + additional_chromatic as i16).clamp(0, 127) as u8;
                    let display_midi = (base_midi as i16 + (clef_offset * 12 + total_chromatic_offset) as i16).clamp(0, 127) as u8;

                    // Check for two-note tremolo
                    if let Some(strokes) = get_tremolo_start(note) {
                        // Start of two-note tremolo - store first note info
                        let beat_in_measure = current_time - measure_start_time;
                        pending_tremolo = Some(PendingTremolo {
                            midi_note,
                            display_midi,
                            start_time: current_time,
                            duration,
                            strokes,
                            velocity: current_velocity,
                            measure_number,
                            beat_in_measure,
                            osmd_quarter_time,
                            instrument: None,
                            source_span: note.source_span,
                        });
                    } else if get_tremolo_stop(note).is_some() {
                        // End of two-note tremolo - generate alternating notes
                        // Total duration equals ONE note's duration (both notes share the time)
                        if let Some(first) = pending_tremolo.take() {
                            let total_duration = first.duration; // Use first note's duration as total
                            generate_tremolo_notes(
                                &first,
                                midi_note,
                                display_midi,
                                total_duration,
                                &mut note_index,
                                &mut notes,
                                swing,
                                0,
                                0,
                            );
                        }
                    } else {
                        // Regular note processing
                        let ctx = NoteContext {
                            current_key: &current_key,
                            accidental_state: &accidental_state,
                            base_octave_shift: octave_shift,
                            playback_semitone_offset: additional_chromatic as i16,
                            display_semitone_offset: (clef_offset * 12 + total_chromatic_offset) as i16,
                            current_time,
                            measure_start_time,
                            measure_number,
                            osmd_quarter_time,
                            duration,
                            velocity: current_velocity,
                            swing,
                            part_idx: 0,
                            staff_idx: 0,
                            instrument: None,
                            source_span: note.source_span,
                        };
                        process_note_with_ties(note, &ctx, &mut note_index, &mut notes, &mut pending_ties);
                    }
                }
                Element::Rest { chord, source_span, .. } => {
                    // Handle chord symbol on rest if present
                    if let Some(chord_ann) = chord {
                        process_chord_annotation(chord_ann, current_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                    }
                    // Rests clear any pending ties for this staff
                    clear_ties_for_staff(&mut pending_ties, 0, 0);

                    // Emit rest as a PlaybackNote with midi_note=0 for editor highlighting
                    // (midiNote 0 is never a playable note, so it's a safe marker for rests)
                    let beat_in_measure = current_time - measure_start_time;
                    notes.push(PlaybackNote {
                        midi_note: 0,           // Marker for rest
                        display_midi_note: 0,
                        start_time: current_time,
                        swung_start_time: current_time, // Rests don't swing
                        duration,
                        audio_duration: 0.0,    // No audio for rests
                        velocity: 0,
                        note_index,
                        measure_number,
                        beat_in_measure,
                        osmd_timestamp: osmd_quarter_time,
                        osmd_match_key: String::new(), // No OSMD matching for rests
                        instrument: None,
                        source_span: *source_span,
                    });
                    note_index += 1;
                }
                Element::Chord { notes: chord_notes, dynamic, ornaments, source_span, .. } => {
                    // Update velocity if this chord has a dynamic marking
                    if let Some(vel) = dynamic.to_velocity() {
                        current_velocity = vel;
                    }

                    // Check for two-note tremolo on the chord
                    if let Some(strokes) = get_ornament_tremolo_start(ornaments) {
                        // Start of two-note tremolo - store first chord's info (use first note's pitch)
                        if let Some(first_note) = chord_notes.first() {
                            update_accidental_state(first_note, &mut accidental_state);
                            let base_midi = first_note.to_midi_note(&current_key, octave_shift, &accidental_state);
                            let midi_note = (base_midi as i16 + additional_chromatic as i16).clamp(0, 127) as u8;
                            let display_midi = (base_midi as i16 + (clef_offset * 12 + total_chromatic_offset) as i16).clamp(0, 127) as u8;
                            let beat_in_measure = current_time - measure_start_time;
                            pending_tremolo = Some(PendingTremolo {
                                midi_note,
                                display_midi,
                                start_time: current_time,
                                duration,
                                strokes,
                                velocity: current_velocity,
                                measure_number,
                                beat_in_measure,
                                osmd_quarter_time,
                                instrument: None,
                                source_span: *source_span,
                            });
                        }
                    } else if get_ornament_tremolo_stop(ornaments).is_some() {
                        // End of two-note tremolo - generate alternating notes
                        // Total duration equals ONE chord's duration (both chords share the time)
                        if let Some(first) = pending_tremolo.take() {
                            if let Some(first_note) = chord_notes.first() {
                                update_accidental_state(first_note, &mut accidental_state);
                                let base_midi = first_note.to_midi_note(&current_key, octave_shift, &accidental_state);
                                let midi_note = (base_midi as i16 + additional_chromatic as i16).clamp(0, 127) as u8;
                                let display_midi = (base_midi as i16 + (clef_offset * 12 + total_chromatic_offset) as i16).clamp(0, 127) as u8;
                                let total_duration = first.duration; // Use first chord's duration as total
                                generate_tremolo_notes(
                                    &first,
                                    midi_note,
                                    display_midi,
                                    total_duration,
                                    &mut note_index,
                                    &mut notes,
                                    swing,
                                    0,
                                    0,
                                );
                            }
                        }
                    } else {
                        // Regular chord processing - handle ties for each note in the chord
                        // All notes in the chord share the chord's source_span
                        for note in chord_notes {
                            update_accidental_state(note, &mut accidental_state);

                            let ctx = NoteContext {
                                current_key: &current_key,
                                accidental_state: &accidental_state,
                                base_octave_shift: octave_shift,
                                playback_semitone_offset: additional_chromatic as i16,
                                display_semitone_offset: (clef_offset * 12 + total_chromatic_offset) as i16,
                                current_time,
                                measure_start_time,
                                measure_number,
                                osmd_quarter_time,
                                duration,
                                velocity: current_velocity,
                                swing,
                                part_idx: 0,
                                staff_idx: 0,
                                instrument: None,
                                source_span: *source_span,
                            };
                            process_note_with_ties(note, &ctx, &mut note_index, &mut notes, &mut pending_ties);
                        }
                    }
                }
            }

            current_time += duration;            // Playback time (triplet-adjusted)
            element_osmd_offset += osmd_duration; // Track position within measure for OSMD
        }

        // Process additional voices (voice 2, 3, etc.)
        // These play simultaneously with voice 1, starting at measure_start_time
        for voice in &measure.voices {
            let mut voice_time = measure_start_time;
            let mut voice_osmd_offset = 0.0;
            let mut voice_accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();

            for element in voice {
                let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                let element_osmd_time = measure_osmd_start + voice_osmd_offset;
                let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;

                match element {
                    Element::Note(note) => {
                        if let Some(chord_ann) = &note.chord {
                            process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                        }
                        if let Some(vel) = note.dynamic.to_velocity() {
                            current_velocity = vel;
                        }
                        update_accidental_state(note, &mut voice_accidental_state);

                        let ctx = NoteContext {
                            current_key: &current_key,
                            accidental_state: &voice_accidental_state,
                            base_octave_shift: octave_shift,
                            playback_semitone_offset: additional_chromatic as i16,
                            display_semitone_offset: (clef_offset * 12 + total_chromatic_offset) as i16,
                            current_time: voice_time,
                            measure_start_time,
                            measure_number,
                            osmd_quarter_time,
                            duration,
                            velocity: current_velocity,
                            swing,
                            part_idx: 0,
                            staff_idx: 0,
                            instrument: None,
                            source_span: note.source_span,
                        };
                        process_note_with_ties(note, &ctx, &mut note_index, &mut notes, &mut pending_ties);
                    }
                    Element::Rest { chord, source_span, .. } => {
                        if let Some(chord_ann) = chord {
                            process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                        }
                        clear_ties_for_staff(&mut pending_ties, 0, 0);

                        // Emit rest for editor highlighting
                        let beat_in_measure = voice_time - measure_start_time;
                        notes.push(PlaybackNote {
                            midi_note: 0,
                            display_midi_note: 0,
                            start_time: voice_time,
                            swung_start_time: voice_time,
                            duration,
                            audio_duration: 0.0,
                            velocity: 0,
                            note_index,
                            measure_number,
                            beat_in_measure,
                            osmd_timestamp: osmd_quarter_time,
                            osmd_match_key: String::new(),
                            instrument: None,
                            source_span: *source_span,
                        });
                        note_index += 1;
                    }
                    Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                        if let Some(vel) = dynamic.to_velocity() {
                            current_velocity = vel;
                        }
                        for note in chord_notes {
                            update_accidental_state(note, &mut voice_accidental_state);
                            let ctx = NoteContext {
                                current_key: &current_key,
                                accidental_state: &voice_accidental_state,
                                base_octave_shift: octave_shift,
                                playback_semitone_offset: additional_chromatic as i16,
                                display_semitone_offset: (clef_offset * 12 + total_chromatic_offset) as i16,
                                current_time: voice_time,
                                measure_start_time,
                                measure_number,
                                osmd_quarter_time,
                                duration,
                                velocity: current_velocity,
                                swing,
                                part_idx: 0,
                                staff_idx: 0,
                                instrument: None,
                                source_span: *source_span,
                            };
                            process_note_with_ties(note, &ctx, &mut note_index, &mut notes, &mut pending_ties);
                        }
                    }
                }

                voice_time += duration;
                voice_osmd_offset += osmd_duration;
            }
        }
    }

    // Times are in quarter-note beats (converted from time-signature beats via osmd_to_quarter_multiplier)
    // We return quarter-note equivalent BPM, so the frontend can calculate:
    // time_seconds = start_time / (tempo / 60)
    // With both tempo and times in quarter-note units, this gives correct playback speed

    // Return quarter-note equivalent BPM for a unified playback API
    let quarter_note_bpm = if let Some(ref tempo) = score.metadata.tempo {
        tempo.to_quarter_note_bpm() as u16
    } else {
        120 // Default quarter-note BPM
    };

    Ok(PlaybackData {
        tempo: quarter_note_bpm,
        notes,
        chords,
        swing,
        tempo_changes,
    })
}

/// Generate playback data for multi-part scores
/// All parts are combined into a single playback stream
fn generate_multi_part_playback_data(score: &Score) -> Result<PlaybackData, GenError> {
    let mut notes = Vec::new();
    let mut chords = Vec::new();
    let mut tempo_changes = Vec::new();

    let osmd_to_quarter_multiplier = 4.0 / score.metadata.time_signature.beat_type as f64;

    // Extract swing setting early so we can use it while building notes
    let swing = score.metadata.swing.map(|s| match s {
        crate::ast::Swing::Eighth => SwingType::Eighth,
        crate::ast::Swing::Sixteenth => SwingType::Sixteenth,
    });

    // Global note index across all parts
    let mut global_note_index = 0usize;

    // Process each part
    for (part_idx, part) in score.parts.iter().enumerate() {
        let mut current_time = 0.0;
        let mut current_key = score.metadata.key_signature.clone();
        // Track pending ties by (part_idx, staff_idx, midi_note) -> (note index in notes vec, accumulated duration)
        let mut pending_ties: std::collections::HashMap<TieKey, (usize, f64)> = std::collections::HashMap::new();
        // Track current velocity per part (persists until next dynamic marking)
        let mut current_velocity: u8 = 80; // Default to mf

        // Get the instrument's octave shift for proper playback
        let part_octave_shift = part.instrument.octave_shift();

        // Get the instrument soundfont ID for playback routing
        let instrument_id = part.instrument.soundfont_id().to_string();

        // Calculate written notation transposition offset for playback
        // When written_notation is Transposed, notes in AST are in written pitch,
        // so we need to apply the instrument's transposition to get concert pitch for playback
        let written_notation_offset: i8 = match score.metadata.written_notation {
            WrittenNotation::Transposed => part.instrument.transposition(),
            WrittenNotation::Concert => 0,
        };

        // Pre-calculate OSMD timestamps for each measure in this part
        let mut measure_osmd_times: Vec<f64> = Vec::with_capacity(part.measures.len());
        let mut osmd_time = 0.0;
        for measure in &part.measures {
            measure_osmd_times.push(osmd_time);
            // For grand staff, use treble_elements for OSMD timing (both staves have same duration)
            if let Some(ref treble_elements) = measure.treble_elements {
                for element in treble_elements {
                    osmd_time += element_osmd_duration(element, &score.metadata.time_signature);
                }
            } else {
                for element in &measure.elements {
                    osmd_time += element_osmd_duration(element, &score.metadata.time_signature);
                }
            }
        }

        // Build playback sequence (handles repeats)
        let playback_sequence = build_playback_sequence(&part.measures);

        for (measure_idx, _osmd_measure_idx) in &playback_sequence {
            let measure = &part.measures[*measure_idx];
            let measure_number = measure_idx + 1; // 1-indexed
            let measure_start_time = current_time;
            let measure_osmd_start = measure_osmd_times[*measure_idx];
            let mut element_osmd_offset = 0.0;

            // Check for key changes
            if let Some(new_key) = &measure.key_change {
                current_key = new_key.clone();
            }

            // Check for tempo changes (only collect from first part to avoid duplicates)
            if part_idx == 0 {
                if let Some(new_tempo) = &measure.tempo_change {
                    tempo_changes.push(TempoChange {
                        beat: current_time,
                        tempo: new_tempo.to_quarter_note_bpm() as u16,
                    });
                }
            }

            // Track sticky accidentals within this measure
            let mut accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();

            // For grand staff (piano), process treble and bass elements
            // They play simultaneously, so we process each staff separately then take max duration
            let is_grand_staff = measure.treble_elements.is_some() || measure.bass_elements.is_some();

            if is_grand_staff {
                let mut treble_duration = 0.0;
                let mut bass_duration = 0.0;

                // Process treble elements
                if let Some(ref treble_elements) = measure.treble_elements {
                    let mut treble_time = current_time;
                    let mut treble_osmd_offset = 0.0;

                    for element in treble_elements {
                        let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                        let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                        let element_osmd_time = measure_osmd_start + treble_osmd_offset;
                        let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;

                        let octave_semitones = part_octave_shift as i16 * 12;

                        match element {
                            Element::Note(note) => {
                                if let Some(chord_ann) = &note.chord {
                                    process_chord_annotation(chord_ann, treble_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                if let Some(vel) = note.dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                update_accidental_state(note, &mut accidental_state);

                                let ctx = NoteContext {
                                    current_key: &current_key,
                                    accidental_state: &accidental_state,
                                    base_octave_shift: 0,
                                    playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                    display_semitone_offset: octave_semitones,
                                    current_time: treble_time,
                                    measure_start_time,
                                    measure_number,
                                    osmd_quarter_time,
                                    duration,
                                    velocity: current_velocity,
                                    swing,
                                    part_idx,
                                    staff_idx: 0,
                                    instrument: Some(instrument_id.clone()),
                                    source_span: note.source_span,
                                };
                                process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                            }
                            Element::Rest { chord, source_span, .. } => {
                                if let Some(chord_ann) = chord {
                                    process_chord_annotation(chord_ann, treble_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                // Only clear ties for treble staff (staff_idx 0), not bass
                                clear_ties_for_staff(&mut pending_ties, part_idx, 0);

                                // Emit rest as a PlaybackNote with midi_note=0 for editor highlighting
                                let beat_in_measure = treble_time - measure_start_time;
                                notes.push(PlaybackNote {
                                    midi_note: 0,
                                    display_midi_note: 0,
                                    start_time: treble_time,
                                    swung_start_time: treble_time,
                                    duration,
                                    audio_duration: 0.0,
                                    velocity: 0,
                                    note_index: global_note_index,
                                    measure_number,
                                    beat_in_measure,
                                    osmd_timestamp: osmd_quarter_time,
                                    osmd_match_key: String::new(),
                                    instrument: Some(instrument_id.clone()),
                                    source_span: *source_span,
                                });
                                global_note_index += 1;
                            }
                            Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                                if let Some(vel) = dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                for note in chord_notes {
                                    update_accidental_state(note, &mut accidental_state);
                                    let ctx = NoteContext {
                                        current_key: &current_key,
                                        accidental_state: &accidental_state,
                                        base_octave_shift: 0,
                                        playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                        display_semitone_offset: octave_semitones,
                                        current_time: treble_time,
                                        measure_start_time,
                                        measure_number,
                                        osmd_quarter_time,
                                        duration,
                                        velocity: current_velocity,
                                        swing,
                                        part_idx,
                                        staff_idx: 0,
                                        instrument: Some(instrument_id.clone()),
                                        source_span: *source_span,
                                    };
                                    process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                                }
                            }
                        }

                        treble_time += duration;
                        treble_osmd_offset += osmd_duration;
                    }
                    treble_duration = treble_time - current_time;
                }

                // Process bass elements (reset accidental state for bass staff)
                let mut bass_accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();

                if let Some(ref bass_elements) = measure.bass_elements {
                    let mut bass_time = current_time;
                    let mut bass_osmd_offset = 0.0;

                    for element in bass_elements {
                        let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                        let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                        let element_osmd_time = measure_osmd_start + bass_osmd_offset;
                        let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;

                        let octave_semitones = part_octave_shift as i16 * 12;

                        match element {
                            Element::Note(note) => {
                                if let Some(chord_ann) = &note.chord {
                                    process_chord_annotation(chord_ann, bass_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                if let Some(vel) = note.dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                update_accidental_state(note, &mut bass_accidental_state);

                                // Bass clef octave shift: -1 octave = -12 semitones
                                let bass_octave_semitones = octave_semitones - 12;

                                let ctx = NoteContext {
                                    current_key: &current_key,
                                    accidental_state: &bass_accidental_state,
                                    base_octave_shift: 0,
                                    playback_semitone_offset: bass_octave_semitones + written_notation_offset as i16,
                                    display_semitone_offset: bass_octave_semitones,
                                    current_time: bass_time,
                                    measure_start_time,
                                    measure_number,
                                    osmd_quarter_time,
                                    duration,
                                    velocity: current_velocity,
                                    swing,
                                    part_idx,
                                    staff_idx: 1, // Second staff (bass)
                                    instrument: Some(instrument_id.clone()),
                                    source_span: note.source_span,
                                };
                                process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                            }
                            Element::Rest { chord, source_span, .. } => {
                                if let Some(chord_ann) = chord {
                                    process_chord_annotation(chord_ann, bass_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                // Only clear ties for bass staff (staff_idx 1), not treble
                                clear_ties_for_staff(&mut pending_ties, part_idx, 1);

                                // Emit rest as a PlaybackNote with midi_note=0 for editor highlighting
                                let beat_in_measure = bass_time - measure_start_time;
                                notes.push(PlaybackNote {
                                    midi_note: 0,
                                    display_midi_note: 0,
                                    start_time: bass_time,
                                    swung_start_time: bass_time,
                                    duration,
                                    audio_duration: 0.0,
                                    velocity: 0,
                                    note_index: global_note_index,
                                    measure_number,
                                    beat_in_measure,
                                    osmd_timestamp: osmd_quarter_time,
                                    osmd_match_key: String::new(),
                                    instrument: Some(instrument_id.clone()),
                                    source_span: *source_span,
                                });
                                global_note_index += 1;
                            }
                            Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                                if let Some(vel) = dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                // Bass clef octave shift: -1 octave = -12 semitones
                                let bass_octave_semitones = octave_semitones - 12;
                                for note in chord_notes {
                                    update_accidental_state(note, &mut bass_accidental_state);
                                    let ctx = NoteContext {
                                        current_key: &current_key,
                                        accidental_state: &bass_accidental_state,
                                        base_octave_shift: 0,
                                        playback_semitone_offset: bass_octave_semitones + written_notation_offset as i16,
                                        display_semitone_offset: bass_octave_semitones,
                                        current_time: bass_time,
                                        measure_start_time,
                                        measure_number,
                                        osmd_quarter_time,
                                        duration,
                                        velocity: current_velocity,
                                        swing,
                                        part_idx,
                                        staff_idx: 1, // Second staff (bass)
                                        instrument: Some(instrument_id.clone()),
                                        source_span: *source_span,
                                    };
                                    process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                                }
                            }
                        }

                        bass_time += duration;
                        bass_osmd_offset += osmd_duration;
                    }
                    bass_duration = bass_time - current_time;
                }

                // Process additional treble voices
                for voice in &measure.treble_voices {
                    let mut voice_time = measure_start_time;
                    let mut voice_osmd_offset = 0.0;
                    let mut voice_accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();

                    for element in voice {
                        let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                        let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                        let element_osmd_time = measure_osmd_start + voice_osmd_offset;
                        let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;
                        let octave_semitones = part_octave_shift as i16 * 12;

                        match element {
                            Element::Note(note) => {
                                if let Some(chord_ann) = &note.chord {
                                    process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                if let Some(vel) = note.dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                update_accidental_state(note, &mut voice_accidental_state);

                                let ctx = NoteContext {
                                    current_key: &current_key,
                                    accidental_state: &voice_accidental_state,
                                    base_octave_shift: 0,
                                    playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                    display_semitone_offset: octave_semitones,
                                    current_time: voice_time,
                                    measure_start_time,
                                    measure_number,
                                    osmd_quarter_time,
                                    duration,
                                    velocity: current_velocity,
                                    swing,
                                    part_idx,
                                    staff_idx: 0,
                                    instrument: Some(instrument_id.clone()),
                                    source_span: note.source_span,
                                };
                                process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                            }
                            Element::Rest { chord, source_span, .. } => {
                                if let Some(chord_ann) = chord {
                                    process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                clear_ties_for_staff(&mut pending_ties, part_idx, 0);

                                let beat_in_measure = voice_time - measure_start_time;
                                notes.push(PlaybackNote {
                                    midi_note: 0,
                                    display_midi_note: 0,
                                    start_time: voice_time,
                                    swung_start_time: voice_time,
                                    duration,
                                    audio_duration: 0.0,
                                    velocity: 0,
                                    note_index: global_note_index,
                                    measure_number,
                                    beat_in_measure,
                                    osmd_timestamp: osmd_quarter_time,
                                    osmd_match_key: String::new(),
                                    instrument: Some(instrument_id.clone()),
                                    source_span: *source_span,
                                });
                                global_note_index += 1;
                            }
                            Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                                if let Some(vel) = dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                for note in chord_notes {
                                    update_accidental_state(note, &mut voice_accidental_state);
                                    let ctx = NoteContext {
                                        current_key: &current_key,
                                        accidental_state: &voice_accidental_state,
                                        base_octave_shift: 0,
                                        playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                        display_semitone_offset: octave_semitones,
                                        current_time: voice_time,
                                        measure_start_time,
                                        measure_number,
                                        osmd_quarter_time,
                                        duration,
                                        velocity: current_velocity,
                                        swing,
                                        part_idx,
                                        staff_idx: 0,
                                        instrument: Some(instrument_id.clone()),
                                        source_span: *source_span,
                                    };
                                    process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                                }
                            }
                        }

                        voice_time += duration;
                        voice_osmd_offset += osmd_duration;
                    }
                }

                // Process additional bass voices
                for voice in &measure.bass_voices {
                    let mut voice_time = measure_start_time;
                    let mut voice_osmd_offset = 0.0;
                    let mut voice_accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();
                    let octave_semitones = part_octave_shift as i16 * 12;
                    let bass_octave_semitones = octave_semitones - 12;

                    for element in voice {
                        let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                        let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                        let element_osmd_time = measure_osmd_start + voice_osmd_offset;
                        let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;

                        match element {
                            Element::Note(note) => {
                                if let Some(chord_ann) = &note.chord {
                                    process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                if let Some(vel) = note.dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                update_accidental_state(note, &mut voice_accidental_state);

                                let ctx = NoteContext {
                                    current_key: &current_key,
                                    accidental_state: &voice_accidental_state,
                                    base_octave_shift: 0,
                                    playback_semitone_offset: bass_octave_semitones + written_notation_offset as i16,
                                    display_semitone_offset: bass_octave_semitones,
                                    current_time: voice_time,
                                    measure_start_time,
                                    measure_number,
                                    osmd_quarter_time,
                                    duration,
                                    velocity: current_velocity,
                                    swing,
                                    part_idx,
                                    staff_idx: 1,
                                    instrument: Some(instrument_id.clone()),
                                    source_span: note.source_span,
                                };
                                process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                            }
                            Element::Rest { chord, source_span, .. } => {
                                if let Some(chord_ann) = chord {
                                    process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                                }
                                clear_ties_for_staff(&mut pending_ties, part_idx, 1);

                                let beat_in_measure = voice_time - measure_start_time;
                                notes.push(PlaybackNote {
                                    midi_note: 0,
                                    display_midi_note: 0,
                                    start_time: voice_time,
                                    swung_start_time: voice_time,
                                    duration,
                                    audio_duration: 0.0,
                                    velocity: 0,
                                    note_index: global_note_index,
                                    measure_number,
                                    beat_in_measure,
                                    osmd_timestamp: osmd_quarter_time,
                                    osmd_match_key: String::new(),
                                    instrument: Some(instrument_id.clone()),
                                    source_span: *source_span,
                                });
                                global_note_index += 1;
                            }
                            Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                                if let Some(vel) = dynamic.to_velocity() {
                                    current_velocity = vel;
                                }
                                for note in chord_notes {
                                    update_accidental_state(note, &mut voice_accidental_state);
                                    let ctx = NoteContext {
                                        current_key: &current_key,
                                        accidental_state: &voice_accidental_state,
                                        base_octave_shift: 0,
                                        playback_semitone_offset: bass_octave_semitones + written_notation_offset as i16,
                                        display_semitone_offset: bass_octave_semitones,
                                        current_time: voice_time,
                                        measure_start_time,
                                        measure_number,
                                        osmd_quarter_time,
                                        duration,
                                        velocity: current_velocity,
                                        swing,
                                        part_idx,
                                        staff_idx: 1,
                                        instrument: Some(instrument_id.clone()),
                                        source_span: *source_span,
                                    };
                                    process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                                }
                            }
                        }

                        voice_time += duration;
                        voice_osmd_offset += osmd_duration;
                    }
                }

                // Advance by the max duration of either staff
                current_time += treble_duration.max(bass_duration);
                continue; // Skip the regular elements loop below
            }

            // Regular single-staff processing
            for element in &measure.elements {
                // Convert duration to quarter-note beats to match the quarter-note BPM we return
                let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                let element_osmd_time = measure_osmd_start + element_osmd_offset;
                let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;

                // Multi-part uses octave shift in semitones and written notation transposition
                let octave_semitones = part_octave_shift as i16 * 12;

                match element {
                    Element::Note(note) => {
                        // Handle chord symbol if present
                        if let Some(chord_ann) = &note.chord {
                            process_chord_annotation(chord_ann, current_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                        }

                        // Update velocity if this note has a dynamic marking
                        if let Some(vel) = note.dynamic.to_velocity() {
                            current_velocity = vel;
                        }

                        update_accidental_state(note, &mut accidental_state);

                        let ctx = NoteContext {
                            current_key: &current_key,
                            accidental_state: &accidental_state,
                            base_octave_shift: 0, // Multi-part applies octave as semitones
                            playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                            display_semitone_offset: octave_semitones,
                            current_time,
                            measure_start_time,
                            measure_number,
                            osmd_quarter_time,
                            duration,
                            velocity: current_velocity,
                            swing,
                            part_idx,
                            staff_idx: 0,
                            instrument: Some(instrument_id.clone()),
                            source_span: note.source_span,
                        };
                        process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                    }
                    Element::Rest { chord, source_span, .. } => {
                        // Handle chord on rest
                        if let Some(chord_ann) = chord {
                            process_chord_annotation(chord_ann, current_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                        }
                        // Clear ties for this part's staff
                        clear_ties_for_staff(&mut pending_ties, part_idx, 0);

                        // Emit rest as a PlaybackNote with midi_note=0 for editor highlighting
                        let beat_in_measure = current_time - measure_start_time;
                        notes.push(PlaybackNote {
                            midi_note: 0,
                            display_midi_note: 0,
                            start_time: current_time,
                            swung_start_time: current_time,
                            duration,
                            audio_duration: 0.0,
                            velocity: 0,
                            note_index: global_note_index,
                            measure_number,
                            beat_in_measure,
                            osmd_timestamp: osmd_quarter_time,
                            osmd_match_key: String::new(),
                            instrument: Some(instrument_id.clone()),
                            source_span: *source_span,
                        });
                        global_note_index += 1;
                    }
                    Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                        // Update velocity if this chord has a dynamic marking
                        if let Some(vel) = dynamic.to_velocity() {
                            current_velocity = vel;
                        }

                        // Simultaneous notes for multi-part scores
                        for note in chord_notes {
                            update_accidental_state(note, &mut accidental_state);

                            let ctx = NoteContext {
                                current_key: &current_key,
                                accidental_state: &accidental_state,
                                base_octave_shift: 0,
                                playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                display_semitone_offset: octave_semitones,
                                current_time,
                                measure_start_time,
                                measure_number,
                                osmd_quarter_time,
                                duration,
                                velocity: current_velocity,
                                swing,
                                part_idx,
                                staff_idx: 0,
                                instrument: Some(instrument_id.clone()),
                                source_span: *source_span,
                            };
                            process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                        }
                    }
                }

                current_time += duration;
                element_osmd_offset += osmd_duration;
            }

            // Process additional voices for multi-part (single-staff) instruments
            for voice in &measure.voices {
                let mut voice_time = measure_start_time;
                let mut voice_osmd_offset = 0.0;
                let mut voice_accidental_state: std::collections::HashMap<(NoteName, Octave), Accidental> = std::collections::HashMap::new();

                for element in voice {
                    let duration = element.total_beats(&score.metadata.time_signature) * osmd_to_quarter_multiplier;
                    let osmd_duration = element_osmd_duration(element, &score.metadata.time_signature);
                    let element_osmd_time = measure_osmd_start + voice_osmd_offset;
                    let osmd_quarter_time = element_osmd_time * osmd_to_quarter_multiplier;
                    let octave_semitones = part_octave_shift as i16 * 12;

                    match element {
                        Element::Note(note) => {
                            if let Some(chord_ann) = &note.chord {
                                process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                            }
                            if let Some(vel) = note.dynamic.to_velocity() {
                                current_velocity = vel;
                            }
                            update_accidental_state(note, &mut voice_accidental_state);

                            let ctx = NoteContext {
                                current_key: &current_key,
                                accidental_state: &voice_accidental_state,
                                base_octave_shift: 0,
                                playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                display_semitone_offset: octave_semitones,
                                current_time: voice_time,
                                measure_start_time,
                                measure_number,
                                osmd_quarter_time,
                                duration,
                                velocity: current_velocity,
                                swing,
                                part_idx,
                                staff_idx: 0,
                                instrument: Some(instrument_id.clone()),
                                source_span: note.source_span,
                            };
                            process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                        }
                        Element::Rest { chord, source_span, .. } => {
                            if let Some(chord_ann) = chord {
                                process_chord_annotation(chord_ann, voice_time, osmd_quarter_time, &score.metadata.time_signature, &mut chords);
                            }
                            clear_ties_for_staff(&mut pending_ties, part_idx, 0);

                            let beat_in_measure = voice_time - measure_start_time;
                            notes.push(PlaybackNote {
                                midi_note: 0,
                                display_midi_note: 0,
                                start_time: voice_time,
                                swung_start_time: voice_time,
                                duration,
                                audio_duration: 0.0,
                                velocity: 0,
                                note_index: global_note_index,
                                measure_number,
                                beat_in_measure,
                                osmd_timestamp: osmd_quarter_time,
                                osmd_match_key: String::new(),
                                instrument: Some(instrument_id.clone()),
                                source_span: *source_span,
                            });
                            global_note_index += 1;
                        }
                        Element::Chord { notes: chord_notes, dynamic, source_span, .. } => {
                            if let Some(vel) = dynamic.to_velocity() {
                                current_velocity = vel;
                            }
                            for note in chord_notes {
                                update_accidental_state(note, &mut voice_accidental_state);
                                let ctx = NoteContext {
                                    current_key: &current_key,
                                    accidental_state: &voice_accidental_state,
                                    base_octave_shift: 0,
                                    playback_semitone_offset: octave_semitones + written_notation_offset as i16,
                                    display_semitone_offset: octave_semitones,
                                    current_time: voice_time,
                                    measure_start_time,
                                    measure_number,
                                    osmd_quarter_time,
                                    duration,
                                    velocity: current_velocity,
                                    swing,
                                    part_idx,
                                    staff_idx: 0,
                                    instrument: Some(instrument_id.clone()),
                                    source_span: *source_span,
                                };
                                process_note_with_ties(note, &ctx, &mut global_note_index, &mut notes, &mut pending_ties);
                            }
                        }
                    }

                    voice_time += duration;
                    voice_osmd_offset += osmd_duration;
                }
            }
        }
    }

    // Times are already in quarter-note beats (from as_beats in 4/4 time)
    // We return quarter-note equivalent BPM, so no conversion needed

    // Return quarter-note equivalent BPM for a unified playback API
    let quarter_note_bpm = if let Some(ref tempo) = score.metadata.tempo {
        tempo.to_quarter_note_bpm() as u16
    } else {
        120 // Default quarter-note BPM
    };

    Ok(PlaybackData {
        tempo: quarter_note_bpm,
        notes,
        chords,
        swing,
        tempo_changes,
    })
}
