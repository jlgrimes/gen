//! Shared Gen syntax generation utilities
//!
//! This module provides common functions for generating Gen syntax text,
//! used by both the MIDI importer and the MusicXML importer.

use crate::{Duration, DynamicMarking, KeySignature, Mode, NoteName, Octave, Tempo};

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
}
