//! # Abstract Syntax Tree (AST) Types
//!
//! This module defines all type structures for the Gen music notation language AST.
//!
//! ## Type Hierarchy
//! ```text
//! Score
//!   ├── Metadata (title, composer, key sig, time sig, tempo)
//!   ├── ModPoints (per-line octave shifts for instruments)
//!   ├── line_to_measure: HashMap<line, measure_idx>
//!   └── Vec<Measure>
//!         ├── Vec<Element> (Note | Rest)
//!         ├── repeat_start/end: bool
//!         ├── ending: Option<Ending>
//!         └── key_change: Option<KeySignature>
//!
//! Element (enum)
//!   ├── Note
//!   │     ├── name: NoteName (A-G)
//!   │     ├── accidental: Accidental (#, b, natural)
//!   │     ├── octave: Octave (^, ^^, _, __)
//!   │     ├── duration: Duration (whole, half, quarter, eighth, sixteenth, 32nd)
//!   │     ├── dotted: bool
//!   │     ├── tuplet: Option<TupletInfo>
//!   │     ├── tie_start/stop: bool
//!   │     ├── slur_start/stop: bool
//!   │     ├── pedal_start/stop: bool
//!   │     └── chord: Option<String>
//!   └── Rest
//!         ├── duration: Duration
//!         ├── dotted: bool
//!         ├── tuplet: Option<TupletInfo>
//!         └── chord: Option<String>
//! ```
//!
//! ## Key Concepts
//!
//! ### Element
//! Either a `Note` or `Rest` (discriminated union). Each element has a duration
//! which can be modified by dotted rhythms and tuplets.
//!
//! ### Duration Calculation
//! - **Base rhythm** + **dotted modifier** + **tuplet** = actual duration
//! - Example: Dotted quarter note = `1.0 * 1.5 = 1.5 beats`
//! - Example: Quarter note triplet = `1.0 * (2/3) = 0.667 beats`
//!
//! ### Octave System (CRITICAL)
//! - Octaves are **ALWAYS** relative to the C-B range, regardless of key signature
//! - Base octave (no modifier): `C D E F G A B` (middle octave)
//! - High octave (`^` modifier): `C^ D^ E^ F^ G^ A^ B^` (one octave up)
//! - Low octave (`_` modifier): `C_ D_ E_ F_ G_ A_ B_` (one octave down)
//! - The octave **ALWAYS resets at C**, not at the tonic of the key
//! - Example: In F major, `E F G A B C^` goes up through the octave break at C
//!
//! ### Tuplets
//! - Defined by `actual_notes` notes in the time of `normal_notes`
//! - Common: triplet = 3 notes in time of 2 (3:2 ratio)
//! - Quintuplet = 5 notes in time of 4 (5:4 ratio)
//! - Duration per note = `(normal_notes / actual_notes) * base_duration`
//!
//! ### Ties
//! - `tie_start = true` and `tie_stop = false`: First note of a tied group
//! - `tie_start = true` and `tie_stop = true`: Middle note (continues tie)
//! - `tie_start = false` and `tie_stop = true`: Last note of a tied group
//! - Only the first note plays audio; others are visual only
//!
//! ## Related Modules
//! - `parser` - Creates these types from Gen source
//! - `semantic` - Validates these types (measure durations, repeats)
//! - `musicxml` - Generates MusicXML from these types
//! - `lib` - Uses these types for playback data generation

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Source position span for a note or element in the Gen source code.
/// Used to map playback notes back to their source text for highlighting.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSpan {
    /// 1-indexed line number in the source
    pub line: usize,
    /// 1-indexed column number (start of the element)
    pub column: usize,
    /// Length in characters (for highlighting the full element)
    pub length: usize,
}

/// Time signature symbol for common/cut time display
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum TimeSignatureSymbol {
    #[default]
    Normal,  // Display as numeric fraction (e.g., 4/4)
    Common,  // Display as C symbol (common time, 4/4)
    Cut,     // Display as C with vertical line (cut time, 2/2)
}

/// Time signature (e.g., 4/4, 3/4, 6/8)
#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignature {
    pub beats: u8,
    pub beat_type: u8,
    pub symbol: TimeSignatureSymbol,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            beats: 4,
            beat_type: 4,
            symbol: TimeSignatureSymbol::Normal,
        }
    }
}

/// Written notation mode for multi-part scores
/// Determines how notes in the source are interpreted:
/// - Concert: Notes are written in concert pitch (default)
/// - Transposed: Notes are written as they appear on each instrument's part (transposed)
/// - ConcertOctave: Notes are concert pitch but octave is as written (for transcribing from parts)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum WrittenNotation {
    #[default]
    Concert,       // Notes are in concert pitch - C on trumpet sounds C
    Transposed,    // Notes are as written for each instrument - C on trumpet IS C on the page (sounds Bb)
    ConcertOctave, // Concert pitch names, but octave as written (for 8vb instruments like bari sax)
}

/// Display pitch mode for MusicXML output
/// Controls whether notes are displayed in concert pitch or transposed (written) pitch
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum DisplayPitch {
    #[default]
    Concert,    // Display notes in concert pitch (what they sound like)
    Transposed, // Display notes in written pitch (what the player reads)
}

/// Mode for key signature
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Mode {
    #[default]
    Major,
    Minor,
}

/// Key signature (number of sharps/flats)
/// Positive = sharps, Negative = flats, Zero = C major / A minor
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KeySignature {
    pub fifths: i8, // -7 to +7 (flats to sharps)
    pub mode: Mode,
}

impl KeySignature {
    /// Parse a key signature string like "G", "D", "F", "Bb", "Eb", etc.
    /// Also supports minor keys: "Am", "Dm", "Ebm", etc.
    /// Also supports sharp/flat count notation: "#", "##", "###", etc. or "b", "bb", "bbb", etc.
    pub fn from_str(s: &str) -> Option<Self> {
        let trimmed = s.trim();

        // Check for sharp count notation (e.g., "#", "##", "###")
        if !trimmed.is_empty() && trimmed.chars().all(|c| c == '#') {
            let count = trimmed.len() as i8;
            if count >= 1 && count <= 7 {
                return Some(Self { fifths: count, mode: Mode::Major });
            }
            return None;
        }

        // Check for flat count notation (e.g., "b", "bb", "bbb", etc.)
        // Note: "b" alone is ambiguous with B major, so we only accept 2+ for flat count
        // Use "F" for 1 flat instead
        if trimmed.len() >= 2 && trimmed.chars().all(|c| c == 'b') {
            let count = trimmed.len() as i8;
            if count >= 2 && count <= 7 {
                return Some(Self { fifths: -count, mode: Mode::Major });
            }
            return None;
        }

        // Check if it's a minor key (ends with 'm')
        if trimmed.ends_with('m') && trimmed.len() > 1 {
            let key_name = &trimmed[..trimmed.len()-1];
            let fifths = match key_name {
                // Minor keys (using their natural key signature)
                "A" => 0,        // A minor (no sharps/flats, same as C major)
                "E" => 1,        // E minor (1 sharp, same as G major)
                "B" => 2,        // B minor (2 sharps, same as D major)
                "F#" | "Fs" => 3, // F# minor (3 sharps, same as A major)
                "C#" | "Cs" => 4, // C# minor (4 sharps, same as E major)
                "G#" | "Gs" => 5, // G# minor (5 sharps, same as B major)
                "D#" | "Ds" => 6, // D# minor (6 sharps, same as F# major)
                "A#" | "As" => 7, // A# minor (7 sharps, same as C# major)
                "D" => -1,       // D minor (1 flat, same as F major)
                "G" => -2,       // G minor (2 flats, same as Bb major)
                "C" => -3,       // C minor (3 flats, same as Eb major)
                "F" => -4,       // F minor (4 flats, same as Ab major)
                "Bb" | "Bf" => -5, // Bb minor (5 flats, same as Db major)
                "Eb" | "Ef" => -6, // Eb minor (6 flats, same as Gb major)
                "Ab" | "Af" => -7, // Ab minor (7 flats, same as Cb major)
                _ => return None,
            };
            return Some(Self { fifths, mode: Mode::Minor });
        }

        // Major keys
        let fifths = match trimmed {
            "C" => 0,
            "G" => 1,
            "D" => 2,
            "A" => 3,
            "E" => 4,
            "B" => 5,
            "F#" | "Fs" => 6,
            "C#" | "Cs" => 7,
            "F" => -1,
            "Bb" | "Bf" => -2,
            "Eb" | "Ef" => -3,
            "Ab" | "Af" => -4,
            "Db" | "Df" => -5,
            "Gb" | "Gf" => -6,
            "Cb" | "Cf" => -7,
            _ => return None,
        };
        Some(Self { fifths, mode: Mode::Major })
    }

    /// Returns the accidental for a note based on this key signature.
    /// Notes without explicit accidentals should use this to determine their pitch.
    /// Order of sharps: F C G D A E B
    /// Order of flats: B E A D G C F
    pub fn accidental_for_note(&self, note: NoteName) -> Accidental {
        if self.fifths > 0 {
            // Sharp keys - sharps are added in order: F C G D A E B
            let sharped_notes = match self.fifths {
                1 => [NoteName::F].as_slice(),
                2 => [NoteName::F, NoteName::C].as_slice(),
                3 => [NoteName::F, NoteName::C, NoteName::G].as_slice(),
                4 => [NoteName::F, NoteName::C, NoteName::G, NoteName::D].as_slice(),
                5 => [NoteName::F, NoteName::C, NoteName::G, NoteName::D, NoteName::A].as_slice(),
                6 => [NoteName::F, NoteName::C, NoteName::G, NoteName::D, NoteName::A, NoteName::E].as_slice(),
                7 => [NoteName::F, NoteName::C, NoteName::G, NoteName::D, NoteName::A, NoteName::E, NoteName::B].as_slice(),
                _ => [].as_slice(),
            };
            if sharped_notes.contains(&note) {
                Accidental::Sharp
            } else {
                Accidental::Natural
            }
        } else if self.fifths < 0 {
            // Flat keys - flats are added in order: B E A D G C F
            let flatted_notes = match self.fifths {
                -1 => [NoteName::B].as_slice(),
                -2 => [NoteName::B, NoteName::E].as_slice(),
                -3 => [NoteName::B, NoteName::E, NoteName::A].as_slice(),
                -4 => [NoteName::B, NoteName::E, NoteName::A, NoteName::D].as_slice(),
                -5 => [NoteName::B, NoteName::E, NoteName::A, NoteName::D, NoteName::G].as_slice(),
                -6 => [NoteName::B, NoteName::E, NoteName::A, NoteName::D, NoteName::G, NoteName::C].as_slice(),
                -7 => [NoteName::B, NoteName::E, NoteName::A, NoteName::D, NoteName::G, NoteName::C, NoteName::F].as_slice(),
                _ => [].as_slice(),
            };
            if flatted_notes.contains(&note) {
                Accidental::Flat
            } else {
                Accidental::Natural
            }
        } else {
            // C major - all notes are natural
            Accidental::Natural
        }
    }
}

/// Tempo specification with optional rhythm modifier
#[derive(Debug, Clone, PartialEq)]
pub struct Tempo {
    pub bpm: u16,              // Beats per minute at the specified duration
    pub duration: Duration,    // Which note duration gets the beat (default: Quarter)
    pub dotted: bool,          // Whether the duration is dotted (1.5x the duration)
}

/// Swing feel specification
/// Specifies which note duration should be played with swing feel
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Swing {
    Eighth,     // Swing eighth notes (standard jazz swing)
    Sixteenth,  // Swing sixteenth notes (sometimes used in funk/fusion)
}

impl Default for Tempo {
    fn default() -> Self {
        Self {
            bpm: 120,
            duration: Duration::Quarter,
            dotted: false,
        }
    }
}

impl Tempo {
    /// Convert to quarter note BPM (standard MIDI tempo)
    /// For example, if tempo is "d160" (half note = 160), quarter note = 320
    /// Or if tempo is "*120" (dotted quarter = 120), quarter note = 120 * (1.0 / 1.5) = 80
    pub fn to_quarter_note_bpm(&self) -> f64 {
        // Calculate the multiplier based on the rhythm duration
        let mut multiplier = match self.duration {
            Duration::Whole => 4.0,       // Whole note = 4 quarters
            Duration::Half => 2.0,         // Half note = 2 quarters
            Duration::Quarter => 1.0,      // Quarter note = 1 quarter
            Duration::Eighth => 0.5,       // Eighth note = 0.5 quarters
            Duration::Sixteenth => 0.25,   // Sixteenth = 0.25 quarters
            Duration::ThirtySecond => 0.125, // 32nd = 0.125 quarters
        };

        // If dotted, the duration is 1.5x longer, so we need to adjust the multiplier
        // For example: dotted quarter at 120 BPM means the dotted quarter (1.5 quarters) = 120 BPM
        // So quarter note BPM = 120 * (1.0 / 1.5) = 80
        if self.dotted {
            multiplier = multiplier * 1.5;
        }

        self.bpm as f64 * multiplier
    }
}

/// Document metadata from YAML header
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub title: Option<String>,
    pub composer: Option<String>,
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub written_notation: WrittenNotation,
    pub tempo: Option<Tempo>, // Tempo with optional rhythm modifier (default 120 quarter notes if not specified)
    pub swing: Option<Swing>, // Optional swing feel (eighth or sixteenth notes)
}

/// Raw metadata for YAML deserialization
#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "kebab-case")]
pub struct RawMetadata {
    pub title: Option<String>,
    pub composer: Option<String>,
    pub time_signature: Option<String>,
    pub key_signature: Option<String>,
    pub written_notation: Option<String>,
    pub tempo: Option<String>, // Can be just "120" or with rhythm "d160" or "*120"
    pub swing: Option<String>, // "/" for eighth note swing, "//" for sixteenth note swing
}

/// Note names A through G
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NoteName {
    #[default]
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl NoteName {
    /// Convert note name to diatonic index (C=0, D=1, E=2, F=3, G=4, A=5, B=6)
    pub fn to_index(self) -> i8 {
        match self {
            NoteName::C => 0,
            NoteName::D => 1,
            NoteName::E => 2,
            NoteName::F => 3,
            NoteName::G => 4,
            NoteName::A => 5,
            NoteName::B => 6,
        }
    }

    /// Convert diatonic index to note name (wraps around)
    pub fn from_index(i: i8) -> NoteName {
        match i.rem_euclid(7) {
            0 => NoteName::C,
            1 => NoteName::D,
            2 => NoteName::E,
            3 => NoteName::F,
            4 => NoteName::G,
            5 => NoteName::A,
            6 => NoteName::B,
            _ => unreachable!(),
        }
    }

    /// Convert note name to semitone value (C=0, D=2, E=4, F=5, G=7, A=9, B=11)
    pub fn to_semitone(self) -> i8 {
        match self {
            NoteName::C => 0,
            NoteName::D => 2,
            NoteName::E => 4,
            NoteName::F => 5,
            NoteName::G => 7,
            NoteName::A => 9,
            NoteName::B => 11,
        }
    }
}

/// Convert chromatic semitones to approximate diatonic steps
/// This maps semitones to the closest diatonic interval, preferring flats for descending intervals
pub fn chromatic_to_diatonic(semitones: i8) -> i8 {
    let normalized = semitones.rem_euclid(12);
    let octaves = semitones.div_euclid(12);

    // Map semitones to diatonic steps
    // 0=C, 1=Db, 2=D, 3=Eb, 4=E, 5=F, 6=Gb, 7=G, 8=Ab, 9=A, 10=Bb, 11=B
    let diatonic_in_octave = match normalized {
        0 => 0,   // C
        1 => 1,   // Db
        2 => 1,   // D
        3 => 2,   // Eb
        4 => 2,   // E
        5 => 3,   // F
        6 => 4,   // Gb
        7 => 4,   // G
        8 => 5,   // Ab
        9 => 5,   // A
        10 => 6,  // Bb
        11 => 6,  // B
        _ => 0,
    };

    diatonic_in_octave + (octaves * 7)
}

/// Convert chromatic semitones to fifths on the circle of fifths
/// Prefers flats for most chromatic notes (Bb not A#, Eb not D#, etc.)
pub fn chromatic_to_fifths(semitones: i8) -> i8 {
    let normalized = semitones.rem_euclid(12) as i8;

    match normalized {
        0 => 0,    // C
        1 => -5,   // Db (prefer flat)
        2 => 2,    // D
        3 => -3,   // Eb (prefer flat)
        4 => 4,    // E
        5 => -1,   // F
        6 => -6,   // Gb (prefer flat)
        7 => 1,    // G
        8 => -4,   // Ab (prefer flat)
        9 => 3,    // A
        10 => -2,  // Bb (prefer flat)
        11 => 5,   // B
        _ => 0,
    }
}

/// Transpose a pitch using diatonic and chromatic intervals
/// Returns (new_note_name, alteration in semitones, octave_adjustment)
/// This is the core transposition logic used by both Note::transpose and MusicXML generation
pub fn transpose_pitch(note_name: NoteName, accidental: Accidental, diatonic: i8, chromatic: i8) -> (NoteName, i8, i8) {
    let alter_value = accidental.to_semitone_offset();

    let current_semitone = note_name.to_semitone() + alter_value;

    // Apply transposition
    let new_note_index = note_name.to_index() + diatonic;
    let new_semitone = current_semitone + chromatic;

    // Calculate octave change from diatonic steps (wrapping C-D-E-F-G-A-B)
    let octave_adjustment = new_note_index.div_euclid(7);

    // Get the new note name
    let new_note = NoteName::from_index(new_note_index);

    // Calculate what alteration is needed
    let expected_semitone = new_note.to_semitone();
    let new_alter = new_semitone.rem_euclid(12) - expected_semitone;

    (new_note, new_alter, octave_adjustment)
}

/// Accidentals: sharp, flat, natural (default/unspecified), or force natural (explicit %)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Accidental {
    #[default]
    Natural,      // No accidental specified - follows key signature
    Sharp,        // #
    Flat,         // b
    DoubleSharp,  // ##
    DoubleFlat,   // bb
    ForceNatural, // % - explicitly show natural sign
}

impl Accidental {
    /// Convert accidental to semitone offset for pitch calculation.
    /// DoubleSharp = +2, Sharp = +1, Flat = -1, DoubleFlat = -2, Natural/ForceNatural = 0
    pub fn to_semitone_offset(&self) -> i8 {
        match self {
            Accidental::DoubleSharp => 2,
            Accidental::Sharp => 1,
            Accidental::Flat => -1,
            Accidental::DoubleFlat => -2,
            Accidental::Natural | Accidental::ForceNatural => 0,
        }
    }

    /// Convert to MusicXML alter value (same as semitone offset)
    pub fn to_alter(&self) -> i8 {
        self.to_semitone_offset()
    }
}

/// Articulation marking for a note
/// Articulations affect how a note is played (attack, duration, emphasis)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Articulation {
    Staccato,   // . - short, detached
    Accent,     // ! - emphasized attack
    Tenuto,     // - - held for full value
    Marcato,    // ` - strong accent with full value
}

impl Articulation {
    /// MusicXML element name for the articulation
    pub fn musicxml_tag(&self) -> &'static str {
        match self {
            Articulation::Staccato => "staccato",
            Articulation::Accent => "accent",
            Articulation::Tenuto => "tenuto",
            Articulation::Marcato => "strong-accent",
        }
    }
}

/// Ornament marking for a note
/// Ornaments are melodic embellishments that decorate a note
/// In MusicXML, these go in the <ornaments> element within <notations>
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ornament {
    /// Single-note tremolo: rapid repetition of one note
    /// The u8 value is the number of strokes (1, 2, or 3), default is 2
    /// Syntax: <trem/>:C or <trem:2/>:C
    Tremolo(u8),
    /// Two-note tremolo start: alternating between two notes
    /// First note of the tremolo pair
    /// Syntax: <trem>Co Do</trem> - this note gets TremoloStart
    TremoloStart(u8),
    /// Two-note tremolo stop: second note of the tremolo pair
    TremoloStop(u8),
    // Future ornaments: Trill, TrillStart, TrillStop, Mordent, Turn, etc.
}

/// Ottava markings (8va/8vb) - play one octave higher/lower than written
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OttavaType {
    Alta,   // 8va - play one octave higher than written
    Bassa,  // 8vb - play one octave lower than written
}

/// Dynamic marking for note volume/intensity
/// Notation: `.ppp`, `.pp`, `.p`, `.mp`, `.mf`, `.f`, `.ff`, `.fff` after rhythm modifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DynamicMarking {
    #[default]
    None,            // No dynamic marking
    Pianississimo,   // ppp - very very soft
    Pianissimo,      // pp - very soft
    Piano,           // p - soft
    MezzoPiano,      // mp - moderately soft
    MezzoForte,      // mf - moderately loud
    Forte,           // f - loud
    Fortissimo,      // ff - very loud
    Fortississimo,   // fff - very very loud
    // Accent dynamics
    Sforzando,       // sf - sudden strong accent
    Sforzato,        // sfz - sudden strong accent (variant)
    SforzandoFortissimo,  // sff - sforzando fortissimo
    SforzatoFortissimo,   // sffz - sforzato fortissimo
    SforzandoPiano,  // sfp - loud then immediately soft
    SforzandoPianissimo,  // sfpp - loud then immediately very soft
    FortePiano,      // fp - loud then immediately soft
    Forzando,        // fz - similar to sforzando
}

impl DynamicMarking {
    /// MusicXML tag name for the dynamic
    pub fn musicxml_tag(&self) -> Option<&'static str> {
        match self {
            DynamicMarking::None => None,
            DynamicMarking::Pianississimo => Some("ppp"),
            DynamicMarking::Pianissimo => Some("pp"),
            DynamicMarking::Piano => Some("p"),
            DynamicMarking::MezzoPiano => Some("mp"),
            DynamicMarking::MezzoForte => Some("mf"),
            DynamicMarking::Forte => Some("f"),
            DynamicMarking::Fortissimo => Some("ff"),
            DynamicMarking::Fortississimo => Some("fff"),
            DynamicMarking::Sforzando => Some("sf"),
            DynamicMarking::Sforzato => Some("sfz"),
            DynamicMarking::SforzandoFortissimo => Some("sff"),
            DynamicMarking::SforzatoFortissimo => Some("sffz"),
            DynamicMarking::SforzandoPiano => Some("sfp"),
            DynamicMarking::SforzandoPianissimo => Some("sfpp"),
            DynamicMarking::FortePiano => Some("fp"),
            DynamicMarking::Forzando => Some("fz"),
        }
    }

    /// Parse dynamic marking from string (without the leading dot)
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "ppp" => Some(DynamicMarking::Pianississimo),
            "pp" => Some(DynamicMarking::Pianissimo),
            "p" => Some(DynamicMarking::Piano),
            "mp" => Some(DynamicMarking::MezzoPiano),
            "mf" => Some(DynamicMarking::MezzoForte),
            "f" => Some(DynamicMarking::Forte),
            "ff" => Some(DynamicMarking::Fortissimo),
            "fff" => Some(DynamicMarking::Fortississimo),
            "sf" => Some(DynamicMarking::Sforzando),
            "sfz" => Some(DynamicMarking::Sforzato),
            "sff" => Some(DynamicMarking::SforzandoFortissimo),
            "sffz" => Some(DynamicMarking::SforzatoFortissimo),
            "sfp" => Some(DynamicMarking::SforzandoPiano),
            "sfpp" => Some(DynamicMarking::SforzandoPianissimo),
            "fp" => Some(DynamicMarking::FortePiano),
            "fz" => Some(DynamicMarking::Forzando),
            _ => None,
        }
    }

    /// Convert dynamic marking to MIDI velocity (0-127)
    /// Returns None for DynamicMarking::None (use current/default velocity)
    pub fn to_velocity(&self) -> Option<u8> {
        match self {
            DynamicMarking::None => None,
            DynamicMarking::Pianississimo => Some(20),
            DynamicMarking::Pianissimo => Some(36),
            DynamicMarking::Piano => Some(52),
            DynamicMarking::MezzoPiano => Some(68),
            DynamicMarking::MezzoForte => Some(80),
            DynamicMarking::Forte => Some(96),
            DynamicMarking::Fortissimo => Some(112),
            DynamicMarking::Fortississimo => Some(127),
            // Accent dynamics - all are loud/accented
            DynamicMarking::Sforzando => Some(112),
            DynamicMarking::Sforzato => Some(112),
            DynamicMarking::SforzandoFortissimo => Some(120),
            DynamicMarking::SforzatoFortissimo => Some(120),
            DynamicMarking::SforzandoPiano => Some(112),
            DynamicMarking::SforzandoPianissimo => Some(112),
            DynamicMarking::FortePiano => Some(108),
            DynamicMarking::Forzando => Some(108),
        }
    }
}

/// Octave relative to middle octave
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Octave {
    DoubleLow,  // __
    Low,        // _
    #[default]
    Middle,     // (none)
    High,       // ^
    DoubleHigh, // ^^
}

impl Octave {
    /// Convert to base MusicXML octave number.
    /// Middle octave (C4-B4) = 4, with modifiers adjusting up/down.
    pub fn to_base_int(&self) -> i8 {
        match self {
            Octave::DoubleLow => 2,
            Octave::Low => 3,
            Octave::Middle => 4,
            Octave::High => 5,
            Octave::DoubleHigh => 6,
        }
    }

    /// Convert to octave offset from middle octave.
    /// DoubleLow = -2, Low = -1, Middle = 0, High = 1, DoubleHigh = 2
    pub fn to_offset(&self) -> i8 {
        match self {
            Octave::DoubleLow => -2,
            Octave::Low => -1,
            Octave::Middle => 0,
            Octave::High => 1,
            Octave::DoubleHigh => 2,
        }
    }
}

/// Note duration
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Duration {
    Whole,       // o
    Half,        // d
    #[default]
    Quarter,     // (none)
    Eighth,      // /
    Sixteenth,   // //
    ThirtySecond, // ///
}

impl Duration {
    /// Returns the duration as a fraction of a whole note
    pub fn as_fraction(&self) -> f64 {
        match self {
            Duration::Whole => 1.0,
            Duration::Half => 0.5,
            Duration::Quarter => 0.25,
            Duration::Eighth => 0.125,
            Duration::Sixteenth => 0.0625,
            Duration::ThirtySecond => 0.03125,
        }
    }

    /// Returns duration in beats based on time signature
    /// In 4/4 time: quarter = 1 beat, eighth = 0.5 beats, etc.
    /// In 6/8 time: eighth = 1 beat, quarter = 2 beats, etc.
    pub fn as_beats(&self, time_sig: &TimeSignature) -> f64 {
        // Calculate based on what note type gets the beat
        // beat_type of 4 means quarter note gets the beat (1/4 of whole note)
        // beat_type of 8 means eighth note gets the beat (1/8 of whole note)

        // Fraction of a whole note that gets one beat
        let beat_value = 1.0 / time_sig.beat_type as f64;

        // This note's fraction of a whole note divided by the beat value
        // Example in 4/4: quarter note (0.25) / beat_value (0.25) = 1.0 beat
        // Example in 4/4: eighth note (0.125) / beat_value (0.25) = 0.5 beats
        self.as_fraction() / beat_value
    }

    /// MusicXML type name
    pub fn musicxml_type(&self) -> &'static str {
        match self {
            Duration::Whole => "whole",
            Duration::Half => "half",
            Duration::Quarter => "quarter",
            Duration::Eighth => "eighth",
            Duration::Sixteenth => "16th",
            Duration::ThirtySecond => "32nd",
        }
    }
}

/// Tuplet information for a note (e.g., triplet = 3 notes in the time of 2)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TupletInfo {
    pub actual_notes: u8,   // Number of notes played (e.g., 3 for triplet)
    pub normal_notes: u8,   // Number of notes in normal time (e.g., 2 for triplet)
    pub is_start: bool,     // First note of the tuplet group
    pub is_stop: bool,      // Last note of the tuplet group
}

impl TupletInfo {
    /// Create tuplet info for a standard tuplet (N notes in the time of the next lower power of 2)
    pub fn new(actual_notes: u8) -> Self {
        // Standard tuplet: N notes in the time of (N-1) for odd, or N in N-1 for even
        // But the common convention is:
        // 3 (triplet) = 3 in the time of 2
        // 5 (quintuplet) = 5 in the time of 4
        // 6 (sextuplet) = 6 in the time of 4
        // 7 (septuplet) = 7 in the time of 4
        let normal_notes = if actual_notes <= 4 {
            actual_notes - 1
        } else {
            4 // For 5, 6, 7, etc., they're typically in the time of 4
        };

        Self {
            actual_notes,
            normal_notes,
            is_start: false,
            is_stop: false,
        }
    }
}

/// Chord annotation with its own duration (independent from the melody)
#[derive(Debug, Clone, PartialEq)]
pub struct ChordAnnotation {
    pub symbol: String,       // Chord symbol (e.g., "Cmaj7", "Dm", "G7")
    pub duration: Duration,   // Duration for playback (default: Whole)
    pub dotted: bool,         // Whether the duration is dotted
}

impl ChordAnnotation {
    /// Create a new chord annotation with default whole-note duration
    pub fn new(symbol: String) -> Self {
        Self {
            symbol,
            duration: Duration::Whole,
            dotted: false,
        }
    }

    /// Create a chord annotation with a specific duration
    pub fn with_duration(symbol: String, duration: Duration, dotted: bool) -> Self {
        Self {
            symbol,
            duration,
            dotted,
        }
    }

    /// Returns duration in beats based on time signature
    pub fn duration_beats(&self, time_sig: &TimeSignature) -> f64 {
        let base = self.duration.as_beats(time_sig);
        if self.dotted { base * 1.5 } else { base }
    }
}

/// A musical note
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub name: NoteName,
    pub accidental: Accidental,
    pub octave: Octave,
    pub duration: Duration,
    pub dotted: bool,
    pub tuplet: Option<TupletInfo>,
    pub tie_start: bool,   // This note starts a tie (to the next note)
    pub tie_stop: bool,    // This note ends a tie (from the previous note)
    pub slur_start: bool,  // This note starts a slur
    pub slur_stop: bool,   // This note ends a slur
    pub pedal_start: bool, // This note starts a pedal marking
    pub pedal_stop: bool,  // This note ends a pedal marking
    pub ottava_start: Option<OttavaType>, // This note starts an ottava marking (8va or 8vb)
    pub ottava_stop: bool,  // This note ends an ottava marking
    pub chord: Option<ChordAnnotation>,  // Optional chord symbol with independent duration
    pub dynamic: DynamicMarking,  // Dynamic marking (pp, p, mp, mf, f, ff) - persists until changed
    pub attack_dynamic: DynamicMarking,  // Attack dynamic (sfz:, fp:, etc.) - single note only
    pub articulations: Vec<Articulation>,  // Articulations (staccato, accent, tenuto, marcato)
    pub ornaments: Vec<Ornament>,  // Ornaments (tremolo, trill, etc.)
    pub source_span: Option<SourceSpan>,  // Source position for editor highlighting during playback
}

impl Note {
    /// Returns total duration in beats including dotted and tuplet modifiers
    pub fn total_beats(&self, time_sig: &TimeSignature) -> f64 {
        let base = self.duration.as_beats(time_sig);
        let with_dot = if self.dotted { base * 1.5 } else { base };

        match &self.tuplet {
            Some(tuplet) => with_dot * (tuplet.normal_notes as f64 / tuplet.actual_notes as f64),
            None => with_dot,
        }
    }

    /// Returns MIDI note number (C4 = 60, middle C)
    /// Takes into account: note name, explicit accidental, octave offset, key signature,
    /// and sticky accidentals from earlier in the measure.
    ///
    /// The accidental_state parameter tracks accidentals that have been applied to notes
    /// earlier in the same measure. If a note doesn't have an explicit accidental but
    /// the same pitch had one earlier, that accidental "sticks" (standard music notation).
    pub fn to_midi_note(
        &self,
        key_sig: &KeySignature,
        clef_offset: i8,
        accidental_state: &std::collections::HashMap<(NoteName, Octave), Accidental>,
    ) -> u8 {
        // Base MIDI numbers for each note (C4=60)
        let base_midi = match self.name {
            NoteName::C => 60,
            NoteName::D => 62,
            NoteName::E => 64,
            NoteName::F => 65,
            NoteName::G => 67,
            NoteName::A => 69,
            NoteName::B => 71,
        };

        // Determine effective accidental using sticky accidental logic:
        // 1. Explicit accidental on this note takes precedence
        // 2. Check if same pitch had an accidental earlier in measure (sticky)
        // 3. Fall back to key signature
        let pitch_key = (self.name, self.octave);
        let effective_accidental = match self.accidental {
            Accidental::Sharp | Accidental::Flat | Accidental::DoubleSharp | Accidental::DoubleFlat => self.accidental,
            Accidental::ForceNatural => Accidental::Natural,
            Accidental::Natural => {
                // Check sticky accidentals first, then key signature
                if let Some(&sticky) = accidental_state.get(&pitch_key) {
                    sticky
                } else {
                    key_sig.accidental_for_note(self.name)
                }
            }
        };

        let accidental_offset = effective_accidental.to_semitone_offset();

        // Apply octave offset (^ = +12, _ = -12, etc.)
        let octave_offset = self.octave.to_offset() * 12;

        // Apply clef offset (treble vs bass, etc.)
        let total = base_midi + accidental_offset + octave_offset + (clef_offset * 12);

        // Clamp to valid MIDI range (0-127)
        total.clamp(0, 127) as u8
    }

    /// Returns MIDI note number without considering sticky accidentals.
    /// Use this when you don't have measure context (e.g., standalone note calculations).
    /// For measure-aware MIDI calculation, use `to_midi_note` with accidental_state.
    pub fn to_midi_note_simple(&self, key_sig: &KeySignature, clef_offset: i8) -> u8 {
        let empty_state = std::collections::HashMap::new();
        self.to_midi_note(key_sig, clef_offset, &empty_state)
    }

    /// Transpose this note by a number of semitones
    /// Positive = up, Negative = down
    /// Returns a new Note with adjusted name, accidental, and octave
    /// Uses diatonic transposition to get proper enharmonic spelling (Bb not A#)
    pub fn transpose(&self, semitones: i8) -> Note {
        let diatonic = chromatic_to_diatonic(semitones);
        let (new_name, alter, octave_adj) = transpose_pitch(self.name, self.accidental, diatonic, semitones);

        // Convert alter (-2 to +2) back to Accidental
        let new_accidental = match alter {
            -1 => Accidental::Flat,
            1 => Accidental::Sharp,
            0 => Accidental::Natural,
            // Double sharps/flats - normalize to enharmonic equivalent
            2 => Accidental::Natural, // Will be handled by note name shift
            -2 => Accidental::Natural,
            _ => Accidental::Natural,
        };

        // Calculate new octave from current octave + adjustment
        let current_octave_num: i8 = match self.octave {
            Octave::DoubleLow => -2,
            Octave::Low => -1,
            Octave::Middle => 0,
            Octave::High => 1,
            Octave::DoubleHigh => 2,
        };

        let new_octave_num = current_octave_num + octave_adj;
        let new_octave = match new_octave_num {
            n if n <= -2 => Octave::DoubleLow,
            -1 => Octave::Low,
            0 => Octave::Middle,
            1 => Octave::High,
            _ => Octave::DoubleHigh,
        };

        Note {
            name: new_name,
            accidental: new_accidental,
            octave: new_octave,
            duration: self.duration,
            dotted: self.dotted,
            tuplet: self.tuplet.clone(),
            tie_start: self.tie_start,
            tie_stop: self.tie_stop,
            slur_start: self.slur_start,
            slur_stop: self.slur_stop,
            pedal_start: self.pedal_start,
            pedal_stop: self.pedal_stop,
            ottava_start: self.ottava_start,
            ottava_stop: self.ottava_stop,
            chord: self.chord.clone(),
            dynamic: self.dynamic,
            attack_dynamic: self.attack_dynamic,
            articulations: self.articulations.clone(),
            ornaments: self.ornaments.clone(),
            source_span: self.source_span,
        }
    }
}

/// An element in a measure: a note, rest, or chord (simultaneous notes)
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Note(Note),
    Rest { duration: Duration, dotted: bool, tuplet: Option<TupletInfo>, chord: Option<ChordAnnotation>, dynamic: DynamicMarking, attack_dynamic: DynamicMarking, source_span: Option<SourceSpan> },
    /// Simultaneous notes (chord voicing) - all notes play at the same time
    Chord {
        notes: Vec<Note>,
        duration: Duration,
        dotted: bool,
        tuplet: Option<TupletInfo>,
        chord_annotation: Option<ChordAnnotation>,
        slur_start: bool,
        slur_stop: bool,
        pedal_start: bool,
        pedal_stop: bool,
        ottava_start: Option<OttavaType>,
        ottava_stop: bool,
        dynamic: DynamicMarking,
        attack_dynamic: DynamicMarking,
        articulations: Vec<Articulation>,
        ornaments: Vec<Ornament>,
        source_span: Option<SourceSpan>,
    },
}

impl Element {
    /// Returns total duration in beats
    pub fn total_beats(&self, time_sig: &TimeSignature) -> f64 {
        match self {
            Element::Note(note) => note.total_beats(time_sig),
            Element::Rest { duration, dotted, tuplet, .. } |
            Element::Chord { duration, dotted, tuplet, .. } => {
                let base = duration.as_beats(time_sig);
                let with_dot = if *dotted { base * 1.5 } else { base };

                match tuplet {
                    Some(t) => with_dot * (t.normal_notes as f64 / t.actual_notes as f64),
                    None => with_dot,
                }
            }
        }
    }
}

/// Ending type for volta brackets (1st/2nd endings)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ending {
    First,   // 1.
    Second,  // 2.
}

/// A single measure containing musical elements
#[derive(Debug, Clone)]
pub struct Measure {
    pub elements: Vec<Element>,       // Voice 1 (primary voice) - for single-staff instruments
    pub voices: Vec<Vec<Element>>,    // Additional voices (voice 2, 3, etc.) - empty for single-voice measures
    pub repeat_start: bool,           // <repeat> at the beginning of the measure
    pub repeat_end: bool,             // </repeat> at the end of the measure
    pub ending: Option<Ending>,       // 1. or 2. volta bracket
    pub key_change: Option<KeySignature>, // @key: annotation - changes key signature from this point forward
    pub tempo_change: Option<Tempo>,  // @tempo: annotation - changes tempo from this point forward
    pub time_sig_change: Option<TimeSignature>, // @time: annotation - changes time signature from this point forward
    pub is_pickup: bool,              // @pickup annotation - skip duration validation for this measure
    // Grand staff support (piano)
    pub treble_elements: Option<Vec<Element>>,   // Staff 1 elements (treble clef) - None for single-staff
    pub bass_elements: Option<Vec<Element>>,     // Staff 2 elements (bass clef) - None for single-staff
    pub treble_voices: Vec<Vec<Element>>,        // Additional voices for treble staff
    pub bass_voices: Vec<Vec<Element>>,          // Additional voices for bass staff
}

/// Instrument groups for mod points and transposition
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstrumentGroup {
    Concert, // C instruments (flute, trombone, piano, etc.)
    Bb,      // Trumpet, Tenor sax, Clarinet
    Eb,      // Alto sax, Baritone sax
    F,       // French horn
}

impl InstrumentGroup {
    /// Parse from string (case-insensitive)
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "eb" => Some(InstrumentGroup::Eb),
            "bb" => Some(InstrumentGroup::Bb),
            _ => None,
        }
    }
}

/// Staff designation for grand staff instruments (piano)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Staff {
    Treble, // Staff 1 - upper staff (right hand for piano)
    Bass,   // Staff 2 - lower staff (left hand for piano)
}

impl Staff {
    /// Parse staff name from string
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "treble" => Some(Staff::Treble),
            "bass" => Some(Staff::Bass),
            _ => None,
        }
    }

    /// MusicXML staff number (1-indexed)
    pub fn number(&self) -> u8 {
        match self {
            Staff::Treble => 1,
            Staff::Bass => 2,
        }
    }

    /// Get the clef for this staff
    pub fn clef(&self) -> Clef {
        match self {
            Staff::Treble => Clef::Treble,
            Staff::Bass => Clef::Bass,
        }
    }
}

/// Clef types for notation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clef {
    #[default]
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl Clef {
    /// MusicXML sign name
    pub fn sign(&self) -> &'static str {
        match self {
            Clef::Treble => "G",
            Clef::Bass => "F",
            Clef::Alto | Clef::Tenor => "C",
        }
    }

    /// MusicXML line number
    pub fn line(&self) -> u8 {
        match self {
            Clef::Treble => 2,
            Clef::Bass => 4,
            Clef::Alto => 3,
            Clef::Tenor => 4,
        }
    }
}

impl std::fmt::Display for Clef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Clef::Treble => "treble",
            Clef::Bass => "bass",
            Clef::Alto => "alto",
            Clef::Tenor => "tenor",
        };
        write!(f, "{}", s)
    }
}

/// Predefined instruments with their musical properties
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    // Concert pitch instruments
    Flute,
    Oboe,
    Bassoon,
    Trombone,
    Tuba,
    Piano,
    TrebleClef,
    Violin,
    Viola,
    Cello,
    Bass,
    Guitar,
    BassGuitar,
    // Bb instruments
    Trumpet,
    Clarinet,
    BassClarinet,
    TenorSax,
    SopranoSax,
    // Eb instruments
    AltoSax,
    BariSax,
    // F instruments
    FrenchHorn,
}

impl Instrument {
    /// Parse instrument from string ID (case-insensitive, supports hyphens)
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().replace('-', "_").as_str() {
            "flute" => Some(Instrument::Flute),
            "oboe" => Some(Instrument::Oboe),
            "bassoon" => Some(Instrument::Bassoon),
            "trombone" => Some(Instrument::Trombone),
            "tuba" => Some(Instrument::Tuba),
            "piano" => Some(Instrument::Piano),
            "treble_clef" | "trebleclef" | "treble" => Some(Instrument::TrebleClef),
            "violin" => Some(Instrument::Violin),
            "viola" => Some(Instrument::Viola),
            "cello" => Some(Instrument::Cello),
            "bass" | "double_bass" | "upright_bass" => Some(Instrument::Bass),
            "guitar" => Some(Instrument::Guitar),
            "bass_guitar" | "bassguitar" | "electric_bass" => Some(Instrument::BassGuitar),
            "trumpet" => Some(Instrument::Trumpet),
            "clarinet" => Some(Instrument::Clarinet),
            "bass_clarinet" | "bassclarinet" => Some(Instrument::BassClarinet),
            "tenor_sax" | "tenorsax" => Some(Instrument::TenorSax),
            "soprano_sax" | "sopranosax" => Some(Instrument::SopranoSax),
            "alto_sax" | "altosax" => Some(Instrument::AltoSax),
            "bari_sax" | "barisax" | "baritone_sax" => Some(Instrument::BariSax),
            "french_horn" | "frenchhorn" | "horn" => Some(Instrument::FrenchHorn),
            _ => None,
        }
    }

    /// Display name for the instrument
    pub fn name(&self) -> &'static str {
        match self {
            Instrument::Flute => "Flute",
            Instrument::Oboe => "Oboe",
            Instrument::Bassoon => "Bassoon",
            Instrument::Trombone => "Trombone",
            Instrument::Tuba => "Tuba",
            Instrument::Piano => "Piano",
            Instrument::TrebleClef => "Treble Clef",
            Instrument::Violin => "Violin",
            Instrument::Viola => "Viola",
            Instrument::Cello => "Cello",
            Instrument::Bass => "Bass",
            Instrument::Guitar => "Guitar",
            Instrument::BassGuitar => "Bass Guitar",
            Instrument::Trumpet => "Trumpet",
            Instrument::Clarinet => "Clarinet",
            Instrument::BassClarinet => "Bass Clarinet",
            Instrument::TenorSax => "Tenor Sax",
            Instrument::SopranoSax => "Soprano Sax",
            Instrument::AltoSax => "Alto Sax",
            Instrument::BariSax => "Baritone Sax",
            Instrument::FrenchHorn => "French Horn",
        }
    }

    /// Instrument group (for transposition)
    pub fn group(&self) -> InstrumentGroup {
        match self {
            Instrument::Flute
            | Instrument::Oboe
            | Instrument::Bassoon
            | Instrument::Trombone
            | Instrument::Tuba
            | Instrument::Piano
            | Instrument::TrebleClef
            | Instrument::Violin
            | Instrument::Viola
            | Instrument::Cello
            | Instrument::Bass
            | Instrument::Guitar
            | Instrument::BassGuitar => InstrumentGroup::Concert,
            Instrument::Trumpet
            | Instrument::Clarinet
            | Instrument::BassClarinet
            | Instrument::TenorSax
            | Instrument::SopranoSax => InstrumentGroup::Bb,
            Instrument::AltoSax | Instrument::BariSax => InstrumentGroup::Eb,
            Instrument::FrenchHorn => InstrumentGroup::F,
        }
    }

    /// Default clef for the instrument
    pub fn clef(&self) -> Clef {
        match self {
            Instrument::Bassoon
            | Instrument::Trombone
            | Instrument::Tuba
            | Instrument::Cello
            | Instrument::Bass
            | Instrument::BassGuitar => Clef::Bass,
            Instrument::Viola => Clef::Alto,
            _ => Clef::Treble,
        }
    }

    /// Transposition interval in semitones from concert pitch
    /// Positive = instrument sounds higher than written
    /// Negative = instrument sounds lower than written
    pub fn transposition(&self) -> i8 {
        match self {
            // Concert pitch
            Instrument::Flute
            | Instrument::Oboe
            | Instrument::Bassoon
            | Instrument::Trombone
            | Instrument::Tuba
            | Instrument::Piano
            | Instrument::TrebleClef
            | Instrument::Violin
            | Instrument::Viola
            | Instrument::Cello => 0,
            // Octave transposing
            Instrument::Bass | Instrument::Guitar | Instrument::BassGuitar => -12, // Sound octave lower
            // Bb instruments (sound M2 lower than written)
            Instrument::Trumpet | Instrument::Clarinet | Instrument::SopranoSax => -2,
            Instrument::TenorSax | Instrument::BassClarinet => -14, // Bb + octave down
            // Eb instruments (sound M6 lower than written)
            Instrument::AltoSax => -9,  // Eb (M6 down)
            Instrument::BariSax => -21, // Eb + octave down
            // F instruments (sound P5 lower than written)
            Instrument::FrenchHorn => -7,
        }
    }

    /// Returns the octave transposition component only (for concert-octave mode)
    /// This is the -12 or +12 part, NOT the chromatic transposition (Bb, Eb, F)
    /// Used when notes are written in concert pitch but at the written octave
    pub fn octave_transposition(&self) -> i8 {
        match self {
            // Octave transposing concert pitch instruments
            Instrument::Bass | Instrument::Guitar | Instrument::BassGuitar => -12,
            // Bb instruments that sound an octave lower (tenor sax, bass clarinet)
            Instrument::TenorSax | Instrument::BassClarinet => -12,
            // Eb instruments that sound an octave lower (bari sax)
            Instrument::BariSax => -12,
            // All others have no octave transposition component
            _ => 0,
        }
    }

    /// Maps to the UI preset ID for transposition dropdown
    pub fn ui_preset_id(&self) -> &'static str {
        match self.group() {
            InstrumentGroup::Concert => {
                if self.clef() == Clef::Bass {
                    "bass"
                } else {
                    "concert"
                }
            }
            InstrumentGroup::Bb => "bb",
            InstrumentGroup::Eb => "eb",
            InstrumentGroup::F => "f-horn",
        }
    }

    /// Octave shift for notation display
    /// Bass clef and alto clef instruments are shifted down one octave so "C" appears
    /// in a consistent visual position relative to the staff across all clefs
    pub fn octave_shift(&self) -> i8 {
        match self.clef() {
            Clef::Bass | Clef::Alto => -1,
            Clef::Tenor => 0,
            Clef::Treble => {
                // Flute/piccolo often written an octave higher
                match self {
                    Instrument::Flute => 1,
                    _ => 0,
                }
            }
        }
    }

    /// Whether this instrument uses a grand staff (multiple staves in one part)
    pub fn is_grand_staff(&self) -> bool {
        matches!(self, Instrument::Piano)
        // Could extend for organ, harp, etc. in the future
    }

    /// String ID for playback, matching soundfont-player instrument names
    pub fn soundfont_id(&self) -> &'static str {
        match self {
            Instrument::Flute => "flute",
            Instrument::Oboe => "oboe",
            Instrument::Bassoon => "bassoon",
            Instrument::Trombone => "trombone",
            Instrument::Tuba => "tuba",
            Instrument::Piano => "acoustic_grand_piano",
            Instrument::TrebleClef => "acoustic_grand_piano",
            Instrument::Violin => "violin",
            Instrument::Viola => "viola",
            Instrument::Cello => "cello",
            Instrument::Bass => "contrabass",
            Instrument::Guitar => "acoustic_guitar_nylon",
            Instrument::BassGuitar => "electric_bass_finger",
            Instrument::Trumpet => "trumpet",
            Instrument::Clarinet => "clarinet",
            Instrument::BassClarinet => "clarinet",
            Instrument::TenorSax => "tenor_sax",
            Instrument::SopranoSax => "soprano_sax",
            Instrument::AltoSax => "alto_sax",
            Instrument::BariSax => "baritone_sax",
            Instrument::FrenchHorn => "french_horn",
        }
    }

    /// Category for UI grouping
    pub fn category(&self) -> &'static str {
        match self {
            Instrument::Violin | Instrument::Viola | Instrument::Cello | Instrument::Bass | Instrument::Guitar | Instrument::BassGuitar => "Strings",
            Instrument::Flute | Instrument::Oboe | Instrument::Clarinet | Instrument::BassClarinet |
            Instrument::Bassoon | Instrument::SopranoSax | Instrument::AltoSax | Instrument::TenorSax | Instrument::BariSax => "Woodwinds",
            Instrument::Trumpet | Instrument::FrenchHorn | Instrument::Trombone | Instrument::Tuba => "Brass",
            Instrument::Piano | Instrument::TrebleClef => "Keyboards",
        }
    }

    /// Transpose index for UI (maps to TRANSPOSE_OPTIONS: 0=C, 1=Bb, 2=Eb, 3=F)
    pub fn transpose_index(&self) -> u8 {
        match self.group() {
            InstrumentGroup::Concert => 0,
            InstrumentGroup::Bb => 1,
            InstrumentGroup::Eb => 2,
            InstrumentGroup::F => 3,
        }
    }

    /// Alternate clefs this instrument can use (besides its default)
    pub fn alternate_clefs(&self) -> Vec<Clef> {
        match self {
            // Guitar and bass guitar can switch to TAB (handled specially in musicxml.rs)
            Instrument::Guitar | Instrument::BassGuitar => vec![], // TAB is handled as a special clef type in musicxml.rs
            _ => vec![],
        }
    }

    /// String ID for the instrument (lowercase, used for serialization)
    pub fn id(&self) -> &'static str {
        match self {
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
            Instrument::Bass => "double-bass",
            Instrument::Guitar => "guitar",
            Instrument::BassGuitar => "bass-guitar",
            Instrument::Trumpet => "trumpet",
            Instrument::Clarinet => "clarinet",
            Instrument::BassClarinet => "bass-clarinet",
            Instrument::TenorSax => "tenor-sax",
            Instrument::SopranoSax => "soprano-sax",
            Instrument::AltoSax => "alto-sax",
            Instrument::BariSax => "bari-sax",
            Instrument::FrenchHorn => "french-horn",
        }
    }

    /// Returns all instrument variants
    pub fn all() -> Vec<Instrument> {
        vec![
            // Keyboards (Treble Clef first as default)
            Instrument::TrebleClef,
            Instrument::Piano,
            // Strings
            Instrument::Violin,
            Instrument::Viola,
            Instrument::Cello,
            Instrument::Bass,
            Instrument::Guitar,
            Instrument::BassGuitar,
            // Woodwinds
            Instrument::Flute,
            Instrument::Oboe,
            Instrument::Clarinet,
            Instrument::BassClarinet,
            Instrument::Bassoon,
            Instrument::SopranoSax,
            Instrument::AltoSax,
            Instrument::TenorSax,
            Instrument::BariSax,
            // Brass
            Instrument::Trumpet,
            Instrument::FrenchHorn,
            Instrument::Trombone,
            Instrument::Tuba,
        ]
    }

    /// Convert to InstrumentInfo for serialization to frontend
    pub fn to_info(&self) -> InstrumentInfo {
        let clef = self.clef();
        let group = self.group();
        InstrumentInfo {
            id: self.id().to_string(),
            name: self.name().to_string(),
            category: self.category().to_string(),
            clef: clef.to_string(),
            instrument_group: match group {
                InstrumentGroup::Concert => None,
                InstrumentGroup::Bb => Some("bb".to_string()),
                InstrumentGroup::Eb => Some("eb".to_string()),
                InstrumentGroup::F => None, // F horn doesn't use mod points
            },
            transpose_index: self.transpose_index(),
            octave_shift: self.octave_shift(),
            soundfont_id: self.soundfont_id().to_string(),
            alternate_clefs: if matches!(self, Instrument::Guitar | Instrument::BassGuitar) {
                vec!["tab".to_string()]
            } else {
                vec![]
            },
        }
    }
}

/// Serializable instrument information for frontend
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub clef: String,
    pub instrument_group: Option<String>,
    pub transpose_index: u8,
    pub octave_shift: i8,
    pub soundfont_id: String,
    pub alternate_clefs: Vec<String>,
}

/// A part in a multi-instrument score
#[derive(Debug, Clone)]
pub struct Part {
    pub instrument: Instrument,
    pub measures: Vec<Measure>,
    pub staves: u8,  // Number of staves: 1 for most instruments, 2 for piano (grand staff)
}

/// Mod points - per-line octave shifts for instrument groups
#[derive(Debug, Clone, Default)]
pub struct ModPoints {
    /// Maps line number -> (instrument group -> octave shift)
    /// Line numbers are 1-indexed (matching editor display)
    pub points: HashMap<usize, HashMap<InstrumentGroup, i8>>,
}

impl ModPoints {
    /// Get the octave shift for a specific line and instrument group
    pub fn get_shift(&self, line: usize, group: InstrumentGroup) -> Option<i8> {
        self.points.get(&line).and_then(|groups| groups.get(&group).copied())
    }

    /// Set the octave shift for a specific line and instrument group
    pub fn set_shift(&mut self, line: usize, group: InstrumentGroup, shift: i8) {
        self.points
            .entry(line)
            .or_insert_with(HashMap::new)
            .insert(group, shift);
    }

    /// Remove the octave shift for a specific line and instrument group
    pub fn remove_shift(&mut self, line: usize, group: InstrumentGroup) {
        if let Some(groups) = self.points.get_mut(&line) {
            groups.remove(&group);
            if groups.is_empty() {
                self.points.remove(&line);
            }
        }
    }
}

/// A complete musical score
#[derive(Debug, Clone)]
pub struct Score {
    pub metadata: Metadata,
    /// For single-part scores (backward compatible)
    pub measures: Vec<Measure>,
    /// For multi-part scores (new)
    pub parts: Vec<Part>,
    pub mod_points: ModPoints,
    /// Maps source line number (1-indexed) to measure index
    pub line_to_measure: HashMap<usize, usize>,
}

impl Score {
    /// Returns true if this is a multi-part score
    pub fn is_multi_part(&self) -> bool {
        !self.parts.is_empty()
    }
}
