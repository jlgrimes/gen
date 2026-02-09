//! Generate Gen source code from parsed MIDI

use super::parser::{MidiError, MidiMetadata, MidiNoteEvent, MidiScore, MidiTrack, parse_midi};
use super::quantizer::{generate_exact_rest_sequence, ticks_to_duration, QuantizedDuration};
use crate::ast::Instrument;
use crate::gen_syntax::{duration_suffix, key_fifths_to_string, midi_pitch_to_gen_with_fifths};

/// Options for MIDI to Gen conversion
#[derive(Debug, Clone, Default)]
pub struct MidiConvertOptions {
    /// If true, all tracks are combined into a single piano instrument
    /// with treble/bass clef split based on pitch
    pub piano_mode: bool,
    /// Default title to use if MIDI file doesn't have one (typically the filename)
    pub default_title: Option<String>,
}

/// Convert MIDI file bytes to Gen source code
pub fn convert_midi_to_gen(data: &[u8]) -> Result<String, MidiError> {
    convert_midi_to_gen_with_options(data, &MidiConvertOptions::default())
}

/// Convert MIDI file bytes to Gen source code with options
pub fn convert_midi_to_gen_with_options(data: &[u8], options: &MidiConvertOptions) -> Result<String, MidiError> {
    let score = parse_midi(data)?;
    if options.piano_mode {
        Ok(generate_piano_source(&score, options))
    } else {
        Ok(generate_gen_source(&score, options))
    }
}

/// Generate Gen source code from a parsed MIDI score
fn generate_gen_source(score: &MidiScore, options: &MidiConvertOptions) -> String {
    let mut output = String::new();

    let tpq = score.metadata.ticks_per_quarter;
    let (num, denom) = score.metadata.time_signature;
    let ticks_per_measure = (tpq as u64 * 4 * num as u64) / denom as u64;

    // Generate music content first (Gen prefers music before metadata)
    if score.tracks.len() > 1 {
        output.push_str(&generate_multi_part(&score.tracks, tpq, ticks_per_measure, &score.metadata));
    } else if score.tracks.len() == 1 {
        output.push_str(&generate_single_part(&score.tracks[0], tpq, ticks_per_measure, &score.metadata));
    }

    // Add metadata at the end
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output.push_str("---\n");
    let title = score.metadata.title.as_ref()
        .or(options.default_title.as_ref())
        .map(|s| s.as_str())
        .unwrap_or("Untitled");
    output.push_str(&format!("title: {}\n", title));
    output.push_str(&format!(
        "time-signature: {}/{}\n",
        score.metadata.time_signature.0, score.metadata.time_signature.1
    ));
    output.push_str(&format!(
        "key-signature: {}\n",
        key_fifths_to_string(score.metadata.key_signature, score.metadata.key_is_minor)
    ));
    output.push_str(&format!("tempo: {}\n", score.metadata.tempo_bpm));
    output.push_str("---\n");

    output
}

/// Generate Gen source code for piano mode (all tracks combined into treble/bass clefs)
fn generate_piano_source(score: &MidiScore, options: &MidiConvertOptions) -> String {
    let mut output = String::new();

    let tpq = score.metadata.ticks_per_quarter;
    let (num, denom) = score.metadata.time_signature;
    let ticks_per_measure = (tpq as u64 * 4 * num as u64) / denom as u64;

    // Collect all notes from all tracks
    let mut all_notes: Vec<MidiNoteEvent> = score.tracks
        .iter()
        .flat_map(|track| track.notes.iter().cloned())
        .collect();

    // Sort by start tick
    all_notes.sort_by_key(|n| n.start_tick);

    // Split notes into treble (pitch >= 60, middle C) and bass (pitch < 60)
    let treble_notes: Vec<MidiNoteEvent> = all_notes.iter()
        .filter(|n| n.pitch >= 60)
        .cloned()
        .collect();
    let bass_notes: Vec<MidiNoteEvent> = all_notes.iter()
        .filter(|n| n.pitch < 60)
        .cloned()
        .collect();

    // Create virtual tracks for treble and bass
    let treble_track = MidiTrack {
        notes: treble_notes,
        instrument: Some(Instrument::Piano),
        instrument_name: Some("treble".to_string()),
        channel: 0, // Piano typically on channel 0
    };
    let bass_track = MidiTrack {
        notes: bass_notes,
        instrument: Some(Instrument::Piano),
        instrument_name: Some("bass".to_string()),
        channel: 0, // Piano typically on channel 0
    };

    // Find total duration
    let max_tick: u64 = all_notes.iter()
        .map(|n| n.end_tick)
        .max()
        .unwrap_or(0);
    let num_measures = ((max_tick + ticks_per_measure - 1) / ticks_per_measure).max(1) as usize;

    // Generate measures for both clefs - only treble gets metadata annotations
    let treble_measures = generate_track_measures_with_metadata(&treble_track, tpq, ticks_per_measure, num_measures, Some(&score.metadata));
    let bass_measures = generate_track_measures(&bass_track, tpq, ticks_per_measure, num_measures);

    // Output with @part:piano:treble and @part:piano:bass syntax
    // First measure with both parts
    output.push_str(&format!("@part:piano:treble {}\n", treble_measures[0]));
    output.push_str(&format!("@part:piano:bass {}\n", bass_measures[0]));

    // Subsequent measures
    for measure_idx in 1..num_measures {
        output.push('\n');
        output.push_str(&format!("{}\n", treble_measures[measure_idx]));
        output.push_str(&format!("{}\n", bass_measures[measure_idx]));
    }

    // Add metadata at the end
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output.push_str("---\n");
    let title = score.metadata.title.as_ref()
        .or(options.default_title.as_ref())
        .map(|s| s.as_str())
        .unwrap_or("Untitled");
    output.push_str(&format!("title: {}\n", title));
    output.push_str(&format!(
        "time-signature: {}/{}\n",
        score.metadata.time_signature.0, score.metadata.time_signature.1
    ));
    output.push_str(&format!(
        "key-signature: {}\n",
        key_fifths_to_string(score.metadata.key_signature, score.metadata.key_is_minor)
    ));
    output.push_str(&format!("tempo: {}\n", score.metadata.tempo_bpm));
    output.push_str("---\n");

    output
}

/// Generate multi-part score using @part: syntax
fn generate_multi_part(tracks: &[MidiTrack], tpq: u16, ticks_per_measure: u64, metadata: &MidiMetadata) -> String {
    let mut output = String::new();

    // Find the total duration across all tracks
    let max_tick: u64 = tracks
        .iter()
        .flat_map(|t| t.notes.iter())
        .map(|n| n.end_tick)
        .max()
        .unwrap_or(0);

    let num_measures = ((max_tick + ticks_per_measure - 1) / ticks_per_measure) as usize;
    if num_measures == 0 {
        return output;
    }

    // Generate each track's measures - only first track gets metadata annotations
    let track_measures: Vec<Vec<String>> = tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            if i == 0 {
                generate_track_measures_with_metadata(track, tpq, ticks_per_measure, num_measures, Some(metadata))
            } else {
                generate_track_measures(track, tpq, ticks_per_measure, num_measures)
            }
        })
        .collect();

    // Output first measure with @part: declarations
    for (track_idx, track) in tracks.iter().enumerate() {
        let instrument_name = get_instrument_name(track);
        let measure_content = &track_measures[track_idx][0];
        output.push_str(&format!("@part:{} {}\n", instrument_name, measure_content));
    }

    // Output subsequent measures (no \\ prefix needed)
    for measure_idx in 1..num_measures {
        output.push('\n'); // Blank line between measures
        for track_idx in 0..tracks.len() {
            let measure_content = &track_measures[track_idx][measure_idx];
            output.push_str(&format!("{}\n", measure_content));
        }
    }

    output
}

/// Generate a single-part score with @part: declaration
fn generate_single_part(track: &MidiTrack, tpq: u16, ticks_per_measure: u64, metadata: &MidiMetadata) -> String {
    let max_tick: u64 = track.notes.iter().map(|n| n.end_tick).max().unwrap_or(0);
    let num_measures = ((max_tick + ticks_per_measure - 1) / ticks_per_measure) as usize;

    if num_measures == 0 {
        return String::new();
    }

    let measures = generate_track_measures_with_metadata(track, tpq, ticks_per_measure, num_measures, Some(metadata));
    let instrument_name = get_instrument_name(track);

    // First measure gets @part: prefix
    let mut output = format!("@part:{} {}", instrument_name, measures[0]);

    // Subsequent measures on new lines
    for measure in measures.iter().skip(1) {
        output.push('\n');
        output.push_str(measure);
    }

    output
}

/// Generate measures for a single track
fn generate_track_measures(
    track: &MidiTrack,
    tpq: u16,
    ticks_per_measure: u64,
    num_measures: usize,
) -> Vec<String> {
    generate_track_measures_with_metadata(track, tpq, ticks_per_measure, num_measures, None)
}

/// Generate measures for a single track with metadata for mid-score changes
fn generate_track_measures_with_metadata(
    track: &MidiTrack,
    tpq: u16,
    ticks_per_measure: u64,
    num_measures: usize,
    metadata: Option<&MidiMetadata>,
) -> Vec<String> {
    // Generate each measure, tracking dynamic state across measures
    // Note: We don't use voice separation for MIDI import - simultaneous notes become chords
    let mut measures: Vec<String> = Vec::new();
    let mut last_dynamic_level: Option<u8> = None;

    // Track current key signature for enharmonic spelling
    let mut current_key_fifths: i8 = metadata.map(|m| m.key_signature).unwrap_or(0);

    // Track notes that extend across measure boundaries (for ties)
    let mut held_notes: Vec<HeldNote> = Vec::new();

    for measure_idx in 0..num_measures {
        let measure_start = measure_idx as u64 * ticks_per_measure;
        let measure_end = measure_start + ticks_per_measure;

        // Check for mid-score changes at this measure
        let mut prefix = String::new();
        if let Some(meta) = metadata {
            // Check for key changes in this measure
            for kc in &meta.key_changes {
                if kc.tick >= measure_start && kc.tick < measure_end {
                    let key_name = key_fifths_to_string(kc.fifths, kc.is_minor);
                    prefix.push_str(&format!("@key:{} ", key_name));
                    // Update current key for enharmonic spelling
                    current_key_fifths = kc.fifths;
                }
            }
            // Check for tempo changes in this measure
            for tc in &meta.tempo_changes {
                if tc.tick >= measure_start && tc.tick < measure_end {
                    prefix.push_str(&format!("@tempo:{} ", tc.bpm));
                }
            }
            // Check for time signature changes in this measure
            for tsc in &meta.time_sig_changes {
                if tsc.tick >= measure_start && tsc.tick < measure_end {
                    prefix.push_str(&format!("@time:{}/{} ", tsc.numerator, tsc.denominator));
                }
            }
        }

        let (measure_str, new_dynamic, new_held_notes) = generate_measure_simple(
            &track.notes,
            measure_start,
            measure_end,
            tpq,
            ticks_per_measure,
            last_dynamic_level,
            current_key_fifths,
            &held_notes,
        );

        if prefix.is_empty() {
            measures.push(measure_str);
        } else {
            measures.push(format!("{}{}", prefix, measure_str));
        }
        last_dynamic_level = new_dynamic;
        held_notes = new_held_notes;
    }

    measures
}

/// Generate a single measure without voice separation
/// Groups simultaneous notes into chords based on their start time
/// Returns (measure_string, last_dynamic_level, held_notes) so dynamics and ties can persist across measures
///
/// IMPORTANT: This function tracks accumulated QUANTIZED ticks to ensure the measure
/// sums to exactly ticks_per_measure. The original MIDI tick positions are used for
/// gap detection, but the quantized durations are used for accumulation.
fn generate_measure_simple(
    notes: &[MidiNoteEvent],
    measure_start: u64,
    measure_end: u64,
    tpq: u16,
    ticks_per_measure: u64,
    initial_dynamic_level: Option<u8>,
    key_fifths: i8,
    incoming_held_notes: &[HeldNote],
) -> (String, Option<u8>, Vec<HeldNote>) {
    let mut output = String::new();
    // Track the accumulated quantized ticks (what the Gen output actually represents)
    let mut accumulated_quantized_ticks: u64 = 0;
    let mut last_dynamic_level = initial_dynamic_level;
    let mut outgoing_held_notes: Vec<HeldNote> = Vec::new();

    // First, process any incoming held notes (ties from previous measure)
    // These notes start at tick 0 of this measure
    let mut held_note_units: Vec<NoteUnit> = Vec::new();
    for held in incoming_held_notes {
        // Calculate how much of this held note fits in this measure
        let duration_in_measure = held.remaining_ticks.min(ticks_per_measure);
        let quantized = ticks_to_duration(duration_in_measure, tpq);
        let quantized_ticks = quantized.to_ticks(tpq);

        // Check if this held note extends past this measure too
        let is_tie_start = held.remaining_ticks > ticks_per_measure;
        if is_tie_start {
            outgoing_held_notes.push(HeldNote {
                pitch: held.pitch,
                pitch_str: held.pitch_str.clone(),
                remaining_ticks: held.remaining_ticks - ticks_per_measure,
                velocity: held.velocity,
            });
        }

        held_note_units.push(NoteUnit {
            pitch_str: held.pitch_str.clone(),
            duration: quantized,
            start_tick: measure_start,
            quantized_ticks,
            velocity: held.velocity,
            is_tie_start,
        });
    }

    // Output held notes at the start of the measure
    if !held_note_units.is_empty() {
        // Handle dynamics for held notes
        let velocity = held_note_units.first().map(|n| n.velocity).unwrap_or(80);
        let current_dynamic_level = velocity_to_dynamic_level(velocity);
        if last_dynamic_level.is_none() || current_dynamic_level != last_dynamic_level.unwrap() {
            let dynamic = velocity_to_dynamic(velocity);
            output.push_str(dynamic);
            output.push(' ');
            last_dynamic_level = Some(current_dynamic_level);
        }

        // Output held notes (if multiple, they form a chord continuation)
        if held_note_units.len() == 1 {
            let note = &held_note_units[0];
            output.push_str(&note.pitch_str);
            output.push_str(&duration_to_gen_suffix_no_tuplet(&note.duration));
            if note.is_tie_start {
                output.push('+');
            }
            accumulated_quantized_ticks += note.quantized_ticks;
        } else {
            // Multiple held notes - chord
            output.push('(');
            for (i, note) in held_note_units.iter().enumerate() {
                if i > 0 {
                    output.push(' ');
                }
                output.push_str(&note.pitch_str);
            }
            output.push(')');
            output.push_str(&duration_to_gen_suffix_no_tuplet(&held_note_units[0].duration));
            if held_note_units.iter().any(|n| n.is_tie_start) {
                output.push('+');
            }
            accumulated_quantized_ticks += held_note_units[0].quantized_ticks;
        }
    }

    // Filter notes that START in this measure and sort by start time
    let mut notes_in_measure: Vec<&MidiNoteEvent> = notes
        .iter()
        .filter(|n| n.start_tick >= measure_start && n.start_tick < measure_end)
        .collect();
    notes_in_measure.sort_by_key(|n| (n.start_tick, n.pitch));

    if notes_in_measure.is_empty() && incoming_held_notes.is_empty() {
        return (generate_rest_for_duration(ticks_per_measure, tpq), last_dynamic_level, outgoing_held_notes);
    }

    if notes_in_measure.is_empty() {
        // Only held notes, fill the rest with rests
        if accumulated_quantized_ticks < ticks_per_measure {
            let gap = ticks_per_measure - accumulated_quantized_ticks;
            if !output.is_empty() {
                output.push(' ');
            }
            output.push_str(&generate_rest_for_duration(gap, tpq));
        }
        return (output, last_dynamic_level, outgoing_held_notes);
    }

    // Group notes by start time (within tolerance) to form chords
    const SIMULTANEOUS_TOLERANCE: u64 = 10;
    let mut time_groups: Vec<Vec<&MidiNoteEvent>> = Vec::new();
    let mut current_group: Vec<&MidiNoteEvent> = Vec::new();
    let mut current_start: Option<u64> = None;

    for note in &notes_in_measure {
        match current_start {
            Some(start) if note.start_tick <= start + SIMULTANEOUS_TOLERANCE => {
                current_group.push(note);
            }
            _ => {
                if !current_group.is_empty() {
                    time_groups.push(current_group);
                }
                current_group = vec![note];
                current_start = Some(note.start_tick);
            }
        }
    }
    if !current_group.is_empty() {
        time_groups.push(current_group);
    }

    // Convert time groups to NoteUnits (chords or single notes)
    // Store both original start tick (for gap detection) and quantized duration
    let mut note_units: Vec<NoteUnit> = Vec::new();

    for (group_idx, group) in time_groups.iter().enumerate() {
        let group_start = group.first().map(|n| n.start_tick).unwrap_or(measure_start);

        // Calculate end tick - use the shortest note in the group for the chord duration
        // Or look at the next group to determine actual duration
        let min_end = group.iter().map(|n| n.end_tick).min().unwrap_or(measure_end);
        let next_start = time_groups.get(group_idx + 1)
            .and_then(|g| g.first())
            .map(|n| n.start_tick);

        // Check if any note in this group extends past the measure boundary
        let max_end = group.iter().map(|n| n.end_tick).max().unwrap_or(measure_end);
        let extends_past_measure = max_end > measure_end;

        let elem_end = match next_start {
            Some(ns) if ns < min_end => ns,
            _ => min_end.min(measure_end),
        };

        // Handle zero-duration
        let elem_end = if elem_end <= group_start {
            (group_start + tpq as u64 / 4).min(measure_end)
        } else {
            elem_end
        };

        if elem_end <= group_start {
            continue;
        }

        let duration_ticks = elem_end - group_start;
        let quantized = ticks_to_duration(duration_ticks, tpq);
        // Store the quantized tick value for accumulation
        let quantized_ticks = quantized.to_ticks(tpq);
        let avg_velocity = (group.iter().map(|n| n.velocity as u32).sum::<u32>() / group.len() as u32) as u8;

        // Track notes that extend past the measure for ties
        if extends_past_measure {
            for note in group.iter() {
                if note.end_tick > measure_end {
                    outgoing_held_notes.push(HeldNote {
                        pitch: note.pitch,
                        pitch_str: midi_pitch_to_gen_with_fifths(note.pitch, key_fifths, false),
                        remaining_ticks: note.end_tick - measure_end,
                        velocity: note.velocity,
                    });
                }
            }
        }

        if group.len() == 1 {
            note_units.push(NoteUnit {
                pitch_str: midi_pitch_to_gen_with_fifths(group[0].pitch, key_fifths, false),
                duration: quantized,
                start_tick: group_start,
                quantized_ticks,
                velocity: group[0].velocity,
                is_tie_start: extends_past_measure && group[0].end_tick > measure_end,
            });
        } else {
            // Multiple notes - create chord
            let mut chord_str = String::from("(");
            let mut sorted_group = group.clone();
            sorted_group.sort_by_key(|n| n.pitch);
            for (i, note) in sorted_group.iter().enumerate() {
                if i > 0 {
                    chord_str.push(' ');
                }
                chord_str.push_str(&midi_pitch_to_gen_with_fifths(note.pitch, key_fifths, false));
            }
            chord_str.push(')');
            // Mark as tie start if any note in the chord extends past measure
            let any_extends = group.iter().any(|n| n.end_tick > measure_end);
            note_units.push(NoteUnit {
                pitch_str: chord_str,
                duration: quantized,
                start_tick: group_start,
                quantized_ticks,
                velocity: avg_velocity,
                is_tie_start: any_extends,
            });
        }
    }

    // Group consecutive notes with same groupable duration
    let grouped = group_consecutive_notes(note_units);

    // Output the grouped notes, tracking accumulated quantized time
    for group in grouped {
        let group_start = group.first().map(|n| n.start_tick).unwrap_or(measure_start);
        let relative_start = group_start - measure_start;

        // Fill gap with rests if the note starts after our current accumulated position
        // Use the original MIDI tick position to detect gaps, but generate exact rests
        if relative_start > accumulated_quantized_ticks {
            let gap = relative_start - accumulated_quantized_ticks;
            if !output.is_empty() {
                output.push(' ');
            }
            let rest_str = generate_rest_for_duration(gap, tpq);
            // Calculate exactly how many ticks the generated rests represent
            let rest_ticks = calculate_rest_string_ticks(&rest_str, tpq);
            output.push_str(&rest_str);
            accumulated_quantized_ticks += rest_ticks;
        }

        // Handle dynamics for first note in group
        let velocity = group.first().map(|n| n.velocity).unwrap_or(80);
        let current_dynamic_level = velocity_to_dynamic_level(velocity);
        if last_dynamic_level.is_none() || current_dynamic_level != last_dynamic_level.unwrap() {
            let dynamic = velocity_to_dynamic(velocity);
            if !output.is_empty() {
                output.push(' ');
            }
            output.push_str(dynamic);
            last_dynamic_level = Some(current_dynamic_level);
        } else if !output.is_empty() {
            output.push(' ');
        }

        // Output the group and accumulate quantized ticks
        if group.len() == 1 {
            let note = &group[0];
            output.push_str(&note.pitch_str);
            // Single notes should never have triplet markers - output without tuplet
            output.push_str(&duration_to_gen_suffix_no_tuplet(&note.duration));
            // Add tie marker if this note extends past measure
            if note.is_tie_start {
                output.push('+');
            }
            accumulated_quantized_ticks += note.quantized_ticks;
        } else {
            // Multiple notes - use bracket notation
            let first = &group[0];
            output.push('[');
            for (i, note) in group.iter().enumerate() {
                if i > 0 {
                    output.push(' ');
                }
                output.push_str(&note.pitch_str);
            }
            output.push(']');
            output.push_str(&duration_to_gen_suffix(&first.duration));
            // Add tie marker if any note in bracket group extends past measure
            // Note: bracket groups shouldn't typically have ties, but handle it anyway
            if group.iter().any(|n| n.is_tie_start) {
                output.push('+');
            }
            // Sum quantized ticks for all notes in the group
            accumulated_quantized_ticks += group.iter().map(|n| n.quantized_ticks).sum::<u64>();
        }
    }

    // Fill remaining time with rests to hit exactly ticks_per_measure
    if accumulated_quantized_ticks < ticks_per_measure {
        let gap = ticks_per_measure - accumulated_quantized_ticks;
        if !output.is_empty() {
            output.push(' ');
        }
        output.push_str(&generate_rest_for_duration(gap, tpq));
    }

    (output, last_dynamic_level, outgoing_held_notes)
}

/// Calculate how many ticks a rest string represents
fn calculate_rest_string_ticks(rest_str: &str, tpq: u16) -> u64 {
    let tpq64 = tpq as u64;
    let mut total = 0u64;

    for rest in rest_str.split_whitespace() {
        if !rest.starts_with('$') {
            continue;
        }
        let suffix = &rest[1..]; // Remove '$'
        let (base_ticks, is_dotted) = match suffix {
            "o" => (4 * tpq64, false),
            "o*" => (4 * tpq64, true),
            "p" => (2 * tpq64, false),
            "p*" => (2 * tpq64, true),
            "" => (tpq64, false),       // quarter
            "*" => (tpq64, true),       // dotted quarter
            "/" => (tpq64 / 2, false),
            "/*" => (tpq64 / 2, true),
            "//" => (tpq64 / 4, false),
            "//*" => (tpq64 / 4, true),
            "///" => (tpq64 / 8, false),
            "///*" => (tpq64 / 8, true),
            _ => (tpq64, false), // fallback to quarter
        };
        total += if is_dotted { base_ticks * 3 / 2 } else { base_ticks };
    }

    total
}

/// Represents a groupable unit for bracket notation
#[derive(Debug, Clone)]
struct NoteUnit {
    pitch_str: String,          // The pitch part (e.g., "C", "^D#")
    duration: QuantizedDuration,
    start_tick: u64,            // Original MIDI start tick (for gap detection)
    quantized_ticks: u64,       // Quantized duration in ticks (for accumulation)
    velocity: u8,
    is_tie_start: bool,         // True if this note ties into the next measure
}

/// Represents a note that extends from one measure into the next
#[derive(Debug, Clone)]
struct HeldNote {
    pitch: u8,                  // MIDI pitch for matching
    pitch_str: String,          // Gen notation pitch string
    remaining_ticks: u64,       // Ticks remaining after the measure boundary
    velocity: u8,
}

/// A group key for determining which notes can be bracketed together
#[derive(Debug, Clone, PartialEq)]
struct GroupKey {
    duration_suffix: String, // The duration suffix (e.g., "/", "//", "3/")
    tuplet: Option<u8>,
}

impl GroupKey {
    fn from_quantized(q: &QuantizedDuration) -> Self {
        GroupKey {
            duration_suffix: duration_to_gen_suffix(q),
            tuplet: q.tuplet,
        }
    }

    /// Check if this group key represents a groupable duration (triplets, eighths, sixteenths)
    fn is_groupable(&self) -> bool {
        // Group triplets, eighths, and sixteenths
        if self.tuplet.is_some() {
            return true;
        }
        // Group eighths ("/") and sixteenths ("//") - but not dotted versions
        matches!(self.duration_suffix.as_str(), "/" | "//" | "///")
    }

    /// Get the maximum group size for tuplets (e.g., 3 for triplets)
    /// Returns None for regular even-metered notes (no limit)
    fn max_group_size(&self) -> Option<usize> {
        // Only tuplets have a group size limit
        self.tuplet.map(|t| t as usize)
    }
}

/// Group consecutive notes that have the same groupable duration type
/// For triplets, groups are capped at 3x the single triplet duration
/// For regular even-metered notes (eighths, sixteenths), no limit - group all consecutive
fn group_consecutive_notes(notes: Vec<NoteUnit>) -> Vec<Vec<NoteUnit>> {
    let mut groups: Vec<Vec<NoteUnit>> = Vec::new();
    let mut current_group: Vec<NoteUnit> = Vec::new();
    let mut current_key: Option<GroupKey> = None;
    let mut group_start_tick: Option<u64> = None;

    for note in notes {
        let key = GroupKey::from_quantized(&note.duration);

        if key.is_groupable() {
            // This is a groupable note (e.g., triplet, eighth, sixteenth)
            let should_start_new_group = if current_key.as_ref() == Some(&key) {
                // Same type - check if we need to cap (only for tuplets like triplets)
                if let Some(group_size) = key.max_group_size() {
                    // Triplets: cap at 3x single note duration
                    if let Some(start) = group_start_tick {
                        let single_duration = note.quantized_ticks;
                        let max_group_duration = single_duration * group_size as u64;
                        // Calculate how far from the group start this note ends
                        let note_end_from_start = note.start_tick + note.quantized_ticks - start;
                        note_end_from_start > max_group_duration
                    } else {
                        false
                    }
                } else {
                    // No limit for regular even-metered notes
                    false
                }
            } else {
                // Different type
                true
            };

            if should_start_new_group {
                // Flush current group and start new
                if !current_group.is_empty() {
                    groups.push(current_group);
                }
                current_group = vec![note.clone()];
                group_start_tick = Some(note.start_tick);
                current_key = Some(key);
            } else {
                // Add to current group
                if current_group.is_empty() {
                    group_start_tick = Some(note.start_tick);
                    current_key = Some(key);
                }
                current_group.push(note);
            }
        } else {
            // Not groupable - flush any current group and add as single
            if !current_group.is_empty() {
                groups.push(current_group);
                current_group = Vec::new();
                current_key = None;
                group_start_tick = None;
            }
            groups.push(vec![note]);
        }
    }

    // Flush remaining group
    if !current_group.is_empty() {
        groups.push(current_group);
    }

    groups
}

/// Generate rest(s) to fill a duration exactly.
/// Uses generate_exact_rest_sequence to ensure the rests sum to exactly the given ticks.
fn generate_rest_for_duration(ticks: u64, tpq: u16) -> String {
    if ticks == 0 {
        return String::new();
    }

    let rest_sequence = generate_exact_rest_sequence(ticks, tpq);
    let mut output = String::new();

    for (i, quantized) in rest_sequence.iter().enumerate() {
        if i > 0 {
            output.push(' ');
        }
        output.push('$');
        output.push_str(duration_suffix(quantized.duration));
        if quantized.dotted {
            output.push('*');
        }
    }

    output
}

/// Convert quantized duration to Gen suffix
/// For bracket groups, this includes the tuplet marker (e.g., "3/")
/// The tuplet marker goes before the duration suffix
fn duration_to_gen_suffix(quantized: &QuantizedDuration) -> String {
    let mut suffix = String::new();

    // Add tuplet marker if present (e.g., "3" for triplet)
    // This is used when outputting bracket group suffixes like [C D E]3/
    if let Some(tuplet) = quantized.tuplet {
        suffix.push_str(&tuplet.to_string());
    }

    // Add duration suffix
    suffix.push_str(duration_suffix(quantized.duration));

    if quantized.dotted {
        suffix.push('*');
    }

    suffix
}

/// Convert quantized duration to Gen suffix WITHOUT tuplet marker
/// Used for single notes where triplet notation doesn't apply
fn duration_to_gen_suffix_no_tuplet(quantized: &QuantizedDuration) -> String {
    let mut suffix = String::new();

    // Add duration suffix (no tuplet marker for single notes)
    suffix.push_str(duration_suffix(quantized.duration));

    if quantized.dotted {
        suffix.push('*');
    }

    suffix
}

/// Get the instrument name for Gen @part: syntax
fn get_instrument_name(track: &MidiTrack) -> String {
    if let Some(instrument) = &track.instrument {
        instrument_to_gen_name(instrument)
    } else if let Some(name) = &track.instrument_name {
        name.clone()
    } else {
        "piano:treble".to_string()
    }
}

/// Convert Instrument enum to Gen name
fn instrument_to_gen_name(instrument: &Instrument) -> String {
    match instrument {
        Instrument::Flute => "flute",
        Instrument::Oboe => "oboe",
        Instrument::Bassoon => "bassoon",
        Instrument::Trombone => "trombone",
        Instrument::Tuba => "tuba",
        Instrument::Piano => "piano",
        Instrument::TrebleClef => "treble-clef",
        Instrument::Violin => "violin",
        Instrument::Viola => "viola",
        Instrument::Cello => "cello",
        Instrument::Bass => "bass",
        Instrument::Guitar => "guitar",
        Instrument::BassGuitar => "bass-guitar",
        Instrument::Trumpet => "trumpet",
        Instrument::Clarinet => "clarinet",
        Instrument::BassClarinet => "bass-clarinet",
        Instrument::TenorSax => "tenor-sax",
        Instrument::SopranoSax => "soprano-sax",
        Instrument::AltoSax => "alto-sax",
        Instrument::BariSax => "bari-sax",
        Instrument::FrenchHorn => "horn",
    }
    .to_string()
}

/// Convert velocity to Gen dynamic marking
fn velocity_to_dynamic(velocity: u8) -> &'static str {
    match velocity {
        0..=27 => "\\ppp",
        28..=43 => "\\pp",
        44..=59 => "\\p",
        60..=73 => "\\mp",
        74..=87 => "\\mf",
        88..=103 => "\\f",
        104..=119 => "\\ff",
        120..=127 => "\\fff",
        _ => "\\mf", // Should never happen
    }
}

/// Get dynamic "level" for comparison (to avoid redundant dynamics)
fn velocity_to_dynamic_level(velocity: u8) -> u8 {
    match velocity {
        0..=27 => 0,
        28..=43 => 1,
        44..=59 => 2,
        60..=73 => 3,
        74..=87 => 4,
        88..=103 => 5,
        104..=119 => 6,
        120..=127 => 7,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Duration;

    #[test]
    fn test_key_fifths_to_string() {
        assert_eq!(key_fifths_to_string(0, false), "C");
        assert_eq!(key_fifths_to_string(1, false), "G");
        assert_eq!(key_fifths_to_string(-1, false), "F");
        assert_eq!(key_fifths_to_string(2, false), "D");
        assert_eq!(key_fifths_to_string(-2, false), "Bb");
        assert_eq!(key_fifths_to_string(0, true), "Am");
        assert_eq!(key_fifths_to_string(1, true), "Em");
    }

    #[test]
    fn test_velocity_to_dynamic() {
        assert_eq!(velocity_to_dynamic(20), "\\ppp");
        assert_eq!(velocity_to_dynamic(50), "\\p");
        assert_eq!(velocity_to_dynamic(80), "\\mf");
        assert_eq!(velocity_to_dynamic(100), "\\f");
        assert_eq!(velocity_to_dynamic(127), "\\fff");
    }

    #[test]
    fn test_duration_suffix() {
        let whole = QuantizedDuration {
            duration: Duration::Whole,
            dotted: false,
            tuplet: None,
        };
        assert_eq!(duration_to_gen_suffix(&whole), "o");

        let dotted_half = QuantizedDuration {
            duration: Duration::Half,
            dotted: true,
            tuplet: None,
        };
        assert_eq!(duration_to_gen_suffix(&dotted_half), "p*");

        let eighth = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: None,
        };
        assert_eq!(duration_to_gen_suffix(&eighth), "/");
    }

    #[test]
    fn test_triplet_duration_suffix() {
        // Eighth note triplet: 3/
        let eighth_triplet = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: Some(3),
        };
        assert_eq!(duration_to_gen_suffix(&eighth_triplet), "3/");

        // Quarter note triplet: 3 (no duration suffix for quarter)
        let quarter_triplet = QuantizedDuration {
            duration: Duration::Quarter,
            dotted: false,
            tuplet: Some(3),
        };
        assert_eq!(duration_to_gen_suffix(&quarter_triplet), "3");

        // Sixteenth note triplet: 3//
        let sixteenth_triplet = QuantizedDuration {
            duration: Duration::Sixteenth,
            dotted: false,
            tuplet: Some(3),
        };
        assert_eq!(duration_to_gen_suffix(&sixteenth_triplet), "3//");
    }

    #[test]
    fn test_triplet_grouping() {
        // Test that consecutive triplets are grouped based on duration (3x single triplet)
        let triplet_duration = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: Some(3),
        };

        // 6 triplet notes spanning 960 ticks total
        // Each triplet is 160 ticks, max group duration is 3*160=480
        // So we should get 2 groups
        let notes = vec![
            NoteUnit {
                pitch_str: "C".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 0,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "D".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 160,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "E".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 320,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "F".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 480,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "G".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 640,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "A".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 800,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
        ];

        let grouped = group_consecutive_notes(notes);

        // Should be two groups (based on duration cap)
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].len(), 3);
        assert_eq!(grouped[1].len(), 3);
    }

    #[test]
    fn test_sixteenth_grouping() {
        // Test that sixteenths are grouped together (no limit for even-metered notes)
        let sixteenth_duration = QuantizedDuration {
            duration: Duration::Sixteenth,
            dotted: false,
            tuplet: None,
        };

        // 8 sixteenth notes - should all be in one group (no limit)
        let notes: Vec<NoteUnit> = (0..8).map(|i| {
            NoteUnit {
                pitch_str: "C".to_string(),
                duration: sixteenth_duration.clone(),
                start_tick: i * 120,
                quantized_ticks: 120,
                velocity: 80,
                is_tie_start: false,
            }
        }).collect();

        let grouped = group_consecutive_notes(notes);

        // Should be one group of all 8 sixteenths
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].len(), 8);
    }

    #[test]
    fn test_mixed_grouping() {
        // Test mixed durations - eighths are now also grouped
        let quarter_duration = QuantizedDuration {
            duration: Duration::Quarter,
            dotted: false,
            tuplet: None,
        };
        let triplet_duration = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: Some(3),
        };

        let notes = vec![
            NoteUnit {
                pitch_str: "C".to_string(),
                duration: quarter_duration.clone(),
                start_tick: 0,
                quantized_ticks: 480,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "D".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 480,
                quantized_ticks: 640,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "E".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 640,
                quantized_ticks: 800,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "F".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 800,
                quantized_ticks: 960,
                velocity: 80,
                is_tie_start: false,
            },
        ];

        let grouped = group_consecutive_notes(notes);

        // Should be: [C] (single quarter - not groupable), [D E F] (triplet group)
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].len(), 1); // Single quarter
        assert_eq!(grouped[1].len(), 3); // Triplet group
    }

    #[test]
    fn test_bracket_output_format_sixteenths() {
        // Test that bracket grouping produces correct output format [C D E F]//
        let sixteenth_duration = QuantizedDuration {
            duration: Duration::Sixteenth,
            dotted: false,
            tuplet: None,
        };

        // 4 sixteenth notes should be grouped with bracket notation
        let notes = vec![
            NoteUnit {
                pitch_str: "C".to_string(),
                duration: sixteenth_duration.clone(),
                start_tick: 0,
                quantized_ticks: 120,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "D".to_string(),
                duration: sixteenth_duration.clone(),
                start_tick: 120,
                quantized_ticks: 240,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "E".to_string(),
                duration: sixteenth_duration.clone(),
                start_tick: 240,
                quantized_ticks: 360,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "F".to_string(),
                duration: sixteenth_duration.clone(),
                start_tick: 360,
                quantized_ticks: 480,
                velocity: 80,
                is_tie_start: false,
            },
        ];

        let grouped = group_consecutive_notes(notes);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].len(), 4);

        // Verify the suffix for this group would be "//"
        let suffix = duration_to_gen_suffix(&sixteenth_duration);
        assert_eq!(suffix, "//");
    }

    #[test]
    fn test_bracket_output_format_eighths() {
        // Test that bracket grouping produces correct output format [C D E F]/
        let eighth_duration = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: None,
        };

        // 4 eighth notes should be grouped with bracket notation
        let notes = vec![
            NoteUnit {
                pitch_str: "G".to_string(),
                duration: eighth_duration.clone(),
                start_tick: 0,
                quantized_ticks: 240,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "A".to_string(),
                duration: eighth_duration.clone(),
                start_tick: 240,
                quantized_ticks: 480,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "B".to_string(),
                duration: eighth_duration.clone(),
                start_tick: 480,
                quantized_ticks: 720,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "^C".to_string(),
                duration: eighth_duration.clone(),
                start_tick: 720,
                quantized_ticks: 960,
                velocity: 80,
                is_tie_start: false,
            },
        ];

        let grouped = group_consecutive_notes(notes);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].len(), 4);

        // Verify the suffix for this group would be "/"
        let suffix = duration_to_gen_suffix(&eighth_duration);
        assert_eq!(suffix, "/");
    }

    #[test]
    fn test_bracket_output_format_triplets() {
        // Test that triplet grouping produces correct output format [C D E]3/
        let triplet_duration = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: Some(3),
        };

        let notes = vec![
            NoteUnit {
                pitch_str: "C".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 0,
                quantized_ticks: 160,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "D".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 160,
                quantized_ticks: 320,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "E".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 320,
                quantized_ticks: 480,
                velocity: 80,
                is_tie_start: false,
            },
        ];

        let grouped = group_consecutive_notes(notes);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].len(), 3);

        // Verify the suffix for this group would be "3/" (triplet eighth)
        let suffix = duration_to_gen_suffix(&triplet_duration);
        assert_eq!(suffix, "3/");
    }

    #[test]
    fn test_bracket_output_format_quarter_triplets() {
        // Test that quarter note triplet grouping produces [C D E]3 (no slash)
        let triplet_duration = QuantizedDuration {
            duration: Duration::Quarter,
            dotted: false,
            tuplet: Some(3),
        };

        let notes = vec![
            NoteUnit {
                pitch_str: "F".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 0,
                quantized_ticks: 320,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "G".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 320,
                quantized_ticks: 640,
                velocity: 80,
                is_tie_start: false,
            },
            NoteUnit {
                pitch_str: "A".to_string(),
                duration: triplet_duration.clone(),
                start_tick: 640,
                quantized_ticks: 960,
                velocity: 80,
                is_tie_start: false,
            },
        ];

        let grouped = group_consecutive_notes(notes);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].len(), 3);

        // Verify the suffix for this group would be "3" (triplet quarter, no slash)
        let suffix = duration_to_gen_suffix(&triplet_duration);
        assert_eq!(suffix, "3");
    }

    #[test]
    fn test_cross_measure_tie_detection() {
        // Test that notes extending past measure boundary are marked for ties
        use super::super::parser::MidiNoteEvent;

        let tpq: u16 = 480;
        let ticks_per_measure: u64 = 4 * tpq as u64; // 4/4 time = 1920 ticks

        // Create a note that starts in measure 1 and extends into measure 2
        // Note starts at tick 1440 (3 beats into measure 1)
        // Note duration is 960 ticks (2 beats), so it ends at tick 2400
        // Measure 1 ends at tick 1920, so note extends 480 ticks into measure 2
        let notes = vec![
            MidiNoteEvent {
                pitch: 60, // Middle C
                start_tick: 1440,
                end_tick: 2400, // Extends 480 ticks past measure boundary
                velocity: 80,
                channel: 0,
                track: 0,
            },
        ];

        let (measure_output, _, held_notes) = generate_measure_simple(
            &notes,
            0,                   // measure_start
            ticks_per_measure,   // measure_end (1920)
            tpq,
            ticks_per_measure,
            None,
            0, // key_fifths (C major)
            &[], // no incoming held notes
        );

        // The note should have a tie marker (+) since it extends past the measure
        assert!(measure_output.contains('+'), "Note extending past measure should have tie marker. Output: {}", measure_output);

        // Should have one held note for the next measure
        assert_eq!(held_notes.len(), 1, "Should have one held note for next measure");
        assert_eq!(held_notes[0].pitch, 60);
        assert_eq!(held_notes[0].remaining_ticks, 480); // 480 ticks remaining after measure end
    }

    #[test]
    fn test_held_note_continuation() {
        // Test that held notes from previous measure are properly continued
        use super::super::parser::MidiNoteEvent;

        let tpq: u16 = 480;
        let ticks_per_measure: u64 = 4 * tpq as u64; // 4/4 time = 1920 ticks

        // No notes starting in this measure
        let notes: Vec<MidiNoteEvent> = vec![];

        // But we have a held note from the previous measure
        let incoming_held = vec![
            HeldNote {
                pitch: 60,
                pitch_str: "C".to_string(),
                remaining_ticks: 960, // Half note worth remaining
                velocity: 80,
            },
        ];

        let (measure_output, _, held_notes) = generate_measure_simple(
            &notes,
            ticks_per_measure,       // measure_start (measure 2)
            ticks_per_measure * 2,   // measure_end
            tpq,
            ticks_per_measure,
            None,
            0, // key_fifths (C major)
            &incoming_held,
        );

        // The output should contain the held note (C with half note duration)
        assert!(measure_output.contains("Cp"), "Held note should appear as half note. Output: {}", measure_output);

        // No more held notes since the remaining duration fits in this measure
        assert!(held_notes.is_empty(), "No held notes should remain after this measure");
    }

    #[test]
    fn test_multi_measure_tie() {
        // Test a note that spans more than 2 measures
        use super::super::parser::MidiNoteEvent;

        let tpq: u16 = 480;
        let ticks_per_measure: u64 = 4 * tpq as u64; // 4/4 time = 1920 ticks

        // Create a very long note - whole note starting near end of measure 1
        // that extends through measure 2 and into measure 3
        let notes = vec![
            MidiNoteEvent {
                pitch: 60,
                start_tick: 1440, // Start at beat 3 of measure 1
                end_tick: 1440 + (3 * ticks_per_measure), // 3 measures worth of duration
                velocity: 80,
                channel: 0,
                track: 0,
            },
        ];

        // Generate measure 1
        let (m1_output, _, held_notes_1) = generate_measure_simple(
            &notes, 0, ticks_per_measure, tpq, ticks_per_measure, None, 0, &[],
        );

        // Measure 1 should have tie marker
        assert!(m1_output.contains('+'), "Measure 1 should have tie marker");
        assert_eq!(held_notes_1.len(), 1);

        // Generate measure 2 (no notes starting, but held note continues)
        let (m2_output, _, held_notes_2) = generate_measure_simple(
            &notes, ticks_per_measure, ticks_per_measure * 2, tpq, ticks_per_measure, None, 0, &held_notes_1,
        );

        // Measure 2 should continue the held note and have another tie marker
        assert!(m2_output.contains('+'), "Measure 2 should have tie marker (note continues). Output: {}", m2_output);
        assert_eq!(held_notes_2.len(), 1, "Held note should continue to measure 3");

        // Generate measure 3
        let (m3_output, _, held_notes_3) = generate_measure_simple(
            &notes, ticks_per_measure * 2, ticks_per_measure * 3, tpq, ticks_per_measure, None, 0, &held_notes_2,
        );

        // Measure 3 should have the final continuation (may or may not have tie depending on remaining duration)
        // The key is that held_notes_3 should eventually be empty
        assert!(held_notes_3.len() <= 1, "Held notes should be decreasing");
    }
}
