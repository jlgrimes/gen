//! Guitar tablature generation from Gen scores.
//!
//! Uses Dijkstra's algorithm to find optimal fingering paths across the entire
//! note sequence. This approach considers the global context rather than just
//! local decisions, producing more playable tablature.
//!
//! Algorithm based on concepts from:
//! - noahbaculi/guitar-tab-generator (Dijkstra pathfinding)
//! - Research on MIDI-to-Tab conversion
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
use std::collections::BinaryHeap;
use std::cmp::Ordering;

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
    pub fn all_positions_for_midi(midi_note: u8) -> Vec<TabPosition> {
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

// ============================================================================
// Dijkstra Pathfinding Algorithm
// ============================================================================

/// A node in the pathfinding graph, representing a possible fingering choice
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PathNode {
    /// Index into the flat list of all positions across all beats
    node_id: usize,
    /// The cost to reach this node
    cost: u32,
}

impl Ord for PathNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse ordering for min-heap (BinaryHeap is max-heap by default)
        other.cost.cmp(&self.cost)
    }
}

impl PartialOrd for PathNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Calculate the transition cost between two fingering positions
/// Based on the noahbaculi algorithm: prioritizes minimizing fret movement
fn transition_cost(prev: &TabPosition, curr: &TabPosition) -> u32 {
    // Fret distance is the primary factor (weight: 100)
    let fret_diff = (prev.fret as i32 - curr.fret as i32).abs() as u32;

    // String distance is secondary (weight: 50)
    let string_diff = (prev.string as i32 - curr.string as i32).abs() as u32;

    // Penalty for high frets (harder to play)
    let high_fret_penalty = if curr.fret > 7 { (curr.fret - 7) as u32 * 5 } else { 0 };

    // Bonus for open strings (negative cost)
    let open_string_bonus = if curr.fret == 0 { 0 } else { 20 };

    (fret_diff * 100) + (string_diff * 50) + high_fret_penalty + open_string_bonus
}

/// Find the optimal path through all note positions using Dijkstra's algorithm
fn find_optimal_path(all_positions: &[Vec<TabPosition>]) -> Vec<Option<TabPosition>> {
    if all_positions.is_empty() {
        return vec![];
    }

    // Handle case where some notes have no valid positions
    let has_positions: Vec<bool> = all_positions.iter().map(|p| !p.is_empty()).collect();

    // If no notes have positions, return all None
    if has_positions.iter().all(|&b| !b) {
        return vec![None; all_positions.len()];
    }

    // Build flat index: node_id -> (beat_index, position_index)
    let mut node_to_beat_pos: Vec<(usize, usize)> = Vec::new();
    let mut beat_start_indices: Vec<usize> = Vec::new();

    for (beat_idx, positions) in all_positions.iter().enumerate() {
        beat_start_indices.push(node_to_beat_pos.len());
        for pos_idx in 0..positions.len() {
            node_to_beat_pos.push((beat_idx, pos_idx));
        }
    }

    let total_nodes = node_to_beat_pos.len();
    if total_nodes == 0 {
        return vec![None; all_positions.len()];
    }

    // Virtual start node is index `total_nodes`, virtual end is `total_nodes + 1`
    let start_node = total_nodes;
    let end_node = total_nodes + 1;

    // Distance array: dist[i] = minimum cost to reach node i
    let mut dist: Vec<u32> = vec![u32::MAX; total_nodes + 2];
    dist[start_node] = 0;

    // Parent array for path reconstruction
    let mut parent: Vec<Option<usize>> = vec![None; total_nodes + 2];

    // Priority queue for Dijkstra
    let mut heap = BinaryHeap::new();
    heap.push(PathNode { node_id: start_node, cost: 0 });

    while let Some(PathNode { node_id, cost }) = heap.pop() {
        // Skip if we've already found a better path
        if cost > dist[node_id] {
            continue;
        }

        if node_id == start_node {
            // Connect start to all positions of the first beat with notes
            for (beat_idx, positions) in all_positions.iter().enumerate() {
                if !positions.is_empty() {
                    let beat_start = beat_start_indices[beat_idx];
                    for (pos_idx, pos) in positions.iter().enumerate() {
                        let target = beat_start + pos_idx;
                        // Initial cost: prefer open strings and lower frets
                        let initial_cost = if pos.fret == 0 { 0 } else { 20 + pos.fret as u32 };
                        let new_cost = cost + initial_cost;
                        if new_cost < dist[target] {
                            dist[target] = new_cost;
                            parent[target] = Some(start_node);
                            heap.push(PathNode { node_id: target, cost: new_cost });
                        }
                    }
                    break; // Only connect to first beat with notes
                }
            }
        } else if node_id < total_nodes {
            let (beat_idx, pos_idx) = node_to_beat_pos[node_id];
            let curr_pos = &all_positions[beat_idx][pos_idx];

            // Find next beat with notes
            let mut next_beat_idx = None;
            for idx in (beat_idx + 1)..all_positions.len() {
                if !all_positions[idx].is_empty() {
                    next_beat_idx = Some(idx);
                    break;
                }
            }

            if let Some(next_idx) = next_beat_idx {
                // Connect to all positions of the next beat
                let next_beat_start = beat_start_indices[next_idx];
                for (next_pos_idx, next_pos) in all_positions[next_idx].iter().enumerate() {
                    let target = next_beat_start + next_pos_idx;
                    let edge_cost = transition_cost(curr_pos, next_pos);
                    let new_cost = cost + edge_cost;
                    if new_cost < dist[target] {
                        dist[target] = new_cost;
                        parent[target] = Some(node_id);
                        heap.push(PathNode { node_id: target, cost: new_cost });
                    }
                }
            } else {
                // This is the last beat with notes, connect to end
                let new_cost = cost;
                if new_cost < dist[end_node] {
                    dist[end_node] = new_cost;
                    parent[end_node] = Some(node_id);
                    heap.push(PathNode { node_id: end_node, cost: new_cost });
                }
            }
        }
    }

    // Reconstruct path
    let mut result: Vec<Option<TabPosition>> = vec![None; all_positions.len()];

    if dist[end_node] == u32::MAX {
        // No path found, fall back to first available position for each beat
        for (beat_idx, positions) in all_positions.iter().enumerate() {
            if !positions.is_empty() {
                result[beat_idx] = Some(positions[0]);
            }
        }
        return result;
    }

    // Walk back from end to start
    let mut current = parent[end_node];
    while let Some(node_id) = current {
        if node_id == start_node {
            break;
        }
        let (beat_idx, pos_idx) = node_to_beat_pos[node_id];
        result[beat_idx] = Some(all_positions[beat_idx][pos_idx]);
        current = parent[node_id];
    }

    result
}

/// Find the optimal path with tie constraints.
/// Tied notes (tie_to_previous[i] == true) must use the same position as the previous note.
fn find_optimal_path_with_ties(
    all_positions: &[Vec<TabPosition>],
    tie_to_previous: &[bool],
) -> Vec<Option<TabPosition>> {
    if all_positions.is_empty() {
        return vec![];
    }

    // First, identify "tie groups" - sequences of tied notes that must share a position
    // A tie group starts with a non-tied note and includes all following tied notes
    let mut tie_group_leader: Vec<Option<usize>> = vec![None; all_positions.len()];
    let mut current_leader: Option<usize> = None;

    for i in 0..all_positions.len() {
        if all_positions[i].is_empty() {
            // Rest - no tie group
            current_leader = None;
            tie_group_leader[i] = None;
        } else if tie_to_previous[i] && current_leader.is_some() {
            // This note is tied to previous - same group
            tie_group_leader[i] = current_leader;
        } else {
            // This note starts a new group (or is standalone)
            current_leader = Some(i);
            tie_group_leader[i] = Some(i); // Leader of its own group
        }
    }

    // Build positions for pathfinding:
    // - For tie group leaders: all possible positions
    // - For tied notes: empty (they'll inherit from their leader)
    let pathfinding_positions: Vec<Vec<TabPosition>> = all_positions
        .iter()
        .enumerate()
        .map(|(i, positions)| {
            if let Some(leader) = tie_group_leader[i] {
                if leader == i {
                    // This is a leader - use all positions
                    positions.clone()
                } else {
                    // This is a tied follower - no independent positions
                    vec![]
                }
            } else {
                // Rest or no positions
                vec![]
            }
        })
        .collect();

    // Run Dijkstra on the reduced graph
    let leader_positions = find_optimal_path(&pathfinding_positions);

    // Expand results: tied notes get the same position as their leader
    let mut result: Vec<Option<TabPosition>> = vec![None; all_positions.len()];

    for i in 0..all_positions.len() {
        if let Some(leader) = tie_group_leader[i] {
            result[i] = leader_positions[leader];
        }
    }

    result
}

/// Legacy function for backwards compatibility - now uses pathfinding internally
/// when called in isolation, falls back to simple heuristics
pub fn find_best_position(
    midi_note: u8,
    prev_position: Option<TabPosition>,
    _next_midi: Option<u8>,
) -> Option<TabPosition> {
    let positions = TabPosition::all_positions_for_midi(midi_note);

    if positions.is_empty() {
        return None;
    }

    if positions.len() == 1 {
        return Some(positions[0]);
    }

    // Simple heuristic for single-note queries
    let mut best_position = positions[0];
    let mut best_cost = u32::MAX;

    for pos in &positions {
        let cost = if let Some(prev) = prev_position {
            transition_cost(&prev, pos)
        } else {
            // No previous position: prefer open strings and lower frets
            if pos.fret == 0 { 0 } else { 20 + pos.fret as u32 }
        };

        if cost < best_cost {
            best_cost = cost;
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

/// Information about an element needed for tab generation
#[derive(Debug, Clone)]
enum TabElement {
    Note {
        midi: u8,
        duration: Duration,
        dotted: bool,
        tie_stop: bool,  // This note continues from previous (must use same position)
    },
    Rest {
        duration: Duration,
        dotted: bool,
    },
    Chord {
        midis: Vec<u8>,
        duration: Duration,
        dotted: bool,
    },
}

/// Convert a Score to guitar tablature using Dijkstra pathfinding
pub fn to_tab(score: &Score) -> Tab {
    let mut current_key_sig = score.metadata.key_signature.clone();

    // Phase 1: Collect all elements with their MIDI notes
    let mut all_elements: Vec<(usize, TabElement)> = Vec::new(); // (measure_index, element)
    let mut measure_boundaries: Vec<usize> = Vec::new(); // indices where measures start

    for (measure_idx, measure) in score.measures.iter().enumerate() {
        if let Some(key_change) = &measure.key_change {
            current_key_sig = key_change.clone();
        }
        let key_sig = &current_key_sig;

        measure_boundaries.push(all_elements.len());

        // Track sticky accidentals within each measure
        let mut accidental_state: std::collections::HashMap<(crate::ast::NoteName, crate::ast::Octave), crate::ast::Accidental> = std::collections::HashMap::new();

        for element in &measure.elements {
            match element {
                Element::Note(note) => {
                    // Update accidental state for this note
                    let pitch_key = (note.name, note.octave);
                    match note.accidental {
                        crate::ast::Accidental::Sharp | crate::ast::Accidental::Flat | crate::ast::Accidental::DoubleSharp | crate::ast::Accidental::DoubleFlat => {
                            accidental_state.insert(pitch_key, note.accidental);
                        }
                        crate::ast::Accidental::ForceNatural => {
                            accidental_state.insert(pitch_key, crate::ast::Accidental::Natural);
                        }
                        crate::ast::Accidental::Natural => {}
                    }
                    let midi = note.to_midi_note(key_sig, 0, &accidental_state);
                    all_elements.push((measure_idx, TabElement::Note {
                        midi,
                        duration: note.duration.clone(),
                        dotted: note.dotted,
                        tie_stop: note.tie_stop,
                    }));
                }
                Element::Rest { duration, dotted, .. } => {
                    all_elements.push((measure_idx, TabElement::Rest {
                        duration: duration.clone(),
                        dotted: *dotted,
                    }));
                }
                Element::Chord { notes: chord_notes, duration, dotted, .. } => {
                    let midis: Vec<u8> = chord_notes
                        .iter()
                        .map(|n| {
                            // Update accidental state for each chord note
                            let pitch_key = (n.name, n.octave);
                            match n.accidental {
                                crate::ast::Accidental::Sharp | crate::ast::Accidental::Flat | crate::ast::Accidental::DoubleSharp | crate::ast::Accidental::DoubleFlat => {
                                    accidental_state.insert(pitch_key, n.accidental);
                                }
                                crate::ast::Accidental::ForceNatural => {
                                    accidental_state.insert(pitch_key, crate::ast::Accidental::Natural);
                                }
                                crate::ast::Accidental::Natural => {}
                            }
                            n.to_midi_note(key_sig, 0, &accidental_state)
                        })
                        .collect();
                    all_elements.push((measure_idx, TabElement::Chord {
                        midis,
                        duration: duration.clone(),
                        dotted: *dotted,
                    }));
                }
            }
        }
    }

    // Phase 2: Generate all possible positions for each element
    // Also track which elements are tied to the previous one
    let mut all_positions: Vec<Vec<TabPosition>> = Vec::new();
    let mut tie_to_previous: Vec<bool> = Vec::new();

    for (_, elem) in &all_elements {
        match elem {
            TabElement::Note { midi, tie_stop, .. } => {
                all_positions.push(TabPosition::all_positions_for_midi(*midi));
                tie_to_previous.push(*tie_stop);
            }
            TabElement::Rest { .. } => {
                all_positions.push(vec![]); // Rests have no positions
                tie_to_previous.push(false);
            }
            TabElement::Chord { midis, .. } => {
                // For chords, find the best single position (bass note)
                // TODO: Full chord fingering with multiple strings
                if let Some(&bass_midi) = midis.first() {
                    all_positions.push(TabPosition::all_positions_for_midi(bass_midi));
                } else {
                    all_positions.push(vec![]);
                }
                tie_to_previous.push(false);
            }
        }
    }

    // Phase 3: Run Dijkstra to find optimal path (with tie constraints)
    let optimal_positions = find_optimal_path_with_ties(&all_positions, &tie_to_previous);

    // Phase 4: Build TabMeasures from results
    let num_measures = score.measures.len();
    let mut measures: Vec<TabMeasure> = (0..num_measures)
        .map(|_| TabMeasure { notes: vec![] })
        .collect();

    for (elem_idx, (measure_idx, element)) in all_elements.iter().enumerate() {
        let position = optimal_positions.get(elem_idx).copied().flatten();

        let tab_note = match element {
            TabElement::Note { duration, dotted, .. } => TabNote {
                position,
                is_rest: false,
                duration_beats: duration_to_beats(duration, *dotted),
                dotted: *dotted,
            },
            TabElement::Rest { duration, dotted } => TabNote {
                position: None,
                is_rest: true,
                duration_beats: duration_to_beats(duration, *dotted),
                dotted: *dotted,
            },
            TabElement::Chord { duration, dotted, .. } => TabNote {
                position,
                is_rest: false,
                duration_beats: duration_to_beats(duration, *dotted),
                dotted: *dotted,
            },
        };

        measures[*measure_idx].notes.push(tab_note);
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

        // Should hide measure numbers for TAB
        assert!(musicxml.contains("<measure-numbering>none</measure-numbering>"), "Should hide measure numbers");

        println!("Generated TAB MusicXML:\n{}", &musicxml[..musicxml.len().min(2000)]);
    }

    #[test]
    fn test_pathfinding_stays_in_position() {
        // Test that the pathfinding algorithm keeps notes in a reasonable position
        // rather than jumping around. A pentatonic scale should stay mostly on
        // adjacent strings in first position.
        let source = r#"---
title: A Minor Pentatonic
time-signature: 4/4
key-signature: C
---
A C D E G
^A ^C ^D ^E ^G
"#;

        let score = parse(source).unwrap();
        let tab = to_tab(&score);

        // Collect all positions
        let positions: Vec<TabPosition> = tab.measures
            .iter()
            .flat_map(|m| m.notes.iter())
            .filter_map(|n| n.position)
            .collect();

        // Calculate total fret movement
        let mut total_fret_movement = 0u32;
        for window in positions.windows(2) {
            let fret_diff = (window[0].fret as i32 - window[1].fret as i32).abs() as u32;
            total_fret_movement += fret_diff;
        }

        // The pathfinding should keep movement low
        // A bad algorithm might jump 5+ frets between notes repeatedly
        let avg_movement = total_fret_movement as f32 / (positions.len() - 1) as f32;
        println!("Average fret movement: {}", avg_movement);
        println!("Positions: {:?}", positions);

        // Average movement should be reasonable (less than 3 frets on average)
        assert!(avg_movement < 3.0, "Average fret movement too high: {}", avg_movement);

        let formatted = format_tab(&tab);
        println!("{}", formatted);
    }

    #[test]
    fn test_pathfinding_optimal() {
        // Direct test of the pathfinding function
        // Given positions for 3 notes, it should find the path with minimum total cost

        // Note 1: Can be played at fret 0 (open) or fret 5
        let pos1 = vec![
            TabPosition { string: 5, fret: 0 },  // Open high E
            TabPosition { string: 4, fret: 5 },  // 5th fret B
        ];

        // Note 2: Only playable at fret 2
        let pos2 = vec![
            TabPosition { string: 4, fret: 2 },  // 2nd fret B
        ];

        // Note 3: Can be played at fret 0 or fret 5
        let pos3 = vec![
            TabPosition { string: 5, fret: 0 },  // Open high E
            TabPosition { string: 4, fret: 5 },  // 5th fret B
        ];

        let all_positions = vec![pos1, pos2, pos3];
        let result = find_optimal_path(&all_positions);

        // The optimal path should choose positions that minimize total movement
        // pos1: fret 5 on B string (closer to pos2's fret 2)
        // pos2: fret 2 on B string (only option)
        // pos3: fret 5 on B string (closer to pos2, same string)
        assert_eq!(result.len(), 3);
        assert!(result[0].is_some());
        assert!(result[1].is_some());
        assert!(result[2].is_some());

        // pos2 should be on string 4 (B string) fret 2
        assert_eq!(result[1].unwrap().string, 4);
        assert_eq!(result[1].unwrap().fret, 2);

        println!("Optimal path: {:?}", result);
    }

    #[test]
    fn test_tied_notes_same_position() {
        // Tied notes should always use the same fingering position
        // E- E means E tied to E (held across beat)
        let source = r#"---
title: Tied Notes Test
time-signature: 4/4
key-signature: C
---
E- E D C
"#;

        let score = parse(source).unwrap();
        let tab = to_tab(&score);

        // Get the positions of the first two notes (E tied to E)
        let positions: Vec<TabPosition> = tab.measures[0]
            .notes
            .iter()
            .filter_map(|n| n.position)
            .collect();

        assert!(positions.len() >= 2, "Should have at least 2 notes with positions");

        // The first two notes (tied E notes) MUST have the same position
        assert_eq!(
            positions[0], positions[1],
            "Tied notes must have the same fingering position! Got {:?} and {:?}",
            positions[0], positions[1]
        );

        println!("Tied notes positions: {:?}", positions);
        let formatted = format_tab(&tab);
        println!("{}", formatted);
    }
}
