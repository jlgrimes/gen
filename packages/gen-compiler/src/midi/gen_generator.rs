//! Generate Gen source code from parsed MIDI

use super::parser::{MidiError, MidiMetadata, MidiNoteEvent, MidiScore, MidiTrack, parse_midi};
use super::quantizer::{ticks_to_duration, QuantizedDuration};
use super::voice_separator::{separate_voices, ChordOrNote, SeparatedVoices};
use crate::ast::{Duration, Instrument};

/// Options for MIDI to Gen conversion
#[derive(Debug, Clone, Default)]
pub struct MidiConvertOptions {
    /// If true, all tracks are combined into a single piano instrument
    /// with treble/bass clef split based on pitch
    pub piano_mode: bool,
}

/// Convert MIDI file bytes to Gen source code
pub fn convert_midi_to_gen(data: &[u8]) -> Result<String, MidiError> {
    convert_midi_to_gen_with_options(data, &MidiConvertOptions::default())
}

/// Convert MIDI file bytes to Gen source code with options
pub fn convert_midi_to_gen_with_options(data: &[u8], options: &MidiConvertOptions) -> Result<String, MidiError> {
    let score = parse_midi(data)?;
    if options.piano_mode {
        Ok(generate_piano_source(&score))
    } else {
        Ok(generate_gen_source(&score))
    }
}

/// Generate Gen source code from a parsed MIDI score
fn generate_gen_source(score: &MidiScore) -> String {
    let mut output = String::new();

    // Generate metadata
    output.push_str("---\n");
    if let Some(title) = &score.metadata.title {
        output.push_str(&format!("title: {}\n", title));
    } else {
        output.push_str("title: Imported from MIDI\n");
    }
    output.push_str(&format!(
        "time-signature: {}/{}\n",
        score.metadata.time_signature.0, score.metadata.time_signature.1
    ));
    output.push_str(&format!(
        "key-signature: {}\n",
        key_fifths_to_gen(score.metadata.key_signature, score.metadata.key_is_minor)
    ));
    output.push_str(&format!("tempo: {}\n", score.metadata.tempo_bpm));
    output.push_str("---\n\n");

    let tpq = score.metadata.ticks_per_quarter;
    let (num, denom) = score.metadata.time_signature;
    let ticks_per_measure = (tpq as u64 * 4 * num as u64) / denom as u64;

    // Check if we have multiple tracks (multi-part score)
    if score.tracks.len() > 1 {
        output.push_str(&generate_multi_part(&score.tracks, tpq, ticks_per_measure, &score.metadata));
    } else if score.tracks.len() == 1 {
        output.push_str(&generate_single_part(&score.tracks[0], tpq, ticks_per_measure, &score.metadata));
    }

    output
}

/// Generate Gen source code for piano mode (all tracks combined into treble/bass clefs)
fn generate_piano_source(score: &MidiScore) -> String {
    let mut output = String::new();

    // Generate metadata
    output.push_str("---\n");
    if let Some(title) = &score.metadata.title {
        output.push_str(&format!("title: {}\n", title));
    } else {
        output.push_str("title: Imported from MIDI\n");
    }
    output.push_str(&format!(
        "time-signature: {}/{}\n",
        score.metadata.time_signature.0, score.metadata.time_signature.1
    ));
    output.push_str(&format!(
        "key-signature: {}\n",
        key_fifths_to_gen(score.metadata.key_signature, score.metadata.key_is_minor)
    ));
    output.push_str(&format!("tempo: {}\n", score.metadata.tempo_bpm));
    output.push_str("---\n\n");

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

    // Output with @part:piano syntax
    // First measure with both parts
    output.push_str(&format!("@part:piano {}\n", treble_measures[0]));
    output.push_str(&format!("\\\\ @clef:bass {}\n", bass_measures[0]));

    // Subsequent measures
    for measure_idx in 1..num_measures {
        output.push('\n');
        output.push_str(&format!("{}\n", treble_measures[measure_idx]));
        output.push_str(&format!("\\\\ {}\n", bass_measures[measure_idx]));
    }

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

    // Output subsequent measures with continuation lines
    for measure_idx in 1..num_measures {
        output.push('\n'); // Blank line between measures
        for track_idx in 0..tracks.len() {
            let measure_content = &track_measures[track_idx][measure_idx];
            if track_idx == 0 {
                output.push_str(&format!("{}\n", measure_content));
            } else {
                output.push_str(&format!("\\\\ {}\n", measure_content));
            }
        }
    }

    output
}

/// Generate a single-part score (simpler, no @part: needed)
fn generate_single_part(track: &MidiTrack, tpq: u16, ticks_per_measure: u64, metadata: &MidiMetadata) -> String {
    let max_tick: u64 = track.notes.iter().map(|n| n.end_tick).max().unwrap_or(0);
    let num_measures = ((max_tick + ticks_per_measure - 1) / ticks_per_measure) as usize;

    if num_measures == 0 {
        return String::new();
    }

    let measures = generate_track_measures_with_metadata(track, tpq, ticks_per_measure, num_measures, Some(metadata));
    measures.join("\n")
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
    // Separate voices
    let separated = separate_voices(&track.notes, tpq);

    // Generate each measure, tracking dynamic state across measures
    let mut measures: Vec<String> = Vec::new();
    let mut last_dynamic_level: Option<u8> = None;

    for measure_idx in 0..num_measures {
        let measure_start = measure_idx as u64 * ticks_per_measure;
        let measure_end = measure_start + ticks_per_measure;

        // Check for mid-score changes at this measure
        let mut prefix = String::new();
        if let Some(meta) = metadata {
            // Check for key changes in this measure
            for kc in &meta.key_changes {
                if kc.tick >= measure_start && kc.tick < measure_end {
                    let key_name = key_fifths_to_gen(kc.fifths, kc.is_minor);
                    prefix.push_str(&format!("@key:{} ", key_name));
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

        let (measure_str, new_dynamic) = generate_measure(&separated, measure_start, measure_end, tpq, ticks_per_measure, last_dynamic_level);

        if prefix.is_empty() {
            measures.push(measure_str);
        } else {
            measures.push(format!("{}{}", prefix, measure_str));
        }
        last_dynamic_level = new_dynamic;
    }

    measures
}

/// Generate a single measure from separated voices
/// Returns (measure_string, last_dynamic_level) so dynamics can persist across measures
fn generate_measure(
    voices: &SeparatedVoices,
    measure_start: u64,
    measure_end: u64,
    tpq: u16,
    ticks_per_measure: u64,
    initial_dynamic_level: Option<u8>,
) -> (String, Option<u8>) {
    if voices.voices.is_empty() {
        // Empty measure - return whole rest
        return ("$o".to_string(), initial_dynamic_level);
    }

    let mut voice_strings: Vec<String> = Vec::new();
    let mut last_dynamic_level = initial_dynamic_level;

    for (i, voice) in voices.voices.iter().enumerate() {
        // Check if this voice has any notes in this measure
        let has_notes_in_measure = voice.elements.iter().any(|e| {
            let start = e.start_tick();
            start >= measure_start && start < measure_end
        });

        // For secondary voices (i > 0), skip if they have no notes in this measure
        // They would just be rests, which is redundant with the primary voice
        if i > 0 && !has_notes_in_measure {
            continue;
        }

        let (voice_str, new_dynamic) = generate_voice_measure(voice, measure_start, measure_end, tpq, ticks_per_measure, last_dynamic_level);
        voice_strings.push(voice_str);
        // Only track dynamic from primary voice
        if i == 0 {
            last_dynamic_level = new_dynamic;
        }
    }

    // Join voices with && syntax
    let result = if voice_strings.len() == 1 {
        voice_strings[0].clone()
    } else {
        let mut result = voice_strings[0].clone();
        for voice_str in voice_strings.iter().skip(1) {
            result.push_str(&format!("\n&& {}", voice_str));
        }
        result
    };

    (result, last_dynamic_level)
}

/// Generate a single voice's content for a measure
/// Returns (measure_string, last_dynamic_level) so dynamics can persist across measures
fn generate_voice_measure(
    voice: &super::voice_separator::Voice,
    measure_start: u64,
    measure_end: u64,
    tpq: u16,
    ticks_per_measure: u64,
    initial_dynamic_level: Option<u8>,
) -> (String, Option<u8>) {
    let mut output = String::new();
    let mut current_tick = measure_start;
    let mut last_dynamic_level = initial_dynamic_level;

    // Filter elements in this measure
    let elements_in_measure: Vec<_> = voice
        .elements
        .iter()
        .filter(|e| {
            let start = e.start_tick();
            start >= measure_start && start < measure_end
        })
        .collect();

    if elements_in_measure.is_empty() {
        // Empty voice for this measure - fill with rest
        return (generate_rest_for_duration(ticks_per_measure, tpq), last_dynamic_level);
    }

    for (idx, element) in elements_in_measure.iter().enumerate() {
        let elem_start = element.start_tick();
        let mut elem_end = element.end_tick().min(measure_end);

        // Handle zero-duration notes (grace notes / articulation markers)
        // Extend their duration to fill the gap to the next note or use a minimum duration
        if elem_end <= elem_start {
            // Look at next element to determine duration
            if let Some(next_elem) = elements_in_measure.get(idx + 1) {
                elem_end = next_elem.start_tick().min(measure_end);
            } else {
                // No next element - extend to measure end or use eighth note
                elem_end = (elem_start + tpq as u64 / 2).min(measure_end);
            }
            // If still zero duration, skip this note
            if elem_end <= elem_start {
                continue;
            }
        }

        // Fill gap with rests if needed
        if elem_start > current_tick {
            let gap = elem_start - current_tick;
            if !output.is_empty() {
                output.push(' ');
            }
            output.push_str(&generate_rest_for_duration(gap, tpq));
        }

        // Add dynamic only if it CHANGES from the previous dynamic
        let velocity = element.velocity();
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

        // Generate the note/chord
        let duration_ticks = elem_end - elem_start;
        let quantized = ticks_to_duration(duration_ticks, tpq);

        match element {
            ChordOrNote::Note(note) => {
                output.push_str(&midi_to_gen_note(note.pitch, &quantized));
            }
            ChordOrNote::Chord(notes) => {
                output.push('(');
                for (i, note) in notes.iter().enumerate() {
                    if i > 0 {
                        output.push(' ');
                    }
                    // Notes in chord don't get individual durations
                    output.push_str(&midi_to_gen_pitch(note.pitch));
                }
                output.push(')');
                output.push_str(&duration_to_gen_suffix(&quantized));
            }
        }

        current_tick = elem_end;
    }

    // Fill remaining time with rests
    if current_tick < measure_end {
        let gap = measure_end - current_tick;
        if !output.is_empty() {
            output.push(' ');
        }
        output.push_str(&generate_rest_for_duration(gap, tpq));
    }

    (output, last_dynamic_level)
}

/// Generate rest(s) to fill a duration
fn generate_rest_for_duration(ticks: u64, tpq: u16) -> String {
    if ticks == 0 {
        return String::new();
    }

    let quantized = ticks_to_duration(ticks, tpq);
    let mut rest = "$".to_string();
    rest.push_str(&duration_to_gen_suffix(&quantized));
    rest
}

/// Convert MIDI pitch to Gen note string with duration
fn midi_to_gen_note(pitch: u8, quantized: &QuantizedDuration) -> String {
    let mut note = midi_to_gen_pitch(pitch);
    note.push_str(&duration_to_gen_suffix(quantized));
    note
}

/// Convert MIDI pitch (0-127) to Gen pitch string (octave + note + accidental)
fn midi_to_gen_pitch(pitch: u8) -> String {
    // MIDI 60 = middle C = Gen's base octave
    // MIDI 72 = C one octave up = ^C
    // MIDI 48 = C one octave down = _C

    let octave_from_middle = (pitch as i8 - 60) / 12;
    let semitone = pitch % 12;

    let octave_prefix = match octave_from_middle {
        i if i <= -2 => "__",
        -1 => "_",
        0 => "",
        1 => "^",
        _ => "^^", // 2 or more
    };

    // Map semitone to note name (prefer sharps for simplicity)
    let (note_name, accidental) = match semitone {
        0 => ("C", ""),
        1 => ("C", "#"),
        2 => ("D", ""),
        3 => ("D", "#"),
        4 => ("E", ""),
        5 => ("F", ""),
        6 => ("F", "#"),
        7 => ("G", ""),
        8 => ("G", "#"),
        9 => ("A", ""),
        10 => ("A", "#"),
        11 => ("B", ""),
        _ => ("C", ""), // Should never happen
    };

    format!("{}{}{}", octave_prefix, note_name, accidental)
}

/// Convert quantized duration to Gen suffix
fn duration_to_gen_suffix(quantized: &QuantizedDuration) -> String {
    let mut suffix = match quantized.duration {
        Duration::Whole => "o",
        Duration::Half => "p",
        Duration::Quarter => "",
        Duration::Eighth => "/",
        Duration::Sixteenth => "//",
        Duration::ThirtySecond => "///",
    }
    .to_string();

    if quantized.dotted {
        suffix.push('*');
    }

    // Tuplets are handled differently in Gen (bracket groups)
    // For now we'll output the closest standard duration

    suffix
}

/// Get the instrument name for Gen @part: syntax
fn get_instrument_name(track: &MidiTrack) -> String {
    if let Some(instrument) = &track.instrument {
        instrument_to_gen_name(instrument)
    } else if let Some(name) = &track.instrument_name {
        name.clone()
    } else {
        "treble".to_string()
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
        Instrument::Violin => "violin",
        Instrument::Viola => "viola",
        Instrument::Cello => "cello",
        Instrument::Bass => "bass",
        Instrument::Guitar => "guitar",
        Instrument::Trumpet => "trumpet",
        Instrument::Clarinet => "clarinet",
        Instrument::TenorSax => "tenor_sax",
        Instrument::SopranoSax => "soprano_sax",
        Instrument::AltoSax => "alto_sax",
        Instrument::BariSax => "bari_sax",
        Instrument::FrenchHorn => "horn",
    }
    .to_string()
}

/// Convert MIDI key signature (fifths) to Gen key name
fn key_fifths_to_gen(fifths: i8, is_minor: bool) -> String {
    let major_keys = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    let minor_keys = [
        "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m", "A#m",
    ];

    // fifths ranges from -7 to +7, with 0 = C major / A minor
    // Array index: fifths + 7
    let index = (fifths + 7).clamp(0, 14) as usize;

    if is_minor {
        minor_keys[index].to_string()
    } else {
        major_keys[index].to_string()
    }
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

    #[test]
    fn test_midi_to_gen_pitch() {
        assert_eq!(midi_to_gen_pitch(60), "C");
        assert_eq!(midi_to_gen_pitch(61), "C#");
        assert_eq!(midi_to_gen_pitch(62), "D");
        assert_eq!(midi_to_gen_pitch(72), "^C");
        assert_eq!(midi_to_gen_pitch(48), "_C");
        assert_eq!(midi_to_gen_pitch(84), "^^C");
        assert_eq!(midi_to_gen_pitch(36), "__C");
    }

    #[test]
    fn test_key_fifths_to_gen() {
        assert_eq!(key_fifths_to_gen(0, false), "C");
        assert_eq!(key_fifths_to_gen(1, false), "G");
        assert_eq!(key_fifths_to_gen(-1, false), "F");
        assert_eq!(key_fifths_to_gen(2, false), "D");
        assert_eq!(key_fifths_to_gen(-2, false), "Bb");
        assert_eq!(key_fifths_to_gen(0, true), "Am");
        assert_eq!(key_fifths_to_gen(1, true), "Em");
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
}
