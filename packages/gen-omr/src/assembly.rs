use crate::classifier::{
    count_beams_for_stem, merge_stems_with_heads, ClassifiedSymbol, SymbolKind,
};
use crate::staff::StaffGroup;

/// A recognized musical event before final pitch/duration assignment.
#[derive(Debug, Clone)]
pub enum EventType {
    Note {
        pitch_position: i32, // Staff position (0 = top line)
        duration: gen::Duration,
        dotted: bool,
    },
    Rest {
        duration: gen::Duration,
    },
    Chord {
        pitches: Vec<i32>, // Multiple staff positions
        duration: gen::Duration,
        dotted: bool,
    },
    Barline,
}

/// A musical event with its x-position for ordering.
#[derive(Debug, Clone)]
pub struct MusicalEvent {
    pub event: EventType,
    pub x: f64,
    pub measure_idx: usize,
}

/// Assemble classified symbols into musical events.
/// This is the main entry point for converting symbols into music.
pub fn assemble_events(symbols: &[ClassifiedSymbol], staff: &StaffGroup) -> Vec<MusicalEvent> {
    let s = staff.staff_space;

    // 1. Find barlines to partition into measures
    let mut barline_xs: Vec<f64> = symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Barline)
        .map(|s| s.component.center_x())
        .collect();
    barline_xs.sort_by(|a, b| a.partial_cmp(b).unwrap());

    // 2. Merge stems with note heads
    let head_stem_pairs = merge_stems_with_heads(symbols, s);

    // Track which components are already used in pairs
    let mut used_indices: std::collections::HashSet<usize> = std::collections::HashSet::new();
    for &(hi, si) in &head_stem_pairs {
        used_indices.insert(hi);
        used_indices.insert(si);
    }

    let mut events: Vec<MusicalEvent> = Vec::new();

    // 3. Process head+stem pairs
    for &(hi, si) in &head_stem_pairs {
        let head = &symbols[hi];
        let cx = head.component.center_x();
        let cy = head.component.center_y();

        // Determine duration from head type + beams
        let beam_count = count_beams_for_stem(si, symbols, s);
        let duration = match &head.kind {
            SymbolKind::FilledNoteHead => match beam_count {
                0 => gen::Duration::Quarter,
                1 => gen::Duration::Eighth,
                2 => gen::Duration::Sixteenth,
                _ => gen::Duration::ThirtySecond,
            },
            SymbolKind::HollowNoteHead => gen::Duration::Half,
            _ => gen::Duration::Quarter,
        };

        // Check for augmentation dot to the right
        let dotted = has_dot_to_right(cx, cy, symbols, s);

        // Convert y position to staff position
        let staff_pos = staff.y_to_staff_position(cy);
        let rounded_pos = staff_pos.round() as i32;

        let measure_idx = find_measure(cx, &barline_xs);

        events.push(MusicalEvent {
            event: EventType::Note {
                pitch_position: rounded_pos,
                duration,
                dotted,
            },
            x: cx,
            measure_idx,
        });
    }

    // 4. Process whole notes (no stem needed)
    for (i, sym) in symbols.iter().enumerate() {
        if used_indices.contains(&i) {
            continue;
        }
        if sym.kind == SymbolKind::WholeNote {
            let cx = sym.component.center_x();
            let cy = sym.component.center_y();
            let staff_pos = staff.y_to_staff_position(cy);
            let rounded_pos = staff_pos.round() as i32;
            let dotted = has_dot_to_right(cx, cy, symbols, s);
            let measure_idx = find_measure(cx, &barline_xs);

            events.push(MusicalEvent {
                event: EventType::Note {
                    pitch_position: rounded_pos,
                    duration: gen::Duration::Whole,
                    dotted,
                },
                x: cx,
                measure_idx,
            });
        }
    }

    // 5. Process hollow note heads without stems (also whole notes)
    for (i, sym) in symbols.iter().enumerate() {
        if used_indices.contains(&i) {
            continue;
        }
        if sym.kind == SymbolKind::HollowNoteHead {
            let cx = sym.component.center_x();
            let cy = sym.component.center_y();
            let staff_pos = staff.y_to_staff_position(cy);
            let rounded_pos = staff_pos.round() as i32;
            let dotted = has_dot_to_right(cx, cy, symbols, s);
            let measure_idx = find_measure(cx, &barline_xs);

            events.push(MusicalEvent {
                event: EventType::Note {
                    pitch_position: rounded_pos,
                    duration: gen::Duration::Whole,
                    dotted,
                },
                x: cx,
                measure_idx,
            });
        }
    }

    // 6. Process quarter rests
    for (i, sym) in symbols.iter().enumerate() {
        if used_indices.contains(&i) {
            continue;
        }
        if sym.kind == SymbolKind::QuarterRest {
            let cx = sym.component.center_x();
            let measure_idx = find_measure(cx, &barline_xs);

            events.push(MusicalEvent {
                event: EventType::Rest {
                    duration: gen::Duration::Quarter,
                },
                x: cx,
                measure_idx,
            });
        }
    }

    // 7. Add barline events
    for &bx in &barline_xs {
        let measure_idx = find_measure(bx, &barline_xs);
        events.push(MusicalEvent {
            event: EventType::Barline,
            x: bx,
            measure_idx,
        });
    }

    // 8. Group notes at the same x-position into chords
    events = group_chords(events, s);

    // Sort by x position
    events.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());

    events
}

/// Check if there's an augmentation dot to the right of a note head.
fn has_dot_to_right(head_x: f64, head_y: f64, symbols: &[ClassifiedSymbol], s: f64) -> bool {
    for sym in symbols {
        if sym.kind != SymbolKind::Dot {
            continue;
        }
        let dx = sym.component.center_x() - head_x;
        let dy = (sym.component.center_y() - head_y).abs();

        // Dot should be to the right and vertically close
        if dx > 0.0 && dx < s * 1.5 && dy < s * 0.6 {
            return true;
        }
    }
    false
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

/// Group notes at nearby x-positions into chords.
fn group_chords(events: Vec<MusicalEvent>, staff_space: f64) -> Vec<MusicalEvent> {
    let chord_threshold = staff_space * 0.5;
    let mut result: Vec<MusicalEvent> = Vec::new();

    let mut notes: Vec<MusicalEvent> = events
        .iter()
        .filter(|e| matches!(e.event, EventType::Note { .. }))
        .cloned()
        .collect();
    let non_notes: Vec<MusicalEvent> = events
        .into_iter()
        .filter(|e| !matches!(e.event, EventType::Note { .. }))
        .collect();

    notes.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());

    let mut i = 0;
    while i < notes.len() {
        let mut group = vec![i];
        let mut j = i + 1;

        while j < notes.len() && (notes[j].x - notes[i].x).abs() < chord_threshold {
            group.push(j);
            j += 1;
        }

        if group.len() == 1 {
            result.push(notes[i].clone());
        } else {
            // Merge into chord
            let mut pitches = Vec::new();
            let mut duration = gen::Duration::Quarter;
            let mut dotted = false;
            let avg_x = group.iter().map(|&idx| notes[idx].x).sum::<f64>() / group.len() as f64;

            for &idx in &group {
                if let EventType::Note {
                    pitch_position,
                    duration: d,
                    dotted: dot,
                } = &notes[idx].event
                {
                    pitches.push(*pitch_position);
                    duration = *d;
                    dotted = *dot;
                }
            }

            result.push(MusicalEvent {
                event: EventType::Chord {
                    pitches,
                    duration,
                    dotted,
                },
                x: avg_x,
                measure_idx: notes[group[0]].measure_idx,
            });
        }

        i = j;
    }

    result.extend(non_notes);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_measure() {
        let barlines = vec![100.0, 200.0, 300.0];
        assert_eq!(find_measure(50.0, &barlines), 0);
        assert_eq!(find_measure(150.0, &barlines), 1);
        assert_eq!(find_measure(250.0, &barlines), 2);
        assert_eq!(find_measure(350.0, &barlines), 3);
    }
}
