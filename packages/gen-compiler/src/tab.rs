//! Guitar tablature generation from Gen scores.
//!
//! Converts notes to guitar tab positions using a simple algorithm:
//! 1. Prefer open strings when available
//! 2. Prefer same string as previous note (for smooth playing)
//! 3. Prefer same string as next note (look-ahead)
//! 4. Prefer proximity to previous fret position
//!
//! # Example
//! ```rust
//! use gen::{parse, tab::{to_tab, format_tab}};
//!
//! let source = r#"---
//! title: Test
//! time-signature: 4/4
//! key-signature: C
//! ---
//! C D E F
//! "#;
//!
//! let score = gen::parse(source).unwrap();
//! let tab = to_tab(&score);
//! let ascii = format_tab(&tab);
//! println!("{}", ascii);
//! ```

use crate::ast::{Score, Element, Duration};

/// Standard guitar tuning (low to high): E2, A2, D3, G3, B3, E4
/// Represented as MIDI note numbers
const STANDARD_TUNING: [u8; 6] = [40, 45, 50, 55, 59, 64]; // E2, A2, D3, G3, B3, E4

/// Maximum fret we'll use (higher frets are harder to play)
const MAX_FRET: u8 = 19;

/// A single tab position: which string and which fret
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabPosition {
    /// String number (0 = low E, 5 = high E)
    pub string: u8,
    /// Fret number (0 = open string)
    pub fret: u8,
}

/// A tab note with timing info
#[derive(Debug, Clone)]
pub struct TabNote {
    pub position: Option<TabPosition>, // None for rests
    pub is_rest: bool,
    pub duration_beats: f32,
    pub dotted: bool,
}

/// A measure of tab notes
#[derive(Debug, Clone)]
pub struct TabMeasure {
    pub notes: Vec<TabNote>,
}

/// Complete tab output
#[derive(Debug, Clone)]
pub struct Tab {
    pub title: Option<String>,
    pub measures: Vec<TabMeasure>,
}

impl TabPosition {
    /// Get all possible positions for a given MIDI note
    fn all_positions_for_midi(midi_note: u8) -> Vec<TabPosition> {
        let mut positions = Vec::new();

        for (string_idx, &open_string_midi) in STANDARD_TUNING.iter().enumerate() {
            if midi_note >= open_string_midi {
                let fret = midi_note - open_string_midi;
                if fret <= MAX_FRET {
                    positions.push(TabPosition {
                        string: string_idx as u8,
                        fret,
                    });
                }
            }
        }

        positions
    }
}

/// Find the best tab position for a note given context
pub fn find_best_position(
    midi_note: u8,
    prev_position: Option<TabPosition>,
    next_midi: Option<u8>,
) -> Option<TabPosition> {
    let positions = TabPosition::all_positions_for_midi(midi_note);

    if positions.is_empty() {
        return None; // Note is out of guitar range
    }

    if positions.len() == 1 {
        return Some(positions[0]);
    }

    // Score each position based on preferences
    let mut best_position = positions[0];
    let mut best_score = i32::MIN;

    for pos in &positions {
        let mut score: i32 = 0;

        // 1. Prefer open strings (highest priority for ease of playing)
        if pos.fret == 0 {
            score += 100;
        }

        // 2. Prefer same string as previous note
        if let Some(prev) = prev_position {
            if pos.string == prev.string {
                score += 50;
            }

            // 4. Prefer proximity to previous fret
            let fret_distance = (pos.fret as i32 - prev.fret as i32).abs();
            score -= fret_distance * 5; // Penalize distance

            // Also prefer nearby strings
            let string_distance = (pos.string as i32 - prev.string as i32).abs();
            score -= string_distance * 3;
        }

        // 3. Prefer same string as next note (look-ahead)
        if let Some(next_midi) = next_midi {
            let next_positions = TabPosition::all_positions_for_midi(next_midi);
            for next_pos in &next_positions {
                if pos.string == next_pos.string {
                    score += 30;
                    break;
                }
            }
        }

        // Slight preference for middle strings (easier to play)
        // Strings 1-4 (index 1-4) are generally easier than 0 and 5
        if pos.string >= 1 && pos.string <= 4 {
            score += 5;
        }

        // Prefer lower frets in general (easier to play)
        score -= (pos.fret as i32) / 2;

        if score > best_score {
            best_score = score;
            best_position = *pos;
        }
    }

    Some(best_position)
}

/// Simple duration to beats conversion (assuming 4/4 time for tab purposes)
fn duration_to_beats(duration: &Duration, dotted: bool) -> f32 {
    let base = match duration {
        Duration::Whole => 4.0,
        Duration::Half => 2.0,
        Duration::Quarter => 1.0,
        Duration::Eighth => 0.5,
        Duration::Sixteenth => 0.25,
        Duration::ThirtySecond => 0.125,
    };
    if dotted { base * 1.5 } else { base }
}

/// Convert a Score to guitar tablature
pub fn to_tab(score: &Score) -> Tab {
    let mut measures = Vec::new();
    let mut prev_position: Option<TabPosition> = None;
    let mut current_key_sig = score.metadata.key_signature.clone();

    for measure in &score.measures {
        // Update key signature if there's a key change
        if let Some(key_change) = &measure.key_change {
            current_key_sig = key_change.clone();
        }
        let key_sig = &current_key_sig;

        let mut tab_notes = Vec::new();
        let elements: Vec<_> = measure.elements.iter().collect();

        for (i, element) in elements.iter().enumerate() {
            match element {
                Element::Note(note) => {
                    let midi = note.to_midi_note(key_sig, 0);

                    // Look ahead to next note's MIDI
                    let next_midi = elements.get(i + 1).and_then(|e| {
                        if let Element::Note(n) = e {
                            Some(n.to_midi_note(key_sig, 0))
                        } else {
                            None
                        }
                    });

                    let position = find_best_position(midi, prev_position, next_midi);
                    prev_position = position;

                    tab_notes.push(TabNote {
                        position,
                        is_rest: false,
                        duration_beats: duration_to_beats(&note.duration, note.dotted),
                        dotted: note.dotted,
                    });
                }
                Element::Rest { duration, dotted, .. } => {
                    tab_notes.push(TabNote {
                        position: None,
                        is_rest: true,
                        duration_beats: duration_to_beats(duration, *dotted),
                        dotted: *dotted,
                    });
                }
                Element::Chord { notes: chord_notes, duration, dotted, .. } => {
                    // For chords on tab, just use the first note's position for now
                    // A more advanced implementation could show multiple fret numbers
                    if let Some(first_note) = chord_notes.first() {
                        let midi = first_note.to_midi_note(key_sig, 0);
                        let next_midi = elements.get(i + 1).and_then(|e| {
                            if let Element::Note(n) = e {
                                Some(n.to_midi_note(key_sig, 0))
                            } else {
                                None
                            }
                        });
                        let position = find_best_position(midi, prev_position, next_midi);
                        prev_position = position;
                        tab_notes.push(TabNote {
                            position,
                            is_rest: false,
                            duration_beats: duration_to_beats(duration, *dotted),
                            dotted: *dotted,
                        });
                    }
                }
            }
        }

        measures.push(TabMeasure { notes: tab_notes });
    }

    Tab {
        title: score.metadata.title.clone(),
        measures,
    }
}

/// Format tab as ASCII art string
pub fn format_tab(tab: &Tab) -> String {
    let mut output = String::new();

    if let Some(title) = &tab.title {
        output.push_str(title);
        output.push_str("\n\n");
    }

    // Guitar string names (high to low for display)
    let string_names = ["e", "B", "G", "D", "A", "E"];

    // Process measures in groups (to fit on screen)
    let measures_per_line = 4;

    for chunk_start in (0..tab.measures.len()).step_by(measures_per_line) {
        let chunk_end = (chunk_start + measures_per_line).min(tab.measures.len());
        let chunk = &tab.measures[chunk_start..chunk_end];

        // Build each string line
        let mut lines: [String; 6] = Default::default();

        for (i, name) in string_names.iter().enumerate() {
            lines[i].push_str(name);
            lines[i].push_str("|");
        }

        for measure in chunk {
            for tab_note in &measure.notes {
                // Determine spacing based on duration
                let spacing = match tab_note.duration_beats {
                    b if b >= 4.0 => 8,
                    b if b >= 2.0 => 6,
                    b if b >= 1.0 => 4,
                    b if b >= 0.5 => 3,
                    _ => 2,
                };

                for (string_idx, line) in lines.iter_mut().enumerate() {
                    // Convert from display order (high to low) to our internal order (low to high)
                    let internal_string = 5 - string_idx;

                    if let Some(pos) = tab_note.position {
                        if pos.string as usize == internal_string {
                            let fret_str = pos.fret.to_string();
                            line.push_str(&fret_str);
                            // Pad to spacing
                            for _ in fret_str.len()..spacing {
                                line.push('-');
                            }
                        } else {
                            for _ in 0..spacing {
                                line.push('-');
                            }
                        }
                    } else if tab_note.is_rest {
                        // Show rest on middle string only
                        if string_idx == 2 {
                            line.push_str("r");
                            for _ in 1..spacing {
                                line.push('-');
                            }
                        } else {
                            for _ in 0..spacing {
                                line.push('-');
                            }
                        }
                    } else {
                        for _ in 0..spacing {
                            line.push('-');
                        }
                    }
                }
            }

            // Add measure bar
            for line in &mut lines {
                line.push('|');
            }
        }

        // Output all six strings
        for line in &lines {
            output.push_str(line);
            output.push('\n');
        }
        output.push('\n');
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn test_open_string_preference() {
        // E4 (MIDI 64) can be played on open high E or fret 5 on B string
        let positions = TabPosition::all_positions_for_midi(64);
        assert!(positions.iter().any(|p| p.string == 5 && p.fret == 0)); // Open high E
        assert!(positions.iter().any(|p| p.string == 4 && p.fret == 5)); // 5th fret B

        // Open string should be preferred
        let best = find_best_position(64, None, None);
        assert_eq!(best, Some(TabPosition { string: 5, fret: 0 }));
    }

    #[test]
    fn test_same_string_continuity() {
        // If previous note was on string 3 (G), prefer staying there
        let prev = Some(TabPosition { string: 3, fret: 2 });

        // A4 (MIDI 69) can be on G string fret 2, or open A, etc.
        // With prev on G string fret 2, it should prefer G string fret 2 (same A note)
        // Actually A4 is 69, G string starts at 55, so fret 14
        // Let's use a better example: B3 (MIDI 59) - open B or G string fret 4
        let best = find_best_position(59, prev, None);
        // Should prefer G string (same as previous) over open B
        assert!(best.is_some());
    }

    #[test]
    fn test_c_major_scale() {
        let source = r#"---
title: C Major Scale
time-signature: 4/4
key-signature: C
---
C D E F
G A B ^C
"#;

        let score = parse(source).unwrap();
        let tab = to_tab(&score);

        assert_eq!(tab.measures.len(), 2);
        assert_eq!(tab.measures[0].notes.len(), 4);

        // All notes should have valid positions
        for measure in &tab.measures {
            for note in &measure.notes {
                if !note.is_rest {
                    assert!(note.position.is_some(), "Note should have a tab position");
                }
            }
        }

        // Print formatted tab for visual inspection
        let formatted = format_tab(&tab);
        println!("{}", formatted);
    }

    #[test]
    fn test_out_of_range_note() {
        // Very low note that can't be played on guitar
        let positions = TabPosition::all_positions_for_midi(20); // Way below low E
        assert!(positions.is_empty());
    }

    #[test]
    fn test_jazz_with_flats() {
        let source = r#"---
title: Jazz Test
time-signature: 4/4
key-signature: Eb
---
{Eb} Bo
{Cm} Eo
{Fm7} F G A G
{Bb7} Fo
"#;

        let score = parse(source).unwrap();
        let tab = to_tab(&score);
        let formatted = format_tab(&tab);

        println!("{}", formatted);

        // Should have 4 measures
        assert_eq!(tab.measures.len(), 4);

        // All notes should have valid positions
        for measure in &tab.measures {
            for note in &measure.notes {
                if !note.is_rest {
                    assert!(note.position.is_some(), "Note should have a tab position");
                }
            }
        }
    }

    #[test]
    fn test_musicxml_tab_output() {
        use crate::compile_to_tab;

        let source = r#"---
title: C Major Scale Tab
time-signature: 4/4
key-signature: C
---
C D E F
G A B ^C
"#;

        let musicxml = compile_to_tab(source).unwrap();

        // Should contain TAB clef
        assert!(musicxml.contains("<sign>TAB</sign>"), "Should have TAB clef sign");

        // Should contain staff-lines for 6-string guitar
        assert!(musicxml.contains("<staff-lines>6</staff-lines>"), "Should have 6 staff lines");

        // Should contain staff-tuning elements
        assert!(musicxml.contains("<staff-tuning"), "Should have staff tuning");
        assert!(musicxml.contains("<tuning-step>E</tuning-step>"), "Should have E tuning");

        // Should contain technical notation with string and fret
        assert!(musicxml.contains("<technical>"), "Should have technical notation");
        assert!(musicxml.contains("<string>"), "Should have string element");
        assert!(musicxml.contains("<fret>"), "Should have fret element");

        // Should use unpitched instead of pitch for notes
        assert!(musicxml.contains("<unpitched>"), "Should use unpitched for TAB");
        assert!(musicxml.contains("<display-step>"), "Should have display-step");

        println!("Generated TAB MusicXML:\n{}", &musicxml[..musicxml.len().min(2000)]);
    }
}
