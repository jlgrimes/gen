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
///
/// Measures are split by beat accumulation against the detected time signature.
/// Detected barlines also force measure breaks.
pub fn build_score(
    symbols: &[ScannedSymbol],
    _staff: &StaffGroup,
    clef: DetectedClef,
    title: Option<String>,
    time_sig: Option<(u8, u8)>,
) -> gen::Score {
    let (ts_beats, ts_beat_type) = time_sig.unwrap_or((4, 4));
    let beats_per_measure = ts_beats as f64 * 4.0 / ts_beat_type as f64;

    // Collect barline x-positions
    let barline_xs: Vec<f64> = symbols
        .iter()
        .filter_map(|s| match s {
            ScannedSymbol::Barline { x } => Some(*x as f64),
            _ => None,
        })
        .collect();

    // Collect non-barline symbols sorted by x
    let mut sorted: Vec<&ScannedSymbol> = symbols
        .iter()
        .filter(|s| !matches!(s, ScannedSymbol::Barline { .. }))
        .collect();
    sorted.sort_by(|a, b| sym_x(a).partial_cmp(&sym_x(b)).unwrap());

    // Walk through symbols, accumulating beats and splitting at measure boundaries
    let mut measures: Vec<gen::Measure> = Vec::new();
    let mut current_elements: Vec<gen::Element> = Vec::new();
    let mut current_beats = 0.0_f64;
    let mut last_x = f64::NEG_INFINITY;

    for sym in &sorted {
        let x = sym_x(sym);

        // Check if a barline falls between the last symbol and this one
        let barline_between = barline_xs.iter().any(|&bx| bx > last_x && bx <= x);

        if barline_between && !current_elements.is_empty() {
            measures.push(make_measure(std::mem::take(&mut current_elements)));
            current_beats = 0.0;
        }

        let (elem, beats) = symbol_to_element(sym, clef);

        // If adding this element would exceed the measure, flush first
        if current_beats + beats > beats_per_measure + 0.001 && !current_elements.is_empty() {
            measures.push(make_measure(std::mem::take(&mut current_elements)));
            current_beats = 0.0;
        }

        current_elements.push(elem);
        current_beats += beats;
        last_x = x;

        // Exact measure boundary — flush
        if (current_beats - beats_per_measure).abs() < 0.001 {
            measures.push(make_measure(std::mem::take(&mut current_elements)));
            current_beats = 0.0;
        }
    }

    // Remaining elements go in a final measure
    if !current_elements.is_empty() {
        measures.push(make_measure(current_elements));
    }

    let metadata = gen::Metadata {
        title,
        composer: None,
        time_signature: gen::TimeSignature {
            beats: ts_beats,
            beat_type: ts_beat_type,
            symbol: gen::TimeSignatureSymbol::Normal,
        },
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

/// Get the x position of a symbol.
fn sym_x(s: &ScannedSymbol) -> f64 {
    match s {
        ScannedSymbol::Barline { x } => *x as f64,
        ScannedSymbol::Note { x, .. } => *x,
        ScannedSymbol::Rest { x, .. } => *x,
        ScannedSymbol::Chord { x, .. } => *x,
    }
}

/// Convert a duration + dotted flag to beat count (quarter = 1 beat).
fn duration_beats(duration: gen::Duration, dotted: bool) -> f64 {
    let base = match duration {
        gen::Duration::Whole => 4.0,
        gen::Duration::Half => 2.0,
        gen::Duration::Quarter => 1.0,
        gen::Duration::Eighth => 0.5,
        gen::Duration::Sixteenth => 0.25,
        gen::Duration::ThirtySecond => 0.125,
    };
    if dotted { base * 1.5 } else { base }
}

/// Convert a ScannedSymbol to a gen::Element and its beat duration.
fn symbol_to_element(sym: &ScannedSymbol, clef: DetectedClef) -> (gen::Element, f64) {
    match sym {
        ScannedSymbol::Note {
            pitch_position,
            duration,
            dotted,
            ..
        } => {
            let (name, octave) = position_to_pitch(*pitch_position, clef);
            let beats = duration_beats(*duration, *dotted);
            let elem = gen::Element::Note(gen::Note {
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
            });
            (elem, beats)
        }
        ScannedSymbol::Rest { duration, .. } => {
            let beats = duration_beats(*duration, false);
            let elem = gen::Element::Rest {
                duration: *duration,
                dotted: false,
                tuplet: None,
                chord: None,
                dynamic: gen::DynamicMarking::None,
                attack_dynamic: gen::DynamicMarking::None,
                source_span: None,
            };
            (elem, beats)
        }
        ScannedSymbol::Chord {
            pitches,
            duration,
            dotted,
            ..
        } => {
            let beats = duration_beats(*duration, *dotted);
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
            let elem = gen::Element::Chord {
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
            };
            (elem, beats)
        }
        ScannedSymbol::Barline { .. } => unreachable!(),
    }
}

/// Build a gen::Measure from elements.
fn make_measure(elements: Vec<gen::Element>) -> gen::Measure {
    gen::Measure {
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

        let symbols = vec![];
        let score = build_score(&symbols, &staff, DetectedClef::Treble, Some("Test".to_string()), None);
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

        let score = build_score(&symbols, &staff, DetectedClef::Treble, None, None);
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
    fn test_measure_splitting() {
        let staff = StaffGroup {
            lines: vec![],
            staff_space: 10.0,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 400,
        };

        // 8 quarter notes = 8 beats = 2 measures in 4/4
        let symbols: Vec<ScannedSymbol> = (0..8)
            .map(|i| ScannedSymbol::Note {
                x: 50.0 + i as f64 * 30.0,
                pitch_position: 6,
                duration: gen::Duration::Quarter,
                dotted: false,
            })
            .collect();

        let score = build_score(&symbols, &staff, DetectedClef::Treble, None, None);
        assert_eq!(score.measures.len(), 2, "8 quarter notes should split into 2 measures");
        assert_eq!(score.measures[0].elements.len(), 4);
        assert_eq!(score.measures[1].elements.len(), 4);
    }

    #[test]
    fn test_measure_splitting_mixed() {
        let staff = StaffGroup {
            lines: vec![],
            staff_space: 10.0,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 400,
        };

        // Half note (2) + quarter (1) + quarter (1) = 4 beats = 1 measure
        // Then whole note (4) = 4 beats = 1 measure
        let symbols = vec![
            ScannedSymbol::Note { x: 50.0, pitch_position: 4, duration: gen::Duration::Half, dotted: false },
            ScannedSymbol::Note { x: 100.0, pitch_position: 6, duration: gen::Duration::Quarter, dotted: false },
            ScannedSymbol::Note { x: 150.0, pitch_position: 8, duration: gen::Duration::Quarter, dotted: false },
            ScannedSymbol::Note { x: 250.0, pitch_position: 4, duration: gen::Duration::Whole, dotted: false },
        ];

        let score = build_score(&symbols, &staff, DetectedClef::Treble, None, None);
        assert_eq!(score.measures.len(), 2);
        assert_eq!(score.measures[0].elements.len(), 3);
        assert_eq!(score.measures[1].elements.len(), 1);
    }

    #[test]
    fn test_duration_beats() {
        assert!((duration_beats(gen::Duration::Whole, false) - 4.0).abs() < 0.001);
        assert!((duration_beats(gen::Duration::Half, false) - 2.0).abs() < 0.001);
        assert!((duration_beats(gen::Duration::Quarter, false) - 1.0).abs() < 0.001);
        assert!((duration_beats(gen::Duration::Eighth, false) - 0.5).abs() < 0.001);
        assert!((duration_beats(gen::Duration::Quarter, true) - 1.5).abs() < 0.001);
    }
}
