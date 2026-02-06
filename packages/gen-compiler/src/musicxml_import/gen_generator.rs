//! Gen syntax generator from AST
//!
//! This module converts a Gen AST (Score) back into Gen source code.
//! It handles:
//! - Metadata generation (YAML frontmatter)
//! - Note formatting with octave, accidental, and duration modifiers
//! - Chord notation
//! - Slurs and ties
//! - Bracket groups for tuplets and rhythm grouping
//! - Repeats and endings
//! - Key/tempo/time signature changes

use crate::{
    gen_syntax::{
        duration_suffix, dynamic_prefix, key_signature_to_string, note_name_char, octave_prefix,
        tempo_to_string,
    },
    Accidental, Duration, Element, Ending, KeySignature, Measure, Mode, Note, Octave, Score,
    TupletInfo,
};
use std::fmt::Write;

/// Generate Gen source code from a Score AST
pub fn generate_gen(score: &Score) -> String {
    let mut output = String::new();

    // Generate music content first (Gen prefers music before metadata)
    let music_content = if score.is_multi_part() {
        generate_multi_part_music(&score.parts, &score.metadata)
    } else {
        generate_single_part_music(&score.measures, &score.metadata)
    };

    output.push_str(&music_content);

    // Add metadata at the end
    let metadata = generate_metadata(&score.metadata);
    if !metadata.is_empty() {
        if !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        output.push_str(&metadata);
    }

    output
}

/// Generate YAML metadata block
fn generate_metadata(metadata: &crate::Metadata) -> String {
    let mut lines = Vec::new();

    if let Some(ref title) = metadata.title {
        lines.push(format!("title: {}", title));
    }

    if let Some(ref composer) = metadata.composer {
        lines.push(format!("composer: {}", composer));
    }

    // Time signature (only if not default 4/4)
    if metadata.time_signature.beats != 4 || metadata.time_signature.beat_type != 4 {
        lines.push(format!(
            "time-signature: {}/{}",
            metadata.time_signature.beats, metadata.time_signature.beat_type
        ));
    }

    // Key signature (only if not C major)
    if metadata.key_signature.fifths != 0 || metadata.key_signature.mode != Mode::Major {
        let key_str = key_signature_to_string(&metadata.key_signature);
        lines.push(format!("key-signature: {}", key_str));
    }

    // Tempo
    if let Some(ref tempo) = metadata.tempo {
        let tempo_str = tempo_to_string(tempo);
        lines.push(format!("tempo: {}", tempo_str));
    }

    if lines.is_empty() {
        String::new()
    } else {
        format!("---\n{}\n---\n", lines.join("\n"))
    }
}


/// Generate music content for single-part score
fn generate_single_part_music(measures: &[Measure], metadata: &crate::Metadata) -> String {
    let mut output = String::new();

    for measure in measures {
        let measure_str = generate_measure(measure, metadata);
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&measure_str);
    }

    output
}

/// Generate music content for multi-part score
fn generate_multi_part_music(parts: &[crate::Part], metadata: &crate::Metadata) -> String {
    // For multi-part scores, we'd need instrument headers
    // For now, just concatenate parts with comments
    let mut output = String::new();

    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            output.push_str("\n\n");
        }
        output.push_str(&format!("# {}\n", part.instrument.name()));

        for measure in &part.measures {
            let measure_str = generate_measure(measure, metadata);
            output.push_str(&measure_str);
            output.push('\n');
        }
    }

    output
}

/// Generate a single measure
fn generate_measure(measure: &Measure, metadata: &crate::Metadata) -> String {
    let mut output = String::new();

    // Pickup measure annotation
    if measure.is_pickup {
        output.push_str("@pickup ");
    }

    // Repeat start
    if measure.repeat_start {
        output.push_str("<repeat> ");
    }

    // Ending marker
    if let Some(ending) = &measure.ending {
        match ending {
            Ending::First => output.push_str("@1. "),
            Ending::Second => output.push_str("@2. "),
        }
    }

    // Key change annotation
    if let Some(ref key) = measure.key_change {
        let key_str = key_signature_to_string(key);
        let _ = write!(output, "@key:{} ", key_str);
    }

    // Tempo change annotation
    if let Some(ref tempo) = measure.tempo_change {
        let tempo_str = tempo_to_string(tempo);
        // Remove quotes for annotation
        let clean_tempo = tempo_str.trim_matches('"');
        let _ = write!(output, "@tempo:{} ", clean_tempo);
    }

    // Time signature change annotation
    if let Some(ref time) = measure.time_sig_change {
        let _ = write!(output, "@time:{}/{} ", time.beats, time.beat_type);
    }

    // Generate elements with intelligent grouping
    let elements_str = generate_elements(&measure.elements, &metadata.key_signature);
    output.push_str(&elements_str);

    // Repeat end
    if measure.repeat_end {
        output.push_str(" </repeat>");
    }

    // Additional voices
    for voice in &measure.voices {
        output.push_str("\n&& ");
        let voice_str = generate_elements(voice, &metadata.key_signature);
        output.push_str(&voice_str);
    }

    output
}

/// Generate elements with intelligent grouping for tuplets and rhythms
fn generate_elements(elements: &[Element], key_sig: &KeySignature) -> String {
    let mut output = String::new();
    let mut i = 0;

    while i < elements.len() {
        if !output.is_empty() {
            output.push(' ');
        }

        // Check for slur start
        let slur_start = match &elements[i] {
            Element::Note(n) => n.slur_start,
            Element::Chord { slur_start, .. } => *slur_start,
            _ => false,
        };

        if slur_start {
            output.push_str("<~> ");
        }

        // Check for tuplet group
        if let Some(tuplet) = get_tuplet_info(&elements[i]) {
            if tuplet.is_start || is_tuplet_start_candidate(&elements, i) {
                // Find the end of this tuplet group
                let group_end = find_tuplet_group_end(&elements, i, tuplet.actual_notes);
                let group = &elements[i..=group_end];

                // Generate the tuplet group
                let group_str = generate_tuplet_group(group, tuplet, key_sig);
                output.push_str(&group_str);

                // Check for slur end within the group
                let slur_stop = group.iter().any(|e| match e {
                    Element::Note(n) => n.slur_stop,
                    Element::Chord { slur_stop, .. } => *slur_stop,
                    _ => false,
                });
                if slur_stop {
                    output.push_str(" </~>");
                }

                i = group_end + 1;
                continue;
            }
        }

        // Generate single element
        let elem_str = generate_element(&elements[i], key_sig);
        output.push_str(&elem_str);

        // Check for slur end
        let slur_stop = match &elements[i] {
            Element::Note(n) => n.slur_stop,
            Element::Chord { slur_stop, .. } => *slur_stop,
            _ => false,
        };
        if slur_stop {
            output.push_str(" </~>");
        }

        i += 1;
    }

    output
}

/// Get tuplet info from an element
fn get_tuplet_info(element: &Element) -> Option<TupletInfo> {
    match element {
        Element::Note(n) => n.tuplet.clone(),
        Element::Rest { tuplet, .. } => tuplet.clone(),
        Element::Chord { tuplet, .. } => tuplet.clone(),
    }
}

/// Check if this element could be the start of a tuplet (even without is_start flag)
fn is_tuplet_start_candidate(elements: &[Element], index: usize) -> bool {
    if index > 0 {
        // Check if previous element has a different tuplet or no tuplet
        let prev_tuplet = get_tuplet_info(&elements[index - 1]);
        let curr_tuplet = get_tuplet_info(&elements[index]);

        match (prev_tuplet, curr_tuplet) {
            (None, Some(_)) => true,
            (Some(p), Some(c)) => p.actual_notes != c.actual_notes,
            _ => false,
        }
    } else {
        get_tuplet_info(&elements[index]).is_some()
    }
}

/// Find the end of a tuplet group
fn find_tuplet_group_end(elements: &[Element], start: usize, actual_notes: u8) -> usize {
    let mut count = 0;
    for i in start..elements.len() {
        if let Some(tuplet) = get_tuplet_info(&elements[i]) {
            if tuplet.actual_notes == actual_notes {
                count += 1;
                if count == actual_notes as usize || tuplet.is_stop {
                    return i;
                }
            } else {
                return if i > start { i - 1 } else { start };
            }
        } else {
            return if i > start { i - 1 } else { start };
        }
    }
    elements.len() - 1
}

/// Generate a tuplet group like [C D E]3
fn generate_tuplet_group(elements: &[Element], tuplet: TupletInfo, key_sig: &KeySignature) -> String {
    // Check if all elements share the same rhythm (can use bracket group)
    let first_duration = get_element_duration(&elements[0]);
    let first_dotted = get_element_dotted(&elements[0]);
    let all_same_rhythm = elements.iter().all(|e| {
        get_element_duration(e) == first_duration && get_element_dotted(e) == first_dotted
    });

    // Check if all elements share the same octave (can factor out)
    let first_octave = get_element_octave(&elements[0]);
    let all_same_octave =
        first_octave.is_some() && elements.iter().all(|e| get_element_octave(e) == first_octave);

    let mut output = String::new();

    // Octave prefix if all same
    if all_same_octave {
        if let Some(oct) = first_octave {
            output.push_str(octave_prefix(oct));
        }
    }

    output.push('[');

    for (i, elem) in elements.iter().enumerate() {
        if i > 0 {
            output.push(' ');
        }
        // Generate element without rhythm (will be added to bracket) and possibly without octave
        let elem_str = generate_element_for_group(elem, key_sig, all_same_rhythm, all_same_octave);
        output.push_str(&elem_str);
    }

    output.push(']');

    // Tuplet number
    let _ = write!(output, "{}", tuplet.actual_notes);

    // Rhythm suffix (if all same)
    if all_same_rhythm {
        output.push_str(duration_suffix(first_duration));
        if first_dotted {
            output.push('*');
        }
    }

    output
}

/// Generate a single element
fn generate_element(element: &Element, key_sig: &KeySignature) -> String {
    match element {
        Element::Note(note) => generate_note(note, key_sig),
        Element::Rest {
            duration,
            dotted,
            dynamic,
            ..
        } => {
            let mut s = String::new();
            // Dynamic prefix
            s.push_str(dynamic_prefix(*dynamic));
            s.push('$');
            s.push_str(duration_suffix(*duration));
            if *dotted {
                s.push('*');
            }
            s
        }
        Element::Chord {
            notes,
            duration,
            dotted,
            dynamic,
            ..
        } => {
            let mut s = String::new();
            // Dynamic prefix
            s.push_str(dynamic_prefix(*dynamic));
            s.push('(');
            for (i, note) in notes.iter().enumerate() {
                if i > 0 {
                    s.push(' ');
                }
                // Notes in chord don't include rhythm
                s.push_str(&generate_note_without_rhythm(note, key_sig));
            }
            s.push(')');
            s.push_str(duration_suffix(*duration));
            if *dotted {
                s.push('*');
            }
            s
        }
    }
}

/// Generate element for use in a bracket group (possibly without rhythm/octave)
fn generate_element_for_group(
    element: &Element,
    key_sig: &KeySignature,
    skip_rhythm: bool,
    skip_octave: bool,
) -> String {
    match element {
        Element::Note(note) => {
            generate_note_for_group(note, key_sig, skip_rhythm, skip_octave)
        }
        Element::Rest {
            duration, dotted, ..
        } => {
            let mut s = String::from("$");
            if !skip_rhythm {
                s.push_str(duration_suffix(*duration));
                if *dotted {
                    s.push('*');
                }
            }
            s
        }
        Element::Chord { notes, duration, dotted, .. } => {
            let mut s = String::from("(");
            for (i, note) in notes.iter().enumerate() {
                if i > 0 {
                    s.push(' ');
                }
                s.push_str(&generate_note_for_group(note, key_sig, true, skip_octave));
            }
            s.push(')');
            if !skip_rhythm {
                s.push_str(duration_suffix(*duration));
                if *dotted {
                    s.push('*');
                }
            }
            s
        }
    }
}

/// Generate a single note
fn generate_note(note: &Note, key_sig: &KeySignature) -> String {
    let mut s = String::new();

    // Tie indicator
    if note.tie_stop && !note.tie_start {
        // This note ends a tie - in Gen, ties are written as note+note
        // We'll handle ties separately
    }

    // Dynamic prefix
    s.push_str(dynamic_prefix(note.dynamic));

    // Octave prefix
    s.push_str(octave_prefix(note.octave));

    // Note name
    s.push(note_name_char(note.name));

    // Accidental (only if different from key signature)
    let key_accidental = key_sig.accidental_for_note(note.name);
    match note.accidental {
        Accidental::Sharp if key_accidental != Accidental::Sharp => s.push('#'),
        Accidental::Flat if key_accidental != Accidental::Flat => s.push('b'),
        Accidental::ForceNatural => s.push('%'),
        Accidental::Natural if key_accidental != Accidental::Natural => s.push('%'),
        _ => {}
    }

    // Duration suffix
    s.push_str(duration_suffix(note.duration));

    // Dotted
    if note.dotted {
        s.push('*');
    }

    // Tie start (Gen uses + between tied notes)
    if note.tie_start {
        s.push('+');
    }

    s
}

/// Generate a note without rhythm (for use in chords)
fn generate_note_without_rhythm(note: &Note, key_sig: &KeySignature) -> String {
    let mut s = String::new();

    // Octave prefix
    s.push_str(octave_prefix(note.octave));

    // Note name
    s.push(note_name_char(note.name));

    // Accidental
    let key_accidental = key_sig.accidental_for_note(note.name);
    match note.accidental {
        Accidental::Sharp if key_accidental != Accidental::Sharp => s.push('#'),
        Accidental::Flat if key_accidental != Accidental::Flat => s.push('b'),
        Accidental::ForceNatural => s.push('%'),
        Accidental::Natural if key_accidental != Accidental::Natural => s.push('%'),
        _ => {}
    }

    s
}

/// Generate a note for bracket groups (conditionally skipping rhythm/octave)
fn generate_note_for_group(
    note: &Note,
    key_sig: &KeySignature,
    skip_rhythm: bool,
    skip_octave: bool,
) -> String {
    let mut s = String::new();

    // Octave prefix (unless skipped because group has common octave)
    if !skip_octave {
        s.push_str(octave_prefix(note.octave));
    }

    // Note name
    s.push(note_name_char(note.name));

    // Accidental
    let key_accidental = key_sig.accidental_for_note(note.name);
    match note.accidental {
        Accidental::Sharp if key_accidental != Accidental::Sharp => s.push('#'),
        Accidental::Flat if key_accidental != Accidental::Flat => s.push('b'),
        Accidental::ForceNatural => s.push('%'),
        Accidental::Natural if key_accidental != Accidental::Natural => s.push('%'),
        _ => {}
    }

    // Duration suffix (unless skipped)
    if !skip_rhythm {
        s.push_str(duration_suffix(note.duration));
        if note.dotted {
            s.push('*');
        }
    }

    // Tie
    if note.tie_start {
        s.push('+');
    }

    s
}


/// Get duration from element
fn get_element_duration(element: &Element) -> Duration {
    match element {
        Element::Note(n) => n.duration,
        Element::Rest { duration, .. } => *duration,
        Element::Chord { duration, .. } => *duration,
    }
}

/// Get dotted flag from element
fn get_element_dotted(element: &Element) -> bool {
    match element {
        Element::Note(n) => n.dotted,
        Element::Rest { dotted, .. } => *dotted,
        Element::Chord { dotted, .. } => *dotted,
    }
}

/// Get octave from element (None for rests)
fn get_element_octave(element: &Element) -> Option<Octave> {
    match element {
        Element::Note(n) => Some(n.octave),
        Element::Rest { .. } => None,
        Element::Chord { notes, .. } => notes.first().map(|n| n.octave),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Accidental, DynamicMarking, NoteName, TupletInfo};

    /// Helper to create a simple note
    fn make_note(
        name: NoteName,
        octave: Octave,
        duration: Duration,
        accidental: Accidental,
    ) -> Note {
        Note {
            name,
            octave,
            accidental,
            duration,
            dotted: false,
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            tie_start: false,
            tie_stop: false,
            slur_start: false,
            slur_stop: false,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            chord: None,
            tuplet: None,
            articulations: vec![],
            ornaments: vec![],
            source_span: None,
        }
    }

    /// Helper to create a note with tuplet info
    fn make_tuplet_note(
        name: NoteName,
        octave: Octave,
        duration: Duration,
        tuplet: TupletInfo,
    ) -> Note {
        Note {
            name,
            octave,
            accidental: Accidental::Natural,
            duration,
            dotted: false,
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            tie_start: false,
            tie_stop: false,
            slur_start: false,
            slur_stop: false,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            chord: None,
            tuplet: Some(tuplet),
            articulations: vec![],
            ornaments: vec![],
            source_span: None,
        }
    }

    fn default_key_sig() -> KeySignature {
        KeySignature {
            fifths: 0,
            mode: Mode::Major,
        }
    }

    #[test]
    fn test_bracket_grouping_sixteenth_notes() {
        // Test that consecutive sixteenth notes get bracket notation [C D E F]//
        let elements = vec![
            Element::Note(make_note(NoteName::C, Octave::Middle, Duration::Sixteenth, Accidental::Natural)),
            Element::Note(make_note(NoteName::D, Octave::Middle, Duration::Sixteenth, Accidental::Natural)),
            Element::Note(make_note(NoteName::E, Octave::Middle, Duration::Sixteenth, Accidental::Natural)),
            Element::Note(make_note(NoteName::F, Octave::Middle, Duration::Sixteenth, Accidental::Natural)),
        ];

        let result = generate_elements(&elements, &default_key_sig());
        // Should NOT be "[C D E F]//" because these aren't tuplets
        // Regular notes without tuplet info are output individually
        assert!(result.contains("C//"));
        assert!(result.contains("D//"));
    }

    #[test]
    fn test_bracket_grouping_triplets() {
        // Test that triplet notes get bracket notation [C D E]3/
        let triplet_start = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: true,
            is_stop: false,
        };
        let triplet_mid = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: false,
            is_stop: false,
        };
        let triplet_end = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: false,
            is_stop: true,
        };

        let elements = vec![
            Element::Note(make_tuplet_note(NoteName::C, Octave::Middle, Duration::Eighth, triplet_start)),
            Element::Note(make_tuplet_note(NoteName::D, Octave::Middle, Duration::Eighth, triplet_mid)),
            Element::Note(make_tuplet_note(NoteName::E, Octave::Middle, Duration::Eighth, triplet_end)),
        ];

        let result = generate_elements(&elements, &default_key_sig());
        // Should be "[C D E]3/"
        assert!(result.contains("[C D E]3/"), "Expected bracket grouping [C D E]3/, got: {}", result);
    }

    #[test]
    fn test_bracket_grouping_triplets_same_octave() {
        // Test that triplets with same octave factor out the octave prefix
        let triplet_start = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: true,
            is_stop: false,
        };
        let triplet_mid = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: false,
            is_stop: false,
        };
        let triplet_end = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: false,
            is_stop: true,
        };

        let elements = vec![
            Element::Note(make_tuplet_note(NoteName::C, Octave::High, Duration::Eighth, triplet_start)),
            Element::Note(make_tuplet_note(NoteName::D, Octave::High, Duration::Eighth, triplet_mid)),
            Element::Note(make_tuplet_note(NoteName::E, Octave::High, Duration::Eighth, triplet_end)),
        ];

        let result = generate_elements(&elements, &default_key_sig());
        // Should be "^[C D E]3/" with factored octave prefix
        assert!(result.contains("^[C D E]3/"), "Expected ^[C D E]3/, got: {}", result);
    }

    #[test]
    fn test_bracket_grouping_quarter_triplets() {
        // Test quarter note triplets [C D E]3 (no slash)
        let triplet_start = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: true,
            is_stop: false,
        };
        let triplet_mid = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: false,
            is_stop: false,
        };
        let triplet_end = TupletInfo {
            actual_notes: 3,
            normal_notes: 2,
            is_start: false,
            is_stop: true,
        };

        let elements = vec![
            Element::Note(make_tuplet_note(NoteName::C, Octave::Middle, Duration::Quarter, triplet_start)),
            Element::Note(make_tuplet_note(NoteName::D, Octave::Middle, Duration::Quarter, triplet_mid)),
            Element::Note(make_tuplet_note(NoteName::E, Octave::Middle, Duration::Quarter, triplet_end)),
        ];

        let result = generate_elements(&elements, &default_key_sig());
        // Quarter notes have no suffix, so should be "[C D E]3"
        assert!(result.contains("[C D E]3"), "Expected [C D E]3, got: {}", result);
        // Make sure it's not [C D E]3/ (that would be eighth triplet)
        assert!(!result.contains("[C D E]3/"), "Should not have slash suffix for quarter triplet");
    }

    #[test]
    fn test_generate_note_basic() {
        let note = make_note(NoteName::C, Octave::Middle, Duration::Quarter, Accidental::Natural);
        let result = generate_note(&note, &default_key_sig());
        assert_eq!(result, "C");
    }

    #[test]
    fn test_generate_note_with_octave() {
        let note = make_note(NoteName::C, Octave::High, Duration::Quarter, Accidental::Natural);
        let result = generate_note(&note, &default_key_sig());
        assert_eq!(result, "^C");
    }

    #[test]
    fn test_generate_note_with_accidental() {
        let note = make_note(NoteName::F, Octave::Middle, Duration::Quarter, Accidental::Sharp);
        let result = generate_note(&note, &default_key_sig());
        assert_eq!(result, "F#");
    }

    #[test]
    fn test_generate_note_eighth() {
        let note = make_note(NoteName::G, Octave::Middle, Duration::Eighth, Accidental::Natural);
        let result = generate_note(&note, &default_key_sig());
        assert_eq!(result, "G/");
    }

    #[test]
    fn test_generate_note_sixteenth() {
        let note = make_note(NoteName::A, Octave::Middle, Duration::Sixteenth, Accidental::Natural);
        let result = generate_note(&note, &default_key_sig());
        assert_eq!(result, "A//");
    }
}
