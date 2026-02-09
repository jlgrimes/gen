//! Shared Gen syntax generation utilities
//!
//! This module provides common functions for generating Gen syntax text,
//! used by both the MIDI importer and the MusicXML importer.

use crate::{Accidental, Duration, DynamicMarking, KeySignature, Mode, NoteName, Octave, Tempo};

/// Get the Gen duration suffix for a Duration.
///
/// Returns the rhythm modifier that follows a note:
/// - Whole note: "o"
/// - Half note: "p"
/// - Quarter note: "" (empty)
/// - Eighth note: "/"
/// - Sixteenth note: "//"
/// - 32nd note: "///"
pub fn duration_suffix(duration: Duration) -> &'static str {
    match duration {
        Duration::Whole => "o",
        Duration::Half => "p",
        Duration::Quarter => "",
        Duration::Eighth => "/",
        Duration::Sixteenth => "//",
        Duration::ThirtySecond => "///",
    }
}

/// Get the Gen octave prefix for an Octave.
///
/// Returns the octave modifier that precedes a note:
/// - DoubleLow: "__"
/// - Low: "_"
/// - Middle: "" (empty)
/// - High: "^"
/// - DoubleHigh: "^^"
pub fn octave_prefix(octave: Octave) -> &'static str {
    match octave {
        Octave::DoubleLow => "__",
        Octave::Low => "_",
        Octave::Middle => "",
        Octave::High => "^",
        Octave::DoubleHigh => "^^",
    }
}

/// Get the character representation of a NoteName.
pub fn note_name_char(name: NoteName) -> char {
    match name {
        NoteName::C => 'C',
        NoteName::D => 'D',
        NoteName::E => 'E',
        NoteName::F => 'F',
        NoteName::G => 'G',
        NoteName::A => 'A',
        NoteName::B => 'B',
    }
}

/// Convert a MIDI pitch (0-127) to Gen pitch string with key-signature-aware spelling.
///
/// This function:
/// 1. Uses the correct enharmonic spelling based on the diatonic scale of the key
/// 2. Omits accidentals that are already implied by the key signature
///
/// For example, in F major (1 flat, Bb):
/// - MIDI pitch 70 (Bb) → "B" (not "Bb" because Bb is in the key)
/// - MIDI pitch 66 (F#/Gb) → "F#" (spelled as F# because F is natural in F major)
///
/// # Arguments
/// * `pitch` - MIDI pitch (0-127, where 60 = middle C)
/// * `key_sig` - The key signature to use for spelling decisions
///
/// # Returns
/// A Gen pitch string with octave prefix, note name, and accidental (if needed)
pub fn midi_pitch_to_gen(pitch: u8, key_sig: &KeySignature) -> String {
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

    // Get the note name and accidental using key-signature-aware spelling
    let (note_name, accidental) = semitone_to_note_with_key(semitone, key_sig);

    // Check if accidental matches key signature - if so, omit it
    let key_accidental = key_sig.accidental_for_note(note_name);
    let accidental_str = if accidental == key_accidental {
        "" // Accidental matches key signature, omit it
    } else {
        match accidental {
            Accidental::Sharp => "#",
            Accidental::Flat => "b",
            Accidental::Natural | Accidental::ForceNatural => {
                // Only show natural if key signature has an accidental for this note
                if key_accidental != Accidental::Natural {
                    "%"
                } else {
                    ""
                }
            }
            Accidental::DoubleSharp => "##",
            Accidental::DoubleFlat => "bb",
        }
    };

    format!(
        "{}{}{}",
        octave_prefix,
        note_name_char(note_name),
        accidental_str
    )
}

/// Convert a semitone (0-11) to note name and accidental using key-signature-aware spelling.
///
/// The spelling logic:
/// 1. For notes that are diatonic to the key (in the scale), use the diatonic note name
/// 2. For chromatic notes (not in scale), prefer the spelling that matches the key's tendency:
///    - Sharp keys: prefer sharps
///    - Flat keys: prefer flats
fn semitone_to_note_with_key(semitone: u8, key_sig: &KeySignature) -> (NoteName, Accidental) {
    // Build the diatonic scale for this key signature
    // Each entry: (semitone, note_name, accidental)
    let scale = build_diatonic_scale(key_sig.fifths);

    // Check if this semitone is diatonic (in the scale)
    for (s, name, acc) in &scale {
        if *s == semitone {
            return (*name, *acc);
        }
    }

    // Semitone is chromatic - choose spelling based on key preference
    let prefer_flats = key_sig.fifths < 0;

    match semitone {
        0 => (NoteName::C, Accidental::Natural),
        1 => {
            if prefer_flats {
                (NoteName::D, Accidental::Flat)
            } else {
                (NoteName::C, Accidental::Sharp)
            }
        }
        2 => (NoteName::D, Accidental::Natural),
        3 => {
            if prefer_flats {
                (NoteName::E, Accidental::Flat)
            } else {
                (NoteName::D, Accidental::Sharp)
            }
        }
        4 => (NoteName::E, Accidental::Natural),
        5 => (NoteName::F, Accidental::Natural),
        6 => {
            if prefer_flats {
                (NoteName::G, Accidental::Flat)
            } else {
                (NoteName::F, Accidental::Sharp)
            }
        }
        7 => (NoteName::G, Accidental::Natural),
        8 => {
            if prefer_flats {
                (NoteName::A, Accidental::Flat)
            } else {
                (NoteName::G, Accidental::Sharp)
            }
        }
        9 => (NoteName::A, Accidental::Natural),
        10 => {
            if prefer_flats {
                (NoteName::B, Accidental::Flat)
            } else {
                (NoteName::A, Accidental::Sharp)
            }
        }
        11 => (NoteName::B, Accidental::Natural),
        _ => (NoteName::C, Accidental::Natural), // Should never happen
    }
}

/// Build the diatonic scale for a given key signature.
///
/// Returns a list of (semitone, note_name, accidental) tuples for the 7 diatonic notes.
fn build_diatonic_scale(fifths: i8) -> Vec<(u8, NoteName, Accidental)> {
    // Base C major scale: C D E F G A B
    // Semitones:          0 2 4 5 7 9 11
    let base_notes = [
        NoteName::C,
        NoteName::D,
        NoteName::E,
        NoteName::F,
        NoteName::G,
        NoteName::A,
        NoteName::B,
    ];
    let base_semitones = [0u8, 2, 4, 5, 7, 9, 11];

    // Order of sharps: F C G D A E B
    let sharp_order = [
        NoteName::F,
        NoteName::C,
        NoteName::G,
        NoteName::D,
        NoteName::A,
        NoteName::E,
        NoteName::B,
    ];
    // Order of flats: B E A D G C F
    let flat_order = [
        NoteName::B,
        NoteName::E,
        NoteName::A,
        NoteName::D,
        NoteName::G,
        NoteName::C,
        NoteName::F,
    ];

    let mut scale = Vec::with_capacity(7);

    for (i, &note) in base_notes.iter().enumerate() {
        let base_semitone = base_semitones[i];

        let accidental = if fifths > 0 {
            // Sharp key - check if this note is sharped
            let sharp_count = fifths as usize;
            if sharp_order.iter().take(sharp_count).any(|&n| n == note) {
                Accidental::Sharp
            } else {
                Accidental::Natural
            }
        } else if fifths < 0 {
            // Flat key - check if this note is flatted
            let flat_count = (-fifths) as usize;
            if flat_order.iter().take(flat_count).any(|&n| n == note) {
                Accidental::Flat
            } else {
                Accidental::Natural
            }
        } else {
            Accidental::Natural
        };

        // Adjust semitone based on accidental
        let semitone = match accidental {
            Accidental::Sharp => (base_semitone + 1) % 12,
            Accidental::Flat => (base_semitone + 11) % 12, // -1 mod 12
            _ => base_semitone,
        };

        scale.push((semitone, note, accidental));
    }

    scale
}

/// Convert a MIDI pitch (0-127) to Gen pitch string using key fifths.
///
/// This is a convenience wrapper around `midi_pitch_to_gen` that takes
/// raw fifths value instead of a KeySignature struct.
///
/// # Arguments
/// * `pitch` - MIDI pitch (0-127, where 60 = middle C)
/// * `fifths` - Key signature fifths (-7 to +7)
/// * `is_minor` - Whether the key is minor (affects nothing for now, but included for API consistency)
pub fn midi_pitch_to_gen_with_fifths(pitch: u8, fifths: i8, _is_minor: bool) -> String {
    let key_sig = KeySignature {
        fifths,
        mode: Mode::Major, // Mode doesn't affect pitch spelling, only relative minor naming
    };
    midi_pitch_to_gen(pitch, &key_sig)
}

/// Convert a KeySignature to its Gen string representation.
///
/// Examples: "C", "G", "D", "Bb", "Eb", "Am", "Em", "F#m"
pub fn key_signature_to_string(key: &KeySignature) -> String {
    let base_key = match key.fifths {
        0 => "C",
        1 => "G",
        2 => "D",
        3 => "A",
        4 => "E",
        5 => "B",
        6 => "F#",
        7 => "C#",
        -1 => "F",
        -2 => "Bb",
        -3 => "Eb",
        -4 => "Ab",
        -5 => "Db",
        -6 => "Gb",
        -7 => "Cb",
        _ => "C",
    };

    match key.mode {
        Mode::Minor => {
            // Convert to relative minor
            let minor_key = match key.fifths {
                0 => "Am",
                1 => "Em",
                2 => "Bm",
                3 => "F#m",
                4 => "C#m",
                5 => "G#m",
                6 => "D#m",
                7 => "A#m",
                -1 => "Dm",
                -2 => "Gm",
                -3 => "Cm",
                -4 => "Fm",
                -5 => "Bbm",
                -6 => "Ebm",
                -7 => "Abm",
                _ => "Am",
            };
            minor_key.to_string()
        }
        Mode::Major => base_key.to_string(),
    }
}

/// Convert key fifths (with is_minor flag) to Gen key string.
///
/// This is an alternative API that takes raw fifths and is_minor separately,
/// useful when working with MIDI data that doesn't use the KeySignature struct.
///
/// Examples: "C", "G", "D", "Bb", "Am", "Em"
pub fn key_fifths_to_string(fifths: i8, is_minor: bool) -> String {
    let major_keys = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    let minor_keys = [
        "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m",
        "A#m",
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

/// Get the Gen dynamic prefix string for a DynamicMarking.
///
/// Returns the backslash-prefixed dynamic that precedes a note.
/// Returns empty string for DynamicMarking::None.
pub fn dynamic_prefix(dynamic: DynamicMarking) -> &'static str {
    match dynamic {
        DynamicMarking::None => "",
        DynamicMarking::Pianississimo => "\\ppp",
        DynamicMarking::Pianissimo => "\\pp",
        DynamicMarking::Piano => "\\p",
        DynamicMarking::MezzoPiano => "\\mp",
        DynamicMarking::MezzoForte => "\\mf",
        DynamicMarking::Forte => "\\f",
        DynamicMarking::Fortissimo => "\\ff",
        DynamicMarking::Fortississimo => "\\fff",
        DynamicMarking::Sforzando => "\\sf",
        DynamicMarking::Sforzato => "\\sfz",
        DynamicMarking::SforzandoFortissimo => "\\sff",
        DynamicMarking::SforzatoFortissimo => "\\sffz",
        DynamicMarking::SforzandoPiano => "\\sfp",
        DynamicMarking::SforzandoPianissimo => "\\sfpp",
        DynamicMarking::FortePiano => "\\fp",
        DynamicMarking::Forzando => "\\fz",
    }
}

/// Convert a Tempo to its Gen string representation.
///
/// Handles rhythm modifiers and dotted values. Quotes the result
/// if it contains special characters like '*'.
///
/// Examples: "120", "160p", "180/", "\"120*\"", "\"80p*\""
pub fn tempo_to_string(tempo: &Tempo) -> String {
    let rhythm_suffix = duration_suffix(tempo.duration);
    let dotted_suffix = if tempo.dotted { "*" } else { "" };

    // Quote if contains special characters
    let base = format!("{}{}{}", tempo.bpm, rhythm_suffix, dotted_suffix);
    if rhythm_suffix.is_empty() && !tempo.dotted {
        base
    } else if dotted_suffix == "*" {
        format!("\"{}\"", base)
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_duration_suffix() {
        assert_eq!(duration_suffix(Duration::Whole), "o");
        assert_eq!(duration_suffix(Duration::Half), "p");
        assert_eq!(duration_suffix(Duration::Quarter), "");
        assert_eq!(duration_suffix(Duration::Eighth), "/");
        assert_eq!(duration_suffix(Duration::Sixteenth), "//");
        assert_eq!(duration_suffix(Duration::ThirtySecond), "///");
    }

    #[test]
    fn test_octave_prefix() {
        assert_eq!(octave_prefix(Octave::DoubleLow), "__");
        assert_eq!(octave_prefix(Octave::Low), "_");
        assert_eq!(octave_prefix(Octave::Middle), "");
        assert_eq!(octave_prefix(Octave::High), "^");
        assert_eq!(octave_prefix(Octave::DoubleHigh), "^^");
    }

    #[test]
    fn test_note_name_char() {
        assert_eq!(note_name_char(NoteName::C), 'C');
        assert_eq!(note_name_char(NoteName::D), 'D');
        assert_eq!(note_name_char(NoteName::E), 'E');
        assert_eq!(note_name_char(NoteName::F), 'F');
        assert_eq!(note_name_char(NoteName::G), 'G');
        assert_eq!(note_name_char(NoteName::A), 'A');
        assert_eq!(note_name_char(NoteName::B), 'B');
    }

    #[test]
    fn test_key_signature_to_string() {
        // Major keys
        assert_eq!(
            key_signature_to_string(&KeySignature {
                fifths: 0,
                mode: Mode::Major
            }),
            "C"
        );
        assert_eq!(
            key_signature_to_string(&KeySignature {
                fifths: 1,
                mode: Mode::Major
            }),
            "G"
        );
        assert_eq!(
            key_signature_to_string(&KeySignature {
                fifths: -2,
                mode: Mode::Major
            }),
            "Bb"
        );

        // Minor keys
        assert_eq!(
            key_signature_to_string(&KeySignature {
                fifths: 0,
                mode: Mode::Minor
            }),
            "Am"
        );
        assert_eq!(
            key_signature_to_string(&KeySignature {
                fifths: 1,
                mode: Mode::Minor
            }),
            "Em"
        );
    }

    #[test]
    fn test_key_fifths_to_string() {
        assert_eq!(key_fifths_to_string(0, false), "C");
        assert_eq!(key_fifths_to_string(1, false), "G");
        assert_eq!(key_fifths_to_string(-1, false), "F");
        assert_eq!(key_fifths_to_string(-2, false), "Bb");
        assert_eq!(key_fifths_to_string(0, true), "Am");
        assert_eq!(key_fifths_to_string(1, true), "Em");
    }

    #[test]
    fn test_dynamic_prefix() {
        assert_eq!(dynamic_prefix(DynamicMarking::None), "");
        assert_eq!(dynamic_prefix(DynamicMarking::Piano), "\\p");
        assert_eq!(dynamic_prefix(DynamicMarking::MezzoForte), "\\mf");
        assert_eq!(dynamic_prefix(DynamicMarking::Forte), "\\f");
        assert_eq!(dynamic_prefix(DynamicMarking::Fortississimo), "\\fff");
    }

    #[test]
    fn test_tempo_to_string() {
        // Quarter note tempo (no suffix needed)
        assert_eq!(
            tempo_to_string(&Tempo {
                bpm: 120,
                duration: Duration::Quarter,
                dotted: false
            }),
            "120"
        );

        // Half note tempo
        assert_eq!(
            tempo_to_string(&Tempo {
                bpm: 160,
                duration: Duration::Half,
                dotted: false
            }),
            "160p"
        );

        // Dotted quarter (needs quotes)
        assert_eq!(
            tempo_to_string(&Tempo {
                bpm: 120,
                duration: Duration::Quarter,
                dotted: true
            }),
            "\"120*\""
        );

        // Dotted half (needs quotes)
        assert_eq!(
            tempo_to_string(&Tempo {
                bpm: 80,
                duration: Duration::Half,
                dotted: true
            }),
            "\"80p*\""
        );
    }

    #[test]
    fn test_midi_pitch_to_gen_c_major() {
        let c_major = KeySignature {
            fifths: 0,
            mode: Mode::Major,
        };

        // Natural notes
        assert_eq!(midi_pitch_to_gen(60, &c_major), "C"); // Middle C
        assert_eq!(midi_pitch_to_gen(62, &c_major), "D");
        assert_eq!(midi_pitch_to_gen(64, &c_major), "E");
        assert_eq!(midi_pitch_to_gen(65, &c_major), "F");
        assert_eq!(midi_pitch_to_gen(67, &c_major), "G");
        assert_eq!(midi_pitch_to_gen(69, &c_major), "A");
        assert_eq!(midi_pitch_to_gen(71, &c_major), "B");
        assert_eq!(midi_pitch_to_gen(72, &c_major), "^C"); // Octave up

        // Chromatic notes (C major prefers sharps)
        assert_eq!(midi_pitch_to_gen(61, &c_major), "C#");
        assert_eq!(midi_pitch_to_gen(63, &c_major), "D#");
        assert_eq!(midi_pitch_to_gen(66, &c_major), "F#");
        assert_eq!(midi_pitch_to_gen(68, &c_major), "G#");
        assert_eq!(midi_pitch_to_gen(70, &c_major), "A#");
    }

    #[test]
    fn test_midi_pitch_to_gen_f_major() {
        // F major has 1 flat: Bb
        let f_major = KeySignature {
            fifths: -1,
            mode: Mode::Major,
        };

        // Diatonic notes
        assert_eq!(midi_pitch_to_gen(60, &f_major), "C");
        assert_eq!(midi_pitch_to_gen(62, &f_major), "D");
        assert_eq!(midi_pitch_to_gen(64, &f_major), "E");
        assert_eq!(midi_pitch_to_gen(65, &f_major), "F");
        assert_eq!(midi_pitch_to_gen(67, &f_major), "G");
        assert_eq!(midi_pitch_to_gen(69, &f_major), "A");
        // Bb is diatonic - should be "B" (accidental omitted because in key)
        assert_eq!(midi_pitch_to_gen(70, &f_major), "B");
        // B natural needs explicit natural sign
        assert_eq!(midi_pitch_to_gen(71, &f_major), "B%");

        // Chromatic notes (F major prefers flats)
        assert_eq!(midi_pitch_to_gen(61, &f_major), "Db");
        assert_eq!(midi_pitch_to_gen(63, &f_major), "Eb");
        assert_eq!(midi_pitch_to_gen(66, &f_major), "Gb");
        assert_eq!(midi_pitch_to_gen(68, &f_major), "Ab");
    }

    #[test]
    fn test_midi_pitch_to_gen_bb_major() {
        // Bb major has 2 flats: Bb, Eb
        let bb_major = KeySignature {
            fifths: -2,
            mode: Mode::Major,
        };

        // Bb is diatonic - accidental omitted
        assert_eq!(midi_pitch_to_gen(70, &bb_major), "B");
        // Eb is diatonic - accidental omitted
        assert_eq!(midi_pitch_to_gen(63, &bb_major), "E");
        // E natural needs explicit natural
        assert_eq!(midi_pitch_to_gen(64, &bb_major), "E%");
        // B natural needs explicit natural
        assert_eq!(midi_pitch_to_gen(71, &bb_major), "B%");
    }

    #[test]
    fn test_midi_pitch_to_gen_g_major() {
        // G major has 1 sharp: F#
        let g_major = KeySignature {
            fifths: 1,
            mode: Mode::Major,
        };

        // F# is diatonic - accidental omitted
        assert_eq!(midi_pitch_to_gen(66, &g_major), "F");
        // F natural needs explicit natural
        assert_eq!(midi_pitch_to_gen(65, &g_major), "F%");
        // Other notes normal
        assert_eq!(midi_pitch_to_gen(60, &g_major), "C");
        assert_eq!(midi_pitch_to_gen(67, &g_major), "G");
    }

    #[test]
    fn test_midi_pitch_to_gen_d_major() {
        // D major has 2 sharps: F#, C#
        let d_major = KeySignature {
            fifths: 2,
            mode: Mode::Major,
        };

        // F# is diatonic - accidental omitted
        assert_eq!(midi_pitch_to_gen(66, &d_major), "F");
        // C# is diatonic - accidental omitted
        assert_eq!(midi_pitch_to_gen(61, &d_major), "C");
        // C natural needs explicit natural
        assert_eq!(midi_pitch_to_gen(60, &d_major), "C%");
        // F natural needs explicit natural
        assert_eq!(midi_pitch_to_gen(65, &d_major), "F%");
    }

    #[test]
    fn test_midi_pitch_to_gen_octaves() {
        let c_major = KeySignature {
            fifths: 0,
            mode: Mode::Major,
        };

        // Test various octaves
        assert_eq!(midi_pitch_to_gen(36, &c_major), "__C"); // 2 octaves down
        assert_eq!(midi_pitch_to_gen(48, &c_major), "_C"); // 1 octave down
        assert_eq!(midi_pitch_to_gen(60, &c_major), "C"); // Middle C
        assert_eq!(midi_pitch_to_gen(72, &c_major), "^C"); // 1 octave up
        assert_eq!(midi_pitch_to_gen(84, &c_major), "^^C"); // 2 octaves up
    }
}
