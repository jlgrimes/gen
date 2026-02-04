//! MIDI file parsing using the midly crate

use midly::{Smf, TrackEventKind, MidiMessage, MetaMessage, Timing};
use std::collections::HashMap;
use thiserror::Error;

use crate::ast::Instrument;

#[derive(Error, Debug)]
pub enum MidiError {
    #[error("Failed to parse MIDI file: {0}")]
    ParseError(String),

    #[error("SMPTE timing not supported - please use a MIDI file with metrical timing")]
    UnsupportedTiming,

    #[error("No note events found in MIDI file")]
    NoNotes,
}

/// A MIDI note event with timing information
#[derive(Debug, Clone)]
pub struct MidiNoteEvent {
    pub pitch: u8,           // MIDI note number (0-127)
    pub velocity: u8,        // Note velocity (0-127)
    pub start_tick: u64,     // Absolute start time in MIDI ticks
    pub end_tick: u64,       // Absolute end time in MIDI ticks
    pub channel: u8,         // MIDI channel (0-15)
    pub track: usize,        // Track index
}

/// A track with its notes and detected instrument
#[derive(Debug, Clone)]
pub struct MidiTrack {
    pub notes: Vec<MidiNoteEvent>,
    pub instrument: Option<Instrument>,
    pub instrument_name: Option<String>, // For tracks without known GM instrument
    pub channel: u8,
}

/// A key signature change event
#[derive(Debug, Clone)]
pub struct KeyChange {
    pub tick: u64,
    pub fifths: i8,
    pub is_minor: bool,
}

/// A tempo change event
#[derive(Debug, Clone)]
pub struct TempoChange {
    pub tick: u64,
    pub bpm: u16,
}

/// A time signature change event
#[derive(Debug, Clone)]
pub struct TimeSignatureChange {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}

/// Extracted metadata from MIDI file
#[derive(Debug, Clone)]
pub struct MidiMetadata {
    pub tempo_bpm: u16,              // Initial tempo (default 120)
    pub time_signature: (u8, u8),    // (numerator, denominator) - default 4/4
    pub key_signature: i8,           // Fifths (-7 to +7), 0 = C major
    pub key_is_minor: bool,          // Whether the key is minor
    pub ticks_per_quarter: u16,      // Resolution
    pub title: Option<String>,       // Track name from meta event
    pub key_changes: Vec<KeyChange>,           // Mid-score key changes
    pub tempo_changes: Vec<TempoChange>,       // Mid-score tempo changes
    pub time_sig_changes: Vec<TimeSignatureChange>, // Mid-score time sig changes
}

impl Default for MidiMetadata {
    fn default() -> Self {
        MidiMetadata {
            tempo_bpm: 120,
            time_signature: (4, 4),
            key_signature: 0,
            key_is_minor: false,
            ticks_per_quarter: 480,
            title: None,
            key_changes: Vec::new(),
            tempo_changes: Vec::new(),
            time_sig_changes: Vec::new(),
        }
    }
}

/// Parsed MIDI score ready for conversion
#[derive(Debug)]
pub struct MidiScore {
    pub metadata: MidiMetadata,
    pub tracks: Vec<MidiTrack>,
}

/// Map General MIDI program numbers to Gen Instrument enum
fn program_to_instrument(program: u8) -> Option<Instrument> {
    match program {
        // Piano family (0-7)
        0..=7 => Some(Instrument::Piano),

        // Guitar family (24-31)
        24..=31 => Some(Instrument::Guitar),

        // Strings
        40 => Some(Instrument::Violin),
        41 => Some(Instrument::Viola),
        42 => Some(Instrument::Cello),
        43 => Some(Instrument::Bass), // Contrabass

        // Brass
        56 => Some(Instrument::Trumpet),
        57 => Some(Instrument::Trombone),
        58 => Some(Instrument::Tuba),
        60 => Some(Instrument::FrenchHorn),

        // Woodwinds
        64 => Some(Instrument::SopranoSax),
        65 => Some(Instrument::AltoSax),
        66 => Some(Instrument::TenorSax),
        67 => Some(Instrument::BariSax),
        68 => Some(Instrument::Oboe),
        70 => Some(Instrument::Bassoon),
        71 => Some(Instrument::Clarinet),
        73 => Some(Instrument::Flute),

        _ => None,
    }
}

/// Determine instrument from pitch range when no program change is found
pub fn instrument_from_pitch_range(min_pitch: u8, max_pitch: u8) -> &'static str {
    let avg = ((min_pitch as u16 + max_pitch as u16) / 2) as u8;

    // MIDI pitch ranges (approximate):
    // Bass clef territory: < 60 (below middle C)
    // Treble clef territory: >= 60 (middle C and above)

    if max_pitch < 48 {
        "bass"           // Very low → bass clef instrument
    } else if min_pitch >= 60 {
        "treble"         // All notes middle C or above → treble
    } else if avg < 55 {
        "bass"           // Average below G3 → bass clef
    } else {
        "treble"         // Default to treble
    }
}

/// Parse a MIDI file from bytes
pub fn parse_midi(data: &[u8]) -> Result<MidiScore, MidiError> {
    let smf = Smf::parse(data).map_err(|e| MidiError::ParseError(e.to_string()))?;

    // Extract ticks per quarter note
    let ticks_per_quarter = match smf.header.timing {
        Timing::Metrical(tpq) => tpq.as_int(),
        Timing::Timecode(_, _) => return Err(MidiError::UnsupportedTiming),
    };

    let mut metadata = MidiMetadata {
        ticks_per_quarter,
        ..Default::default()
    };

    let mut tracks: Vec<MidiTrack> = Vec::new();

    // Process each track
    for (track_idx, track) in smf.tracks.iter().enumerate() {
        let mut current_tick: u64 = 0;
        let mut active_notes: HashMap<(u8, u8), (u64, u8)> = HashMap::new(); // (channel, pitch) -> (start_tick, velocity)
        let mut notes: Vec<MidiNoteEvent> = Vec::new();
        let mut track_instrument: Option<Instrument> = None;
        let mut track_channel: u8 = 0;
        let mut track_name: Option<String> = None;

        for event in track.iter() {
            current_tick += event.delta.as_int() as u64;

            match event.kind {
                TrackEventKind::Meta(meta) => {
                    match meta {
                        MetaMessage::Tempo(tempo) => {
                            // Convert microseconds per quarter to BPM
                            let uspq = tempo.as_int();
                            let bpm = (60_000_000 / uspq) as u16;
                            if current_tick == 0 {
                                metadata.tempo_bpm = bpm;
                            } else {
                                // Mid-score tempo change
                                metadata.tempo_changes.push(TempoChange {
                                    tick: current_tick,
                                    bpm,
                                });
                            }
                        }
                        MetaMessage::TimeSignature(num, denom_power, _, _) => {
                            let numerator = num;
                            let denominator = 1 << denom_power;
                            if current_tick == 0 {
                                metadata.time_signature = (numerator, denominator);
                            } else {
                                // Mid-score time signature change
                                metadata.time_sig_changes.push(TimeSignatureChange {
                                    tick: current_tick,
                                    numerator,
                                    denominator,
                                });
                            }
                        }
                        MetaMessage::KeySignature(fifths, minor) => {
                            if current_tick == 0 {
                                // Initial key signature for YAML header
                                metadata.key_signature = fifths;
                                metadata.key_is_minor = minor;
                            } else {
                                // Mid-score key change - track for @key: annotation
                                metadata.key_changes.push(KeyChange {
                                    tick: current_tick,
                                    fifths,
                                    is_minor: minor,
                                });
                            }
                        }
                        MetaMessage::TrackName(name) => {
                            if let Ok(s) = std::str::from_utf8(name) {
                                let name_str = s.to_string();
                                if track_idx == 0 && metadata.title.is_none() {
                                    metadata.title = Some(name_str.clone());
                                }
                                track_name = Some(name_str);
                            }
                        }
                        _ => {}
                    }
                }
                TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int();
                    track_channel = ch;

                    match message {
                        MidiMessage::NoteOn { key, vel } => {
                            let pitch = key.as_int();
                            let velocity = vel.as_int();

                            if velocity == 0 {
                                // Note On with velocity 0 is Note Off
                                if let Some((start_tick, vel)) = active_notes.remove(&(ch, pitch)) {
                                    notes.push(MidiNoteEvent {
                                        pitch,
                                        velocity: vel,
                                        start_tick,
                                        end_tick: current_tick,
                                        channel: ch,
                                        track: track_idx,
                                    });
                                }
                            } else {
                                // If there's already an active note for this pitch, close it first
                                // This handles overlapping notes of the same pitch
                                if let Some((start_tick, prev_vel)) = active_notes.remove(&(ch, pitch)) {
                                    notes.push(MidiNoteEvent {
                                        pitch,
                                        velocity: prev_vel,
                                        start_tick,
                                        end_tick: current_tick,
                                        channel: ch,
                                        track: track_idx,
                                    });
                                }
                                active_notes.insert((ch, pitch), (current_tick, velocity));
                            }
                        }
                        MidiMessage::NoteOff { key, vel: _ } => {
                            let pitch = key.as_int();
                            if let Some((start_tick, vel)) = active_notes.remove(&(ch, pitch)) {
                                notes.push(MidiNoteEvent {
                                    pitch,
                                    velocity: vel,
                                    start_tick,
                                    end_tick: current_tick,
                                    channel: ch,
                                    track: track_idx,
                                });
                            }
                        }
                        MidiMessage::ProgramChange { program } => {
                            track_instrument = program_to_instrument(program.as_int());
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        // Close any notes that weren't explicitly ended
        for ((ch, pitch), (start_tick, vel)) in active_notes {
            notes.push(MidiNoteEvent {
                pitch,
                velocity: vel,
                start_tick,
                end_tick: current_tick,
                channel: ch,
                track: track_idx,
            });
        }

        // Only add tracks that have notes
        if !notes.is_empty() {
            // Sort notes by start time
            notes.sort_by_key(|n| n.start_tick);

            // If no instrument detected, determine from pitch range
            let instrument_name = if track_instrument.is_none() {
                let min_pitch = notes.iter().map(|n| n.pitch).min().unwrap_or(60);
                let max_pitch = notes.iter().map(|n| n.pitch).max().unwrap_or(60);
                Some(instrument_from_pitch_range(min_pitch, max_pitch).to_string())
            } else {
                track_name
            };

            tracks.push(MidiTrack {
                notes,
                instrument: track_instrument,
                instrument_name,
                channel: track_channel,
            });
        }
    }

    if tracks.is_empty() {
        return Err(MidiError::NoNotes);
    }

    Ok(MidiScore { metadata, tracks })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_program_to_instrument() {
        assert!(matches!(program_to_instrument(0), Some(Instrument::Piano)));
        assert!(matches!(program_to_instrument(56), Some(Instrument::Trumpet)));
        assert!(matches!(program_to_instrument(65), Some(Instrument::AltoSax)));
        assert!(program_to_instrument(100).is_none());
    }

    #[test]
    fn test_instrument_from_pitch_range() {
        // Very low notes -> bass
        assert_eq!(instrument_from_pitch_range(30, 45), "bass");
        // High notes -> treble
        assert_eq!(instrument_from_pitch_range(65, 85), "treble");
        // Middle range with low average -> bass
        assert_eq!(instrument_from_pitch_range(40, 60), "bass");
        // Middle range with high average -> treble
        assert_eq!(instrument_from_pitch_range(55, 75), "treble");
    }
}

#[test]
fn debug_cap24_midi() {
    use std::fs;
    let data = match fs::read("/Users/jaredgrimes/Downloads/cap_24.mid") {
        Ok(d) => d,
        Err(_) => { println!("File not found, skipping"); return; }
    };

    use midly::{Smf, TrackEventKind, MidiMessage, MetaMessage};
    let smf = Smf::parse(&data).expect("Failed to parse");

    println!("\n=== MIDI FILE DEBUG ===");
    println!("Header: {:?}", smf.header);
    println!("Tracks: {}", smf.tracks.len());

    for (i, track) in smf.tracks.iter().enumerate() {
        println!("\n--- Track {} ---", i);
        let mut note_count = 0;
        let mut current_tick: u64 = 0;

        for event in track.iter() {
            current_tick += event.delta.as_int() as u64;
            match &event.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(name)) => {
                    println!("  TrackName: '{}'", String::from_utf8_lossy(name));
                }
                TrackEventKind::Meta(MetaMessage::InstrumentName(name)) => {
                    println!("  InstrumentName: '{}'", String::from_utf8_lossy(name));
                }
                TrackEventKind::Meta(MetaMessage::KeySignature(fifths, minor)) => {
                    println!("  KeySignature at tick {}: fifths={}, minor={}", current_tick, fifths, minor);
                }
                TrackEventKind::Midi { message: MidiMessage::ProgramChange { program }, channel } => {
                    println!("  ProgramChange: channel={}, program={}", channel, program);
                }
                TrackEventKind::Midi { message: MidiMessage::NoteOn { key, vel }, .. } => {
                    // Show ALL note events in first 250 ticks
                    if current_tick <= 250 {
                        println!("  tick {}: NoteOn pitch={} vel={}", current_tick, key.as_int(), vel.as_int());
                    }
                    if vel.as_int() > 0 {
                        note_count += 1;
                    }
                }
                TrackEventKind::Midi { message: MidiMessage::NoteOff { key, .. }, .. } => {
                    if current_tick <= 250 {
                        println!("  tick {}: NoteOff pitch={}", current_tick, key.as_int());
                    }
                }
                _ => {}
            }
        }
        println!("  Total notes: {}", note_count);
    }
}

#[test]
fn test_cap24_conversion() {
    use std::fs;
    use crate::midi::convert_midi_to_gen;
    use crate::midi::voice_separator::separate_voices;

    let data = match fs::read("/Users/jaredgrimes/Downloads/cap_24.mid") {
        Ok(d) => d,
        Err(_) => { println!("File not found, skipping"); return; }
    };

    // Parse and check note counts
    let score = parse_midi(&data).expect("Parse failed");
    let tpq = score.metadata.ticks_per_quarter;
    println!("\n=== MIDI METADATA ===");
    println!("TPQ: {}", tpq);
    println!("Time sig: {:?}", score.metadata.time_signature);
    println!("Key sig: {} (minor: {})", score.metadata.key_signature, score.metadata.key_is_minor);
    println!("Tempo: {}", score.metadata.tempo_bpm);

    // Show first 20 notes with their exact timing
    println!("\n=== FIRST 20 NOTES ===");
    for (i, track) in score.tracks.iter().enumerate() {
        if track.notes.is_empty() { continue; }
        println!("Track {}:", i);
        for (ni, note) in track.notes.iter().take(20).enumerate() {
            let start_beat = note.start_tick as f64 / tpq as f64;
            let end_beat = note.end_tick as f64 / tpq as f64;
            let duration_beat = (note.end_tick - note.start_tick) as f64 / tpq as f64;
            println!("  Note {}: pitch={}, start={} (beat {:.3}), end={} (beat {:.3}), dur={} (beat {:.3})",
                ni, note.pitch, note.start_tick, start_beat, note.end_tick, end_beat,
                note.end_tick - note.start_tick, duration_beat);
        }
    }

    let result = convert_midi_to_gen(&data).expect("Conversion failed");
    println!("\n=== FIRST 500 CHARS OF OUTPUT ===\n{}", &result[..result.len().min(500)]);

    // Verify @key annotation is present (key changes from C to A at measure ~199)
    assert!(result.contains("@key:A"), "Expected @key:A annotation for mid-score key change");
}
