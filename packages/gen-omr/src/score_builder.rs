use crate::assembly::{EventType, MusicalEvent};
use crate::staff::StaffGroup;

/// Detect whether the staff uses bass clef based on clef symbol position
/// or fall back to treble clef.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DetectedClef {
    Treble,
    Bass,
}

/// Build a gen::Score from assembled musical events.
pub fn build_score(
    events: &[MusicalEvent],
    _staff: &StaffGroup,
    clef: DetectedClef,
    title: Option<String>,
) -> gen::Score {
    // Group events by measure
    let max_measure = events.iter().map(|e| e.measure_idx).max().unwrap_or(0);

    let mut measures: Vec<gen::Measure> = Vec::new();

    for m in 0..=max_measure {
        let mut measure_events: Vec<&MusicalEvent> = events
            .iter()
            .filter(|e| e.measure_idx == m && !matches!(e.event, EventType::Barline))
            .collect();

        measure_events.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());

        let mut elements: Vec<gen::Element> = Vec::new();

        for event in &measure_events {
            match &event.event {
                EventType::Note {
                    pitch_position,
                    duration,
                    dotted,
                } => {
                    let (name, octave) = position_to_pitch(*pitch_position, clef);
                    elements.push(gen::Element::Note(gen::Note {
                        name,
                        octave,
                        accidental: gen::Accidental::Natural,
                        duration: *duration,
                        dotted: *dotted,
                        tuplet: None,
                        tie_start: false,
                        tie_stop: false,
                        slur_start: false,
                        slur_stop: false,
                        pedal_start: false,
                        pedal_stop: false,
                        ottava_start: None,
                        ottava_stop: false,
                        chord: None,
                        dynamic: gen::DynamicMarking::None,
                        attack_dynamic: gen::DynamicMarking::None,
                        articulations: vec![],
                        ornaments: vec![],
                        source_span: None,
                    }));
                }
                EventType::Rest { duration } => {
                    elements.push(gen::Element::Rest {
                        duration: *duration,
                        dotted: false,
                        tuplet: None,
                        chord: None,
                        dynamic: gen::DynamicMarking::None,
                        attack_dynamic: gen::DynamicMarking::None,
                        source_span: None,
                    });
                }
                EventType::Chord {
                    pitches,
                    duration,
                    dotted,
                } => {
                    let notes: Vec<gen::Note> = pitches
                        .iter()
                        .map(|&pos| {
                            let (name, octave) = position_to_pitch(pos, clef);
                            gen::Note {
                                name,
                                octave,
                                accidental: gen::Accidental::Natural,
                                duration: *duration,
                                dotted: *dotted,
                                tuplet: None,
                                tie_start: false,
                                tie_stop: false,
                                slur_start: false,
                                slur_stop: false,
                                pedal_start: false,
                                pedal_stop: false,
                                ottava_start: None,
                                ottava_stop: false,
                                chord: None,
                                dynamic: gen::DynamicMarking::None,
                                attack_dynamic: gen::DynamicMarking::None,
                                articulations: vec![],
                                ornaments: vec![],
                                source_span: None,
                            }
                        })
                        .collect();

                    elements.push(gen::Element::Chord {
                        notes,
                        duration: *duration,
                        dotted: *dotted,
                        tuplet: None,
                        chord_annotation: None,
                        slur_start: false,
                        slur_stop: false,
                        pedal_start: false,
                        pedal_stop: false,
                        ottava_start: None,
                        ottava_stop: false,
                        dynamic: gen::DynamicMarking::None,
                        attack_dynamic: gen::DynamicMarking::None,
                        articulations: vec![],
                        ornaments: vec![],
                        source_span: None,
                    });
                }
                EventType::Barline => {}
            }
        }

        measures.push(gen::Measure {
            elements,
            voices: vec![],
            repeat_start: false,
            repeat_end: false,
            ending: None,
            key_change: None,
            tempo_change: None,
            time_sig_change: None,
            is_pickup: false,
            treble_elements: None,
            bass_elements: None,
            treble_voices: vec![],
            bass_voices: vec![],
        });
    }

    // Build metadata
    let metadata = gen::Metadata {
        title,
        composer: None,
        time_signature: gen::TimeSignature::default(),
        key_signature: gen::KeySignature::default(),
        written_notation: gen::WrittenNotation::default(),
        tempo: None,
        swing: None,
    };

    gen::Score {
        metadata,
        measures,
        parts: vec![],
        mod_points: gen::ModPoints::default(),
        line_to_measure: std::collections::HashMap::new(),
    }
}

/// Convert staff position to pitch using the appropriate clef.
fn position_to_pitch(position: i32, clef: DetectedClef) -> (gen::NoteName, gen::Octave) {
    match clef {
        DetectedClef::Treble => StaffGroup::staff_position_to_pitch(position),
        DetectedClef::Bass => StaffGroup::staff_position_to_pitch_bass(position),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_empty_score() {
        let staff = StaffGroup {
            lines: vec![],
            staff_space: 10.0,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 200,
        };

        let events = vec![];
        let score = build_score(&events, &staff, DetectedClef::Treble, Some("Test".to_string()));
        assert_eq!(score.metadata.title, Some("Test".to_string()));
    }

    #[test]
    fn test_build_single_note() {
        use crate::assembly::{EventType, MusicalEvent};

        let staff = StaffGroup {
            lines: vec![],
            staff_space: 10.0,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 200,
        };

        let events = vec![MusicalEvent {
            event: EventType::Note {
                pitch_position: 6, // G4 in treble
                duration: gen::Duration::Quarter,
                dotted: false,
            },
            x: 50.0,
            measure_idx: 0,
        }];

        let score = build_score(&events, &staff, DetectedClef::Treble, None);
        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 1);

        if let gen::Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.name, gen::NoteName::G);
            assert_eq!(note.octave, gen::Octave::Middle);
            assert_eq!(note.duration, gen::Duration::Quarter);
        } else {
            panic!("Expected Note element");
        }
    }
}
