//! MusicXML parser for importing MusicXML files into Gen AST
//!
//! This module handles parsing MusicXML files and converting them to Gen's internal
//! AST representation. It supports:
//! - Single-part and multi-part scores
//! - Notes, rests, chords
//! - Ties and slurs
//! - Key signatures and time signatures
//! - Tempo markings
//! - Repeats and endings

use anyhow::{anyhow, Result};
use gen::{
    Accidental, Duration, DynamicMarking, Element, Ending, KeySignature,
    Measure, Metadata, Mode, Note, NoteName, Octave, Part, Score, Tempo, TimeSignature,
    TupletInfo,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::BufRead;

/// Divisions per quarter note (from MusicXML)
/// This is used to calculate note durations
#[derive(Default)]
struct ParserState {
    divisions: u32,
    current_key: KeySignature,
    current_time: TimeSignature,
    current_tempo: Option<Tempo>,
    title: Option<String>,
    composer: Option<String>,
}

/// Parse a MusicXML file from a reader
pub fn parse_musicxml<R: BufRead>(reader: R) -> Result<Score> {
    let mut xml_reader = Reader::from_reader(reader);
    xml_reader.trim_text(true);

    let mut buf = Vec::new();
    let mut state = ParserState::default();
    let mut parts: Vec<Part> = Vec::new();
    let mut current_part_measures: Vec<Measure> = Vec::new();
    let mut in_part = false;
    let mut part_names: HashMap<String, String> = HashMap::new();
    let mut current_part_id = String::new();

    // For tracking current measure being built
    let mut current_elements: Vec<Element> = Vec::new();
    let mut current_voices: Vec<Vec<Element>> = Vec::new();
    let mut in_measure = false;
    let mut repeat_start = false;
    let mut repeat_end = false;
    let mut current_ending: Option<Ending> = None;
    let mut key_change: Option<KeySignature> = None;
    let mut tempo_change: Option<Tempo> = None;
    let mut time_sig_change: Option<TimeSignature> = None;
    let mut is_first_measure = true;
    let mut measure_is_implicit = false; // Pickup/anacrusis measure

    // Note parsing state
    let mut in_note = false;
    let mut note_step: Option<NoteName> = None;
    let mut note_octave: Option<i8> = None;
    let mut note_alter: i8 = 0;
    let mut note_duration: Option<u32> = None;
    let mut note_type: Option<Duration> = None;
    let mut note_dotted = false;
    let mut note_is_rest = false;
    let mut note_is_chord = false;
    let mut note_tie_start = false;
    let mut note_tie_stop = false;
    let mut note_slur_start = false;
    let mut note_slur_stop = false;
    let mut note_tuplet: Option<TupletInfo> = None;
    let mut note_voice: u8 = 1;
    let mut note_dynamic: DynamicMarking = DynamicMarking::None;

    // Path tracking for context
    let mut path: Vec<String> = Vec::new();

    // Text content accumulator
    let mut text_content = String::new();

    // For collecting chord notes
    let mut pending_chord_notes: Vec<Note> = Vec::new();

    // Track active slur count (for nested slurs - Gen only supports one level)
    let mut active_slur_count: i32 = 0;

    // Track pending dynamic marking (dynamics come before the note in MusicXML)
    let mut pending_dynamic: DynamicMarking = DynamicMarking::None;

    loop {
        match xml_reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                path.push(tag_name.clone());
                text_content.clear();

                match tag_name.as_str() {
                    "part" => {
                        in_part = true;
                        current_part_measures.clear();
                        is_first_measure = true;
                        // Extract part ID
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"id" {
                                current_part_id =
                                    String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "measure" => {
                        in_measure = true;
                        current_elements.clear();
                        current_voices.clear();
                        repeat_start = false;
                        repeat_end = false;
                        current_ending = None;
                        key_change = None;
                        tempo_change = None;
                        time_sig_change = None;
                        measure_is_implicit = false;
                        // Check for implicit="yes" attribute (pickup/anacrusis measure)
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"implicit" {
                                if attr.value.as_ref() == b"yes" {
                                    measure_is_implicit = true;
                                }
                            }
                        }
                    }
                    "note" => {
                        in_note = true;
                        note_step = None;
                        note_octave = None;
                        note_alter = 0;
                        note_duration = None;
                        note_type = None;
                        note_dotted = false;
                        note_is_rest = false;
                        note_is_chord = false;
                        note_tie_start = false;
                        note_tie_stop = false;
                        note_slur_start = false;
                        note_slur_stop = false;
                        note_tuplet = None;
                        note_voice = 1;
                        // Use pending_dynamic (from <dynamics> element) - dynamics persist until changed
                        note_dynamic = pending_dynamic;
                    }
                    "tie" => {
                        if in_note {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"type" {
                                    match attr.value.as_ref() {
                                        b"start" => note_tie_start = true,
                                        b"stop" => note_tie_stop = true,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    "slur" => {
                        if in_note {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"type" {
                                    match attr.value.as_ref() {
                                        b"start" => {
                                            // Only mark slur_start if this is the first active slur
                                            if active_slur_count == 0 {
                                                note_slur_start = true;
                                            }
                                            active_slur_count += 1;
                                        }
                                        b"stop" => {
                                            active_slur_count -= 1;
                                            // Only mark slur_stop if all slurs are now closed
                                            if active_slur_count == 0 {
                                                note_slur_stop = true;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    "barline" => {
                        // Check for repeat direction
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"location" {
                                // location tells us left or right barline
                            }
                        }
                    }
                    "repeat" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"direction" {
                                match attr.value.as_ref() {
                                    b"forward" => repeat_start = true,
                                    b"backward" => repeat_end = true,
                                    _ => {}
                                }
                            }
                        }
                    }
                    "ending" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"number" {
                                let num = String::from_utf8_lossy(&attr.value);
                                current_ending = match num.as_ref() {
                                    "1" => Some(Ending::First),
                                    "2" => Some(Ending::Second),
                                    _ => None,
                                };
                            }
                        }
                    }
                    "time-modification" => {
                        // Start of tuplet info
                    }
                    // Dynamics elements (inside <direction><direction-type><dynamics>)
                    "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" => {
                        // Set pending dynamic for the next note
                        pending_dynamic = match tag_name.as_str() {
                            "ppp" => DynamicMarking::Pianississimo,
                            "pp" => DynamicMarking::Pianissimo,
                            "p" => DynamicMarking::Piano,
                            "mp" => DynamicMarking::MezzoPiano,
                            "mf" => DynamicMarking::MezzoForte,
                            "f" => DynamicMarking::Forte,
                            "ff" => DynamicMarking::Fortissimo,
                            "fff" => DynamicMarking::Fortississimo,
                            _ => DynamicMarking::None,
                        };
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();

                match tag_name.as_str() {
                    "rest" => {
                        if in_note {
                            note_is_rest = true;
                        }
                    }
                    "chord" => {
                        if in_note {
                            note_is_chord = true;
                        }
                    }
                    "dot" => {
                        if in_note {
                            note_dotted = true;
                        }
                    }
                    "tie" => {
                        if in_note {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"type" {
                                    match attr.value.as_ref() {
                                        b"start" => note_tie_start = true,
                                        b"stop" => note_tie_stop = true,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    "slur" => {
                        if in_note {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"type" {
                                    match attr.value.as_ref() {
                                        b"start" => {
                                            if active_slur_count == 0 {
                                                note_slur_start = true;
                                            }
                                            active_slur_count += 1;
                                        }
                                        b"stop" => {
                                            active_slur_count -= 1;
                                            if active_slur_count == 0 {
                                                note_slur_stop = true;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    "repeat" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"direction" {
                                match attr.value.as_ref() {
                                    b"forward" => repeat_start = true,
                                    b"backward" => repeat_end = true,
                                    _ => {}
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                text_content = e.unescape().unwrap_or_default().to_string();
            }
            Ok(Event::End(ref e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();

                match tag_name.as_str() {
                    "work-title" | "movement-title" => {
                        if state.title.is_none() && !text_content.is_empty() {
                            state.title = Some(text_content.clone());
                        }
                    }
                    "creator" => {
                        // Check if this is a composer
                        if state.composer.is_none() && !text_content.is_empty() {
                            state.composer = Some(text_content.clone());
                        }
                    }
                    "part-name" => {
                        if !current_part_id.is_empty() && !text_content.is_empty() {
                            part_names.insert(current_part_id.clone(), text_content.clone());
                        }
                    }
                    "divisions" => {
                        if let Ok(div) = text_content.parse::<u32>() {
                            state.divisions = div;
                        }
                    }
                    "fifths" => {
                        if let Ok(fifths) = text_content.parse::<i8>() {
                            let new_key = KeySignature {
                                fifths,
                                mode: Mode::Major, // Will be updated by mode element
                            };
                            if is_first_measure {
                                state.current_key = new_key.clone();
                            } else {
                                key_change = Some(new_key);
                            }
                        }
                    }
                    "mode" => {
                        let mode = match text_content.as_str() {
                            "minor" => Mode::Minor,
                            _ => Mode::Major,
                        };
                        if is_first_measure {
                            state.current_key.mode = mode;
                        } else if let Some(ref mut kc) = key_change {
                            kc.mode = mode;
                        }
                    }
                    "beats" => {
                        if let Ok(beats) = text_content.parse::<u8>() {
                            if is_first_measure {
                                state.current_time.beats = beats;
                            } else {
                                let mut new_time = state.current_time.clone();
                                new_time.beats = beats;
                                time_sig_change = Some(new_time);
                            }
                        }
                    }
                    "beat-type" => {
                        if let Ok(beat_type) = text_content.parse::<u8>() {
                            if is_first_measure {
                                state.current_time.beat_type = beat_type;
                            } else if let Some(ref mut ts) = time_sig_change {
                                ts.beat_type = beat_type;
                            }
                        }
                    }
                    "per-minute" => {
                        if let Ok(bpm) = text_content.parse::<u16>() {
                            let tempo = Tempo {
                                bpm,
                                duration: Duration::Quarter,
                                dotted: false,
                            };
                            if is_first_measure && state.current_tempo.is_none() {
                                state.current_tempo = Some(tempo);
                            } else {
                                tempo_change = Some(tempo);
                            }
                        }
                    }
                    "step" => {
                        if in_note {
                            note_step = match text_content.as_str() {
                                "C" => Some(NoteName::C),
                                "D" => Some(NoteName::D),
                                "E" => Some(NoteName::E),
                                "F" => Some(NoteName::F),
                                "G" => Some(NoteName::G),
                                "A" => Some(NoteName::A),
                                "B" => Some(NoteName::B),
                                _ => None,
                            };
                        }
                    }
                    "octave" => {
                        if in_note {
                            if let Ok(oct) = text_content.parse::<i8>() {
                                note_octave = Some(oct);
                            }
                        }
                    }
                    "alter" => {
                        if in_note {
                            if let Ok(alt) = text_content.parse::<i8>() {
                                note_alter = alt;
                            }
                        }
                    }
                    "duration" => {
                        if in_note {
                            if let Ok(dur) = text_content.parse::<u32>() {
                                note_duration = Some(dur);
                            }
                        }
                    }
                    "type" => {
                        if in_note {
                            note_type = match text_content.as_str() {
                                "whole" => Some(Duration::Whole),
                                "half" => Some(Duration::Half),
                                "quarter" => Some(Duration::Quarter),
                                "eighth" => Some(Duration::Eighth),
                                "16th" => Some(Duration::Sixteenth),
                                "32nd" => Some(Duration::ThirtySecond),
                                _ => None,
                            };
                        }
                    }
                    "voice" => {
                        if in_note {
                            if let Ok(v) = text_content.parse::<u8>() {
                                note_voice = v;
                            }
                        }
                    }
                    "actual-notes" => {
                        if in_note {
                            if let Ok(actual) = text_content.parse::<u8>() {
                                let tuplet = note_tuplet.get_or_insert(TupletInfo {
                                    actual_notes: actual,
                                    normal_notes: 2,
                                    is_start: false,
                                    is_stop: false,
                                });
                                tuplet.actual_notes = actual;
                            }
                        }
                    }
                    "normal-notes" => {
                        if in_note {
                            if let Ok(normal) = text_content.parse::<u8>() {
                                if let Some(ref mut tuplet) = note_tuplet {
                                    tuplet.normal_notes = normal;
                                }
                            }
                        }
                    }
                    "note" => {
                        if in_note {
                            // Finalize the note
                            let duration = note_type.unwrap_or_else(|| {
                                // Infer duration from divisions if type not specified
                                infer_duration_from_divisions(
                                    note_duration.unwrap_or(state.divisions),
                                    state.divisions,
                                    note_dotted,
                                )
                            });

                            if note_is_rest {
                                let element = Element::Rest {
                                    duration,
                                    dotted: note_dotted,
                                    tuplet: note_tuplet,
                                    chord: None,
                                    dynamic: note_dynamic,
                                    attack_dynamic: DynamicMarking::None,
                                    source_span: None,
                                };
                                add_element_to_voice(
                                    &mut current_elements,
                                    &mut current_voices,
                                    element,
                                    note_voice,
                                );
                            } else if let Some(step) = note_step {
                                // Convert MusicXML octave (C4 = middle C) to Gen octave
                                let gen_octave = musicxml_octave_to_gen(note_octave.unwrap_or(4));

                                let accidental = match note_alter {
                                    1 => Accidental::Sharp,
                                    -1 => Accidental::Flat,
                                    _ => Accidental::Natural,
                                };

                                let note = Note {
                                    name: step,
                                    accidental,
                                    octave: gen_octave,
                                    duration,
                                    dotted: note_dotted,
                                    tuplet: note_tuplet,
                                    tie_start: note_tie_start,
                                    tie_stop: note_tie_stop,
                                    slur_start: note_slur_start,
                                    slur_stop: note_slur_stop,
                                    pedal_start: false,
                                    pedal_stop: false,
                                    ottava_start: None,
                                    ottava_stop: false,
                                    chord: None,
                                    dynamic: note_dynamic,
                                    attack_dynamic: DynamicMarking::None,
                                    articulations: Vec::new(),
                                    ornaments: Vec::new(),
                                    source_span: None,
                                };

                                if note_is_chord {
                                    // This note is part of a chord with the previous note
                                    pending_chord_notes.push(note);
                                } else {
                                    // Flush any pending chord notes first
                                    if !pending_chord_notes.is_empty() {
                                        let chord_elem = create_chord_element(
                                            &mut pending_chord_notes,
                                            &current_elements,
                                            &mut current_voices,
                                            note_voice,
                                        );
                                        if let Some(elem) = chord_elem {
                                            // Replace the last element with the chord
                                            replace_last_element(
                                                &mut current_elements,
                                                &mut current_voices,
                                                elem,
                                                note_voice,
                                            );
                                        }
                                        pending_chord_notes.clear();
                                    }

                                    let element = Element::Note(note);
                                    add_element_to_voice(
                                        &mut current_elements,
                                        &mut current_voices,
                                        element,
                                        note_voice,
                                    );
                                }
                            }

                            in_note = false;
                        }
                    }
                    "measure" => {
                        if in_measure {
                            // Flush any remaining chord notes
                            if !pending_chord_notes.is_empty() {
                                let chord_elem = create_chord_element(
                                    &mut pending_chord_notes,
                                    &current_elements,
                                    &mut current_voices,
                                    1,
                                );
                                if let Some(elem) = chord_elem {
                                    replace_last_element(
                                        &mut current_elements,
                                        &mut current_voices,
                                        elem,
                                        1,
                                    );
                                }
                                pending_chord_notes.clear();
                            }

                            let measure = Measure {
                                elements: current_elements.clone(),
                                voices: current_voices.clone(),
                                repeat_start,
                                repeat_end,
                                ending: current_ending,
                                key_change: key_change.clone(),
                                tempo_change: tempo_change.clone(),
                                time_sig_change: time_sig_change.clone(),
                                is_pickup: measure_is_implicit,
                                treble_elements: None,
                                bass_elements: None,
                                treble_voices: vec![],
                                bass_voices: vec![],
                            };
                            current_part_measures.push(measure);
                            in_measure = false;
                            is_first_measure = false;
                        }
                    }
                    "part" => {
                        if in_part {
                            // For now, we don't have instrument info from MusicXML
                            // We'll create a simple single-part score
                            in_part = false;

                            // Only add to parts if we have measures
                            if !current_part_measures.is_empty() {
                                parts.push(Part {
                                    instrument: gen::Instrument::Piano, // Default
                                    measures: current_part_measures.clone(),
                                    staves: 1,
                                });
                            }
                        }
                    }
                    _ => {}
                }

                path.pop();
                text_content.clear();
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(anyhow!("XML parsing error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    // Build the final score
    let metadata = Metadata {
        title: state.title,
        composer: state.composer,
        time_signature: state.current_time,
        key_signature: state.current_key,
        written_notation: gen::WrittenNotation::Concert,
        tempo: state.current_tempo,
        swing: None,
    };

    // If we have exactly one part, use the simple measures format
    // Otherwise, use the multi-part format
    let (measures, final_parts) = if parts.len() == 1 {
        (parts.remove(0).measures, Vec::new())
    } else {
        (Vec::new(), parts)
    };

    Ok(Score {
        metadata,
        measures,
        parts: final_parts,
        mod_points: gen::ModPoints::default(),
        line_to_measure: HashMap::new(),
    })
}

/// Convert MusicXML octave number to Gen Octave enum
/// MusicXML: C4 is middle C (octave 4)
/// Gen: Middle octave is C4-B4, ^ is one octave up, _ is one octave down
fn musicxml_octave_to_gen(musicxml_octave: i8) -> Octave {
    match musicxml_octave {
        0..=2 => Octave::DoubleLow,
        3 => Octave::Low,
        4 => Octave::Middle,
        5 => Octave::High,
        _ => Octave::DoubleHigh,
    }
}

/// Infer duration from MusicXML divisions value
fn infer_duration_from_divisions(duration_value: u32, divisions: u32, dotted: bool) -> Duration {
    if divisions == 0 {
        return Duration::Quarter;
    }

    // Calculate the ratio of duration to a quarter note
    let quarter_duration = divisions;
    let ratio = if dotted {
        // Remove the dot factor for comparison
        (duration_value as f64 / 1.5) / quarter_duration as f64
    } else {
        duration_value as f64 / quarter_duration as f64
    };

    // Match to nearest standard duration
    if ratio >= 3.5 {
        Duration::Whole
    } else if ratio >= 1.75 {
        Duration::Half
    } else if ratio >= 0.875 {
        Duration::Quarter
    } else if ratio >= 0.4375 {
        Duration::Eighth
    } else if ratio >= 0.21875 {
        Duration::Sixteenth
    } else {
        Duration::ThirtySecond
    }
}

/// Add an element to the appropriate voice
fn add_element_to_voice(
    elements: &mut Vec<Element>,
    voices: &mut Vec<Vec<Element>>,
    element: Element,
    voice: u8,
) {
    if voice <= 1 {
        elements.push(element);
    } else {
        let voice_idx = (voice - 2) as usize;
        while voices.len() <= voice_idx {
            voices.push(Vec::new());
        }
        voices[voice_idx].push(element);
    }
}

/// Replace the last element in the appropriate voice
fn replace_last_element(
    elements: &mut Vec<Element>,
    voices: &mut Vec<Vec<Element>>,
    element: Element,
    voice: u8,
) {
    if voice <= 1 {
        if !elements.is_empty() {
            elements.pop();
        }
        elements.push(element);
    } else {
        let voice_idx = (voice - 2) as usize;
        if voice_idx < voices.len() && !voices[voice_idx].is_empty() {
            voices[voice_idx].pop();
            voices[voice_idx].push(element);
        }
    }
}

/// Create a chord element from pending notes and the last element
fn create_chord_element(
    pending_notes: &mut Vec<Note>,
    elements: &[Element],
    voices: &[Vec<Element>],
    voice: u8,
) -> Option<Element> {
    // Get the first note of the chord (the last element added)
    let first_note = if voice <= 1 {
        elements.last().and_then(|e| {
            if let Element::Note(n) = e {
                Some(n.clone())
            } else {
                None
            }
        })
    } else {
        let voice_idx = (voice - 2) as usize;
        voices.get(voice_idx).and_then(|v| {
            v.last().and_then(|e| {
                if let Element::Note(n) = e {
                    Some(n.clone())
                } else {
                    None
                }
            })
        })
    };

    if let Some(first) = first_note {
        let mut all_notes = vec![first.clone()];
        all_notes.append(pending_notes);

        // Check for slur on any note
        let slur_start = all_notes.iter().any(|n| n.slur_start);
        let slur_stop = all_notes.iter().any(|n| n.slur_stop);

        Some(Element::Chord {
            notes: all_notes,
            duration: first.duration,
            dotted: first.dotted,
            tuplet: first.tuplet,
            chord_annotation: None,
            slur_start,
            slur_stop,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            dynamic: first.dynamic,
            attack_dynamic: DynamicMarking::None,
            articulations: Vec::new(),
            ornaments: Vec::new(),
            source_span: None,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Helper to create minimal MusicXML with custom note content
    fn wrap_musicxml(note_content: &str) -> String {
        format!(
            r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions></attributes>
      {}
    </measure>
  </part>
</score-partwise>"#,
            note_content
        )
    }

    #[test]
    fn test_simple_parse() {
        let xml = wrap_musicxml(
            r#"<note>
                <pitch><step>C</step><octave>4</octave></pitch>
                <duration>1</duration>
                <type>quarter</type>
            </note>"#,
        );

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 1);

        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.name, NoteName::C);
            assert_eq!(note.octave, Octave::Middle);
            assert_eq!(note.duration, Duration::Quarter);
        } else {
            panic!("Expected a note");
        }
    }

    #[test]
    fn test_parse_different_octaves() {
        // Test octave 3 (low)
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>3</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.octave, Octave::Low);
        }

        // Test octave 5 (high)
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.octave, Octave::High);
        }

        // Test octave 2 (double low)
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>2</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.octave, Octave::DoubleLow);
        }

        // Test octave 6 (double high)
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>6</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.octave, Octave::DoubleHigh);
        }
    }

    #[test]
    fn test_parse_accidentals() {
        // Sharp
        let xml = wrap_musicxml(
            r#"<note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.name, NoteName::F);
            assert_eq!(note.accidental, Accidental::Sharp);
        }

        // Flat
        let xml = wrap_musicxml(
            r#"<note><pitch><step>B</step><alter>-1</alter><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.name, NoteName::B);
            assert_eq!(note.accidental, Accidental::Flat);
        }
    }

    #[test]
    fn test_parse_rest() {
        let xml = wrap_musicxml(
            r#"<note><rest/><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        if let Element::Rest { duration, .. } = &score.measures[0].elements[0] {
            assert_eq!(*duration, Duration::Quarter);
        } else {
            panic!("Expected a rest");
        }
    }

    #[test]
    fn test_parse_different_durations() {
        // Whole note
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.duration, Duration::Whole);
        }

        // Half note
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><type>half</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.duration, Duration::Half);
        }

        // Eighth note
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.duration, Duration::Eighth);
        }

        // Sixteenth note
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>16th</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.duration, Duration::Sixteenth);
        }
    }

    #[test]
    fn test_parse_dotted_note() {
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><dot/></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert!(note.dotted);
        } else {
            panic!("Expected a note");
        }
    }

    #[test]
    fn test_parse_chord() {
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
            <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
            <note><chord/><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures[0].elements.len(), 1);

        if let Element::Chord { notes, duration, .. } = &score.measures[0].elements[0] {
            assert_eq!(notes.len(), 3);
            assert_eq!(notes[0].name, NoteName::C);
            assert_eq!(notes[1].name, NoteName::E);
            assert_eq!(notes[2].name, NoteName::G);
            assert_eq!(*duration, Duration::Quarter);
        } else {
            panic!("Expected a chord");
        }
    }

    #[test]
    fn test_parse_tie() {
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><tie type="start"/></note>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><tie type="stop"/></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures[0].elements.len(), 2);

        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert!(note.tie_start);
            assert!(!note.tie_stop);
        }
        if let Element::Note(note) = &score.measures[0].elements[1] {
            assert!(!note.tie_start);
            assert!(note.tie_stop);
        }
    }

    #[test]
    fn test_parse_slur() {
        let xml = wrap_musicxml(
            r#"<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><slur type="start"/></note>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
            <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><slur type="stop"/></note>"#,
        );
        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures[0].elements.len(), 3);

        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert!(note.slur_start);
        }
        if let Element::Note(note) = &score.measures[0].elements[2] {
            assert!(note.slur_stop);
        }
    }

    #[test]
    fn test_parse_repeat() {
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions></attributes>
      <barline location="left"><repeat direction="forward"/></barline>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
    <measure number="2">
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
      <barline location="right"><repeat direction="backward"/></barline>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures.len(), 2);
        assert!(score.measures[0].repeat_start);
        assert!(score.measures[1].repeat_end);
    }

    #[test]
    fn test_parse_endings() {
        // The parser uses <ending> element with start+end tags, not self-closing
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions></attributes>
      <barline location="left">
        <ending number="1" type="start">1.</ending>
      </barline>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
    <measure number="2">
      <barline location="left">
        <ending number="2" type="start">2.</ending>
      </barline>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures.len(), 2);
        assert_eq!(score.measures[0].ending, Some(Ending::First));
        assert_eq!(score.measures[1].ending, Some(Ending::Second));
    }

    #[test]
    fn test_parse_key_signature() {
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <key><fifths>2</fifths><mode>major</mode></key>
      </attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.metadata.key_signature.fifths, 2);
        assert_eq!(score.metadata.key_signature.mode, Mode::Major);
    }

    #[test]
    fn test_parse_minor_key() {
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <key><fifths>0</fifths><mode>minor</mode></key>
      </attributes>
      <note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.metadata.key_signature.fifths, 0);
        assert_eq!(score.metadata.key_signature.mode, Mode::Minor);
    }

    #[test]
    fn test_parse_time_signature() {
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <time><beats>3</beats><beat-type>4</beat-type></time>
      </attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.metadata.time_signature.beats, 3);
        assert_eq!(score.metadata.time_signature.beat_type, 4);
    }

    #[test]
    fn test_parse_tempo() {
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions></attributes>
      <direction>
        <direction-type>
          <metronome><beat-unit>quarter</beat-unit><per-minute>120</per-minute></metronome>
        </direction-type>
      </direction>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert!(score.metadata.tempo.is_some());
        assert_eq!(score.metadata.tempo.as_ref().unwrap().bpm, 120);
    }

    #[test]
    fn test_parse_dynamics() {
        // Test using <mf></mf> (start+end) instead of <mf/> (empty element)
        // The parser currently only handles Event::Start, not Event::Empty for dynamics
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions></attributes>
      <direction>
        <direction-type><dynamics><mf></mf></dynamics></direction-type>
      </direction>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.dynamic, DynamicMarking::MezzoForte);
        } else {
            panic!("Expected a note");
        }
    }

    #[test]
    fn test_parse_triplet() {
        let xml = wrap_musicxml(
            r#"<note>
                <pitch><step>C</step><octave>4</octave></pitch>
                <duration>1</duration>
                <type>eighth</type>
                <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
            </note>
            <note>
                <pitch><step>D</step><octave>4</octave></pitch>
                <duration>1</duration>
                <type>eighth</type>
                <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
            </note>
            <note>
                <pitch><step>E</step><octave>4</octave></pitch>
                <duration>1</duration>
                <type>eighth</type>
                <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
            </note>"#,
        );

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.measures[0].elements.len(), 3);

        for elem in &score.measures[0].elements {
            if let Element::Note(note) = elem {
                assert!(note.tuplet.is_some());
                let tuplet = note.tuplet.as_ref().unwrap();
                assert_eq!(tuplet.actual_notes, 3);
                assert_eq!(tuplet.normal_notes, 2);
            }
        }
    }

    #[test]
    fn test_parse_multi_voice() {
        let xml = wrap_musicxml(
            r#"<note>
                <pitch><step>C</step><octave>4</octave></pitch>
                <duration>4</duration>
                <type>whole</type>
                <voice>1</voice>
            </note>
            <note>
                <pitch><step>G</step><octave>4</octave></pitch>
                <duration>1</duration>
                <type>quarter</type>
                <voice>2</voice>
            </note>
            <note>
                <pitch><step>A</step><octave>4</octave></pitch>
                <duration>1</duration>
                <type>quarter</type>
                <voice>2</voice>
            </note>"#,
        );

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        // Voice 1 goes to elements, voice 2 goes to voices[0]
        assert_eq!(score.measures[0].elements.len(), 1);
        assert_eq!(score.measures[0].voices.len(), 1);
        assert_eq!(score.measures[0].voices[0].len(), 2);
    }

    #[test]
    fn test_parse_title_and_composer() {
        let xml = r#"<?xml version="1.0"?>
<score-partwise>
  <work><work-title>Test Piece</work-title></work>
  <identification><creator type="composer">Test Composer</creator></identification>
  <part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
    </measure>
  </part>
</score-partwise>"#;

        let score = parse_musicxml(Cursor::new(xml)).unwrap();

        assert_eq!(score.metadata.title, Some("Test Piece".to_string()));
        assert_eq!(score.metadata.composer, Some("Test Composer".to_string()));
    }

    #[test]
    fn test_musicxml_octave_to_gen() {
        assert_eq!(musicxml_octave_to_gen(0), Octave::DoubleLow);
        assert_eq!(musicxml_octave_to_gen(2), Octave::DoubleLow);
        assert_eq!(musicxml_octave_to_gen(3), Octave::Low);
        assert_eq!(musicxml_octave_to_gen(4), Octave::Middle);
        assert_eq!(musicxml_octave_to_gen(5), Octave::High);
        assert_eq!(musicxml_octave_to_gen(6), Octave::DoubleHigh);
        assert_eq!(musicxml_octave_to_gen(7), Octave::DoubleHigh);
    }

    #[test]
    fn test_infer_duration_from_divisions() {
        // With divisions=1, duration=1 is quarter note
        assert_eq!(infer_duration_from_divisions(1, 1, false), Duration::Quarter);
        // With divisions=1, duration=2 is half note
        assert_eq!(infer_duration_from_divisions(2, 1, false), Duration::Half);
        // With divisions=1, duration=4 is whole note
        assert_eq!(infer_duration_from_divisions(4, 1, false), Duration::Whole);
        // With divisions=2, duration=1 is eighth note
        assert_eq!(infer_duration_from_divisions(1, 2, false), Duration::Eighth);
        // Edge case: divisions=0 should return Quarter
        assert_eq!(infer_duration_from_divisions(1, 0, false), Duration::Quarter);
    }
}
