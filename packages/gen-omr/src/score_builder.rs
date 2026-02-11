use crate::scanner::ScannedSymbol;
use crate::staff::StaffGroup;

/// Detect whether the staff uses bass clef based on clef symbol position
/// or fall back to treble clef.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DetectedClef {
    Treble,
    Bass,
}

/// Build a gen::Score from scanned symbols.
pub fn build_score(
    symbols: &[ScannedSymbol],
    _staff: &StaffGroup,
    clef: DetectedClef,
    title: Option<String>,
) -> gen::Score {
    // Extract barline x-positions for measure partitioning
    let mut barline_xs: Vec<f64> = symbols
        .iter()
        .filter_map(|s| match s {
            ScannedSymbol::Barline { x } => Some(*x as f64),
            _ => None,
        })
        .collect();
    barline_xs.sort_by(|a, b| a.partial_cmp(b).unwrap());

    // Collect non-barline symbols with their measure index
    let mut measure_events: Vec<(usize, f64, &ScannedSymbol)> = Vec::new();
    for sym in symbols {
        let x = match sym {
            ScannedSymbol::Barline { .. } => continue,
            ScannedSymbol::Note { x, .. } => *x,
            ScannedSymbol::Rest { x, .. } => *x,
            ScannedSymbol::Chord { x, .. } => *x,
        };
        let measure_idx = find_measure(x, &barline_xs);
        measure_events.push((measure_idx, x, sym));
    }

    // Group by measure
    let max_measure = measure_events
        .iter()
        .map(|(m, _, _)| *m)
        .max()
        .unwrap_or(0);

    let mut measures: Vec<gen::Measure> = Vec::new();

    for m in 0..=max_measure {
        let mut events: Vec<(f64, &ScannedSymbol)> = measure_events
            .iter()
            .filter(|(mi, _, _)| *mi == m)
            .map(|(_, x, s)| (*x, *s))
            .collect();
        events.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        let mut elements: Vec<gen::Element> = Vec::new();

        for (_, sym) in &events {
            match sym {
                ScannedSymbol::Note {
                    pitch_position,
                    duration,
                    dotted,
                    ..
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
                ScannedSymbol::Rest { duration, .. } => {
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
                ScannedSymbol::Chord {
                    pitches,
                    duration,
                    dotted,
                    ..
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
                ScannedSymbol::Barline { .. } => {}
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

    // Handle empty case — produce at least one empty measure
    if measures.is_empty() && !symbols.is_empty() {
        measures.push(gen::Measure {
            elements: vec![],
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

/// Find which measure a given x position belongs to.
fn find_measure(x: f64, barline_xs: &[f64]) -> usize {
    for (i, &bx) in barline_xs.iter().enumerate() {
        if x < bx {
            return i;
        }
    }
    barline_xs.len()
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

        let symbols = vec![];
        let score = build_score(&symbols, &staff, DetectedClef::Treble, Some("Test".to_string()));
        assert_eq!(score.metadata.title, Some("Test".to_string()));
    }

    #[test]
    fn test_build_single_note() {
        let staff = StaffGroup {
            lines: vec![],
            staff_space: 10.0,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 200,
        };

        let symbols = vec![ScannedSymbol::Note {
            x: 50.0,
            pitch_position: 6, // G4 in treble
            duration: gen::Duration::Quarter,
            dotted: false,
        }];

        let score = build_score(&symbols, &staff, DetectedClef::Treble, None);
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

    #[test]
    fn test_find_measure() {
        let barlines = vec![100.0, 200.0, 300.0];
        assert_eq!(find_measure(50.0, &barlines), 0);
        assert_eq!(find_measure(150.0, &barlines), 1);
        assert_eq!(find_measure(250.0, &barlines), 2);
        assert_eq!(find_measure(350.0, &barlines), 3);
    }
}
