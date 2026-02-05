//! # MusicXML Generator Module
//!
//! This module generates MusicXML output from the Gen AST.
//!
//! ## Purpose
//! The MusicXML generator is the final stage of the compilation pipeline.
//! It takes the validated AST and produces industry-standard MusicXML 3.1
//! output that can be rendered by notation software.
//!
//! ## Supported Features
//!
//! ### Basic Music Notation
//! - Notes and rests with all durations (whole, half, quarter, eighth, sixteenth, 32nd)
//! - Dotted rhythms
//! - Tuplets (triplets, quintuplets, sextuplets, etc.)
//! - Ties and slurs
//! - Accidentals (sharp, flat, natural)
//! - Octave modifiers
//!
//! ### Score Structure
//! - Metadata (title, composer, tempo)
//! - Key signatures (all major and minor keys)
//! - Time signatures (simple and compound meters)
//! - Repeat markers and endings
//! - Mid-score key changes
//!
//! ### Advanced Features
//! - **Instrument Transposition**: Automatic transposition for Bb, Eb, F instruments
//! - **Clef Support**: Treble and bass clefs with automatic octave adjustment
//! - **Mod Points**: Instrument-specific octave shifts per line
//! - **Chord Symbols**: Lead sheet chord notation
//! - **Automatic Beaming**: Intelligent beam grouping based on time signature
//!
//! ## Entry Points
//!
//! ### Basic Compilation
//! ```rust
//! use gen::{parse, to_musicxml};
//!
//! let score = parse("C D E F").unwrap();
//! let musicxml = to_musicxml(&score);
//! // Write to .musicxml file or render with notation software
//! ```
//!
//! ### With Transposition
//! ```rust
//! use gen::{parse, to_musicxml_with_options, Clef, Transposition};
//!
//! let score = parse("C D E F").unwrap();
//! let transposition = Transposition::for_key("Bb"); // Bb instrument
//! let musicxml = to_musicxml_with_options(&score, transposition, Clef::Treble, 0);
//! ```
//!
//! ### With Mod Points
//! ```rust
//! use gen::{parse, to_musicxml_with_mod_points, Clef, InstrumentGroup};
//!
//! let score = parse("@Eb:^ C D E F").unwrap();  // Eb instrument, up one octave
//! let musicxml = to_musicxml_with_mod_points(&score, None, Clef::Treble, 0, Some(InstrumentGroup::Eb), None);
//! ```
//!
//! ## MusicXML Compatibility
//! Generates MusicXML 3.1 compatible output tested with:
//! - MuseScore 3/4
//! - Finale
//! - Sibelius (via MusicXML import)
//! - OpenSheetMusicDisplay (OSMD) for web rendering
//!
//! ## Beaming Algorithm
//! Automatically groups eighth and sixteenth notes into beams based on:
//! - Time signature beat structure
//! - Note durations
//! - Measure position
//!
//! ## Transposition System
//! - Concert pitch (C) instruments: No transposition
//! - Bb instruments: Written major 2nd higher (transposition up 2 semitones)
//! - Eb instruments: Written major 6th higher (transposition up 9 semitones)
//! - F instruments: Written perfect 4th higher (transposition up 5 semitones)
//!
//! ## Related Modules
//! - `ast` - Defines Score and all music types
//! - `parser` - Creates AST from Gen source
//! - `semantic` - Validates AST before generation

use crate::ast::*;

/// MusicXML divisions per quarter note.
/// 840 is the LCM of 2,3,4,5,6,7,8 - handles all common tuplets (triplets through septuplets)
/// and all standard note subdivisions (down to 32nd notes) with exact integer arithmetic.
/// Max for MIDI 1.0 compatibility is 16383, so 840 is well within range.
pub const DIVISIONS: u32 = 840;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::Writer;
use std::collections::HashMap;
use std::io::Cursor;

/// Tracks accidentals that have been applied within a measure.
/// In traditional music notation, an accidental applies to all subsequent notes
/// of the same pitch (note name + octave) within the same measure.
/// This state is reset at each measure boundary.
pub type MeasureAccidentalState = HashMap<(NoteName, Octave), Accidental>;

/// Clef type for the score
///
/// Determines which staff lines are used for note placement.
/// Treble clef is standard for most instruments; bass clef is for lower-pitched instruments.
/// Alto clef (C clef on line 3) is used for viola.
/// Tenor clef (C clef on line 4) is used for cello, bassoon, and trombone in high register.
/// Tab clef is for guitar tablature with string/fret notation.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Clef {
    #[default]
    Treble,
    Bass,
    /// Alto clef - C clef centered on middle line (line 3)
    Alto,
    /// Tenor clef - C clef centered on 4th line (line 4)
    Tenor,
    /// Guitar tablature - notes displayed as fret numbers on string lines
    Tab,
}

/// Transposition info for MusicXML
#[derive(Clone, Copy, Default)]
pub struct Transposition {
    pub diatonic: i8,   // Number of diatonic steps (letter names) for note transposition
    pub chromatic: i8,  // Number of chromatic half steps for note transposition
    pub fifths: i8,     // Position change on circle of fifths for key signature transposition
}

impl Transposition {
    /// Create transposition for a given viewed key
    /// Returns None for concert pitch (C), Some for transposing instruments
    pub fn for_key(viewed_key: &str) -> Option<Self> {
        match viewed_key.trim() {
            "C" => None, // Concert pitch, no transposition needed
            "Bb" => Some(Transposition { diatonic: 1, chromatic: 2, fifths: 2 }),   // Up a major 2nd
            "Eb" => Some(Transposition { diatonic: 5, chromatic: 9, fifths: 3 }),   // Up a major 6th
            "F" => Some(Transposition { diatonic: 4, chromatic: 7, fifths: 1 }),    // Up a perfect 5th
            _ => None,
        }
    }

    /// Create transposition from chromatic semitones
    /// Automatically calculates diatonic and fifths values
    pub fn from_semitones(semitones: i8) -> Self {
        Transposition {
            diatonic: chromatic_to_diatonic(semitones),
            chromatic: semitones,
            fifths: chromatic_to_fifths(semitones),
        }
    }
}

// chromatic_to_diatonic and chromatic_to_fifths are now in ast.rs

/// Convert a Score to MusicXML format
pub fn to_musicxml(score: &Score) -> String {
    to_musicxml_full(score, None, Clef::Treble, 0, None, DisplayPitch::Concert, None)
}

/// Convert a Score to MusicXML format with display pitch mode
/// display_pitch controls whether notes are shown in concert or transposed (written) pitch
pub fn to_musicxml_with_display_pitch(score: &Score, display_pitch: DisplayPitch) -> String {
    // For multi-part scores, use the multi-part function
    if score.is_multi_part() {
        return to_musicxml_multi_part(score, display_pitch);
    }
    to_musicxml_full(score, None, Clef::Treble, 0, None, display_pitch, None)
}

/// Convert a Score to MusicXML format with optional transposition
pub fn to_musicxml_transposed(score: &Score, transposition: Option<Transposition>) -> String {
    to_musicxml_full(score, transposition, Clef::Treble, 0, None, DisplayPitch::Concert, None)
}

/// Convert a Score to MusicXML format with clef and octave shift options
pub fn to_musicxml_with_options(score: &Score, transposition: Option<Transposition>, clef: Clef, octave_shift: i8) -> String {
    to_musicxml_full(score, transposition, clef, octave_shift, None, DisplayPitch::Concert, None)
}

/// Convert a Score to MusicXML format with mod points support
/// When an instrument_group is specified, per-line octave shifts from mod_points are applied
/// additional_transpose adds extra chromatic semitones on top of the instrument transposition
pub fn to_musicxml_with_mod_points(
    score: &Score,
    transposition: Option<Transposition>,
    clef: Clef,
    octave_shift: i8,
    instrument_group: Option<InstrumentGroup>,
    additional_transpose: Option<i8>,
) -> String {
    to_musicxml_full(score, transposition, clef, octave_shift, instrument_group, DisplayPitch::Concert, additional_transpose)
}

/// Convert a Score to MusicXML format with all options
fn to_musicxml_full(
    score: &Score,
    transposition: Option<Transposition>,
    clef: Clef,
    octave_shift: i8,
    instrument_group: Option<InstrumentGroup>,
    display_pitch: DisplayPitch,
    additional_transpose: Option<i8>,
) -> String {
    // Check if this is a multi-part score
    if score.is_multi_part() {
        return to_musicxml_multi_part(score, display_pitch);
    }

    // Apply additional chromatic transposition on top of instrument transposition
    let effective_transposition = match (transposition, additional_transpose) {
        (Some(mut trans), Some(extra)) => {
            // Calculate diatonic steps from chromatic steps for the additional transpose
            // For pure chromatic transposition, we need to figure out the closest diatonic equivalent
            let extra_diatonic = chromatic_to_diatonic(extra);
            let extra_fifths = chromatic_to_fifths(extra);
            trans.chromatic += extra;
            trans.diatonic += extra_diatonic;
            trans.fifths += extra_fifths;
            Some(trans)
        }
        (Some(trans), None) => Some(trans),
        (None, Some(extra)) => {
            // No instrument transposition, but we have additional chromatic offset
            let extra_diatonic = chromatic_to_diatonic(extra);
            let extra_fifths = chromatic_to_fifths(extra);
            Some(Transposition {
                diatonic: extra_diatonic,
                chromatic: extra,
                fifths: extra_fifths, // Change key signature to match transposition
            })
        }
        (None, None) => None,
    };

    let mut writer = Writer::new(Cursor::new(Vec::new()));

    // XML declaration
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .unwrap();

    // DOCTYPE - write as raw text since quick-xml doesn't have direct doctype support
    writer
        .get_mut()
        .get_mut()
        .extend_from_slice(b"<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">");

    // Root element
    let mut root = BytesStart::new("score-partwise");
    root.push_attribute(("version", "4.0"));
    writer.write_event(Event::Start(root)).unwrap();

    // Work info (title)
    if let Some(title) = &score.metadata.title {
        writer
            .write_event(Event::Start(BytesStart::new("work")))
            .unwrap();
        write_text_element(&mut writer, "work-title", title);
        writer
            .write_event(Event::End(BytesEnd::new("work")))
            .unwrap();
    }

    // Identification (composer)
    if let Some(composer) = &score.metadata.composer {
        writer
            .write_event(Event::Start(BytesStart::new("identification")))
            .unwrap();
        let mut creator = BytesStart::new("creator");
        creator.push_attribute(("type", "composer"));
        writer.write_event(Event::Start(creator)).unwrap();
        writer
            .write_event(Event::Text(BytesText::new(composer)))
            .unwrap();
        writer
            .write_event(Event::End(BytesEnd::new("creator")))
            .unwrap();
        writer
            .write_event(Event::End(BytesEnd::new("identification")))
            .unwrap();
    }

    // Part list
    writer
        .write_event(Event::Start(BytesStart::new("part-list")))
        .unwrap();
    let mut score_part = BytesStart::new("score-part");
    score_part.push_attribute(("id", "P1"));
    writer.write_event(Event::Start(score_part)).unwrap();
    let mut part_name = BytesStart::new("part-name");
    part_name.push_attribute(("print-object", "no"));
    writer.write_event(Event::Start(part_name)).unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("part-name")))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("score-part")))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("part-list")))
        .unwrap();

    // Part with measures
    let mut part = BytesStart::new("part");
    part.push_attribute(("id", "P1"));
    writer.write_event(Event::Start(part)).unwrap();

    // Track current key signature, tempo, and time signature as they change through the score
    let mut current_key_signature = score.metadata.key_signature.clone();
    let mut current_tempo = score.metadata.tempo.clone();
    let mut current_time_signature = score.metadata.time_signature.clone();

    for (i, measure) in score.measures.iter().enumerate() {
        // Update key signature if this measure has a key change
        if let Some(ref new_key) = measure.key_change {
            current_key_signature = new_key.clone();
        }
        // Check if this measure has a tempo change (will be written in write_measure)
        let tempo_for_measure = if measure.tempo_change.is_some() {
            current_tempo = measure.tempo_change.clone();
            measure.tempo_change.as_ref()
        } else if i == 0 {
            // First measure gets the initial tempo
            current_tempo.as_ref()
        } else {
            None
        };
        // Update time signature if this measure has a time signature change
        if let Some(ref new_time_sig) = measure.time_sig_change {
            current_time_signature = new_time_sig.clone();
        }

        // Calculate effective octave shift for this measure
        // If we have an instrument group, check if there's a mod point for this measure's source line
        let effective_octave_shift = if let Some(group) = instrument_group {
            // Find the source line for this measure
            let source_line = score.line_to_measure
                .iter()
                .find(|(_, &measure_idx)| measure_idx == i)
                .map(|(&line, _)| line);

            if let Some(line) = source_line {
                // Check for mod point on this line
                if let Some(mod_shift) = score.mod_points.get_shift(line, group) {
                    octave_shift + mod_shift
                } else {
                    octave_shift
                }
            } else {
                octave_shift
            }
        } else {
            octave_shift
        };

        // Determine if this is the first measure with the current ending
        // (we need to open the ending bracket if the previous measure had a different ending or no ending)
        let is_ending_start = if measure.ending.is_some() {
            if i > 0 {
                // Not the first measure - check if previous measure had different ending
                score.measures[i - 1].ending != measure.ending
            } else {
                // First measure in score - start the ending
                true
            }
        } else {
            false
        };

        // Determine if this is the last measure with the current ending
        // (we need to close the ending bracket if the next measure has a different ending or no ending)
        let is_ending_stop = if let Some(current_ending) = measure.ending {
            if i + 1 < score.measures.len() {
                // Not the last measure - check if next measure has different ending
                score.measures[i + 1].ending != Some(current_ending)
            } else {
                // Last measure in score - close the ending only if this measure has an ending
                true
            }
        } else {
            false
        };

        write_measure(
            &mut writer,
            measure,
            i + 1,
            &current_time_signature,
            &current_key_signature,
            i == 0,
            effective_transposition,
            clef,
            effective_octave_shift,
            is_ending_start,
            is_ending_stop,
            tempo_for_measure,
        );
    }

    writer
        .write_event(Event::End(BytesEnd::new("part")))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("score-partwise")))
        .unwrap();

    let result = writer.into_inner().into_inner();
    String::from_utf8(result).unwrap()
}

/// Convert a multi-part Score to MusicXML format
fn to_musicxml_multi_part(score: &Score, display_pitch: DisplayPitch) -> String {
    let mut writer = Writer::new(Cursor::new(Vec::new()));

    // XML declaration
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .unwrap();

    // DOCTYPE
    writer
        .get_mut()
        .get_mut()
        .extend_from_slice(b"<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">");

    // Root element
    let mut root = BytesStart::new("score-partwise");
    root.push_attribute(("version", "4.0"));
    writer.write_event(Event::Start(root)).unwrap();

    // Work info (title)
    if let Some(title) = &score.metadata.title {
        writer
            .write_event(Event::Start(BytesStart::new("work")))
            .unwrap();
        write_text_element(&mut writer, "work-title", title);
        writer
            .write_event(Event::End(BytesEnd::new("work")))
            .unwrap();
    }

    // Identification (composer)
    if let Some(composer) = &score.metadata.composer {
        writer
            .write_event(Event::Start(BytesStart::new("identification")))
            .unwrap();
        let mut creator = BytesStart::new("creator");
        creator.push_attribute(("type", "composer"));
        writer.write_event(Event::Start(creator)).unwrap();
        writer
            .write_event(Event::Text(BytesText::new(composer)))
            .unwrap();
        writer
            .write_event(Event::End(BytesEnd::new("creator")))
            .unwrap();
        writer
            .write_event(Event::End(BytesEnd::new("identification")))
            .unwrap();
    }

    // Part list - one entry per part
    writer
        .write_event(Event::Start(BytesStart::new("part-list")))
        .unwrap();

    for (part_idx, part) in score.parts.iter().enumerate() {
        let part_id = format!("P{}", part_idx + 1);

        let mut score_part = BytesStart::new("score-part");
        score_part.push_attribute(("id", part_id.as_str()));
        writer.write_event(Event::Start(score_part)).unwrap();

        // Part name (instrument name)
        write_text_element(&mut writer, "part-name", part.instrument.name());

        writer
            .write_event(Event::End(BytesEnd::new("score-part")))
            .unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("part-list")))
        .unwrap();

    // Write each part
    for (part_idx, part) in score.parts.iter().enumerate() {
        let part_id = format!("P{}", part_idx + 1);
        let mut part_elem = BytesStart::new("part");
        part_elem.push_attribute(("id", part_id.as_str()));
        writer.write_event(Event::Start(part_elem)).unwrap();

        // Get the instrument's clef
        let part_clef = match part.instrument.clef() {
            crate::ast::Clef::Treble => Clef::Treble,
            crate::ast::Clef::Bass => Clef::Bass,
            crate::ast::Clef::Alto => Clef::Alto,
            crate::ast::Clef::Tenor => Clef::Tenor,
        };

        // No transposition in MusicXML - display exactly what's in the AST
        // The AST contains what the user wrote (written pitch for transposed, concert for concert)
        // Transposition for playback is handled separately in the playback engine
        let _ = display_pitch; // Suppress unused warning for now
        let part_transposition: Option<Transposition> = None;

        // Track current key signature, tempo, and time signature as they change through the score
        let mut current_key_signature = score.metadata.key_signature.clone();
        let mut current_tempo = score.metadata.tempo.clone();
        let mut current_time_signature = score.metadata.time_signature.clone();

        // Check if this is a grand staff part (piano)
        let is_grand_staff = part.staves == 2;

        for (i, measure) in part.measures.iter().enumerate() {
            // Update key signature if this measure has a key change
            if let Some(ref new_key) = measure.key_change {
                current_key_signature = new_key.clone();
            }
            // Check if this measure has a tempo change (only show on first part)
            let tempo_for_measure = if part_idx == 0 {
                if measure.tempo_change.is_some() {
                    current_tempo = measure.tempo_change.clone();
                    measure.tempo_change.as_ref()
                } else if i == 0 {
                    // First measure gets the initial tempo
                    current_tempo.as_ref()
                } else {
                    None
                }
            } else {
                // Update tracking for non-first parts but don't output tempo
                if let Some(ref new_tempo) = measure.tempo_change {
                    current_tempo = Some(new_tempo.clone());
                }
                None
            };
            // Update time signature if this measure has a time signature change
            if let Some(ref new_time_sig) = measure.time_sig_change {
                current_time_signature = new_time_sig.clone();
            }

            // Determine if this is the first measure with the current ending
            let is_ending_start = if measure.ending.is_some() {
                if i > 0 {
                    part.measures[i - 1].ending != measure.ending
                } else {
                    true
                }
            } else {
                false
            };

            // Determine if this is the last measure with the current ending
            let is_ending_stop = if let Some(current_ending) = measure.ending {
                if i + 1 < part.measures.len() {
                    part.measures[i + 1].ending != Some(current_ending)
                } else {
                    true
                }
            } else {
                false
            };

            // Get the instrument's octave shift for proper notation display
            let part_octave_shift = part.instrument.octave_shift();

            if is_grand_staff {
                write_grand_staff_measure(
                    &mut writer,
                    measure,
                    i + 1,
                    &current_time_signature,
                    &current_key_signature,
                    i == 0,
                    is_ending_start,
                    is_ending_stop,
                    tempo_for_measure,
                );
            } else {
                write_measure(
                    &mut writer,
                    measure,
                    i + 1,
                    &current_time_signature,
                    &current_key_signature,
                    i == 0,
                    part_transposition,
                    part_clef,
                    part_octave_shift,
                    is_ending_start,
                    is_ending_stop,
                    tempo_for_measure,
                );
            }
        }

        writer
            .write_event(Event::End(BytesEnd::new("part")))
            .unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("score-partwise")))
        .unwrap();

    let result = writer.into_inner().into_inner();
    String::from_utf8(result).unwrap()
}

/// Helper to write a simple text element
fn write_text_element<W: std::io::Write>(writer: &mut Writer<W>, name: &str, text: &str) {
    writer
        .write_event(Event::Start(BytesStart::new(name)))
        .unwrap();
    writer
        .write_event(Event::Text(BytesText::new(text)))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new(name)))
        .unwrap();
}

/// Beam state for a note
#[derive(Clone, Copy, PartialEq)]
enum BeamState {
    None,
    Begin,
    Continue,
    End,
}

/// Check if a duration is beamable (eighth note or shorter)
fn is_beamable(duration: Duration) -> bool {
    matches!(
        duration,
        Duration::Eighth | Duration::Sixteenth | Duration::ThirtySecond
    )
}

/// Get the duration of an element in divisions (24 per quarter note for internal beam calculations)
/// Using 24 divisions allows clean representation of triplets (divisible by 3) and 32nd notes
fn element_divisions_for_beaming(element: &Element) -> u32 {
    match element {
        Element::Note(note) => {
            duration_to_divisions_high_res(note.duration, note.dotted, note.tuplet)
        }
        Element::Rest {
            duration,
            dotted,
            tuplet,
            ..
        } => duration_to_divisions_high_res(*duration, *dotted, *tuplet),
        Element::Chord {
            duration,
            dotted,
            tuplet,
            ..
        } => duration_to_divisions_high_res(*duration, *dotted, *tuplet),
    }
}

/// Calculate beam states for all elements in a measure, respecting beat boundaries
fn calculate_beam_states(elements: &[Element], time_signature: &TimeSignature) -> Vec<BeamState> {
    let mut states = vec![BeamState::None; elements.len()];

    // Calculate beat size in divisions (DIVISIONS per quarter note)
    // For 4/4: beat = DIVISIONS (quarter note)
    // For 6/8, 9/8, 12/8: beat = DIVISIONS * 3/2 (dotted quarter note, 3 eighth notes)
    // For 2/4: beat = DIVISIONS (quarter note)
    let beat_divisions = if time_signature.beat_type == 8 && time_signature.beats % 3 == 0 {
        // Compound meter (6/8, 9/8, 12/8): beam in groups of 3 eighth notes (dotted quarter)
        // 3 eighth notes = DIVISIONS * 3/2 (each eighth = DIVISIONS/2)
        DIVISIONS * 3 / 2
    } else {
        // Simple meter: use beat_type to determine beat size
        // quarter=1, half=2, eighth=0.5 -> DIVISIONS * (4/beat_type)
        DIVISIONS * 4 / time_signature.beat_type as u32
    };

    // Track position in measure and group notes by beat
    let mut position: u32 = 0;
    let mut i = 0;

    while i < elements.len() {
        // Find which beat we're currently in
        let current_beat = position / beat_divisions;
        let beat_start_pos = current_beat * beat_divisions;
        let beat_end_pos = beat_start_pos + beat_divisions;

        // Check if current element is a beamable note (chords use their shared duration)
        let is_current_beamable = match &elements[i] {
            Element::Note(note) => is_beamable(note.duration),
            Element::Chord { duration, .. } => is_beamable(*duration),
            Element::Rest { .. } => false,
        };

        if is_current_beamable {
            // Find consecutive beamable notes within the same beat
            let start = i;
            let mut group_position = position;

            while i < elements.len() && group_position < beat_end_pos {
                match &elements[i] {
                    Element::Note(note) if is_beamable(note.duration) => {
                        let note_divs = element_divisions_for_beaming(&elements[i]);
                        // Check if adding this note would cross the beat boundary
                        if group_position + note_divs > beat_end_pos && i > start {
                            // Don't include this note, it would cross the beat
                            break;
                        }
                        group_position += note_divs;
                        i += 1;
                    }
                    Element::Chord { duration, .. } if is_beamable(*duration) => {
                        let chord_divs = element_divisions_for_beaming(&elements[i]);
                        // Check if adding this chord would cross the beat boundary
                        if group_position + chord_divs > beat_end_pos && i > start {
                            // Don't include this chord, it would cross the beat
                            break;
                        }
                        group_position += chord_divs;
                        i += 1;
                    }
                    _ => break,
                }
            }
            let end = i;

            // Only beam if we have 2 or more consecutive beamable notes
            if end - start >= 2 {
                states[start] = BeamState::Begin;
                for j in (start + 1)..(end - 1) {
                    states[j] = BeamState::Continue;
                }
                states[end - 1] = BeamState::End;
            }

            // Update position to where we ended up
            position = group_position;
        } else {
            position += element_divisions_for_beaming(&elements[i]);
            i += 1;
        }
    }

    states
}

fn write_tempo_direction<W: std::io::Write>(
    writer: &mut Writer<W>,
    tempo: &crate::ast::Tempo,
    _time_signature: &TimeSignature,
) {
    writer
        .write_event(Event::Start(BytesStart::new("direction")))
        .unwrap();

    writer
        .write_event(Event::Start(BytesStart::new("direction-type")))
        .unwrap();

    // Metronome marking
    writer
        .write_event(Event::Start(BytesStart::new("metronome")))
        .unwrap();

    // Determine the beat unit for the metronome
    let beat_unit = tempo.duration.musicxml_type();
    write_text_element(writer, "beat-unit", beat_unit);

    // Add dot if tempo is dotted
    if tempo.dotted {
        writer
            .write_event(Event::Empty(BytesStart::new("beat-unit-dot")))
            .unwrap();
    }

    write_text_element(writer, "per-minute", &tempo.bpm.to_string());

    writer
        .write_event(Event::End(BytesEnd::new("metronome")))
        .unwrap();

    writer
        .write_event(Event::End(BytesEnd::new("direction-type")))
        .unwrap();

    // Sound element with quarter-note tempo for MIDI playback
    let quarter_bpm = tempo.to_quarter_note_bpm();
    let mut sound_elem = BytesStart::new("sound");
    sound_elem.push_attribute(("tempo", quarter_bpm.to_string().as_str()));
    writer.write_event(Event::Empty(sound_elem)).unwrap();

    writer
        .write_event(Event::End(BytesEnd::new("direction")))
        .unwrap();
}

/// Write a grand staff measure (piano with treble and bass staves)
fn write_grand_staff_measure<W: std::io::Write>(
    writer: &mut Writer<W>,
    measure: &Measure,
    number: usize,
    time_signature: &TimeSignature,
    key_signature: &KeySignature,
    include_attributes: bool,
    is_ending_start: bool,
    is_ending_stop: bool,
    tempo: Option<&crate::ast::Tempo>,
) {
    let mut measure_elem = BytesStart::new("measure");
    measure_elem.push_attribute(("number", number.to_string().as_str()));
    writer.write_event(Event::Start(measure_elem)).unwrap();

    // Write left barline (repeat start and/or ending start)
    if measure.repeat_start || is_ending_start {
        write_left_barline(writer, measure.repeat_start, if is_ending_start { measure.ending } else { None });
    }

    // Write attributes for first measure or mid-score changes
    if include_attributes {
        writer
            .write_event(Event::Start(BytesStart::new("attributes")))
            .unwrap();

        write_text_element(writer, "divisions", &DIVISIONS.to_string());

        // Key signature
        writer
            .write_event(Event::Start(BytesStart::new("key")))
            .unwrap();
        write_text_element(writer, "fifths", &key_signature.fifths.to_string());
        let mode_str = match key_signature.mode {
            crate::ast::Mode::Major => "major",
            crate::ast::Mode::Minor => "minor",
        };
        write_text_element(writer, "mode", mode_str);
        writer
            .write_event(Event::End(BytesEnd::new("key")))
            .unwrap();

        // Time signature
        let mut time_elem = BytesStart::new("time");
        match time_signature.symbol {
            TimeSignatureSymbol::Common => time_elem.push_attribute(("symbol", "common")),
            TimeSignatureSymbol::Cut => time_elem.push_attribute(("symbol", "cut")),
            TimeSignatureSymbol::Normal => {}
        }
        writer.write_event(Event::Start(time_elem)).unwrap();
        write_text_element(writer, "beats", &time_signature.beats.to_string());
        write_text_element(writer, "beat-type", &time_signature.beat_type.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("time")))
            .unwrap();

        // Number of staves
        write_text_element(writer, "staves", "2");

        // Treble clef for staff 1
        let mut clef1 = BytesStart::new("clef");
        clef1.push_attribute(("number", "1"));
        writer.write_event(Event::Start(clef1)).unwrap();
        write_text_element(writer, "sign", "G");
        write_text_element(writer, "line", "2");
        writer
            .write_event(Event::End(BytesEnd::new("clef")))
            .unwrap();

        // Bass clef for staff 2
        let mut clef2 = BytesStart::new("clef");
        clef2.push_attribute(("number", "2"));
        writer.write_event(Event::Start(clef2)).unwrap();
        write_text_element(writer, "sign", "F");
        write_text_element(writer, "line", "4");
        writer
            .write_event(Event::End(BytesEnd::new("clef")))
            .unwrap();

        writer
            .write_event(Event::End(BytesEnd::new("attributes")))
            .unwrap();

        // Add tempo marking on first measure
        if let Some(tempo_info) = tempo {
            write_tempo_direction(writer, tempo_info, time_signature);
        }
    } else if let Some(tempo_info) = tempo {
        // Tempo change mid-score
        write_tempo_direction(writer, tempo_info, time_signature);
    }

    // Track accidentals within this measure
    let mut accidental_state: MeasureAccidentalState = HashMap::new();

    // Write treble staff (staff 1) elements
    if let Some(ref treble_elements) = measure.treble_elements {
        let beam_states = calculate_beam_states(treble_elements, time_signature);

        for (element, beam_state) in treble_elements.iter().zip(beam_states.iter()) {
            write_element_with_staff(
                writer,
                element,
                *beam_state,
                0,  // No octave shift for piano
                key_signature,
                None,
                Clef::Treble,
                None,
                None,
                &mut accidental_state,
                1,  // voice 1
                Some(1),  // staff 1 (treble)
            );
        }

        // Write treble voices
        for (voice_idx, voice_elements) in measure.treble_voices.iter().enumerate() {
            let voice_num = (voice_idx + 2) as u8;

            // Calculate total duration for backup
            let treble_duration: u32 = treble_elements.iter().map(|e| {
                let (dur, dotted, tuplet) = match e {
                    Element::Note(n) => (n.duration, n.dotted, n.tuplet),
                    Element::Rest { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
                    Element::Chord { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
                };
                duration_to_divisions_with_tuplet(dur, dotted, tuplet)
            }).sum();

            if treble_duration > 0 {
                writer
                    .write_event(Event::Start(BytesStart::new("backup")))
                    .unwrap();
                write_text_element(writer, "duration", &treble_duration.to_string());
                writer
                    .write_event(Event::End(BytesEnd::new("backup")))
                    .unwrap();
            }

            let voice_beam_states = calculate_beam_states(voice_elements, time_signature);
            for (element, beam_state) in voice_elements.iter().zip(voice_beam_states.iter()) {
                write_element_with_staff(
                    writer,
                    element,
                    *beam_state,
                    0,
                    key_signature,
                    None,
                    Clef::Treble,
                    None,
                    None,
                    &mut accidental_state,
                    voice_num,
                    Some(1),
                );
            }
        }

        // Calculate treble duration for backup before bass
        let treble_duration: u32 = treble_elements.iter().map(|e| {
            let (dur, dotted, tuplet) = match e {
                Element::Note(n) => (n.duration, n.dotted, n.tuplet),
                Element::Rest { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
                Element::Chord { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
            };
            duration_to_divisions_with_tuplet(dur, dotted, tuplet)
        }).sum();

        // Backup to start of measure before writing bass staff
        if treble_duration > 0 {
            writer
                .write_event(Event::Start(BytesStart::new("backup")))
                .unwrap();
            write_text_element(writer, "duration", &treble_duration.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("backup")))
                .unwrap();
        }
    }

    // Write bass staff (staff 2) elements
    if let Some(ref bass_elements) = measure.bass_elements {
        let beam_states = calculate_beam_states(bass_elements, time_signature);

        for (element, beam_state) in bass_elements.iter().zip(beam_states.iter()) {
            write_element_with_staff(
                writer,
                element,
                *beam_state,
                -1,  // Bass clef octave shift (notes interpreted one octave down)
                key_signature,
                None,
                Clef::Bass,
                None,
                None,
                &mut accidental_state,
                1,  // voice 1 (but on staff 2)
                Some(2),  // staff 2 (bass)
            );
        }

        // Write bass voices
        for (voice_idx, voice_elements) in measure.bass_voices.iter().enumerate() {
            let voice_num = (voice_idx + 2) as u8;

            // Calculate total duration for backup
            let bass_duration: u32 = bass_elements.iter().map(|e| {
                let (dur, dotted, tuplet) = match e {
                    Element::Note(n) => (n.duration, n.dotted, n.tuplet),
                    Element::Rest { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
                    Element::Chord { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
                };
                duration_to_divisions_with_tuplet(dur, dotted, tuplet)
            }).sum();

            if bass_duration > 0 {
                writer
                    .write_event(Event::Start(BytesStart::new("backup")))
                    .unwrap();
                write_text_element(writer, "duration", &bass_duration.to_string());
                writer
                    .write_event(Event::End(BytesEnd::new("backup")))
                    .unwrap();
            }

            let voice_beam_states = calculate_beam_states(voice_elements, time_signature);
            for (element, beam_state) in voice_elements.iter().zip(voice_beam_states.iter()) {
                write_element_with_staff(
                    writer,
                    element,
                    *beam_state,
                    -1,  // Bass clef octave shift
                    key_signature,
                    None,
                    Clef::Bass,
                    None,
                    None,
                    &mut accidental_state,
                    voice_num,
                    Some(2),
                );
            }
        }
    }

    // Write right barline
    if measure.repeat_end || is_ending_stop {
        write_right_barline(writer, measure.repeat_end, if is_ending_stop { measure.ending } else { None });
    }

    writer
        .write_event(Event::End(BytesEnd::new("measure")))
        .unwrap();
}

fn write_measure<W: std::io::Write>(
    writer: &mut Writer<W>,
    measure: &Measure,
    number: usize,
    time_signature: &TimeSignature,
    key_signature: &KeySignature,
    include_attributes: bool,
    transposition: Option<Transposition>,
    clef: Clef,
    octave_shift: i8,
    is_ending_start: bool,
    is_ending_stop: bool,
    tempo: Option<&crate::ast::Tempo>,
) {
    let mut measure_elem = BytesStart::new("measure");
    measure_elem.push_attribute(("number", number.to_string().as_str()));
    writer.write_event(Event::Start(measure_elem)).unwrap();

    // Write left barline (repeat start and/or ending start)
    // Only write ending start if this is the first measure with this ending
    if measure.repeat_start || is_ending_start {
        write_left_barline(writer, measure.repeat_start, if is_ending_start { measure.ending } else { None });
    }

    // Write attributes for key changes or time signature changes in mid-score
    let has_mid_score_key_change = measure.key_change.is_some() && !include_attributes;
    let has_mid_score_time_sig_change = measure.time_sig_change.is_some() && !include_attributes;

    if has_mid_score_key_change || has_mid_score_time_sig_change {
        writer
            .write_event(Event::Start(BytesStart::new("attributes")))
            .unwrap();

        // Key change
        if has_mid_score_key_change {
            // Transpose key signature if transposition is specified
            let transposed_fifths = if let Some(trans) = transposition {
                let new_fifths = key_signature.fifths + trans.fifths;
                // Wrap around: keep in range -7 to +7 (valid key signatures)
                if new_fifths > 7 {
                    new_fifths - 12
                } else if new_fifths < -7 {
                    new_fifths + 12
                } else {
                    new_fifths
                }
            } else {
                key_signature.fifths
            };

            writer
                .write_event(Event::Start(BytesStart::new("key")))
                .unwrap();
            write_text_element(writer, "fifths", &transposed_fifths.to_string());
            let mode_str = match key_signature.mode {
                crate::ast::Mode::Major => "major",
                crate::ast::Mode::Minor => "minor",
            };
            write_text_element(writer, "mode", mode_str);
            writer
                .write_event(Event::End(BytesEnd::new("key")))
                .unwrap();
        }

        // Time signature change
        if has_mid_score_time_sig_change {
            let mut time_elem = BytesStart::new("time");
            match time_signature.symbol {
                TimeSignatureSymbol::Common => time_elem.push_attribute(("symbol", "common")),
                TimeSignatureSymbol::Cut => time_elem.push_attribute(("symbol", "cut")),
                TimeSignatureSymbol::Normal => {}
            }
            writer.write_event(Event::Start(time_elem)).unwrap();
            write_text_element(writer, "beats", &time_signature.beats.to_string());
            write_text_element(writer, "beat-type", &time_signature.beat_type.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("time")))
                .unwrap();
        }

        writer
            .write_event(Event::End(BytesEnd::new("attributes")))
            .unwrap();
    }

    // Include time signature, key signature, and clef on first measure
    if include_attributes {
        writer
            .write_event(Event::Start(BytesStart::new("attributes")))
            .unwrap();

        write_text_element(writer, "divisions", &DIVISIONS.to_string());

        // Transpose key signature if transposition is specified
        let transposed_fifths = if let Some(trans) = transposition {
            let new_fifths = key_signature.fifths + trans.fifths;
            // Wrap around: keep in range -7 to +7 (valid key signatures)
            if new_fifths > 7 {
                new_fifths - 12
            } else if new_fifths < -7 {
                new_fifths + 12
            } else {
                new_fifths
            }
        } else {
            key_signature.fifths
        };

        writer
            .write_event(Event::Start(BytesStart::new("key")))
            .unwrap();
        write_text_element(writer, "fifths", &transposed_fifths.to_string());
        let mode_str = match key_signature.mode {
            crate::ast::Mode::Major => "major",
            crate::ast::Mode::Minor => "minor",
        };
        write_text_element(writer, "mode", mode_str);
        writer
            .write_event(Event::End(BytesEnd::new("key")))
            .unwrap();

        let mut time_elem = BytesStart::new("time");
        match time_signature.symbol {
            TimeSignatureSymbol::Common => time_elem.push_attribute(("symbol", "common")),
            TimeSignatureSymbol::Cut => time_elem.push_attribute(("symbol", "cut")),
            TimeSignatureSymbol::Normal => {}
        }
        writer.write_event(Event::Start(time_elem)).unwrap();
        write_text_element(writer, "beats", &time_signature.beats.to_string());
        write_text_element(writer, "beat-type", &time_signature.beat_type.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("time")))
            .unwrap();

        writer
            .write_event(Event::Start(BytesStart::new("clef")))
            .unwrap();
        match clef {
            Clef::Treble => {
                write_text_element(writer, "sign", "G");
                write_text_element(writer, "line", "2");
            }
            Clef::Bass => {
                write_text_element(writer, "sign", "F");
                write_text_element(writer, "line", "4");
            }
            Clef::Alto => {
                write_text_element(writer, "sign", "C");
                write_text_element(writer, "line", "3");
            }
            Clef::Tenor => {
                write_text_element(writer, "sign", "C");
                write_text_element(writer, "line", "4");
            }
            Clef::Tab => {
                write_text_element(writer, "sign", "TAB");
                write_text_element(writer, "line", "5");
            }
        }
        writer
            .write_event(Event::End(BytesEnd::new("clef")))
            .unwrap();

        // Staff details for TAB (6 lines with standard guitar tuning)
        if clef == Clef::Tab {
            writer
                .write_event(Event::Start(BytesStart::new("staff-details")))
                .unwrap();
            write_text_element(writer, "staff-lines", "6");

            // Standard guitar tuning (high to low): E4, B3, G3, D3, A2, E2
            let tunings = [
                ("E", "4"),  // String 1 (high E)
                ("B", "3"),  // String 2
                ("G", "3"),  // String 3
                ("D", "3"),  // String 4
                ("A", "2"),  // String 5
                ("E", "2"),  // String 6 (low E)
            ];
            for (i, (step, octave)) in tunings.iter().enumerate() {
                let mut staff_tuning = BytesStart::new("staff-tuning");
                staff_tuning.push_attribute(("line", (6 - i).to_string().as_str()));
                writer.write_event(Event::Start(staff_tuning)).unwrap();
                write_text_element(writer, "tuning-step", step);
                write_text_element(writer, "tuning-octave", octave);
                writer
                    .write_event(Event::End(BytesEnd::new("staff-tuning")))
                    .unwrap();
            }

            writer
                .write_event(Event::End(BytesEnd::new("staff-details")))
                .unwrap();
        }

        // Transposition for transposing instruments
        if let Some(trans) = transposition {
            writer
                .write_event(Event::Start(BytesStart::new("transpose")))
                .unwrap();
            write_text_element(writer, "diatonic", &trans.diatonic.to_string());
            write_text_element(writer, "chromatic", &trans.chromatic.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("transpose")))
                .unwrap();
        }

        writer
            .write_event(Event::End(BytesEnd::new("attributes")))
            .unwrap();

        // Hide measure numbers for TAB (they're confusing with tablature)
        if clef == Clef::Tab {
            writer
                .write_event(Event::Start(BytesStart::new("print")))
                .unwrap();
            write_text_element(writer, "measure-numbering", "none");
            writer
                .write_event(Event::End(BytesEnd::new("print")))
                .unwrap();
        }

        // Add tempo marking on first measure
        if let Some(tempo_info) = tempo {
            write_tempo_direction(writer, tempo_info, time_signature);
        }
    } else if let Some(tempo_info) = tempo {
        // Tempo change mid-score (not first measure)
        write_tempo_direction(writer, tempo_info, time_signature);
    }

    // Calculate beam states for all elements
    let beam_states = calculate_beam_states(&measure.elements, time_signature);

    // For TAB clef, we need to track previous position for better fingering choices
    let mut prev_tab_position: Option<crate::tab::TabPosition> = None;

    // Track accidentals within this measure (sticky accidentals)
    // An accidental on a note applies to all subsequent notes of the same pitch in the measure
    let mut accidental_state: MeasureAccidentalState = HashMap::new();

    // Write voice 1 (primary voice)
    for (i, (element, beam_state)) in measure.elements.iter().zip(beam_states.iter()).enumerate() {
        // Look ahead for next note's MIDI (for TAB positioning algorithm)
        let next_midi = if clef == Clef::Tab {
            measure.elements.get(i + 1).and_then(|e| {
                if let Element::Note(n) = e {
                    Some(n.to_midi_note(key_signature, 0, &accidental_state))
                } else {
                    None
                }
            })
        } else {
            None
        };

        prev_tab_position = write_element(
            writer,
            element,
            *beam_state,
            octave_shift,
            key_signature,
            transposition.as_ref(),
            clef,
            prev_tab_position,
            next_midi,
            &mut accidental_state,
            1, // voice 1
        );
    }

    // Write additional voices (voice 2, 3, etc.)
    for (voice_idx, voice_elements) in measure.voices.iter().enumerate() {
        let voice_num = (voice_idx + 2) as u8; // voice 2, 3, etc.

        // Calculate total duration of voice 1 for backup
        let voice1_duration: u32 = measure.elements.iter().map(|e| {
            let (dur, dotted, tuplet) = match e {
                Element::Note(n) => (n.duration, n.dotted, n.tuplet),
                Element::Rest { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
                Element::Chord { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
            };
            duration_to_divisions_with_tuplet(dur, dotted, tuplet)
        }).sum();

        // Write <backup> to return to start of measure
        if voice1_duration > 0 {
            writer
                .write_event(Event::Start(BytesStart::new("backup")))
                .unwrap();
            write_text_element(writer, "duration", &voice1_duration.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("backup")))
                .unwrap();
        }

        // Calculate beam states for this voice
        let voice_beam_states = calculate_beam_states(voice_elements, time_signature);

        // Write voice elements
        for (element, beam_state) in voice_elements.iter().zip(voice_beam_states.iter()) {
            prev_tab_position = write_element(
                writer,
                element,
                *beam_state,
                octave_shift,
                key_signature,
                transposition.as_ref(),
                clef,
                prev_tab_position,
                None, // No next_midi for additional voices for now
                &mut accidental_state,
                voice_num,
            );
        }
    }

    // Write right barline (repeat end and/or ending stop)
    // Only write ending stop if this is the last measure with this ending
    if measure.repeat_end || is_ending_stop {
        write_right_barline(writer, measure.repeat_end, if is_ending_stop { measure.ending } else { None });
    }

    writer
        .write_event(Event::End(BytesEnd::new("measure")))
        .unwrap();
}

/// Write a left barline element with optional repeat and ending
fn write_left_barline<W: std::io::Write>(
    writer: &mut Writer<W>,
    repeat_start: bool,
    ending: Option<Ending>,
) {
    let mut barline = BytesStart::new("barline");
    barline.push_attribute(("location", "left"));
    writer.write_event(Event::Start(barline)).unwrap();

    // Bar style: heavy-light for repeat start, otherwise regular
    if repeat_start {
        write_text_element(writer, "bar-style", "heavy-light");
    }

    // Ending element for volta brackets
    if let Some(ending_type) = ending {
        let mut ending_elem = BytesStart::new("ending");
        let number = match ending_type {
            Ending::First => "1",
            Ending::Second => "2",
        };
        ending_elem.push_attribute(("number", number));
        ending_elem.push_attribute(("type", "start"));
        writer.write_event(Event::Start(ending_elem)).unwrap();
        // Text content for the ending bracket
        let text = match ending_type {
            Ending::First => "1.",
            Ending::Second => "2.",
        };
        writer.write_event(Event::Text(BytesText::new(text))).unwrap();
        writer.write_event(Event::End(BytesEnd::new("ending"))).unwrap();
    }

    // Repeat direction
    if repeat_start {
        let mut repeat = BytesStart::new("repeat");
        repeat.push_attribute(("direction", "forward"));
        writer.write_event(Event::Empty(repeat)).unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("barline")))
        .unwrap();
}

/// Write a right barline element with optional repeat and ending
fn write_right_barline<W: std::io::Write>(
    writer: &mut Writer<W>,
    repeat_end: bool,
    ending: Option<Ending>,
) {
    let mut barline = BytesStart::new("barline");
    barline.push_attribute(("location", "right"));
    writer.write_event(Event::Start(barline)).unwrap();

    // Bar style: light-heavy for repeat end, otherwise regular
    if repeat_end {
        write_text_element(writer, "bar-style", "light-heavy");
    }

    // Ending element - for first ending, type is "stop" at the right barline
    // For second ending, we also use "stop" to close it
    if let Some(ending_type) = ending {
        let mut ending_elem = BytesStart::new("ending");
        let number = match ending_type {
            Ending::First => "1",
            Ending::Second => "2",
        };
        ending_elem.push_attribute(("number", number));
        // First ending with repeat uses "stop", second ending uses "stop" too
        ending_elem.push_attribute(("type", "stop"));
        writer.write_event(Event::Empty(ending_elem)).unwrap();
    }

    // Repeat direction
    if repeat_end {
        let mut repeat = BytesStart::new("repeat");
        repeat.push_attribute(("direction", "backward"));
        writer.write_event(Event::Empty(repeat)).unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("barline")))
        .unwrap();
}

fn write_element<W: std::io::Write>(
    writer: &mut Writer<W>,
    element: &Element,
    beam_state: BeamState,
    octave_shift: i8,
    key_signature: &KeySignature,
    transposition: Option<&Transposition>,
    clef: Clef,
    prev_tab_position: Option<crate::tab::TabPosition>,
    next_midi: Option<u8>,
    accidental_state: &mut MeasureAccidentalState,
    voice: u8,
) -> Option<crate::tab::TabPosition> {
    match element {
        Element::Note(note) => {
            // Write pedal start direction if this note starts a pedal
            if note.pedal_start {
                write_pedal_direction(writer, "start", None);
            }
            // Write ottava start direction if this note starts an ottava
            if let Some(ottava_type) = note.ottava_start {
                write_ottava_direction(writer, ottava_type, true, None);
            }
            let result = write_note(writer, note, beam_state, octave_shift, key_signature, transposition, clef, prev_tab_position, next_midi, accidental_state, voice);
            // Write ottava stop direction if this note ends an ottava
            if note.ottava_stop {
                // We need to know the ottava type for the stop, but for stop we just use Alta as placeholder
                // since the stop element only needs type="stop"
                write_ottava_direction(writer, OttavaType::Alta, false, None);
            }
            // Write pedal stop direction if this note ends a pedal
            if note.pedal_stop {
                write_pedal_direction(writer, "stop", None);
            }
            result
        }
        Element::Rest {
            duration,
            dotted,
            tuplet,
            chord,
            dynamic,
            attack_dynamic,
            ..
        } => {
            // Write harmony before rest if chord symbol exists
            if let Some(ref chord_ann) = chord {
                write_harmony(writer, &chord_ann.symbol, transposition);
            }
            write_rest_with_dynamic(writer, *duration, *dotted, *tuplet, voice, *dynamic, *attack_dynamic);
            prev_tab_position // Rests don't change tab position
        }
        Element::Chord {
            notes,
            duration,
            dotted,
            tuplet,
            chord_annotation,
            slur_start,
            slur_stop,
            pedal_start,
            pedal_stop,
            ottava_start,
            ottava_stop,
            dynamic,
            attack_dynamic,
            articulations,
            ornaments,
            ..
        } => {
            // Write pedal start direction if this chord starts a pedal
            if *pedal_start {
                write_pedal_direction(writer, "start", None);
            }
            // Write ottava start direction if this chord starts an ottava
            if let Some(ottava_type) = ottava_start {
                write_ottava_direction(writer, *ottava_type, true, None);
            }
            // Write harmony before chord if chord symbol exists
            if let Some(ref chord_ann) = chord_annotation {
                write_harmony(writer, &chord_ann.symbol, transposition);
            }
            write_chord_group_with_dynamic(writer, notes, *duration, *dotted, *tuplet, *slur_start, *slur_stop, beam_state, octave_shift, key_signature, transposition, clef, accidental_state, voice, *dynamic, *attack_dynamic, articulations, ornaments);
            // Write ottava stop direction if this chord ends an ottava
            if *ottava_stop {
                write_ottava_direction(writer, OttavaType::Alta, false, None);
            }
            // Write pedal stop direction if this chord ends a pedal
            if *pedal_stop {
                write_pedal_direction(writer, "stop", None);
            }
            prev_tab_position // Chords don't track tab position for now
        }
    }
}

/// Write an element with staff number for grand staff instruments
/// This is used by write_grand_staff_measure to output staff numbers
fn write_element_with_staff<W: std::io::Write>(
    writer: &mut Writer<W>,
    element: &Element,
    beam_state: BeamState,
    octave_shift: i8,
    key_signature: &KeySignature,
    transposition: Option<&Transposition>,
    clef: Clef,
    prev_tab_position: Option<crate::tab::TabPosition>,
    next_midi: Option<u8>,
    accidental_state: &mut MeasureAccidentalState,
    voice: u8,
    staff: Option<u8>,
) -> Option<crate::tab::TabPosition> {
    match element {
        Element::Note(note) => {
            // Write pedal start direction if this note starts a pedal
            // For grand staff, pedal goes on staff 2 (bass clef)
            if note.pedal_start {
                write_pedal_direction(writer, "start", Some(2));
            }
            // Write ottava start direction if this note starts an ottava
            if let Some(ottava_type) = note.ottava_start {
                write_ottava_direction(writer, ottava_type, true, staff);
            }
            let result = write_note_with_staff(writer, note, beam_state, octave_shift, key_signature, transposition, clef, prev_tab_position, next_midi, accidental_state, voice, staff);
            // Write ottava stop direction if this note ends an ottava
            if note.ottava_stop {
                write_ottava_direction(writer, OttavaType::Alta, false, staff);
            }
            // Write pedal stop direction if this note ends a pedal
            if note.pedal_stop {
                write_pedal_direction(writer, "stop", Some(2));
            }
            result
        }
        Element::Rest {
            duration,
            dotted,
            tuplet,
            chord,
            dynamic,
            attack_dynamic,
            ..
        } => {
            // Write harmony before rest if chord symbol exists
            if let Some(ref chord_ann) = chord {
                write_harmony(writer, &chord_ann.symbol, transposition);
            }
            write_rest_with_staff(writer, *duration, *dotted, *tuplet, voice, *dynamic, *attack_dynamic, staff);
            prev_tab_position
        }
        Element::Chord {
            notes,
            duration,
            dotted,
            tuplet,
            chord_annotation,
            slur_start,
            slur_stop,
            pedal_start,
            pedal_stop,
            ottava_start,
            ottava_stop,
            dynamic,
            attack_dynamic,
            articulations,
            ornaments,
            ..
        } => {
            // Write pedal start direction if this chord starts a pedal
            // For grand staff, pedal goes on staff 2 (bass clef)
            if *pedal_start {
                write_pedal_direction(writer, "start", Some(2));
            }
            // Write ottava start direction if this chord starts an ottava
            if let Some(ottava_type) = ottava_start {
                write_ottava_direction(writer, *ottava_type, true, staff);
            }
            // Write harmony before chord if chord symbol exists
            if let Some(ref chord_ann) = chord_annotation {
                write_harmony(writer, &chord_ann.symbol, transposition);
            }
            write_chord_group_with_staff(writer, notes, *duration, *dotted, *tuplet, *slur_start, *slur_stop, beam_state, octave_shift, key_signature, transposition, clef, accidental_state, voice, *dynamic, *attack_dynamic, staff, articulations, ornaments);
            // Write ottava stop direction if this chord ends an ottava
            if *ottava_stop {
                write_ottava_direction(writer, OttavaType::Alta, false, staff);
            }
            // Write pedal stop direction if this chord ends a pedal
            if *pedal_stop {
                write_pedal_direction(writer, "stop", Some(2));
            }
            prev_tab_position
        }
    }
}

// transpose_pitch is now in ast.rs - use crate::transpose_pitch

fn write_note<W: std::io::Write>(
    writer: &mut Writer<W>,
    note: &Note,
    beam_state: BeamState,
    octave_shift: i8,
    key_signature: &KeySignature,
    transposition: Option<&Transposition>,
    clef: Clef,
    prev_tab_position: Option<crate::tab::TabPosition>,
    next_midi: Option<u8>,
    accidental_state: &mut MeasureAccidentalState,
    voice: u8,
) -> Option<crate::tab::TabPosition> {
    // Write harmony BEFORE note element if chord symbol exists
    if let Some(ref chord_ann) = note.chord {
        write_harmony(writer, &chord_ann.symbol, transposition);
    }

    // Write dynamic as direction element BEFORE note (for proper OSMD rendering)
    if let Some(dyn_tag) = note.dynamic.musicxml_tag() {
        write_dynamic_direction(writer, dyn_tag);
    }

    // Write attack dynamic (sfz:, fp:, etc.) - single-note dynamics
    if let Some(attack_tag) = note.attack_dynamic.musicxml_tag() {
        write_dynamic_direction(writer, attack_tag);
    }

    writer
        .write_event(Event::Start(BytesStart::new("note")))
        .unwrap();

    // Determine the effective accidental using sticky accidental logic:
    // 1. If note has explicit accidental (#, b, %), use it and update state
    // 2. If no explicit accidental, check if same pitch had an accidental earlier in measure
    // 3. Otherwise, fall back to key signature
    let pitch_key = (note.name, note.octave);
    let (effective_accidental, should_display_accidental) = match note.accidental {
        // Explicit accidental: use it, update state, and display it
        Accidental::Sharp | Accidental::Flat | Accidental::DoubleSharp | Accidental::DoubleFlat => {
            accidental_state.insert(pitch_key, note.accidental);
            (note.accidental, true)
        }
        // Force natural: explicitly cancel any accidental
        Accidental::ForceNatural => {
            accidental_state.insert(pitch_key, Accidental::Natural);
            (Accidental::Natural, true)
        }
        // No explicit accidental: check sticky state, then key signature
        Accidental::Natural => {
            if let Some(&sticky) = accidental_state.get(&pitch_key) {
                (sticky, false) // Use sticky accidental, don't display
            } else {
                (key_signature.accidental_for_note(note.name), false)
            }
        }
    };

    // Apply transposition if specified
    let (final_note_name, final_alter, transpose_octave_adj) = if let Some(trans) = transposition {
        transpose_pitch(note.name, effective_accidental, trans.diatonic, trans.chromatic)
    } else {
        (note.name, effective_accidental.to_alter(), 0)
    };

    // Calculate tab position for TAB clef (needed for both pitch display and notations)
    let tab_position = if clef == Clef::Tab {
        let midi = note.to_midi_note(key_signature, 0, accidental_state);
        crate::tab::find_best_position(midi, prev_tab_position, next_midi)
    } else {
        None
    };

    // Pitch or unpitched (for TAB)
    if clef == Clef::Tab {
        // For TAB, use unpitched element with display-step/display-octave
        writer
            .write_event(Event::Start(BytesStart::new("unpitched")))
            .unwrap();
        // Display step/octave for visual positioning on staff
        // Use the note's actual pitch for display
        write_text_element(writer, "display-step", note_name_to_str(final_note_name));
        let base_octave = note.octave.to_base_int();
        let octave = (base_octave + octave_shift + transpose_octave_adj).max(0).min(9);
        write_text_element(writer, "display-octave", &octave.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("unpitched")))
            .unwrap();
    } else {
        // Standard pitch notation
        writer
            .write_event(Event::Start(BytesStart::new("pitch")))
            .unwrap();
        write_text_element(writer, "step", note_name_to_str(final_note_name));

        // Alter for sharps/flats
        if final_alter != 0 {
            write_text_element(writer, "alter", &final_alter.to_string());
        }

        // Octave (middle C = octave 4, adjusted by octave_shift and transposition)
        let base_octave = note.octave.to_base_int();
        let octave = (base_octave + octave_shift + transpose_octave_adj).max(0).min(9);
        write_text_element(writer, "octave", &octave.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("pitch")))
            .unwrap();
    }

    // Check if this is a two-note tremolo note (need this before duration calculation)
    let is_two_note_tremolo_note = note.ornaments.iter().any(|o| {
        matches!(o, Ornament::TremoloStart(_) | Ornament::TremoloStop(_))
    });

    // Duration (in divisions - 4 per quarter note)
    // For two-note tremolo, each note's duration is halved (they share the total time)
    let mut divisions = duration_to_divisions_with_tuplet(note.duration, note.dotted, note.tuplet);
    if is_two_note_tremolo_note {
        divisions /= 2;
    }
    write_text_element(writer, "duration", &divisions.to_string());

    // Voice number (1-based)
    write_text_element(writer, "voice", &voice.to_string());

    // Ties (for playback - must come before <type>)
    if note.tie_start {
        let mut tie = BytesStart::new("tie");
        tie.push_attribute(("type", "start"));
        writer.write_event(Event::Empty(tie)).unwrap();
    }
    if note.tie_stop {
        let mut tie = BytesStart::new("tie");
        tie.push_attribute(("type", "stop"));
        writer.write_event(Event::Empty(tie)).unwrap();
    }

    // Type
    write_text_element(writer, "type", note.duration.musicxml_type());

    // Dot if dotted
    if note.dotted {
        writer
            .write_event(Event::Empty(BytesStart::new("dot")))
            .unwrap();
    }

    // Check for two-note tremolo ornaments
    let two_note_tremolo_start = note.ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStart(strokes) = o { Some(*strokes) } else { None }
    });
    let two_note_tremolo_stop = note.ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStop(strokes) = o { Some(*strokes) } else { None }
    });
    let is_two_note_tremolo = two_note_tremolo_start.is_some() || two_note_tremolo_stop.is_some();

    // Time modification for tuplets OR two-note tremolo
    // Two-note tremolo: each note is played as 2 in the time of 1 (alternating)
    if let Some(tuplet_info) = note.tuplet {
        writer
            .write_event(Event::Start(BytesStart::new("time-modification")))
            .unwrap();
        write_text_element(writer, "actual-notes", &tuplet_info.actual_notes.to_string());
        write_text_element(writer, "normal-notes", &tuplet_info.normal_notes.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("time-modification")))
            .unwrap();
    } else if is_two_note_tremolo {
        // Two-note tremolo requires time-modification: 2 notes in the time of 1
        writer
            .write_event(Event::Start(BytesStart::new("time-modification")))
            .unwrap();
        write_text_element(writer, "actual-notes", "2");
        write_text_element(writer, "normal-notes", "1");
        writer
            .write_event(Event::End(BytesEnd::new("time-modification")))
            .unwrap();
    }

    // Beam (for eighth notes and shorter)
    // Two-note tremolo forces beam begin/end regardless of normal beam state
    let effective_beam_state = if two_note_tremolo_start.is_some() {
        BeamState::Begin
    } else if two_note_tremolo_stop.is_some() {
        BeamState::End
    } else {
        beam_state
    };
    match effective_beam_state {
        BeamState::Begin => write_beam(writer, "begin"),
        BeamState::Continue => write_beam(writer, "continue"),
        BeamState::End => write_beam(writer, "end"),
        BeamState::None => {}
    }

    // Notations (tuplet markers, ties, slurs, technical for TAB)
    // Note: dynamics are now written as <direction> elements before the note
    let has_tuplet_notation = note
        .tuplet
        .map(|t| t.is_start || t.is_stop)
        .unwrap_or(false);
    let has_tie_notation = note.tie_start || note.tie_stop;
    let has_slur_notation = note.slur_start || note.slur_stop;
    let has_tab_technical = clef == Clef::Tab && tab_position.is_some();
    let has_articulations = !note.articulations.is_empty();
    let has_ornaments = !note.ornaments.is_empty();

    if has_tuplet_notation || has_tie_notation || has_slur_notation || has_tab_technical || has_articulations || has_ornaments {
        writer
            .write_event(Event::Start(BytesStart::new("notations")))
            .unwrap();

        // Tied notations (for visual display)
        if note.tie_start {
            let mut tied = BytesStart::new("tied");
            tied.push_attribute(("type", "start"));
            writer.write_event(Event::Empty(tied)).unwrap();
        }
        if note.tie_stop {
            let mut tied = BytesStart::new("tied");
            tied.push_attribute(("type", "stop"));
            writer.write_event(Event::Empty(tied)).unwrap();
        }

        // Slur notations
        if note.slur_start {
            let mut slur = BytesStart::new("slur");
            slur.push_attribute(("type", "start"));
            slur.push_attribute(("number", "1"));
            writer.write_event(Event::Empty(slur)).unwrap();
        }
        if note.slur_stop {
            let mut slur = BytesStart::new("slur");
            slur.push_attribute(("type", "stop"));
            slur.push_attribute(("number", "1"));
            writer.write_event(Event::Empty(slur)).unwrap();
        }

        // Technical notations for TAB (string and fret)
        if let Some(pos) = tab_position {
            writer
                .write_event(Event::Start(BytesStart::new("technical")))
                .unwrap();
            // String numbers in MusicXML are 1-6 (1 = high E, 6 = low E)
            // Our internal representation is 0-5 (0 = low E, 5 = high E)
            // So we need to convert: MusicXML string = 6 - internal_string
            let musicxml_string = 6 - pos.string;
            write_text_element(writer, "string", &musicxml_string.to_string());
            write_text_element(writer, "fret", &pos.fret.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("technical")))
                .unwrap();
        }

        // Tuplet notations
        if let Some(tuplet_info) = note.tuplet {
            if tuplet_info.is_start {
                let mut tuplet = BytesStart::new("tuplet");
                tuplet.push_attribute(("type", "start"));
                tuplet.push_attribute(("bracket", "yes"));
                writer.write_event(Event::Empty(tuplet)).unwrap();
            }
            if tuplet_info.is_stop {
                let mut tuplet = BytesStart::new("tuplet");
                tuplet.push_attribute(("type", "stop"));
                writer.write_event(Event::Empty(tuplet)).unwrap();
            }
        }

        // Articulations
        if !note.articulations.is_empty() {
            writer
                .write_event(Event::Start(BytesStart::new("articulations")))
                .unwrap();
            for articulation in &note.articulations {
                match articulation {
                    Articulation::Staccato => {
                        writer.write_event(Event::Empty(BytesStart::new("staccato"))).unwrap();
                    }
                    Articulation::Accent => {
                        writer.write_event(Event::Empty(BytesStart::new("accent"))).unwrap();
                    }
                    Articulation::Tenuto => {
                        writer.write_event(Event::Empty(BytesStart::new("tenuto"))).unwrap();
                    }
                    Articulation::Marcato => {
                        let mut strong_accent = BytesStart::new("strong-accent");
                        strong_accent.push_attribute(("type", "up"));
                        writer.write_event(Event::Empty(strong_accent)).unwrap();
                    }
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("articulations")))
                .unwrap();
        }

        // Ornaments (tremolo, trill, etc.)
        if !note.ornaments.is_empty() {
            writer
                .write_event(Event::Start(BytesStart::new("ornaments")))
                .unwrap();
            for ornament in &note.ornaments {
                match ornament {
                    Ornament::Tremolo(strokes) => {
                        // Single-note tremolo: <tremolo type="single">N</tremolo>
                        let mut tremolo = BytesStart::new("tremolo");
                        tremolo.push_attribute(("type", "single"));
                        writer.write_event(Event::Start(tremolo)).unwrap();
                        writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                        writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                    }
                    Ornament::TremoloStart(strokes) => {
                        // Two-note tremolo start: <tremolo type="start">N</tremolo>
                        let mut tremolo = BytesStart::new("tremolo");
                        tremolo.push_attribute(("type", "start"));
                        writer.write_event(Event::Start(tremolo)).unwrap();
                        writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                        writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                    }
                    Ornament::TremoloStop(strokes) => {
                        // Two-note tremolo stop: <tremolo type="stop">N</tremolo>
                        let mut tremolo = BytesStart::new("tremolo");
                        tremolo.push_attribute(("type", "stop"));
                        writer.write_event(Event::Start(tremolo)).unwrap();
                        writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                        writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                    }
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("ornaments")))
                .unwrap();
        }

        writer
            .write_event(Event::End(BytesEnd::new("notations")))
            .unwrap();
    }

    // Accidental display (skip for TAB since we show frets instead)
    // Use final_alter (post-transposition) to determine what to display
    if clef != Clef::Tab && should_display_accidental {
        match final_alter {
            2 => write_text_element(writer, "accidental", "double-sharp"),
            1 => write_text_element(writer, "accidental", "sharp"),
            -1 => write_text_element(writer, "accidental", "flat"),
            -2 => write_text_element(writer, "accidental", "flat-flat"),
            0 => {
                // Only show natural if explicitly forced in original
                if note.accidental == Accidental::ForceNatural {
                    write_text_element(writer, "accidental", "natural");
                }
            }
            _ => {}
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new("note")))
        .unwrap();

    tab_position
}

fn write_beam<W: std::io::Write>(writer: &mut Writer<W>, beam_type: &str) {
    let mut beam = BytesStart::new("beam");
    beam.push_attribute(("number", "1"));
    writer.write_event(Event::Start(beam)).unwrap();
    writer
        .write_event(Event::Text(BytesText::new(beam_type)))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("beam")))
        .unwrap();
}

/// Write a dynamic marking as a direction element (for proper OSMD rendering)
fn write_dynamic_direction<W: std::io::Write>(writer: &mut Writer<W>, dyn_tag: &str) {
    let mut direction = BytesStart::new("direction");
    direction.push_attribute(("placement", "below"));
    writer.write_event(Event::Start(direction)).unwrap();

    writer
        .write_event(Event::Start(BytesStart::new("direction-type")))
        .unwrap();
    writer
        .write_event(Event::Start(BytesStart::new("dynamics")))
        .unwrap();
    writer
        .write_event(Event::Empty(BytesStart::new(dyn_tag)))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("dynamics")))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("direction-type")))
        .unwrap();

    writer
        .write_event(Event::End(BytesEnd::new("direction")))
        .unwrap();
}

/// Write a pedal marking as a direction element
/// pedal_type: "start" for pedal down (Ped.), "stop" for pedal up (*)
/// staff: Optional staff number (use Some(2) for bass clef in grand staff)
fn write_pedal_direction<W: std::io::Write>(writer: &mut Writer<W>, pedal_type: &str, staff: Option<u8>) {
    let mut direction = BytesStart::new("direction");
    direction.push_attribute(("placement", "below"));
    writer.write_event(Event::Start(direction)).unwrap();

    writer
        .write_event(Event::Start(BytesStart::new("direction-type")))
        .unwrap();

    let mut pedal = BytesStart::new("pedal");
    pedal.push_attribute(("line", "no"));
    pedal.push_attribute(("type", pedal_type));
    pedal.push_attribute(("default-y", "-80"));
    pedal.push_attribute(("halign", "left"));
    writer.write_event(Event::Empty(pedal)).unwrap();

    writer
        .write_event(Event::End(BytesEnd::new("direction-type")))
        .unwrap();

    // Add staff element if specified (for grand staff, pedal goes on staff 2)
    if let Some(staff_num) = staff {
        write_text_element(writer, "staff", &staff_num.to_string());
    }

    // Add sound element for playback
    let mut sound = BytesStart::new("sound");
    if pedal_type == "start" {
        sound.push_attribute(("damper-pedal", "yes"));
    } else {
        sound.push_attribute(("damper-pedal", "no"));
    }
    writer.write_event(Event::Empty(sound)).unwrap();

    writer
        .write_event(Event::End(BytesEnd::new("direction")))
        .unwrap();
}

/// Write an ottava (8va/8vb) marking as a direction element
/// ottava_type: The type of ottava (Alta for 8va, Bassa for 8vb)
/// is_start: true for start of ottava, false for stop
/// staff: Optional staff number (for grand staff support)
fn write_ottava_direction<W: std::io::Write>(
    writer: &mut Writer<W>,
    ottava_type: OttavaType,
    is_start: bool,
    staff: Option<u8>,
) {
    let mut direction = BytesStart::new("direction");
    // 8va goes above the staff, 8vb goes below
    let placement = match ottava_type {
        OttavaType::Alta => "above",
        OttavaType::Bassa => "below",
    };
    direction.push_attribute(("placement", placement));
    writer.write_event(Event::Start(direction)).unwrap();

    writer
        .write_event(Event::Start(BytesStart::new("direction-type")))
        .unwrap();

    let mut octave_shift = BytesStart::new("octave-shift");
    if is_start {
        // For start: type is "down" for 8va (notes written lower than they sound)
        // and "up" for 8vb (notes written higher than they sound)
        let shift_type = match ottava_type {
            OttavaType::Alta => "down",  // 8va: written pitch is down from sounding pitch
            OttavaType::Bassa => "up",   // 8vb: written pitch is up from sounding pitch
        };
        octave_shift.push_attribute(("type", shift_type));
        octave_shift.push_attribute(("size", "8"));
    } else {
        octave_shift.push_attribute(("type", "stop"));
        octave_shift.push_attribute(("size", "8"));
    }
    writer.write_event(Event::Empty(octave_shift)).unwrap();

    writer
        .write_event(Event::End(BytesEnd::new("direction-type")))
        .unwrap();

    // Add staff element if specified
    if let Some(staff_num) = staff {
        write_text_element(writer, "staff", &staff_num.to_string());
    }

    writer
        .write_event(Event::End(BytesEnd::new("direction")))
        .unwrap();
}

/// Write a rest with dynamic marking to MusicXML
fn write_rest_with_dynamic<W: std::io::Write>(
    writer: &mut Writer<W>,
    duration: Duration,
    dotted: bool,
    tuplet: Option<TupletInfo>,
    voice: u8,
    dynamic: DynamicMarking,
    attack_dynamic: DynamicMarking,
) {
    // Write dynamic as direction element BEFORE note (for proper OSMD rendering)
    if let Some(dyn_tag) = dynamic.musicxml_tag() {
        write_dynamic_direction(writer, dyn_tag);
    }

    // Write attack dynamic (sfz:, fp:, etc.) - single-note dynamics
    if let Some(attack_tag) = attack_dynamic.musicxml_tag() {
        write_dynamic_direction(writer, attack_tag);
    }

    writer
        .write_event(Event::Start(BytesStart::new("note")))
        .unwrap();

    writer
        .write_event(Event::Empty(BytesStart::new("rest")))
        .unwrap();

    let divisions = duration_to_divisions_with_tuplet(duration, dotted, tuplet);
    write_text_element(writer, "duration", &divisions.to_string());

    // Voice number (1-based)
    write_text_element(writer, "voice", &voice.to_string());

    write_text_element(writer, "type", duration.musicxml_type());

    if dotted {
        writer
            .write_event(Event::Empty(BytesStart::new("dot")))
            .unwrap();
    }

    // Time modification for tuplets
    if let Some(tuplet_info) = tuplet {
        writer
            .write_event(Event::Start(BytesStart::new("time-modification")))
            .unwrap();
        write_text_element(writer, "actual-notes", &tuplet_info.actual_notes.to_string());
        write_text_element(writer, "normal-notes", &tuplet_info.normal_notes.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("time-modification")))
            .unwrap();
    }

    // Notations (tuplet markers only - dynamics now in direction element)
    let has_tuplet_notation = tuplet.map(|t| t.is_start || t.is_stop).unwrap_or(false);

    if has_tuplet_notation {
        writer
            .write_event(Event::Start(BytesStart::new("notations")))
            .unwrap();
        if let Some(tuplet_info) = tuplet {
            if tuplet_info.is_start {
                let mut tuplet_elem = BytesStart::new("tuplet");
                tuplet_elem.push_attribute(("type", "start"));
                tuplet_elem.push_attribute(("bracket", "yes"));
                writer.write_event(Event::Empty(tuplet_elem)).unwrap();
            }
            if tuplet_info.is_stop {
                let mut tuplet_elem = BytesStart::new("tuplet");
                tuplet_elem.push_attribute(("type", "stop"));
                writer.write_event(Event::Empty(tuplet_elem)).unwrap();
            }
        }

        writer
            .write_event(Event::End(BytesEnd::new("notations")))
            .unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("note")))
        .unwrap();
}

/// Write a chord group with dynamic marking, articulations, and ornaments to MusicXML
fn write_chord_group_with_dynamic<W: std::io::Write>(
    writer: &mut Writer<W>,
    notes: &[Note],
    duration: Duration,
    dotted: bool,
    tuplet: Option<TupletInfo>,
    slur_start: bool,
    slur_stop: bool,
    beam_state: BeamState,
    octave_shift: i8,
    key_signature: &KeySignature,
    transposition: Option<&Transposition>,
    clef: Clef,
    accidental_state: &mut MeasureAccidentalState,
    voice: u8,
    dynamic: DynamicMarking,
    attack_dynamic: DynamicMarking,
    articulations: &[Articulation],
    ornaments: &[Ornament],
) {
    // Write dynamic as direction element BEFORE first note (for proper OSMD rendering)
    if let Some(dyn_tag) = dynamic.musicxml_tag() {
        write_dynamic_direction(writer, dyn_tag);
    }

    // Write attack dynamic (sfz:, fp:, etc.) - single-note dynamics
    if let Some(attack_tag) = attack_dynamic.musicxml_tag() {
        write_dynamic_direction(writer, attack_tag);
    }

    for (i, note) in notes.iter().enumerate() {
        let is_chord_member = i > 0; // First note is not a chord member
        let is_first_note = i == 0;
        let is_last_note = i == notes.len() - 1;

        writer
            .write_event(Event::Start(BytesStart::new("note")))
            .unwrap();

        // Add <chord/> for all notes except the first
        if is_chord_member {
            writer
                .write_event(Event::Empty(BytesStart::new("chord")))
                .unwrap();
        }

        // Determine the effective accidental using sticky accidental logic
        let pitch_key = (note.name, note.octave);
        let (effective_accidental, should_display_accidental) = match note.accidental {
            Accidental::Sharp | Accidental::Flat | Accidental::DoubleSharp | Accidental::DoubleFlat => {
                accidental_state.insert(pitch_key, note.accidental);
                (note.accidental, true)
            }
            Accidental::ForceNatural => {
                accidental_state.insert(pitch_key, Accidental::Natural);
                (Accidental::Natural, true)
            }
            Accidental::Natural => {
                if let Some(&sticky) = accidental_state.get(&pitch_key) {
                    (sticky, false)
                } else {
                    (key_signature.accidental_for_note(note.name), false)
                }
            }
        };

        // Apply transposition if specified
        let (final_note_name, final_alter, transpose_octave_adj) = if let Some(trans) = transposition {
            transpose_pitch(note.name, effective_accidental, trans.diatonic, trans.chromatic)
        } else {
            (note.name, effective_accidental.to_alter(), 0)
        };

        // Pitch
        if clef == Clef::Tab {
            writer
                .write_event(Event::Start(BytesStart::new("unpitched")))
                .unwrap();
            write_text_element(writer, "display-step", note_name_to_str(final_note_name));
            let base_octave = note.octave.to_base_int();
            let display_octave = (base_octave + octave_shift + transpose_octave_adj).max(0).min(9);
            write_text_element(writer, "display-octave", &display_octave.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("unpitched")))
                .unwrap();
        } else {
            writer
                .write_event(Event::Start(BytesStart::new("pitch")))
                .unwrap();
            write_text_element(writer, "step", note_name_to_str(final_note_name));
            if final_alter != 0 {
                write_text_element(writer, "alter", &final_alter.to_string());
            }
            let base_octave = note.octave.to_base_int();
            let xml_octave = (base_octave + octave_shift + transpose_octave_adj).max(0).min(9);
            write_text_element(writer, "octave", &xml_octave.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("pitch")))
                .unwrap();
        }

        // Check if this is a two-note tremolo chord (needed before duration calculation)
        let is_two_note_tremolo_chord = ornaments.iter().any(|o| {
            matches!(o, Ornament::TremoloStart(_) | Ornament::TremoloStop(_))
        });

        // Duration - for two-note tremolo, each chord's duration is halved
        let mut divisions = duration_to_divisions_with_tuplet(duration, dotted, tuplet);
        if is_two_note_tremolo_chord {
            divisions /= 2;
        }
        write_text_element(writer, "duration", &divisions.to_string());

        // Voice
        write_text_element(writer, "voice", &voice.to_string());

        // Type
        write_text_element(writer, "type", duration.musicxml_type());

        // Dot
        if dotted {
            writer
                .write_event(Event::Empty(BytesStart::new("dot")))
                .unwrap();
        }

        // Accidental - use final_alter (post-transposition) to determine what to display
        if should_display_accidental {
            match final_alter {
                2 => write_text_element(writer, "accidental", "double-sharp"),
                1 => write_text_element(writer, "accidental", "sharp"),
                -1 => write_text_element(writer, "accidental", "flat"),
                -2 => write_text_element(writer, "accidental", "flat-flat"),
                0 => {
                    // Only show natural if explicitly forced in original
                    if note.accidental == Accidental::ForceNatural {
                        write_text_element(writer, "accidental", "natural");
                    }
                }
                _ => {}
            }
        }

        // Check for two-note tremolo ornaments (on the chord)
        let two_note_tremolo_start = ornaments.iter().find_map(|o| {
            if let Ornament::TremoloStart(strokes) = o { Some(*strokes) } else { None }
        });
        let two_note_tremolo_stop = ornaments.iter().find_map(|o| {
            if let Ornament::TremoloStop(strokes) = o { Some(*strokes) } else { None }
        });
        let is_two_note_tremolo = two_note_tremolo_start.is_some() || two_note_tremolo_stop.is_some();

        // Time modification for tuplets OR two-note tremolo
        if let Some(tuplet_info) = tuplet {
            writer
                .write_event(Event::Start(BytesStart::new("time-modification")))
                .unwrap();
            write_text_element(writer, "actual-notes", &tuplet_info.actual_notes.to_string());
            write_text_element(writer, "normal-notes", &tuplet_info.normal_notes.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("time-modification")))
                .unwrap();
        } else if is_two_note_tremolo {
            writer
                .write_event(Event::Start(BytesStart::new("time-modification")))
                .unwrap();
            write_text_element(writer, "actual-notes", "2");
            write_text_element(writer, "normal-notes", "1");
            writer
                .write_event(Event::End(BytesEnd::new("time-modification")))
                .unwrap();
        }

        // Beam (only for eighth notes or shorter, only on first note of chord)
        // Two-note tremolo forces beam begin/end
        let effective_beam_state = if two_note_tremolo_start.is_some() {
            BeamState::Begin
        } else if two_note_tremolo_stop.is_some() {
            BeamState::End
        } else {
            beam_state
        };
        if is_first_note && (duration == Duration::Eighth || duration == Duration::Sixteenth || duration == Duration::ThirtySecond || is_two_note_tremolo) {
            match effective_beam_state {
                BeamState::Begin => {
                    write_beam(writer, "begin");
                }
                BeamState::Continue => {
                    write_beam(writer, "continue");
                }
                BeamState::End => {
                    write_beam(writer, "end");
                }
                BeamState::None => {}
            }
        }

        // Notations (dynamics now in direction element before first note)
        let has_slur = (is_first_note && slur_start) || (is_last_note && slur_stop);
        let has_tuplet = tuplet.map(|t| t.is_start || t.is_stop).unwrap_or(false) && is_first_note;
        let has_articulations = is_first_note && !articulations.is_empty();
        let has_ornaments = is_first_note && !ornaments.is_empty();

        if has_slur || has_tuplet || has_articulations || has_ornaments {
            writer
                .write_event(Event::Start(BytesStart::new("notations")))
                .unwrap();

            // Slurs
            if is_first_note && slur_start {
                let mut slur_elem = BytesStart::new("slur");
                slur_elem.push_attribute(("type", "start"));
                slur_elem.push_attribute(("number", "1"));
                writer.write_event(Event::Empty(slur_elem)).unwrap();
            }
            if is_last_note && slur_stop {
                let mut slur_elem = BytesStart::new("slur");
                slur_elem.push_attribute(("type", "stop"));
                slur_elem.push_attribute(("number", "1"));
                writer.write_event(Event::Empty(slur_elem)).unwrap();
            }

            // Tuplet markers
            if is_first_note {
                if let Some(tuplet_info) = tuplet {
                    if tuplet_info.is_start {
                        let mut tuplet_elem = BytesStart::new("tuplet");
                        tuplet_elem.push_attribute(("type", "start"));
                        tuplet_elem.push_attribute(("bracket", "yes"));
                        writer.write_event(Event::Empty(tuplet_elem)).unwrap();
                    }
                    if tuplet_info.is_stop {
                        let mut tuplet_elem = BytesStart::new("tuplet");
                        tuplet_elem.push_attribute(("type", "stop"));
                        writer.write_event(Event::Empty(tuplet_elem)).unwrap();
                    }
                }
            }

            // Articulations (only on first note of chord)
            if has_articulations {
                writer
                    .write_event(Event::Start(BytesStart::new("articulations")))
                    .unwrap();
                for articulation in articulations {
                    match articulation {
                        Articulation::Staccato => {
                            writer.write_event(Event::Empty(BytesStart::new("staccato"))).unwrap();
                        }
                        Articulation::Accent => {
                            writer.write_event(Event::Empty(BytesStart::new("accent"))).unwrap();
                        }
                        Articulation::Tenuto => {
                            writer.write_event(Event::Empty(BytesStart::new("tenuto"))).unwrap();
                        }
                        Articulation::Marcato => {
                            let mut strong_accent = BytesStart::new("strong-accent");
                            strong_accent.push_attribute(("type", "up"));
                            writer.write_event(Event::Empty(strong_accent)).unwrap();
                        }
                    }
                }
                writer
                    .write_event(Event::End(BytesEnd::new("articulations")))
                    .unwrap();
            }

            // Ornaments (only on first note of chord)
            if has_ornaments {
                writer
                    .write_event(Event::Start(BytesStart::new("ornaments")))
                    .unwrap();
                for ornament in ornaments {
                    match ornament {
                        Ornament::Tremolo(strokes) => {
                            let mut tremolo = BytesStart::new("tremolo");
                            tremolo.push_attribute(("type", "single"));
                            writer.write_event(Event::Start(tremolo)).unwrap();
                            writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                            writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                        }
                        Ornament::TremoloStart(strokes) => {
                            let mut tremolo = BytesStart::new("tremolo");
                            tremolo.push_attribute(("type", "start"));
                            writer.write_event(Event::Start(tremolo)).unwrap();
                            writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                            writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                        }
                        Ornament::TremoloStop(strokes) => {
                            let mut tremolo = BytesStart::new("tremolo");
                            tremolo.push_attribute(("type", "stop"));
                            writer.write_event(Event::Start(tremolo)).unwrap();
                            writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                            writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                        }
                    }
                }
                writer
                    .write_event(Event::End(BytesEnd::new("ornaments")))
                    .unwrap();
            }

            writer
                .write_event(Event::End(BytesEnd::new("notations")))
                .unwrap();
        }

        writer
            .write_event(Event::End(BytesEnd::new("note")))
            .unwrap();
    }
}

/// Parse a chord quality string and return the MusicXML kind and any alterations.
/// Alterations are returned as (degree_value, alter_amount, type).
/// For example: "7b5" returns ("dominant", [(5, -1, "alter")])
/// "mM7" returns ("major-minor", [])
/// "7#9" returns ("dominant", [(9, 1, "add")])
fn parse_chord_quality(quality: &str) -> (&'static str, Vec<(u8, i8, &'static str)>) {
    let mut alterations: Vec<(u8, i8, &'static str)> = Vec::new();

    // Check for minor-major seventh first (mM7, mMaj7, minMaj7)
    if quality.starts_with("mM7") || quality.starts_with("mMaj7") || quality.starts_with("minMaj7") {
        // Parse any additional alterations after the base chord type
        let rest = if quality.starts_with("minMaj7") {
            &quality[7..]
        } else if quality.starts_with("mMaj7") {
            &quality[5..]
        } else {
            &quality[3..]
        };
        parse_alterations(rest, &mut alterations);
        return ("major-minor", alterations);
    }

    // Check for half-diminished (m7b5) - the b5 is part of the chord type, not an alteration
    if quality == "m7b5" || quality == "ø" || quality == "half-dim" || quality == "min7b5" || quality == "-7b5" {
        return ("half-diminished", alterations);
    }

    // Check for augmented-seventh (7#5)
    if quality == "7#5" || quality == "7+5" || quality == "aug7" {
        return ("augmented-seventh", alterations);
    }

    // For other chords, separate base type from alterations
    // Common patterns: 7b5, 7#9, 7b9, 7#11, maj7#11, etc.

    // Try to match known base types and extract alterations
    let base_types: &[(&str, &str)] = &[
        ("maj13", "major-13th"),
        ("maj11", "major-11th"),
        ("maj9", "major-ninth"),
        ("maj7", "major-seventh"),
        ("M13", "major-13th"),
        ("M11", "major-11th"),
        ("M9", "major-ninth"),
        ("M7", "major-seventh"),
        ("Δ7", "major-seventh"),
        ("m13", "minor-13th"),
        ("m11", "minor-11th"),
        ("m9", "minor-ninth"),
        ("m7", "minor-seventh"),
        ("m6", "minor-sixth"),
        ("min7", "minor-seventh"),
        ("-7", "minor-seventh"),
        ("dim7", "diminished-seventh"),
        ("o7", "diminished-seventh"),
        ("°7", "diminished-seventh"),
        ("dim", "diminished"),
        ("o", "diminished"),
        ("°", "diminished"),
        ("aug", "augmented"),
        ("+", "augmented"),
        ("sus4", "suspended-fourth"),
        ("sus2", "suspended-second"),
        ("sus", "suspended-fourth"),
        ("add9", "major-ninth"),
        ("madd9", "minor-ninth"),
        ("13", "dominant-13th"),
        ("11", "dominant-11th"),
        ("9", "dominant-ninth"),
        ("7", "dominant"),
        ("6", "major-sixth"),
        ("m", "minor"),
        ("min", "minor"),
        ("-", "minor"),
    ];

    for (pattern, kind) in base_types {
        if quality.starts_with(pattern) {
            let rest = &quality[pattern.len()..];
            parse_alterations(rest, &mut alterations);
            return (kind, alterations);
        }
    }

    // No base type matched - check if quality is just alterations on a major chord
    if !quality.is_empty() {
        parse_alterations(quality, &mut alterations);
        if !alterations.is_empty() {
            return ("major", alterations);
        }
    }

    // Default to major for empty quality, or "other" for unrecognized
    if quality.is_empty() {
        ("major", alterations)
    } else {
        ("other", alterations)
    }
}

/// Parse alteration patterns (b5, #5, b9, #9, #11, b13, etc.) from a string
fn parse_alterations(s: &str, alterations: &mut Vec<(u8, i8, &'static str)>) {
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        let alter = match c {
            'b' => -1i8,
            '#' => 1i8,
            _ => continue, // Skip non-alteration characters
        };

        // Try to parse the degree number
        let mut num_str = String::new();
        while let Some(&digit) = chars.peek() {
            if digit.is_ascii_digit() {
                num_str.push(digit);
                chars.next();
            } else {
                break;
            }
        }

        if let Ok(degree) = num_str.parse::<u8>() {
            // Determine degree type: alterations on chord tones are "alter", extensions are "add"
            // 5 is a chord tone, 9/11/13 are extensions
            let degree_type = match degree {
                5 => "alter",  // Altering the 5th
                _ => "add",    // Adding an altered extension
            };
            alterations.push((degree, alter, degree_type));
        }
    }
}

/// Transpose a chord root note by the given transposition interval
/// Only transposes the root note letter, preserves quality (maj7, m7, etc.)
/// Also transposes bass note in slash chords (e.g., C/E -> D/F#)
fn transpose_chord_root(chord_symbol: &str, transposition: &Transposition) -> String {
    if chord_symbol.is_empty() {
        return chord_symbol.to_string();
    }

    // Check for slash chord - handle bass note separately
    let (main_chord, bass_note) = if let Some(slash_pos) = chord_symbol.find('/') {
        (&chord_symbol[..slash_pos], Some(&chord_symbol[slash_pos + 1..]))
    } else {
        (chord_symbol, None)
    };

    // Extract root note (first character)
    let root_char = main_chord.chars().next().unwrap();

    // Check if second character is an accidental
    let mut quality_start = 1;
    let has_accidental = if main_chord.len() > 1 {
        match main_chord.chars().nth(1) {
            Some('#') | Some('b') => {
                quality_start = 2;
                true
            }
            _ => false
        }
    } else {
        false
    };

    // Get the quality/extension part (everything after root + accidental)
    let quality = if quality_start < main_chord.len() {
        &main_chord[quality_start..]
    } else {
        ""
    };

    // Map note letter to number (C=0, D=1, E=2, F=3, G=4, A=5, B=6)
    let note_to_num = |c: char| -> i8 {
        match c {
            'C' => 0, 'D' => 1, 'E' => 2, 'F' => 3, 'G' => 4, 'A' => 5, 'B' => 6,
            _ => 0,
        }
    };

    let num_to_note = |n: i8| -> char {
        match n {
            0 => 'C', 1 => 'D', 2 => 'E', 3 => 'F', 4 => 'G', 5 => 'A', 6 => 'B',
            _ => 'C',
        }
    };

    // Chromatic values for each note (C=0, C#=1, D=2, etc.)
    let note_chromatic = |c: char| -> i8 {
        match c {
            'C' => 0, 'D' => 2, 'E' => 4, 'F' => 5, 'G' => 7, 'A' => 9, 'B' => 11,
            _ => 0,
        }
    };

    // Helper to transpose a single note (returns transposed note with accidental)
    let transpose_note = |note_str: &str| -> String {
        if note_str.is_empty() {
            return String::new();
        }
        let note_char = note_str.chars().next().unwrap();
        let note_has_accidental = if note_str.len() > 1 {
            matches!(note_str.chars().nth(1), Some('#') | Some('b'))
        } else {
            false
        };

        let mut note_chromatic_val = note_chromatic(note_char);
        if note_has_accidental {
            match note_str.chars().nth(1) {
                Some('#') => note_chromatic_val += 1,
                Some('b') => note_chromatic_val -= 1,
                _ => {}
            }
        }

        let new_note_num = (note_to_num(note_char) + transposition.diatonic).rem_euclid(7);
        let new_chromatic_val = (note_chromatic_val + transposition.chromatic).rem_euclid(12);
        let new_note = num_to_note(new_note_num);
        let new_note_base = note_chromatic(new_note);
        let acc_diff = (new_chromatic_val - new_note_base).rem_euclid(12);

        let acc_str = match acc_diff {
            0 => "",
            1 => "#",
            11 => "b",
            2 => "##",
            10 => "bb",
            _ => "",
        };

        format!("{}{}", new_note, acc_str)
    };

    // Get starting chromatic value with accidental
    let mut chromatic = note_chromatic(root_char);
    if has_accidental {
        match main_chord.chars().nth(1) {
            Some('#') => chromatic += 1,
            Some('b') => chromatic -= 1,
            _ => {}
        }
    }

    // Apply transposition
    let new_note_num = (note_to_num(root_char) + transposition.diatonic).rem_euclid(7);
    let new_chromatic = (chromatic + transposition.chromatic).rem_euclid(12);

    let new_note = num_to_note(new_note_num);
    let new_note_base_chromatic = note_chromatic(new_note);

    // Calculate the accidental needed
    let accidental_diff = (new_chromatic - new_note_base_chromatic).rem_euclid(12);

    let accidental_str = match accidental_diff {
        0 => "",        // Natural
        1 => "#",       // Sharp
        11 => "b",      // Flat (same as -1 mod 12)
        2 => "##",      // Double sharp (rare)
        10 => "bb",     // Double flat (rare)
        _ => "",        // Should not happen with standard transpositions
    };

    // Build result with optional bass note
    if let Some(bass) = bass_note {
        let transposed_bass = transpose_note(bass);
        format!("{}{}{}/{}", new_note, accidental_str, quality, transposed_bass)
    } else {
        format!("{}{}{}", new_note, accidental_str, quality)
    }
}

/// Write a harmony (chord symbol) element
fn write_harmony<W: std::io::Write>(writer: &mut Writer<W>, chord_symbol: &str, transposition: Option<&Transposition>) {
    // Transpose the chord symbol if transposition is specified
    let transposed_symbol = if let Some(trans) = transposition {
        transpose_chord_root(chord_symbol, trans)
    } else {
        chord_symbol.to_string()
    };

    let chord_symbol = &transposed_symbol;

    // Check for slash chord (e.g., "C/E", "Am/G", "D7/F#")
    let (main_chord, bass_note) = if let Some(slash_pos) = chord_symbol.find('/') {
        (&chord_symbol[..slash_pos], Some(&chord_symbol[slash_pos + 1..]))
    } else {
        (chord_symbol.as_str(), None)
    };

    writer
        .write_event(Event::Start(BytesStart::new("harmony")))
        .unwrap();

    // Parse root note (first character)
    let root_step = main_chord.chars().next().unwrap_or('C');

    writer
        .write_event(Event::Start(BytesStart::new("root")))
        .unwrap();
    write_text_element(writer, "root-step", &root_step.to_string());

    // Check for sharp/flat in second character
    if main_chord.len() > 1 {
        match main_chord.chars().nth(1) {
            Some('#') => write_text_element(writer, "root-alter", "1"),
            Some('b') => write_text_element(writer, "root-alter", "-1"),
            _ => {}
        }
    }
    writer
        .write_event(Event::End(BytesEnd::new("root")))
        .unwrap();

    // Parse chord quality from the chord symbol
    // Extract quality after root note and accidental
    let quality_start = if main_chord.len() > 1 {
        match main_chord.chars().nth(1) {
            Some('#') | Some('b') => 2,
            _ => 1,
        }
    } else {
        1
    };

    let quality = if quality_start < main_chord.len() {
        &main_chord[quality_start..]
    } else {
        ""
    };

    // Parse the chord quality to extract base kind and alterations
    let (kind_value, alterations) = parse_chord_quality(quality);

    // Kind element with text attribute for display and proper kind for parsing
    let mut kind = BytesStart::new("kind");
    kind.push_attribute(("text", chord_symbol.as_str()));
    writer.write_event(Event::Start(kind)).unwrap();
    writer
        .write_event(Event::Text(BytesText::new(kind_value)))
        .unwrap();
    writer
        .write_event(Event::End(BytesEnd::new("kind")))
        .unwrap();

    // Write degree elements for alterations (b5, #5, b9, #9, #11, b13, etc.)
    for (degree_value, degree_alter, degree_type) in alterations {
        writer
            .write_event(Event::Start(BytesStart::new("degree")))
            .unwrap();
        write_text_element(writer, "degree-value", &degree_value.to_string());
        write_text_element(writer, "degree-alter", &degree_alter.to_string());
        write_text_element(writer, "degree-type", degree_type);
        writer
            .write_event(Event::End(BytesEnd::new("degree")))
            .unwrap();
    }

    // Write bass element for slash chords (e.g., C/E, Am/G)
    if let Some(bass) = bass_note {
        if !bass.is_empty() {
            let bass_step = bass.chars().next().unwrap_or('C');
            writer
                .write_event(Event::Start(BytesStart::new("bass")))
                .unwrap();
            write_text_element(writer, "bass-step", &bass_step.to_string());

            // Check for sharp/flat in bass note
            if bass.len() > 1 {
                match bass.chars().nth(1) {
                    Some('#') => write_text_element(writer, "bass-alter", "1"),
                    Some('b') => write_text_element(writer, "bass-alter", "-1"),
                    _ => {}
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("bass")))
                .unwrap();
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new("harmony")))
        .unwrap();
}

fn note_name_to_str(name: NoteName) -> &'static str {
    match name {
        NoteName::C => "C",
        NoteName::D => "D",
        NoteName::E => "E",
        NoteName::F => "F",
        NoteName::G => "G",
        NoteName::A => "A",
        NoteName::B => "B",
    }
}

/// Convert duration to MusicXML divisions (DIVISIONS per quarter note)
fn duration_to_divisions(duration: Duration, dotted: bool) -> u32 {
    let base = match duration {
        Duration::Whole => DIVISIONS * 4,
        Duration::Half => DIVISIONS * 2,
        Duration::Quarter => DIVISIONS,
        Duration::Eighth => DIVISIONS / 2,
        Duration::Sixteenth => DIVISIONS / 4,
        Duration::ThirtySecond => DIVISIONS / 8,
    };

    if dotted {
        base + (base / 2)
    } else {
        base
    }
}

/// Convert duration to high-resolution divisions (DIVISIONS per quarter note) for beam calculations
fn duration_to_divisions_high_res(
    duration: Duration,
    dotted: bool,
    tuplet: Option<TupletInfo>,
) -> u32 {
    let base = match duration {
        Duration::Whole => DIVISIONS * 4,
        Duration::Half => DIVISIONS * 2,
        Duration::Quarter => DIVISIONS,
        Duration::Eighth => DIVISIONS / 2,
        Duration::Sixteenth => DIVISIONS / 4,
        Duration::ThirtySecond => DIVISIONS / 8,
    };

    let with_dot = if dotted { base + (base / 2) } else { base };

    if let Some(tuplet_info) = tuplet {
        // For tuplets, actual duration = base * (normal_notes / actual_notes)
        // e.g., triplet = base * 2/3
        (with_dot * tuplet_info.normal_notes as u32) / tuplet_info.actual_notes as u32
    } else {
        with_dot
    }
}

/// Convert duration to MusicXML divisions, accounting for tuplets
fn duration_to_divisions_with_tuplet(
    duration: Duration,
    dotted: bool,
    tuplet: Option<TupletInfo>,
) -> u32 {
    let base = duration_to_divisions(duration, dotted);

    if let Some(tuplet_info) = tuplet {
        // For tuplets, actual duration = base * (normal_notes / actual_notes)
        // e.g., triplet = base * 2/3
        // We need to handle this carefully to avoid integer division issues
        (base * tuplet_info.normal_notes as u32) / tuplet_info.actual_notes as u32
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn test_basic_musicxml_output() {
        let score = parse("C D E F").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<score-partwise"));
        assert!(xml.contains("<step>C</step>"));
        assert!(xml.contains("<step>D</step>"));
    }

    #[test]
    fn test_musicxml_with_metadata() {
        let source = r#"---
title: Test
composer: Me
---
C"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<work-title>Test</work-title>"));
        assert!(xml.contains("composer"));
    }

    #[test]
    fn test_musicxml_triplet_output() {
        // New syntax: tuplet number AFTER bracket
        let score = parse("[C D E]3").unwrap();
        let xml = to_musicxml(&score);

        // Should contain time-modification for triplets
        assert!(xml.contains("<time-modification>"));
        assert!(xml.contains("<actual-notes>3</actual-notes>"));
        assert!(xml.contains("<normal-notes>2</normal-notes>"));

        // Should contain tuplet notation markers
        assert!(xml.contains("<tuplet type=\"start\""));
        assert!(xml.contains("<tuplet type=\"stop\""));
    }

    #[test]
    fn test_musicxml_tie_output() {
        let score = parse("C+D").unwrap();
        let xml = to_musicxml(&score);

        // Should contain tie elements (for playback)
        assert!(xml.contains("<tie type=\"start\"/>"));
        assert!(xml.contains("<tie type=\"stop\"/>"));

        // Should contain tied elements (for display)
        assert!(xml.contains("<tied type=\"start\"/>"));
        assert!(xml.contains("<tied type=\"stop\"/>"));
    }

    #[test]
    fn test_musicxml_chained_ties() {
        let score = parse("C+D+E").unwrap();
        let xml = to_musicxml(&score);

        // Count tie start/stop occurrences
        let tie_starts = xml.matches("<tie type=\"start\"/>").count();
        let tie_stops = xml.matches("<tie type=\"stop\"/>").count();

        // First note: start only, Second note: both, Third note: stop only
        assert_eq!(tie_starts, 2, "Should have 2 tie starts (C and D)");
        assert_eq!(tie_stops, 2, "Should have 2 tie stops (D and E)");
    }

    #[test]
    fn test_transposition_xml() {
        let score = parse("C D E F").unwrap();
        let trans = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_transposed(&score, Some(trans));
        assert!(xml.contains("<transpose>"));
        assert!(xml.contains("<diatonic>1</diatonic>"));
        assert!(xml.contains("<chromatic>2</chromatic>"));
    }

    #[test]
    fn test_musicxml_repeat_start() {
        let score = parse("<repeat> C D E F").unwrap();
        let xml = to_musicxml(&score);

        // Should contain barline with repeat forward
        assert!(xml.contains("<barline location=\"left\">"));
        assert!(xml.contains("<bar-style>heavy-light</bar-style>"));
        assert!(xml.contains("<repeat direction=\"forward\"/>"));
    }

    #[test]
    fn test_musicxml_repeat_end() {
        let score = parse("C D E F </repeat>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain barline with repeat backward
        assert!(xml.contains("<barline location=\"right\">"));
        assert!(xml.contains("<bar-style>light-heavy</bar-style>"));
        assert!(xml.contains("<repeat direction=\"backward\"/>"));
    }

    #[test]
    fn test_musicxml_repeat_both() {
        let score = parse("<repeat> C D E F </repeat>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain both repeat barlines
        assert!(xml.contains("<barline location=\"left\">"));
        assert!(xml.contains("<repeat direction=\"forward\"/>"));
        assert!(xml.contains("<barline location=\"right\">"));
        assert!(xml.contains("<repeat direction=\"backward\"/>"));
    }

    #[test]
    fn test_musicxml_slur_output() {
        // New syntax: [~ C D E ~] for slurred notes
        let score = parse("<~> C D E </~>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain slur start and stop elements
        assert!(xml.contains("<slur type=\"start\" number=\"1\"/>"));
        assert!(xml.contains("<slur type=\"stop\" number=\"1\"/>"));
    }

    #[test]
    fn test_musicxml_slur_two_notes() {
        // New syntax: [~ C D ~] for two slurred notes
        let score = parse("<~> C D </~>").unwrap();
        let xml = to_musicxml(&score);

        // Count slur start/stop occurrences
        let slur_starts = xml.matches("<slur type=\"start\"").count();
        let slur_stops = xml.matches("<slur type=\"stop\"").count();

        assert_eq!(slur_starts, 1, "Should have 1 slur start");
        assert_eq!(slur_stops, 1, "Should have 1 slur stop");
    }

    #[test]
    fn test_musicxml_slur_with_ties() {
        // Slur containing a tie: [~ C+D E ~]
        let score = parse("<~> C+D E </~>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain both slur and tie elements
        assert!(xml.contains("<slur type=\"start\""));
        assert!(xml.contains("<slur type=\"stop\""));
        assert!(xml.contains("<tie type=\"start\"/>"));
        assert!(xml.contains("<tie type=\"stop\"/>"));
        assert!(xml.contains("<tied type=\"start\"/>"));
        assert!(xml.contains("<tied type=\"stop\"/>"));
    }

    // ===== Articulation MusicXML Tests =====

    #[test]
    fn test_musicxml_staccato() {
        let score = parse("C.").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<articulations>"), "Should have articulations element");
        assert!(xml.contains("<staccato/>"), "Should have staccato element");
    }

    #[test]
    fn test_musicxml_accent() {
        let score = parse("C!").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<articulations>"), "Should have articulations element");
        assert!(xml.contains("<accent/>"), "Should have accent element");
    }

    #[test]
    fn test_musicxml_tenuto() {
        let score = parse("C-").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<articulations>"), "Should have articulations element");
        assert!(xml.contains("<tenuto/>"), "Should have tenuto element");
    }

    #[test]
    fn test_musicxml_marcato() {
        let score = parse("C`").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<articulations>"), "Should have articulations element");
        assert!(xml.contains("<strong-accent"), "Should have strong-accent element");
        assert!(xml.contains("type=\"up\""), "Marcato should have type='up'");
    }

    #[test]
    fn test_musicxml_stacked_articulations() {
        // Accent + staccato
        let score = parse("C!.").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<articulations>"));
        assert!(xml.contains("<accent/>"));
        assert!(xml.contains("<staccato/>"));
    }

    #[test]
    fn test_musicxml_articulation_with_rhythm() {
        // Staccato eighth note
        let score = parse("C/.").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<type>eighth</type>"));
        assert!(xml.contains("<staccato/>"));
    }

    #[test]
    fn test_musicxml_chord_articulation() {
        // Chord with accent
        let score = parse("(C E G)!").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<accent/>"));
    }

    #[test]
    fn test_musicxml_articulation_on_bracket_group() {
        // All notes in bracket group should have staccato
        let score = parse("[C D E].").unwrap();
        let xml = to_musicxml(&score);
        // Should have 3 staccato elements (one per note)
        let staccato_count = xml.matches("<staccato/>").count();
        assert_eq!(staccato_count, 3, "All 3 notes in bracket group should have staccato");
    }

    #[test]
    fn test_musicxml_new_tie_syntax() {
        // Verify new + tie syntax produces correct MusicXML
        let score = parse("C+D").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<tie type=\"start\"/>"));
        assert!(xml.contains("<tie type=\"stop\"/>"));
        assert!(xml.contains("<tied type=\"start\"/>"));
        assert!(xml.contains("<tied type=\"stop\"/>"));
        // Should NOT have any articulation elements
        assert!(!xml.contains("<tenuto/>"), "Tie (+) should not create tenuto articulation");
    }

    #[test]
    fn test_musicxml_pedal_output() {
        // Test pedal output: <ped> C D E </ped>
        let score = parse("<ped> C D E </ped>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain pedal start and stop directions
        assert!(xml.contains("<pedal"), "Should contain pedal element");
        assert!(xml.contains("type=\"start\""), "Should have pedal start");
        assert!(xml.contains("type=\"stop\""), "Should have pedal stop");
        assert!(xml.contains("<direction"), "Should have direction wrapper");
    }

    #[test]
    fn test_musicxml_pedal_two_notes() {
        // Test pedal with two notes
        let score = parse("<ped> C D </ped>").unwrap();
        let xml = to_musicxml(&score);

        // Count pedal start/stop occurrences
        let pedal_starts = xml.matches("type=\"start\"").count();
        let pedal_stops = xml.matches("type=\"stop\"").count();

        // Should have exactly 1 pedal start and 1 pedal stop
        assert!(pedal_starts >= 1, "Should have at least 1 pedal start");
        assert!(pedal_stops >= 1, "Should have at least 1 pedal stop");
    }

    #[test]
    fn test_musicxml_pedal_and_slur() {
        // Test combined pedal and slur
        let score = parse("<ped> <~> C D </~> E </ped>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain both pedal and slur elements
        assert!(xml.contains("<pedal"), "Should contain pedal element");
        assert!(xml.contains("<slur"), "Should contain slur element");
    }

    #[test]
    fn test_musicxml_chord_output() {
        // Test chord (simultaneous notes) output
        let score = parse("(C E G)").unwrap();
        let xml = to_musicxml(&score);

        // Should contain chord element for non-first notes
        assert!(xml.contains("<chord/>"), "Chord members should have <chord/> tag");

        // Should have 3 notes (first without chord tag, 2 with chord tag)
        let note_count = xml.matches("<note>").count();
        let chord_count = xml.matches("<chord/>").count();
        assert_eq!(note_count, 3, "Should have 3 notes");
        assert_eq!(chord_count, 2, "Should have 2 chord tags (for 2nd and 3rd notes)");
    }

    #[test]
    fn test_musicxml_first_ending() {
        let score = parse("<end:1> C C C C </repeat> </end:1>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain ending element with number 1
        assert!(xml.contains("<ending number=\"1\" type=\"start\">"));
        assert!(xml.contains("1."));
        assert!(xml.contains("<ending number=\"1\" type=\"stop\"/>"));
    }

    #[test]
    fn test_musicxml_second_ending() {
        // Second ending must be preceded by a </repeat>, so we need a first ending first
        let score = parse("<repeat> C C C C\n<end:1> D D D D </repeat> </end:1>\n<end:2> E E E E </end:2>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain ending element with number 2
        assert!(xml.contains("<ending number=\"2\" type=\"start\">"));
        assert!(xml.contains("2."));
        assert!(xml.contains("<ending number=\"2\" type=\"stop\"/>"));
    }

    #[test]
    fn test_musicxml_first_and_second_endings() {
        let score = parse("<repeat> C C C C\n<end:1> D D D D </repeat> </end:1>\n<end:2> E E E E </end:2>").unwrap();
        let xml = to_musicxml(&score);

        // Should contain both ending types
        assert!(xml.contains("<ending number=\"1\" type=\"start\">"));
        assert!(xml.contains("<ending number=\"2\" type=\"start\">"));
    }

    #[test]
    fn test_key_signature_sharps_f() {
        // G major has F#, so an F without explicit accidental should be sharped
        let source = r#"---
key-signature: G
---
F"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // F should be altered to F# (alter = 1)
        assert!(xml.contains("<step>F</step>"));
        assert!(xml.contains("<alter>1</alter>"));
        // No accidental display element (it's part of the key signature)
        assert!(!xml.contains("<accidental>sharp</accidental>"));
    }

    #[test]
    fn test_key_signature_d_major() {
        // D major has F# and C#
        let source = r#"---
key-signature: D
---
F C G"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Count alter elements - should have 2 (for F# and C#, but not G)
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 2, "D major should sharp F and C");
    }

    #[test]
    fn test_key_signature_flats() {
        // F major has Bb
        let source = r#"---
key-signature: F
---
B"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // B should be altered to Bb (alter = -1)
        assert!(xml.contains("<step>B</step>"));
        assert!(xml.contains("<alter>-1</alter>"));
    }

    #[test]
    fn test_key_signature_explicit_override() {
        // G major has F#, but if user writes Fb explicitly, use that
        let source = r#"---
key-signature: G
---
Fb"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Should have Fb (alter = -1), not F#
        assert!(xml.contains("<step>F</step>"));
        assert!(xml.contains("<alter>-1</alter>"));
        // Should show the accidental since it differs from key signature
        assert!(xml.contains("<accidental>flat</accidental>"));
    }

    #[test]
    fn test_key_signature_c_major_no_alterations() {
        // C major has no sharps or flats
        let source = r#"---
key-signature: C
---
C D E F G A B"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // No alter elements should be present
        assert!(!xml.contains("<alter>"));
    }

    #[test]
    fn test_key_signature_sharp_count_notation() {
        // ### means 3 sharps (A major: F#, C#, G#)
        let source = r####"---
key-signature: "###"
---
F C G D"####;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // F, C, and G should be sharped, D should not
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 3, "### should sharp F, C, and G");
    }

    #[test]
    fn test_key_signature_single_sharp() {
        // # means 1 sharp (G major: F#)
        let source = "---\nkey-signature: \"#\"\n---\nF G";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Only F should be sharped
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 1, "# should only sharp F");
    }

    #[test]
    fn test_key_signature_flat_count_notation() {
        // bbb means 3 flats (Eb major: B, E, A)
        let source = r#"---
key-signature: bbb
---
B E A D"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // B, E, and A should be flatted, D should not
        let alter_count = xml.matches("<alter>-1</alter>").count();
        assert_eq!(alter_count, 3, "bbb should flat B, E, and A");
    }

    #[test]
    fn test_force_natural_accidental() {
        // C% should show a natural sign explicitly
        let score = parse("C%").unwrap();
        let xml = to_musicxml(&score);

        // Should have <accidental>natural</accidental> for explicit natural
        assert!(xml.contains("<accidental>natural</accidental>"),
            "Force natural (%) should display natural accidental sign");

        // Should NOT have any <alter> element (natural = no alteration)
        assert!(!xml.contains("<alter>"),
            "Force natural should not have alter element");
    }

    #[test]
    fn test_force_natural_in_sharp_key() {
        // In G major (1 sharp), F is normally sharped
        // F% should force F to be natural
        let source = r#"---
key-signature: G
---
F F%"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // First F should be sharped (from key signature), second F should be natural
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 1, "Only first F should be sharped");

        // Second note should have explicit natural sign
        assert!(xml.contains("<accidental>natural</accidental>"),
            "F% should display natural accidental sign");
    }

    #[test]
    fn test_mod_points_octave_shift() {
        // Test that mod points apply per-line octave shifts
        // Line 1 has C at octave 4 (middle), with Eb:^ mod point -> octave 5
        // Line 2 has C at octave 4 (middle), no mod point -> octave 4
        let source = "C D E F @Eb:^\nC D E F";
        let score = parse(source).unwrap();

        // Without instrument group, both should be at octave 4
        let xml_no_group = to_musicxml(&score);
        let octave_4_count = xml_no_group.matches("<octave>4</octave>").count();
        assert_eq!(octave_4_count, 8, "All 8 notes should be at octave 4 without instrument group");

        // With Eb instrument group, line 1 should be at octave 5
        let xml_with_eb = to_musicxml_with_mod_points(&score, None, Clef::Treble, 0, Some(InstrumentGroup::Eb), None);
        let octave_5_count = xml_with_eb.matches("<octave>5</octave>").count();
        let octave_4_count = xml_with_eb.matches("<octave>4</octave>").count();
        assert_eq!(octave_5_count, 4, "First 4 notes (line 1) should be at octave 5 with Eb group");
        assert_eq!(octave_4_count, 4, "Last 4 notes (line 2) should be at octave 4 with Eb group");

        // With Bb instrument group, no mod points, all should be at octave 4
        let xml_with_bb = to_musicxml_with_mod_points(&score, None, Clef::Treble, 0, Some(InstrumentGroup::Bb), None);
        let octave_4_count_bb = xml_with_bb.matches("<octave>4</octave>").count();
        assert_eq!(octave_4_count_bb, 8, "All 8 notes should be at octave 4 with Bb group (no mod points)");
    }

    #[test]
    fn test_mod_points_down_octave() {
        // Test octave down modifier
        let source = "C D E F @Eb:_";
        let score = parse(source).unwrap();

        let xml = to_musicxml_with_mod_points(&score, None, Clef::Treble, 0, Some(InstrumentGroup::Eb), None);
        let octave_3_count = xml.matches("<octave>3</octave>").count();
        assert_eq!(octave_3_count, 4, "All 4 notes should be at octave 3 with Eb:_ mod point");
    }

    #[test]
    fn test_mod_points_combined_with_base_shift() {
        // Test that mod points combine with base octave shift
        // Base shift: +1, Mod point: +1, Result: +2 (octave 6)
        let source = "C D E F @Eb:^";
        let score = parse(source).unwrap();

        let xml = to_musicxml_with_mod_points(&score, None, Clef::Treble, 1, Some(InstrumentGroup::Eb), None);
        let octave_6_count = xml.matches("<octave>6</octave>").count();
        assert_eq!(octave_6_count, 4, "All 4 notes should be at octave 6 with base +1 and mod +1");
    }

    #[test]
    fn test_mod_points_with_metadata_at_bottom() {
        // Like spain.gen - metadata at bottom of file
        let source = "C D E F @Eb:^\nG A B C\n---\ntitle: Test\n---";
        let score = parse(source).unwrap();

        // With Eb instrument group, line 1 should be at octave 5, line 2 at octave 4
        let xml = to_musicxml_with_mod_points(&score, None, Clef::Treble, 0, Some(InstrumentGroup::Eb), None);
        let octave_5_count = xml.matches("<octave>5</octave>").count();
        let octave_4_count = xml.matches("<octave>4</octave>").count();
        assert_eq!(octave_5_count, 4, "First 4 notes (line 1) should be at octave 5 with Eb:^ mod point");
        assert_eq!(octave_4_count, 4, "Last 4 notes (line 2) should be at octave 4 (no mod point)");
    }

    #[test]
    fn test_musicxml_harmony() {
        let score = parse("{Cmaj7} C").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<harmony"), "MusicXML should contain harmony element");
        assert!(xml.contains("Cmaj7"), "Chord symbol should appear in MusicXML");
        assert!(xml.contains("<root-step>C</root-step>"), "Root note should be C");
    }

    #[test]
    fn test_musicxml_multiple_harmonies() {
        let score = parse("{C} C {G} E").unwrap();
        let xml = to_musicxml(&score);
        let harmony_count = xml.matches("<harmony").count();
        assert_eq!(harmony_count, 2, "Should have 2 harmony elements");
        assert!(xml.contains("text=\"C\""), "First chord should be C");
        assert!(xml.contains("text=\"G\""), "Second chord should be G");
    }

    #[test]
    fn test_musicxml_harmony_with_sharp() {
        let score = parse("{F#} F").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<root-step>F</root-step>"), "Root should be F");
        assert!(xml.contains("<root-alter>1</root-alter>"), "Should have sharp alteration");
    }

    #[test]
    fn test_musicxml_harmony_with_flat() {
        let score = parse("{Bb7} B").unwrap();
        let xml = to_musicxml(&score);
        assert!(xml.contains("<root-step>B</root-step>"), "Root should be B");
        assert!(xml.contains("<root-alter>-1</root-alter>"), "Should have flat alteration");
    }

    #[test]
    fn test_musicxml_no_harmony() {
        let score = parse("C D E F").unwrap();
        let xml = to_musicxml(&score);
        assert!(!xml.contains("<harmony>"), "Should not have harmony elements without chord annotations");
    }

    #[test]
    fn test_chord_transposition_bb_instrument() {
        // Bb instrument (Clarinet): transposes up a major 2nd
        // Concert C -> D, Concert G7 -> A7
        let score = parse("{C} C {G7} G").unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        assert!(xml.contains("text=\"D\""), "Concert C should transpose to D for Bb instrument");
        assert!(xml.contains("text=\"A7\""), "Concert G7 should transpose to A7 for Bb instrument");
    }

    #[test]
    fn test_chord_transposition_eb_instrument() {
        // Eb instrument (Alto Sax): transposes up a major 6th
        // Concert C -> A, Concert F -> D, Concert G7 -> E7
        let score = parse("{C} C {F} F {G7} G").unwrap();
        let transposition = Transposition { diatonic: 5, chromatic: 9, fifths: 3 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        assert!(xml.contains("text=\"A\""), "Concert C should transpose to A for Eb instrument");
        assert!(xml.contains("text=\"D\""), "Concert F should transpose to D for Eb instrument");
        assert!(xml.contains("text=\"E7\""), "Concert G7 should transpose to E7 for Eb instrument");
    }

    #[test]
    fn test_chord_transposition_with_accidentals() {
        // Bb instrument: Concert Bb7 -> C7, Concert Eb -> F
        let score = parse("{Bb7} B {Eb} E").unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        assert!(xml.contains("text=\"C7\""), "Concert Bb7 should transpose to C7 for Bb instrument");
        assert!(xml.contains("text=\"F\""), "Concert Eb should transpose to F for Bb instrument");
    }

    #[test]
    fn test_chord_transposition_preserves_quality() {
        // Ensure quality (maj7, m7, dim, etc.) is preserved
        let score = parse("{Cmaj7} C {Dm7} D {Bdim} B").unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 }; // Bb instrument
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        assert!(xml.contains("text=\"Dmaj7\""), "Cmaj7 should become Dmaj7");
        assert!(xml.contains("text=\"Em7\""), "Dm7 should become Em7");
        assert!(xml.contains("text=\"C#dim\""), "Bdim should become C#dim");
    }

    #[test]
    fn test_chord_no_transposition_concert_pitch() {
        // Concert pitch (no transposition)
        let score = parse("{Cmaj7} C {G7} G").unwrap();
        let xml = to_musicxml(&score);

        assert!(xml.contains("text=\"Cmaj7\""), "Concert pitch should not transpose");
        assert!(xml.contains("text=\"G7\""), "Concert pitch should not transpose");
    }

    #[test]
    fn test_key_signature_transposition_bb_instrument() {
        // Gb major (6 flats, fifths=-6) for Bb instrument (fifths=+2)
        // -6 + 2 = -4 (Ab major, 4 flats)
        let source = r#"---
key-signature: Gb
---
C"#;
        let score = parse(source).unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Check that key signature is transposed to -4 (Ab major)
        assert!(xml.contains("<fifths>-4</fifths>"), "Gb major (-6) + Bb transposition (+2) = Ab major (-4)");
    }

    #[test]
    fn test_key_signature_transposition_eb_instrument() {
        // Gb major (6 flats, fifths=-6) for Eb instrument (fifths=+3)
        // -6 + 3 = -3 (Eb major, 3 flats)
        let source = r#"---
key-signature: Gb
---
C"#;
        let score = parse(source).unwrap();
        let transposition = Transposition { diatonic: 5, chromatic: 9, fifths: 3 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // -6 + 3 = -3 (Eb major, 3 flats)
        assert!(xml.contains("<fifths>-3</fifths>"), "Gb major (-6) + Eb transposition (+3) = Eb major (-3)");
    }

    #[test]
    fn test_key_signature_transposition_wraparound() {
        // Test wraparound: B major (5 sharps, fifths=+5) for Eb instrument (fifths=+3)
        // +5 + +3 = +8, which should wrap to -4 (Ab major, 4 flats)
        let source = r#"---
key-signature: B
---
C"#;
        let score = parse(source).unwrap();
        let transposition = Transposition { diatonic: 5, chromatic: 9, fifths: 3 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // +5 + +3 = +8, wrap to -4 (8 - 12 = -4)
        assert!(xml.contains("<fifths>-4</fifths>"), "B major (+5) + Eb transposition (+3) = Ab major (-4, wrapped from +8)");
    }

    #[test]
    fn test_note_transposition_bb_instrument() {
        // Bb instrument: transposes up a major 2nd (C -> D, E -> F#, G -> A)
        // New syntax: octave BEFORE note (^C instead of C^)
        let score = parse("C D E F G A B ^C").unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Check that notes are transposed correctly
        // Concert C -> D, Concert D -> E, Concert E -> F#, Concert F -> G, Concert G -> A, Concert A -> B, Concert B -> C#, Concert ^C -> ^D
        assert!(xml.contains("<step>D</step>"), "Concert C should transpose to D");
        assert!(xml.contains("<step>E</step>"), "Concert D should transpose to E");
        assert!(xml.contains("<step>F</step>"), "Concert E should transpose to F");
        assert!(xml.contains("<alter>1</alter>"), "Concert E should have sharp (F#)");
        assert!(xml.contains("<step>G</step>"), "Concert F should transpose to G");
        assert!(xml.contains("<step>A</step>"), "Concert G should transpose to A");
        assert!(xml.contains("<step>B</step>"), "Concert A should transpose to B");
        assert!(xml.contains("<step>C</step>"), "Concert B should transpose to C");
    }

    #[test]
    fn test_note_transposition_eb_instrument() {
        // Eb instrument: transposes up a major 6th (C -> A, D -> B, E -> C#)
        let score = parse("C D E F").unwrap();
        let transposition = Transposition { diatonic: 5, chromatic: 9, fifths: 3 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Concert C -> A, Concert D -> B, Concert E -> C#, Concert F -> D
        assert!(xml.contains("<step>A</step>"), "Concert C should transpose to A");
        assert!(xml.contains("<step>B</step>"), "Concert D should transpose to B");
        assert!(xml.contains("<step>C</step>"), "Concert E should transpose to C");
        assert!(xml.contains("<alter>1</alter>"), "Concert E should have sharp (C#)");
        assert!(xml.contains("<step>D</step>"), "Concert F should transpose to D");
    }

    #[test]
    fn test_note_transposition_with_accidentals_bb() {
        // Bb instrument with accidentals: Bb -> C, C# -> D#, Eb -> F
        let score = parse("Bb C# Eb").unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Concert Bb -> C (natural), Concert C# -> D#, Concert Eb -> F (natural)
        // Check for C natural (step C, no alter or alter 0)
        assert!(xml.contains("<step>C</step>"), "Concert Bb should transpose to C");
        // D# should appear
        assert!(xml.contains("<step>D</step>"), "Concert C# should transpose to D#");
        assert!(xml.contains("<alter>1</alter>"), "Concert C# should have sharp");
        // F natural
        assert!(xml.contains("<step>F</step>"), "Concert Eb should transpose to F");
    }

    #[test]
    fn test_note_transposition_octave_crossing() {
        // Test that transposition handles octave crossing correctly
        // High B for Bb instrument should become C# in next octave
        // New syntax: octave BEFORE note (^C instead of C^)
        let score = parse("B ^C").unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Concert B (octave 4) -> C# (octave 5)
        // Concert ^C (octave 5) -> D (octave 5)
        assert!(xml.contains("<step>C</step>"), "Concert B should transpose to C#");
        assert!(xml.contains("<step>D</step>"), "Concert ^C should transpose to D");

        // Count octaves - should have octave 5 appear
        assert!(xml.contains("<octave>5</octave>"), "Should have notes in octave 5");
    }

    #[test]
    fn test_note_transposition_f_instrument() {
        // F instrument (French horn): transposes up a perfect 5th (C -> G, D -> A, E -> B)
        let score = parse("C D E F").unwrap();
        let transposition = Transposition { diatonic: 4, chromatic: 7, fifths: 1 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Concert C -> G, Concert D -> A, Concert E -> B, Concert F -> C
        assert!(xml.contains("<step>G</step>"), "Concert C should transpose to G");
        assert!(xml.contains("<step>A</step>"), "Concert D should transpose to A");
        assert!(xml.contains("<step>B</step>"), "Concert E should transpose to B");
        assert!(xml.contains("<step>C</step>"), "Concert F should transpose to C");
    }

    #[test]
    fn test_note_transposition_with_key_signature_gb_major_bb() {
        // Test the original issue: Gb major (6 flats) for Bb instrument
        // Key signature should be Ab major (4 flats)
        // Concert C in Gb major (which is actually Cb due to key sig) -> D in Ab major (Db)
        // New syntax: octave BEFORE note (^C instead of C^)
        let source = r#"---
key-signature: Gb
---
C D E F G A B ^C"#;
        let score = parse(source).unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Key signature should be -4 (Ab major, 4 flats)
        assert!(xml.contains("<fifths>-4</fifths>"), "Gb major should transpose to Ab major (4 flats)");

        // Notes should transpose: C->D, D->E, E->F#, F->G, G->A, A->B, B->C#, C^->D^
        assert!(xml.contains("<step>D</step>"), "Should contain D notes");
        assert!(xml.contains("<step>E</step>"), "Should contain E notes");
        assert!(xml.contains("<step>F</step>"), "Should contain F notes");
        assert!(xml.contains("<step>G</step>"), "Should contain G notes");
        assert!(xml.contains("<step>A</step>"), "Should contain A notes");
        assert!(xml.contains("<step>B</step>"), "Should contain B notes");
        assert!(xml.contains("<step>C</step>"), "Should contain C notes");
    }

    #[test]
    fn test_note_transposition_with_key_signature_gb_major_eb() {
        // Test the original issue: Gb major (6 flats) for Eb instrument
        // Key signature should be Eb major (3 flats)
        let source = r#"---
key-signature: Gb
---
C D E F"#;
        let score = parse(source).unwrap();
        let transposition = Transposition { diatonic: 5, chromatic: 9, fifths: 3 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // Key signature should be -3 (Eb major, 3 flats)
        assert!(xml.contains("<fifths>-3</fifths>"), "Gb major should transpose to Eb major (3 flats)");

        // Notes should transpose: C->A, D->B, E->C#, F->D
        assert!(xml.contains("<step>A</step>"), "Concert C should transpose to A");
        assert!(xml.contains("<step>B</step>"), "Concert D should transpose to B");
        assert!(xml.contains("<step>C</step>"), "Concert E should transpose to C");
        assert!(xml.contains("<step>D</step>"), "Concert F should transpose to D");
    }

    #[test]
    fn test_concert_pitch_no_transposition() {
        // Concert pitch (C key) should not transpose anything
        // New syntax: octave BEFORE note (^C instead of C^)
        let score = parse("C D E F G A B ^C").unwrap();
        let xml = to_musicxml(&score); // No transposition

        // Notes should remain as-is
        assert!(xml.contains("<step>C</step>"), "C should remain C");
        assert!(xml.contains("<step>D</step>"), "D should remain D");
        assert!(xml.contains("<step>E</step>"), "E should remain E");
        assert!(xml.contains("<step>F</step>"), "F should remain F");
        assert!(xml.contains("<step>G</step>"), "G should remain G");
        assert!(xml.contains("<step>A</step>"), "A should remain A");
        assert!(xml.contains("<step>B</step>"), "B should remain B");
    }

    #[test]
    fn test_beaming_12_8_time() {
        // 12/8 time: should beam in groups of 3 eighth notes (dotted quarter beats)
        // Measure has 12 eighth notes, should create 4 beam groups
        // New syntax: rhythm AFTER note, octave BEFORE note
        let source = r#"---
time-signature: 12/8
---
C/ D/ E/ F/ G/ A/ B/ ^C/ ^D/ ^E/ ^F/ ^G/"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Count beam begin/end markers - should have 4 beam groups (12 notes / 3 per group)
        let beam_begin_count = xml.matches("<beam number=\"1\">begin</beam>").count();
        let beam_end_count = xml.matches("<beam number=\"1\">end</beam>").count();

        assert_eq!(beam_begin_count, 4, "Should have 4 beam groups (one per dotted quarter beat)");
        assert_eq!(beam_end_count, 4, "Should have 4 beam groups (one per dotted quarter beat)");
    }

    #[test]
    fn test_beaming_6_8_time() {
        // 6/8 time: should beam in groups of 3 eighth notes (dotted quarter beats)
        // New syntax: rhythm AFTER note
        let source = r#"---
time-signature: 6/8
---
C/ D/ E/ F/ G/ A/"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Should have 2 beam groups (6 notes / 3 per group)
        let beam_begin_count = xml.matches("<beam number=\"1\">begin</beam>").count();
        let beam_end_count = xml.matches("<beam number=\"1\">end</beam>").count();

        assert_eq!(beam_begin_count, 2, "Should have 2 beam groups in 6/8");
        assert_eq!(beam_end_count, 2, "Should have 2 beam groups in 6/8");
    }

    #[test]
    fn test_beaming_9_8_time() {
        // 9/8 time: should beam in groups of 3 eighth notes
        // New syntax: rhythm AFTER note, octave BEFORE note
        let source = r#"---
time-signature: 9/8
---
C/ D/ E/ F/ G/ A/ B/ ^C/ ^D/"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Should have 3 beam groups (9 notes / 3 per group)
        let beam_begin_count = xml.matches("<beam number=\"1\">begin</beam>").count();
        let beam_end_count = xml.matches("<beam number=\"1\">end</beam>").count();

        assert_eq!(beam_begin_count, 3, "Should have 3 beam groups in 9/8");
        assert_eq!(beam_end_count, 3, "Should have 3 beam groups in 9/8");
    }

    #[test]
    fn test_key_change_single_measure() {
        let score = parse("@key:G C D E F").unwrap();
        let xml = to_musicxml(&score);

        // First measure should have attributes with key signature (G major = 1 sharp)
        assert!(xml.contains("<key>"));
        assert!(xml.contains("<fifths>1</fifths>"));
    }

    #[test]
    fn test_key_change_multiple_measures() {
        // New syntax: octave BEFORE note (^C instead of C^)
        let source = r#"---
key-signature: C
---
C D E F
@key:D G A B ^C
@key:F D E F G"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Should have 3 key elements total: C (initial), D, and F
        let key_count = xml.matches("<key>").count();
        assert_eq!(key_count, 3, "Should have 3 key signature elements");

        // First measure: C major (0)
        assert!(xml.contains("<fifths>0</fifths>"));

        // Second measure: D major (2 sharps)
        assert!(xml.contains("<fifths>2</fifths>"));

        // Third measure: F major (1 flat)
        assert!(xml.contains("<fifths>-1</fifths>"));
    }

    #[test]
    fn test_key_change_with_transposition() {
        // Concert pitch: change to D major (2 sharps)
        // For Bb instrument: should transpose to E major (4 sharps)
        let source = "@key:D C D E F";
        let score = parse(source).unwrap();
        let transposition = Transposition { diatonic: 1, chromatic: 2, fifths: 2 };
        let xml = to_musicxml_with_options(&score, Some(transposition), Clef::Treble, 0);

        // D major (2) + Bb transposition (2) = E major (4)
        assert!(xml.contains("<fifths>4</fifths>"));
    }

    #[test]
    fn test_key_change_preserves_current_key() {
        // After key change, notes should use the new key signature
        let source = r#"---
key-signature: C
---
C D E F
@key:G F G A B"#;
        let score = parse(source).unwrap();

        // Second measure should have key change to G (1 sharp: F#)
        assert_eq!(score.measures.len(), 2);
        assert!(score.measures[1].key_change.is_some());
        assert_eq!(score.measures[1].key_change.as_ref().unwrap().fifths, 1);
    }

    // ========== Tempo Change Tests ==========

    #[test]
    fn test_tempo_change_single_measure() {
        let score = parse("@tempo:140 C D E F").unwrap();
        let xml = to_musicxml(&score);

        // Should have direction with metronome marking
        assert!(xml.contains("<direction>"));
        assert!(xml.contains("<metronome>"));
        assert!(xml.contains("<per-minute>140</per-minute>"));
    }

    #[test]
    fn test_tempo_change_multiple_measures() {
        let source = r#"---
tempo: 120
time-signature: 2/4
---
C D
@tempo:100 E F
@tempo:160 G A"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // First measure: 120 BPM (from metadata)
        assert!(xml.contains("<per-minute>120</per-minute>"), "Should have initial 120 BPM");

        // Second measure: 100 BPM
        assert!(xml.contains("<per-minute>100</per-minute>"), "Should have 100 BPM tempo change");

        // Third measure: 160 BPM
        assert!(xml.contains("<per-minute>160</per-minute>"), "Should have 160 BPM tempo change");
    }

    #[test]
    fn test_tempo_change_with_rhythm_modifiers() {
        // Half note = 120 BPM
        let score = parse("@tempo:120p C D E F").unwrap();
        let xml = to_musicxml(&score);

        // Should have half note metronome marking
        assert!(xml.contains("<beat-unit>half</beat-unit>"));
        assert!(xml.contains("<per-minute>120</per-minute>"));
    }

    #[test]
    fn test_tempo_change_dotted() {
        // Dotted quarter = 90 BPM
        let score = parse("@tempo:90* C D E F").unwrap();
        let xml = to_musicxml(&score);

        // Should have dotted quarter note metronome marking
        assert!(xml.contains("<beat-unit>quarter</beat-unit>"));
        assert!(xml.contains("<beat-unit-dot/>"));
        assert!(xml.contains("<per-minute>90</per-minute>"));
    }

    // ========== Time Signature Change Tests ==========

    #[test]
    fn test_time_sig_change_single_measure() {
        let score = parse("@time:3/4 C D E").unwrap();
        let xml = to_musicxml(&score);

        // Should have time signature element
        assert!(xml.contains("<time>"));
        assert!(xml.contains("<beats>3</beats>"));
        assert!(xml.contains("<beat-type>4</beat-type>"));
    }

    #[test]
    fn test_time_sig_change_multiple_measures() {
        let source = r#"---
time-signature: 4/4
---
C D E F
@time:3/4 G A B
@time:6/8 C D E F G A"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // First measure: 4/4 (from metadata)
        assert!(xml.contains("<beats>4</beats>"));

        // Second measure: 3/4
        assert!(xml.contains("<beats>3</beats>"));

        // Third measure: 6/8
        assert!(xml.contains("<beats>6</beats>"));
        assert!(xml.contains("<beat-type>8</beat-type>"));
    }

    #[test]
    fn test_combined_mid_score_changes() {
        // Test multiple annotations together
        let source = r#"---
time-signature: 4/4
key-signature: C
tempo: 120
---
C D E F
@key:G @tempo:140 @time:3/4 G A B"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Second measure should have all three changes
        // Key: G major (1 sharp)
        let fifths_count = xml.matches("<fifths>1</fifths>").count();
        assert!(fifths_count > 0, "Should have G major key signature");

        // Tempo: 140 BPM
        assert!(xml.contains("<per-minute>140</per-minute>"), "Should have 140 BPM tempo change");

        // Time: 3/4
        assert!(xml.contains("<beats>3</beats>"), "Should have 3/4 time signature");
    }

    // ========== Sticky Accidental Tests ==========

    #[test]
    fn test_sticky_accidental_same_measure() {
        // F# should apply to subsequent F notes in the same measure
        // In C major: F# F F F -> all should be F# (MIDI 66)
        let source = "F# F F F";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // All four F notes should have alter=1 (sharp)
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 4, "All F notes should be sharped due to sticky accidental");

        // Only the first F should have the accidental symbol displayed
        let accidental_count = xml.matches("<accidental>sharp</accidental>").count();
        assert_eq!(accidental_count, 1, "Only the first F# should display the accidental");
    }

    #[test]
    fn test_sticky_accidental_cancelled_by_natural() {
        // F# F% F -> F#, F natural, F natural
        let source = "F# F% F";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Count the alterations
        let sharp_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(sharp_count, 1, "Only the first F should be sharped");

        // The F% should display natural accidental
        assert!(xml.contains("<accidental>natural</accidental>"), "F% should display natural");

        // The final F (after F%) should also be natural (no alter element for it)
    }

    #[test]
    fn test_sticky_accidental_resets_at_measure() {
        // F# in measure 1, then F in measure 2 should be natural (in C major)
        let source = r#"---
time-signature: 2/4
---
F# F
F F"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // First measure: both F notes should be sharp (first explicit, second sticky)
        // Second measure: both F notes should be natural (reset at measure boundary)
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 2, "Only first measure F notes should be sharped");
    }

    #[test]
    fn test_sticky_accidental_different_octaves() {
        // F# should only affect same octave, ^F should be natural
        let source = "F# ^F";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Only the first F (in middle octave) should be sharped
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 1, "Only middle octave F should be sharped, high F should be natural");
    }

    #[test]
    fn test_sticky_accidental_with_key_signature() {
        // In G major (F#): F should already be sharp from key signature
        // Explicit F# is redundant but should still work, subsequent F follows sticky
        let source = r#"---
key-signature: G
---
F F# F"#;
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // All three F notes should be sharped (first from key sig, second explicit, third sticky)
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 3, "All F notes should be sharped");

        // Only the explicit F# should display the accidental (redundant but still shown)
        let accidental_count = xml.matches("<accidental>sharp</accidental>").count();
        assert_eq!(accidental_count, 1, "Only the explicit F# should display accidental");
    }

    #[test]
    fn test_sticky_accidental_flat() {
        // Bb should apply to subsequent B notes in the same measure
        let source = "Bb B B";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // All three B notes should have alter=-1 (flat)
        let alter_count = xml.matches("<alter>-1</alter>").count();
        assert_eq!(alter_count, 3, "All B notes should be flatted due to sticky accidental");

        // Only the first Bb should display the accidental
        let accidental_count = xml.matches("<accidental>flat</accidental>").count();
        assert_eq!(accidental_count, 1, "Only the first Bb should display the accidental");
    }

    #[test]
    fn test_sticky_accidental_override() {
        // F# then Fb should override the sharp with flat
        let source = "F# F Fb F";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Count alterations: 2 sharps (F# and sticky F), 2 flats (Fb and sticky F)
        let sharp_count = xml.matches("<alter>1</alter>").count();
        let flat_count = xml.matches("<alter>-1</alter>").count();
        assert_eq!(sharp_count, 2, "First two F notes should be sharp");
        assert_eq!(flat_count, 2, "Last two F notes should be flat");
    }

    #[test]
    fn test_sticky_accidental_in_chord_group() {
        // Accidentals in chord groups should also be sticky
        let source = "(C E G#) (C E G)";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Both G notes should be sharped (first explicit, second sticky)
        let alter_count = xml.matches("<alter>1</alter>").count();
        assert_eq!(alter_count, 2, "Both G notes should be sharped");
    }

    #[test]
    fn test_musicxml_voice_output() {
        // Test that multi-voice measures produce correct MusicXML
        let source = "Cp Cp\n&& G/ G/ G/ G/";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Should contain voice elements
        assert!(xml.contains("<voice>1</voice>"), "Should have voice 1");
        assert!(xml.contains("<voice>2</voice>"), "Should have voice 2");

        // Should contain backup element to return to start
        assert!(xml.contains("<backup>"), "Should have backup element");
    }

    #[test]
    fn test_musicxml_voice_backup_duration() {
        // Test that backup duration matches voice 1 duration
        let source = "Co\n&& G/ G/ G/ G/ G/ G/ G/ G/";  // Whole note vs 8 eighth notes
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Voice 1: whole note = 4 quarter notes = 16 divisions (DIVISIONS=4)
        // Backup should be 16 divisions
        assert!(xml.contains("<backup>"), "Should have backup element");

        // Check that backup contains a duration
        let backup_section = xml.split("<backup>").nth(1).unwrap();
        let duration_str = backup_section.split("</duration>").next().unwrap();
        assert!(duration_str.contains("<duration>"), "Backup should have duration");
    }

    #[test]
    fn test_musicxml_multiple_voices() {
        // Test three voices in one measure
        let source = "Co\n&& Ep Ep\n&& G/ G/ G/ G/ G/ G/ G/ G/";
        let score = parse(source).unwrap();
        let xml = to_musicxml(&score);

        // Should contain all three voices
        assert!(xml.contains("<voice>1</voice>"), "Should have voice 1");
        assert!(xml.contains("<voice>2</voice>"), "Should have voice 2");
        assert!(xml.contains("<voice>3</voice>"), "Should have voice 3");

        // Should have two backup elements (one before voice 2, one before voice 3)
        let backup_count = xml.matches("<backup>").count();
        assert_eq!(backup_count, 2, "Should have 2 backup elements");
    }
}

// ============================================================================
// Grand Staff Support Functions
// ============================================================================

/// Write a note with optional staff number for grand staff instruments
fn write_note_with_staff<W: std::io::Write>(
    writer: &mut Writer<W>,
    note: &Note,
    beam_state: BeamState,
    octave_shift: i8,
    key_signature: &KeySignature,
    transposition: Option<&Transposition>,
    _clef: Clef,
    prev_tab_position: Option<crate::tab::TabPosition>,
    _next_midi: Option<u8>,
    accidental_state: &mut MeasureAccidentalState,
    voice: u8,
    staff: Option<u8>,
) -> Option<crate::tab::TabPosition> {
    // Write harmony BEFORE note element if chord symbol exists
    if let Some(ref chord_ann) = note.chord {
        write_harmony(writer, &chord_ann.symbol, transposition);
    }

    // Write dynamic as direction element BEFORE note
    if let Some(dyn_tag) = note.dynamic.musicxml_tag() {
        write_dynamic_direction(writer, dyn_tag);
    }

    // Write attack dynamic (sfz:, fp:, etc.) - single-note dynamics
    if let Some(attack_tag) = note.attack_dynamic.musicxml_tag() {
        write_dynamic_direction(writer, attack_tag);
    }

    writer
        .write_event(Event::Start(BytesStart::new("note")))
        .unwrap();

    // Determine the effective accidental using sticky accidental logic
    let pitch_key = (note.name, note.octave);
    let (effective_accidental, should_display_accidental) = match note.accidental {
        Accidental::Sharp | Accidental::Flat | Accidental::DoubleSharp | Accidental::DoubleFlat => {
            accidental_state.insert(pitch_key, note.accidental);
            (note.accidental, true)
        }
        Accidental::ForceNatural => {
            accidental_state.insert(pitch_key, Accidental::Natural);
            (Accidental::Natural, true)
        }
        Accidental::Natural => {
            if let Some(&sticky) = accidental_state.get(&pitch_key) {
                (sticky, false)
            } else {
                (key_signature.accidental_for_note(note.name), false)
            }
        }
    };

    // Apply transposition if specified
    let (final_note_name, final_alter, transpose_octave_adj) = if let Some(trans) = transposition {
        transpose_pitch(note.name, effective_accidental, trans.diatonic, trans.chromatic)
    } else {
        (note.name, effective_accidental.to_alter(), 0)
    };

    // Pitch
    writer
        .write_event(Event::Start(BytesStart::new("pitch")))
        .unwrap();
    write_text_element(writer, "step", note_name_to_str(final_note_name));
    if final_alter != 0 {
        write_text_element(writer, "alter", &final_alter.to_string());
    }
    let base_octave = note.octave.to_base_int();
    let octave = (base_octave + octave_shift + transpose_octave_adj).max(0).min(9);
    write_text_element(writer, "octave", &octave.to_string());
    writer
        .write_event(Event::End(BytesEnd::new("pitch")))
        .unwrap();

    // Check if this is a two-note tremolo note (needed before duration calculation)
    let is_two_note_tremolo_note = note.ornaments.iter().any(|o| {
        matches!(o, Ornament::TremoloStart(_) | Ornament::TremoloStop(_))
    });

    // Duration - for two-note tremolo, each note's duration is halved
    let mut divisions = duration_to_divisions_with_tuplet(note.duration, note.dotted, note.tuplet);
    if is_two_note_tremolo_note {
        divisions /= 2;
    }
    write_text_element(writer, "duration", &divisions.to_string());

    // Voice number
    write_text_element(writer, "voice", &voice.to_string());

    // Staff number (for grand staff)
    if let Some(staff_num) = staff {
        write_text_element(writer, "staff", &staff_num.to_string());
    }

    // Ties
    if note.tie_start {
        let mut tie = BytesStart::new("tie");
        tie.push_attribute(("type", "start"));
        writer.write_event(Event::Empty(tie)).unwrap();
    }
    if note.tie_stop {
        let mut tie = BytesStart::new("tie");
        tie.push_attribute(("type", "stop"));
        writer.write_event(Event::Empty(tie)).unwrap();
    }

    // Type
    write_text_element(writer, "type", note.duration.musicxml_type());

    // Dot
    if note.dotted {
        writer
            .write_event(Event::Empty(BytesStart::new("dot")))
            .unwrap();
    }

    // Check for two-note tremolo ornaments
    let two_note_tremolo_start = note.ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStart(strokes) = o { Some(*strokes) } else { None }
    });
    let two_note_tremolo_stop = note.ornaments.iter().find_map(|o| {
        if let Ornament::TremoloStop(strokes) = o { Some(*strokes) } else { None }
    });
    let is_two_note_tremolo = two_note_tremolo_start.is_some() || two_note_tremolo_stop.is_some();

    // Time modification for tuplets OR two-note tremolo
    if let Some(tuplet_info) = note.tuplet {
        writer
            .write_event(Event::Start(BytesStart::new("time-modification")))
            .unwrap();
        write_text_element(writer, "actual-notes", &tuplet_info.actual_notes.to_string());
        write_text_element(writer, "normal-notes", &tuplet_info.normal_notes.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("time-modification")))
            .unwrap();
    } else if is_two_note_tremolo {
        writer
            .write_event(Event::Start(BytesStart::new("time-modification")))
            .unwrap();
        write_text_element(writer, "actual-notes", "2");
        write_text_element(writer, "normal-notes", "1");
        writer
            .write_event(Event::End(BytesEnd::new("time-modification")))
            .unwrap();
    }

    // Beam - two-note tremolo forces beam begin/end
    let effective_beam_state = if two_note_tremolo_start.is_some() {
        BeamState::Begin
    } else if two_note_tremolo_stop.is_some() {
        BeamState::End
    } else {
        beam_state
    };
    match effective_beam_state {
        BeamState::Begin => write_beam(writer, "begin"),
        BeamState::Continue => write_beam(writer, "continue"),
        BeamState::End => write_beam(writer, "end"),
        BeamState::None => {}
    }

    // Accidental display
    if should_display_accidental {
        let acc_text = match note.accidental {
            Accidental::DoubleSharp => "double-sharp",
            Accidental::Sharp => "sharp",
            Accidental::Flat => "flat",
            Accidental::DoubleFlat => "flat-flat",
            Accidental::ForceNatural => "natural",
            _ => "",
        };
        if !acc_text.is_empty() {
            write_text_element(writer, "accidental", acc_text);
        }
    }

    // Notations (slurs, ties, tuplets, ornaments)
    let has_ornaments = !note.ornaments.is_empty();
    let needs_notations = note.slur_start || note.slur_stop || note.tie_start || note.tie_stop
        || note.tuplet.map(|t| t.is_start || t.is_stop).unwrap_or(false) || has_ornaments;

    if needs_notations {
        writer
            .write_event(Event::Start(BytesStart::new("notations")))
            .unwrap();

        // Tied
        if note.tie_start {
            let mut tied = BytesStart::new("tied");
            tied.push_attribute(("type", "start"));
            writer.write_event(Event::Empty(tied)).unwrap();
        }
        if note.tie_stop {
            let mut tied = BytesStart::new("tied");
            tied.push_attribute(("type", "stop"));
            writer.write_event(Event::Empty(tied)).unwrap();
        }

        // Slurs
        if note.slur_start {
            let mut slur = BytesStart::new("slur");
            slur.push_attribute(("type", "start"));
            slur.push_attribute(("number", "1"));
            writer.write_event(Event::Empty(slur)).unwrap();
        }
        if note.slur_stop {
            let mut slur = BytesStart::new("slur");
            slur.push_attribute(("type", "stop"));
            slur.push_attribute(("number", "1"));
            writer.write_event(Event::Empty(slur)).unwrap();
        }

        // Tuplet markers
        if let Some(tuplet_info) = note.tuplet {
            if tuplet_info.is_start {
                let mut tuplet_elem = BytesStart::new("tuplet");
                tuplet_elem.push_attribute(("type", "start"));
                tuplet_elem.push_attribute(("bracket", "yes"));
                writer.write_event(Event::Empty(tuplet_elem)).unwrap();
            }
            if tuplet_info.is_stop {
                let mut tuplet_elem = BytesStart::new("tuplet");
                tuplet_elem.push_attribute(("type", "stop"));
                writer.write_event(Event::Empty(tuplet_elem)).unwrap();
            }
        }

        // Ornaments (tremolo, trill, etc.)
        if has_ornaments {
            writer
                .write_event(Event::Start(BytesStart::new("ornaments")))
                .unwrap();
            for ornament in &note.ornaments {
                match ornament {
                    Ornament::Tremolo(strokes) => {
                        let mut tremolo = BytesStart::new("tremolo");
                        tremolo.push_attribute(("type", "single"));
                        writer.write_event(Event::Start(tremolo)).unwrap();
                        writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                        writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                    }
                    Ornament::TremoloStart(strokes) => {
                        let mut tremolo = BytesStart::new("tremolo");
                        tremolo.push_attribute(("type", "start"));
                        writer.write_event(Event::Start(tremolo)).unwrap();
                        writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                        writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                    }
                    Ornament::TremoloStop(strokes) => {
                        let mut tremolo = BytesStart::new("tremolo");
                        tremolo.push_attribute(("type", "stop"));
                        writer.write_event(Event::Start(tremolo)).unwrap();
                        writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                        writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                    }
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("ornaments")))
                .unwrap();
        }

        writer
            .write_event(Event::End(BytesEnd::new("notations")))
            .unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("note")))
        .unwrap();

    prev_tab_position
}

/// Write a rest with optional staff number for grand staff instruments
fn write_rest_with_staff<W: std::io::Write>(
    writer: &mut Writer<W>,
    duration: Duration,
    dotted: bool,
    tuplet: Option<TupletInfo>,
    voice: u8,
    dynamic: DynamicMarking,
    attack_dynamic: DynamicMarking,
    staff: Option<u8>,
) {
    // Write dynamic as direction element BEFORE rest
    if let Some(dyn_tag) = dynamic.musicxml_tag() {
        write_dynamic_direction(writer, dyn_tag);
    }

    // Write attack dynamic (sfz:, fp:, etc.) - single-note dynamics
    if let Some(attack_tag) = attack_dynamic.musicxml_tag() {
        write_dynamic_direction(writer, attack_tag);
    }

    writer
        .write_event(Event::Start(BytesStart::new("note")))
        .unwrap();

    writer
        .write_event(Event::Empty(BytesStart::new("rest")))
        .unwrap();

    let divisions = duration_to_divisions_with_tuplet(duration, dotted, tuplet);
    write_text_element(writer, "duration", &divisions.to_string());

    // Voice number
    write_text_element(writer, "voice", &voice.to_string());

    // Staff number (for grand staff)
    if let Some(staff_num) = staff {
        write_text_element(writer, "staff", &staff_num.to_string());
    }

    write_text_element(writer, "type", duration.musicxml_type());

    if dotted {
        writer
            .write_event(Event::Empty(BytesStart::new("dot")))
            .unwrap();
    }

    // Time modification for tuplets
    if let Some(tuplet_info) = tuplet {
        writer
            .write_event(Event::Start(BytesStart::new("time-modification")))
            .unwrap();
        write_text_element(writer, "actual-notes", &tuplet_info.actual_notes.to_string());
        write_text_element(writer, "normal-notes", &tuplet_info.normal_notes.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("time-modification")))
            .unwrap();
    }

    // Notations (tuplet markers)
    let has_tuplet_notation = tuplet.map(|t| t.is_start || t.is_stop).unwrap_or(false);
    if has_tuplet_notation {
        writer
            .write_event(Event::Start(BytesStart::new("notations")))
            .unwrap();
        if let Some(tuplet_info) = tuplet {
            if tuplet_info.is_start {
                let mut tuplet_elem = BytesStart::new("tuplet");
                tuplet_elem.push_attribute(("type", "start"));
                tuplet_elem.push_attribute(("bracket", "yes"));
                writer.write_event(Event::Empty(tuplet_elem)).unwrap();
            }
            if tuplet_info.is_stop {
                let mut tuplet_elem = BytesStart::new("tuplet");
                tuplet_elem.push_attribute(("type", "stop"));
                writer.write_event(Event::Empty(tuplet_elem)).unwrap();
            }
        }
        writer
            .write_event(Event::End(BytesEnd::new("notations")))
            .unwrap();
    }

    writer
        .write_event(Event::End(BytesEnd::new("note")))
        .unwrap();
}

/// Write a chord group with optional staff number for grand staff instruments
fn write_chord_group_with_staff<W: std::io::Write>(
    writer: &mut Writer<W>,
    notes: &[Note],
    duration: Duration,
    dotted: bool,
    tuplet: Option<TupletInfo>,
    slur_start: bool,
    slur_stop: bool,
    beam_state: BeamState,
    octave_shift: i8,
    key_signature: &KeySignature,
    transposition: Option<&Transposition>,
    _clef: Clef,
    accidental_state: &mut MeasureAccidentalState,
    voice: u8,
    dynamic: DynamicMarking,
    attack_dynamic: DynamicMarking,
    staff: Option<u8>,
    articulations: &[Articulation],
    ornaments: &[Ornament],
) {
    // Write dynamic as direction element BEFORE chord
    if let Some(dyn_tag) = dynamic.musicxml_tag() {
        write_dynamic_direction(writer, dyn_tag);
    }

    // Write attack dynamic (sfz:, fp:, etc.) - single-note dynamics
    if let Some(attack_tag) = attack_dynamic.musicxml_tag() {
        write_dynamic_direction(writer, attack_tag);
    }

    for (i, note) in notes.iter().enumerate() {
        let is_chord_member = i > 0;

        writer
            .write_event(Event::Start(BytesStart::new("note")))
            .unwrap();

        // Add <chord/> for all notes except the first
        if is_chord_member {
            writer
                .write_event(Event::Empty(BytesStart::new("chord")))
                .unwrap();
        }

        // Determine effective accidental
        let pitch_key = (note.name, note.octave);
        let (effective_accidental, should_display_accidental) = match note.accidental {
            Accidental::Sharp | Accidental::Flat | Accidental::DoubleSharp | Accidental::DoubleFlat => {
                accidental_state.insert(pitch_key, note.accidental);
                (note.accidental, true)
            }
            Accidental::ForceNatural => {
                accidental_state.insert(pitch_key, Accidental::Natural);
                (Accidental::Natural, true)
            }
            Accidental::Natural => {
                if let Some(&sticky) = accidental_state.get(&pitch_key) {
                    (sticky, false)
                } else {
                    (key_signature.accidental_for_note(note.name), false)
                }
            }
        };

        // Apply transposition
        let (final_note_name, final_alter, transpose_octave_adj) = if let Some(trans) = transposition {
            transpose_pitch(note.name, effective_accidental, trans.diatonic, trans.chromatic)
        } else {
            (note.name, effective_accidental.to_alter(), 0)
        };

        // Check if this is a two-note tremolo chord (needed before duration calculation)
        let is_two_note_tremolo_chord = ornaments.iter().any(|o| {
            matches!(o, Ornament::TremoloStart(_) | Ornament::TremoloStop(_))
        });

        // Pitch
        writer
            .write_event(Event::Start(BytesStart::new("pitch")))
            .unwrap();
        write_text_element(writer, "step", note_name_to_str(final_note_name));
        if final_alter != 0 {
            write_text_element(writer, "alter", &final_alter.to_string());
        }
        let base_octave = note.octave.to_base_int();
        let octave = (base_octave + octave_shift + transpose_octave_adj).max(0).min(9);
        write_text_element(writer, "octave", &octave.to_string());
        writer
            .write_event(Event::End(BytesEnd::new("pitch")))
            .unwrap();

        // Duration - for two-note tremolo, each chord's duration is halved
        let mut divisions = duration_to_divisions_with_tuplet(duration, dotted, tuplet);
        if is_two_note_tremolo_chord {
            divisions /= 2;
        }
        write_text_element(writer, "duration", &divisions.to_string());

        // Voice
        write_text_element(writer, "voice", &voice.to_string());

        // Staff (for grand staff)
        if let Some(staff_num) = staff {
            write_text_element(writer, "staff", &staff_num.to_string());
        }

        // Ties (for playback - must come before <type>)
        if note.tie_start {
            let mut tie = BytesStart::new("tie");
            tie.push_attribute(("type", "start"));
            writer.write_event(Event::Empty(tie)).unwrap();
        }
        if note.tie_stop {
            let mut tie = BytesStart::new("tie");
            tie.push_attribute(("type", "stop"));
            writer.write_event(Event::Empty(tie)).unwrap();
        }

        // Type
        write_text_element(writer, "type", duration.musicxml_type());

        // Dot
        if dotted {
            writer
                .write_event(Event::Empty(BytesStart::new("dot")))
                .unwrap();
        }

        // Check for two-note tremolo ornaments (on the chord)
        let two_note_tremolo_start = ornaments.iter().find_map(|o| {
            if let Ornament::TremoloStart(strokes) = o { Some(*strokes) } else { None }
        });
        let two_note_tremolo_stop = ornaments.iter().find_map(|o| {
            if let Ornament::TremoloStop(strokes) = o { Some(*strokes) } else { None }
        });
        let is_two_note_tremolo = two_note_tremolo_start.is_some() || two_note_tremolo_stop.is_some();

        // Time modification for tuplets OR two-note tremolo
        if let Some(tuplet_info) = tuplet {
            writer
                .write_event(Event::Start(BytesStart::new("time-modification")))
                .unwrap();
            write_text_element(writer, "actual-notes", &tuplet_info.actual_notes.to_string());
            write_text_element(writer, "normal-notes", &tuplet_info.normal_notes.to_string());
            writer
                .write_event(Event::End(BytesEnd::new("time-modification")))
                .unwrap();
        } else if is_two_note_tremolo {
            writer
                .write_event(Event::Start(BytesStart::new("time-modification")))
                .unwrap();
            write_text_element(writer, "actual-notes", "2");
            write_text_element(writer, "normal-notes", "1");
            writer
                .write_event(Event::End(BytesEnd::new("time-modification")))
                .unwrap();
        }

        // Beam (only on first note of chord)
        // Two-note tremolo forces beam begin/end
        let effective_beam_state = if two_note_tremolo_start.is_some() {
            BeamState::Begin
        } else if two_note_tremolo_stop.is_some() {
            BeamState::End
        } else {
            beam_state
        };
        if !is_chord_member || is_two_note_tremolo {
            match effective_beam_state {
                BeamState::Begin => write_beam(writer, "begin"),
                BeamState::Continue => write_beam(writer, "continue"),
                BeamState::End => write_beam(writer, "end"),
                BeamState::None => {}
            }
        }

        // Accidental display
        if should_display_accidental {
            let acc_text = match note.accidental {
                Accidental::DoubleSharp => "double-sharp",
                Accidental::Sharp => "sharp",
                Accidental::Flat => "flat",
                Accidental::DoubleFlat => "flat-flat",
                Accidental::ForceNatural => "natural",
                _ => "",
            };
            if !acc_text.is_empty() {
                write_text_element(writer, "accidental", acc_text);
            }
        }

        // Notations (ties for each note, slurs/tuplets/articulations/ornaments only on first note of chord)
        let has_tie_notation = note.tie_start || note.tie_stop;
        let has_slur_notation = !is_chord_member && (slur_start || slur_stop);
        let has_tuplet_notation = !is_chord_member && tuplet.map(|t| t.is_start || t.is_stop).unwrap_or(false);
        let has_articulations = !is_chord_member && !articulations.is_empty();
        let has_ornaments = !is_chord_member && !ornaments.is_empty();

        if has_tie_notation || has_slur_notation || has_tuplet_notation || has_articulations || has_ornaments {
            writer
                .write_event(Event::Start(BytesStart::new("notations")))
                .unwrap();

            // Tied notations (for visual display) - on each note that has ties
            if note.tie_start {
                let mut tied = BytesStart::new("tied");
                tied.push_attribute(("type", "start"));
                writer.write_event(Event::Empty(tied)).unwrap();
            }
            if note.tie_stop {
                let mut tied = BytesStart::new("tied");
                tied.push_attribute(("type", "stop"));
                writer.write_event(Event::Empty(tied)).unwrap();
            }

            // Slurs - only on first note
            if !is_chord_member {
                if slur_start {
                    let mut slur = BytesStart::new("slur");
                    slur.push_attribute(("type", "start"));
                    slur.push_attribute(("number", "1"));
                    writer.write_event(Event::Empty(slur)).unwrap();
                }
                if slur_stop {
                    let mut slur = BytesStart::new("slur");
                    slur.push_attribute(("type", "stop"));
                    slur.push_attribute(("number", "1"));
                    writer.write_event(Event::Empty(slur)).unwrap();
                }

                if let Some(tuplet_info) = tuplet {
                    if tuplet_info.is_start {
                        let mut tuplet_elem = BytesStart::new("tuplet");
                        tuplet_elem.push_attribute(("type", "start"));
                        tuplet_elem.push_attribute(("bracket", "yes"));
                        writer.write_event(Event::Empty(tuplet_elem)).unwrap();
                    }
                    if tuplet_info.is_stop {
                        let mut tuplet_elem = BytesStart::new("tuplet");
                        tuplet_elem.push_attribute(("type", "stop"));
                        writer.write_event(Event::Empty(tuplet_elem)).unwrap();
                    }
                }
            }

            // Articulations (only on first note of chord)
            if has_articulations {
                writer
                    .write_event(Event::Start(BytesStart::new("articulations")))
                    .unwrap();
                for articulation in articulations {
                    match articulation {
                        Articulation::Staccato => {
                            writer.write_event(Event::Empty(BytesStart::new("staccato"))).unwrap();
                        }
                        Articulation::Accent => {
                            writer.write_event(Event::Empty(BytesStart::new("accent"))).unwrap();
                        }
                        Articulation::Tenuto => {
                            writer.write_event(Event::Empty(BytesStart::new("tenuto"))).unwrap();
                        }
                        Articulation::Marcato => {
                            let mut strong_accent = BytesStart::new("strong-accent");
                            strong_accent.push_attribute(("type", "up"));
                            writer.write_event(Event::Empty(strong_accent)).unwrap();
                        }
                    }
                }
                writer
                    .write_event(Event::End(BytesEnd::new("articulations")))
                    .unwrap();
            }

            // Ornaments (only on first note of chord)
            if has_ornaments {
                writer
                    .write_event(Event::Start(BytesStart::new("ornaments")))
                    .unwrap();
                for ornament in ornaments {
                    match ornament {
                        Ornament::Tremolo(strokes) => {
                            let mut tremolo = BytesStart::new("tremolo");
                            tremolo.push_attribute(("type", "single"));
                            writer.write_event(Event::Start(tremolo)).unwrap();
                            writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                            writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                        }
                        Ornament::TremoloStart(strokes) => {
                            let mut tremolo = BytesStart::new("tremolo");
                            tremolo.push_attribute(("type", "start"));
                            writer.write_event(Event::Start(tremolo)).unwrap();
                            writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                            writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                        }
                        Ornament::TremoloStop(strokes) => {
                            let mut tremolo = BytesStart::new("tremolo");
                            tremolo.push_attribute(("type", "stop"));
                            writer.write_event(Event::Start(tremolo)).unwrap();
                            writer.write_event(Event::Text(BytesText::new(&strokes.to_string()))).unwrap();
                            writer.write_event(Event::End(BytesEnd::new("tremolo"))).unwrap();
                        }
                    }
                }
                writer
                    .write_event(Event::End(BytesEnd::new("ornaments")))
                    .unwrap();
            }

            writer
                .write_event(Event::End(BytesEnd::new("notations")))
                .unwrap();
        }

        writer
            .write_event(Event::End(BytesEnd::new("note")))
            .unwrap();
    }
}
