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

use gen::{
    Accidental, Duration, DynamicMarking, Element, Ending, KeySignature, Measure, Mode, Note,
    NoteName, Octave, Score, Tempo, TimeSignature, TupletInfo,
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
fn generate_metadata(metadata: &gen::Metadata) -> String {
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

/// Convert KeySignature to string representation
fn key_signature_to_string(key: &KeySignature) -> String {
    let base_key = match key.fifths {
        0 => "C",
        1 => "G",
        2 => "D",
        3 => "A",
        4 => "E",
        5 => "B",
        6 => "F#",
        7 => "C#",
        -1 => "F",
        -2 => "Bb",
        -3 => "Eb",
        -4 => "Ab",
        -5 => "Db",
        -6 => "Gb",
        -7 => "Cb",
        _ => "C",
    };

    match key.mode {
        Mode::Minor => {
            // Convert to relative minor
            let minor_key = match key.fifths {
                0 => "Am",
                1 => "Em",
                2 => "Bm",
                3 => "F#m",
                4 => "C#m",
                5 => "G#m",
                6 => "D#m",
                7 => "A#m",
                -1 => "Dm",
                -2 => "Gm",
                -3 => "Cm",
                -4 => "Fm",
                -5 => "Bbm",
                -6 => "Ebm",
                -7 => "Abm",
                _ => "Am",
            };
            minor_key.to_string()
        }
        Mode::Major => base_key.to_string(),
    }
}

/// Convert Tempo to string representation
fn tempo_to_string(tempo: &Tempo) -> String {
    let rhythm_suffix = match tempo.duration {
        Duration::Whole => "o",
        Duration::Half => "p",
        Duration::Quarter => "",
        Duration::Eighth => "/",
        Duration::Sixteenth => "//",
        Duration::ThirtySecond => "///",
    };

    let dotted_suffix = if tempo.dotted { "*" } else { "" };

    // Quote if contains special characters
    let base = format!("{}{}{}", tempo.bpm, rhythm_suffix, dotted_suffix);
    if rhythm_suffix.is_empty() && !tempo.dotted {
        base
    } else if dotted_suffix == "*" {
        format!("\"{}\"", base)
    } else {
        base
    }
}

/// Generate music content for single-part score
fn generate_single_part_music(measures: &[Measure], metadata: &gen::Metadata) -> String {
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
fn generate_multi_part_music(parts: &[gen::Part], metadata: &gen::Metadata) -> String {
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
fn generate_measure(measure: &Measure, metadata: &gen::Metadata) -> String {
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
            output.push_str("[~ ");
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
                    output.push_str("~]");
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
            output.push_str("~]");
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
            s.push('$');
            s.push_str(duration_suffix(*duration));
            if *dotted {
                s.push('*');
            }
            // Dynamic suffix (comes after the rest)
            s.push_str(dynamic_suffix(*dynamic));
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
            // Dynamic suffix (comes after the chord)
            s.push_str(dynamic_suffix(*dynamic));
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
        // This note ends a tie - in Gen, ties are written as note-note
        // We'll handle ties separately
    }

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

    // Dynamic suffix (comes after the note, e.g., C.mf)
    s.push_str(dynamic_suffix(note.dynamic));

    // Tie start (Gen uses - between tied notes)
    if note.tie_start {
        s.push('-');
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
        s.push('-');
    }

    s
}

/// Get octave prefix string
fn octave_prefix(octave: Octave) -> &'static str {
    match octave {
        Octave::DoubleLow => "__",
        Octave::Low => "_",
        Octave::Middle => "",
        Octave::High => "^",
        Octave::DoubleHigh => "^^",
    }
}

/// Get note name character
fn note_name_char(name: NoteName) -> char {
    match name {
        NoteName::C => 'C',
        NoteName::D => 'D',
        NoteName::E => 'E',
        NoteName::F => 'F',
        NoteName::G => 'G',
        NoteName::A => 'A',
        NoteName::B => 'B',
    }
}

/// Get duration suffix string
fn duration_suffix(duration: Duration) -> &'static str {
    match duration {
        Duration::Whole => "o",
        Duration::Half => "p",
        Duration::Quarter => "",
        Duration::Eighth => "/",
        Duration::Sixteenth => "//",
        Duration::ThirtySecond => "///",
    }
}

/// Get dynamic suffix string (postfix syntax: .mf after the note)
fn dynamic_suffix(dynamic: DynamicMarking) -> &'static str {
    match dynamic {
        DynamicMarking::None => "",
        DynamicMarking::Pianississimo => ".ppp",
        DynamicMarking::Pianissimo => ".pp",
        DynamicMarking::Piano => ".p",
        DynamicMarking::MezzoPiano => ".mp",
        DynamicMarking::MezzoForte => ".mf",
        DynamicMarking::Forte => ".f",
        DynamicMarking::Fortissimo => ".ff",
        DynamicMarking::Fortississimo => ".fff",
        DynamicMarking::Sforzando => ".sf",
        DynamicMarking::Sforzato => ".sfz",
        DynamicMarking::SforzandoFortissimo => ".sff",
        DynamicMarking::SforzatoFortissimo => ".sffz",
        DynamicMarking::SforzandoPiano => ".sfp",
        DynamicMarking::SforzandoPianissimo => ".sfpp",
        DynamicMarking::FortePiano => ".fp",
        DynamicMarking::Forzando => ".fz",
    }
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

    /// Helper to create a default note with specified fields
    fn make_note(name: NoteName, octave: Octave, duration: Duration) -> Note {
        Note {
            name,
            accidental: Accidental::Natural,
            octave,
            duration,
            dotted: false,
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
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            articulations: Vec::new(),
            ornaments: Vec::new(),
            source_span: None,
        }
    }

    #[test]
    fn test_note_generation() {
        let key = KeySignature::default();
        let note = make_note(NoteName::C, Octave::Middle, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "C");
    }

    #[test]
    fn test_note_with_octave() {
        let key = KeySignature::default();
        let note = make_note(NoteName::G, Octave::High, Duration::Eighth);
        assert_eq!(generate_note(&note, &key), "^G/");
    }

    #[test]
    fn test_all_octave_prefixes() {
        let key = KeySignature::default();

        let note = make_note(NoteName::C, Octave::DoubleLow, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "__C");

        let note = make_note(NoteName::C, Octave::Low, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "_C");

        let note = make_note(NoteName::C, Octave::Middle, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "C");

        let note = make_note(NoteName::C, Octave::High, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "^C");

        let note = make_note(NoteName::C, Octave::DoubleHigh, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "^^C");
    }

    #[test]
    fn test_all_duration_suffixes() {
        let key = KeySignature::default();

        let note = make_note(NoteName::C, Octave::Middle, Duration::Whole);
        assert_eq!(generate_note(&note, &key), "Co");

        let note = make_note(NoteName::C, Octave::Middle, Duration::Half);
        assert_eq!(generate_note(&note, &key), "Cp");

        let note = make_note(NoteName::C, Octave::Middle, Duration::Quarter);
        assert_eq!(generate_note(&note, &key), "C");

        let note = make_note(NoteName::C, Octave::Middle, Duration::Eighth);
        assert_eq!(generate_note(&note, &key), "C/");

        let note = make_note(NoteName::C, Octave::Middle, Duration::Sixteenth);
        assert_eq!(generate_note(&note, &key), "C//");

        let note = make_note(NoteName::C, Octave::Middle, Duration::ThirtySecond);
        assert_eq!(generate_note(&note, &key), "C///");
    }

    #[test]
    fn test_dotted_note() {
        let key = KeySignature::default();
        let mut note = make_note(NoteName::C, Octave::Middle, Duration::Half);
        note.dotted = true;
        assert_eq!(generate_note(&note, &key), "Cp*");
    }

    #[test]
    fn test_note_with_sharp() {
        let key = KeySignature::default();
        let mut note = make_note(NoteName::F, Octave::Middle, Duration::Quarter);
        note.accidental = Accidental::Sharp;
        assert_eq!(generate_note(&note, &key), "F#");
    }

    #[test]
    fn test_note_with_flat() {
        let key = KeySignature::default();
        let mut note = make_note(NoteName::B, Octave::Middle, Duration::Quarter);
        note.accidental = Accidental::Flat;
        assert_eq!(generate_note(&note, &key), "Bb");
    }

    #[test]
    fn test_note_accidental_respects_key() {
        // In G major (1 sharp = F#), F# should not show accidental
        let key = KeySignature { fifths: 1, mode: Mode::Major };
        let mut note = make_note(NoteName::F, Octave::Middle, Duration::Quarter);
        note.accidental = Accidental::Sharp;
        // Should NOT include # because F# is in key
        assert_eq!(generate_note(&note, &key), "F");
    }

    #[test]
    fn test_natural_in_sharp_key() {
        // In G major (1 sharp = F#), F natural needs explicit natural
        let key = KeySignature { fifths: 1, mode: Mode::Major };
        let mut note = make_note(NoteName::F, Octave::Middle, Duration::Quarter);
        note.accidental = Accidental::Natural;
        // Should include % to cancel the F# from key signature
        assert_eq!(generate_note(&note, &key), "F%");
    }

    #[test]
    fn test_note_with_tie() {
        let key = KeySignature::default();
        let mut note = make_note(NoteName::C, Octave::Middle, Duration::Quarter);
        note.tie_start = true;
        assert_eq!(generate_note(&note, &key), "C-");
    }

    #[test]
    fn test_note_with_dynamic() {
        let key = KeySignature::default();
        let mut note = make_note(NoteName::C, Octave::Middle, Duration::Quarter);
        note.dynamic = DynamicMarking::MezzoForte;
        assert_eq!(generate_note(&note, &key), "C.mf");
    }

    #[test]
    fn test_all_dynamics() {
        assert_eq!(dynamic_suffix(DynamicMarking::None), "");
        assert_eq!(dynamic_suffix(DynamicMarking::Pianississimo), ".ppp");
        assert_eq!(dynamic_suffix(DynamicMarking::Pianissimo), ".pp");
        assert_eq!(dynamic_suffix(DynamicMarking::Piano), ".p");
        assert_eq!(dynamic_suffix(DynamicMarking::MezzoPiano), ".mp");
        assert_eq!(dynamic_suffix(DynamicMarking::MezzoForte), ".mf");
        assert_eq!(dynamic_suffix(DynamicMarking::Forte), ".f");
        assert_eq!(dynamic_suffix(DynamicMarking::Fortissimo), ".ff");
        assert_eq!(dynamic_suffix(DynamicMarking::Fortississimo), ".fff");
    }

    #[test]
    fn test_generate_rest() {
        let key = KeySignature::default();
        let element = Element::Rest {
            duration: Duration::Quarter,
            dotted: false,
            tuplet: None,
            chord: None,
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            source_span: None,
        };
        assert_eq!(generate_element(&element, &key), "$");
    }

    #[test]
    fn test_generate_rest_with_duration() {
        let key = KeySignature::default();
        let element = Element::Rest {
            duration: Duration::Eighth,
            dotted: false,
            tuplet: None,
            chord: None,
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            source_span: None,
        };
        assert_eq!(generate_element(&element, &key), "$/");
    }

    #[test]
    fn test_generate_chord() {
        let key = KeySignature::default();
        let notes = vec![
            make_note(NoteName::C, Octave::Middle, Duration::Quarter),
            make_note(NoteName::E, Octave::Middle, Duration::Quarter),
            make_note(NoteName::G, Octave::Middle, Duration::Quarter),
        ];
        let element = Element::Chord {
            notes,
            duration: Duration::Quarter,
            dotted: false,
            tuplet: None,
            chord_annotation: None,
            slur_start: false,
            slur_stop: false,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            articulations: Vec::new(),
            ornaments: Vec::new(),
            source_span: None,
        };
        assert_eq!(generate_element(&element, &key), "(C E G)");
    }

    #[test]
    fn test_generate_chord_with_duration() {
        let key = KeySignature::default();
        let notes = vec![
            make_note(NoteName::C, Octave::Middle, Duration::Half),
            make_note(NoteName::E, Octave::Middle, Duration::Half),
        ];
        let element = Element::Chord {
            notes,
            duration: Duration::Half,
            dotted: false,
            tuplet: None,
            chord_annotation: None,
            slur_start: false,
            slur_stop: false,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            dynamic: DynamicMarking::None,
            attack_dynamic: DynamicMarking::None,
            articulations: Vec::new(),
            ornaments: Vec::new(),
            source_span: None,
        };
        assert_eq!(generate_element(&element, &key), "(C E)p");
    }

    #[test]
    fn test_key_signature_string() {
        // Major keys
        assert_eq!(key_signature_to_string(&KeySignature { fifths: 0, mode: Mode::Major }), "C");
        assert_eq!(key_signature_to_string(&KeySignature { fifths: 1, mode: Mode::Major }), "G");
        assert_eq!(key_signature_to_string(&KeySignature { fifths: 2, mode: Mode::Major }), "D");
        assert_eq!(key_signature_to_string(&KeySignature { fifths: -1, mode: Mode::Major }), "F");
        assert_eq!(key_signature_to_string(&KeySignature { fifths: -2, mode: Mode::Major }), "Bb");

        // Minor keys
        assert_eq!(key_signature_to_string(&KeySignature { fifths: 0, mode: Mode::Minor }), "Am");
        assert_eq!(key_signature_to_string(&KeySignature { fifths: 1, mode: Mode::Minor }), "Em");
        assert_eq!(key_signature_to_string(&KeySignature { fifths: -1, mode: Mode::Minor }), "Dm");
    }

    #[test]
    fn test_tempo_to_string() {
        // Simple quarter note tempo
        let tempo = Tempo { bpm: 120, duration: Duration::Quarter, dotted: false };
        assert_eq!(tempo_to_string(&tempo), "120");

        // Half note tempo
        let tempo = Tempo { bpm: 60, duration: Duration::Half, dotted: false };
        assert_eq!(tempo_to_string(&tempo), "60p");

        // Eighth note tempo
        let tempo = Tempo { bpm: 160, duration: Duration::Eighth, dotted: false };
        assert_eq!(tempo_to_string(&tempo), "160/");

        // Dotted quarter tempo (needs quotes)
        let tempo = Tempo { bpm: 120, duration: Duration::Quarter, dotted: true };
        assert_eq!(tempo_to_string(&tempo), "\"120*\"");
    }

    #[test]
    fn test_generate_measure_with_repeat_start() {
        let key = KeySignature::default();
        let metadata = gen::Metadata {
            title: None,
            composer: None,
            time_signature: TimeSignature { beats: 4, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: key.clone(),
            written_notation: gen::WrittenNotation::Concert,
            tempo: None,
            swing: None,
        };
        let measure = Measure {
            elements: vec![Element::Note(make_note(NoteName::C, Octave::Middle, Duration::Quarter))],
            voices: vec![],
            repeat_start: true,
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
        };

        let result = generate_measure(&measure, &metadata);
        assert!(result.starts_with("<repeat> "));
        assert!(result.contains("C"));
    }

    #[test]
    fn test_generate_measure_with_repeat_end() {
        let key = KeySignature::default();
        let metadata = gen::Metadata {
            title: None,
            composer: None,
            time_signature: TimeSignature { beats: 4, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: key.clone(),
            written_notation: gen::WrittenNotation::Concert,
            tempo: None,
            swing: None,
        };
        let measure = Measure {
            elements: vec![Element::Note(make_note(NoteName::C, Octave::Middle, Duration::Quarter))],
            voices: vec![],
            repeat_start: false,
            repeat_end: true,
            ending: None,
            key_change: None,
            tempo_change: None,
            time_sig_change: None,
            is_pickup: false,
            treble_elements: None,
            bass_elements: None,
            treble_voices: vec![],
            bass_voices: vec![],
        };

        let result = generate_measure(&measure, &metadata);
        assert!(result.ends_with("</repeat>"));
    }

    #[test]
    fn test_generate_measure_with_ending() {
        let key = KeySignature::default();
        let metadata = gen::Metadata {
            title: None,
            composer: None,
            time_signature: TimeSignature { beats: 4, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: key.clone(),
            written_notation: gen::WrittenNotation::Concert,
            tempo: None,
            swing: None,
        };
        let measure = Measure {
            elements: vec![Element::Note(make_note(NoteName::C, Octave::Middle, Duration::Quarter))],
            voices: vec![],
            repeat_start: false,
            repeat_end: false,
            ending: Some(Ending::First),
            key_change: None,
            tempo_change: None,
            time_sig_change: None,
            is_pickup: false,
            treble_elements: None,
            bass_elements: None,
            treble_voices: vec![],
            bass_voices: vec![],
        };

        let result = generate_measure(&measure, &metadata);
        assert!(result.contains("@1."));
    }

    #[test]
    fn test_generate_measure_with_key_change() {
        let key = KeySignature::default();
        let metadata = gen::Metadata {
            title: None,
            composer: None,
            time_signature: TimeSignature { beats: 4, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: key.clone(),
            written_notation: gen::WrittenNotation::Concert,
            tempo: None,
            swing: None,
        };
        let measure = Measure {
            elements: vec![Element::Note(make_note(NoteName::C, Octave::Middle, Duration::Quarter))],
            voices: vec![],
            repeat_start: false,
            repeat_end: false,
            ending: None,
            key_change: Some(KeySignature { fifths: 1, mode: Mode::Major }),
            tempo_change: None,
            time_sig_change: None,
            is_pickup: false,
            treble_elements: None,
            bass_elements: None,
            treble_voices: vec![],
            bass_voices: vec![],
        };

        let result = generate_measure(&measure, &metadata);
        assert!(result.contains("@key:G"));
    }

    #[test]
    fn test_generate_metadata() {
        let metadata = gen::Metadata {
            title: Some("Test Song".to_string()),
            composer: Some("Test Composer".to_string()),
            time_signature: TimeSignature { beats: 3, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: KeySignature { fifths: 2, mode: Mode::Major },
            written_notation: gen::WrittenNotation::Concert,
            tempo: Some(Tempo { bpm: 120, duration: Duration::Quarter, dotted: false }),
            swing: None,
        };

        let result = generate_metadata(&metadata);
        assert!(result.contains("title: Test Song"));
        assert!(result.contains("composer: Test Composer"));
        assert!(result.contains("time-signature: 3/4"));
        assert!(result.contains("key-signature: D"));
        assert!(result.contains("tempo: 120"));
    }

    #[test]
    fn test_generate_metadata_defaults_omitted() {
        // Default 4/4 time and C major should not be included
        let metadata = gen::Metadata {
            title: None,
            composer: None,
            time_signature: TimeSignature { beats: 4, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: KeySignature { fifths: 0, mode: Mode::Major },
            written_notation: gen::WrittenNotation::Concert,
            tempo: None,
            swing: None,
        };

        let result = generate_metadata(&metadata);
        assert!(result.is_empty());
    }

    #[test]
    fn test_generate_voice_continuation() {
        let key = KeySignature::default();
        let metadata = gen::Metadata {
            title: None,
            composer: None,
            time_signature: TimeSignature { beats: 4, beat_type: 4, symbol: gen::TimeSignatureSymbol::Normal },
            key_signature: key.clone(),
            written_notation: gen::WrittenNotation::Concert,
            tempo: None,
            swing: None,
        };
        let measure = Measure {
            elements: vec![Element::Note(make_note(NoteName::C, Octave::Middle, Duration::Whole))],
            voices: vec![
                vec![
                    Element::Note(make_note(NoteName::G, Octave::Middle, Duration::Quarter)),
                    Element::Note(make_note(NoteName::A, Octave::Middle, Duration::Quarter)),
                ]
            ],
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
        };

        let result = generate_measure(&measure, &metadata);
        assert!(result.contains("&&"));
        assert!(result.contains("G"));
        assert!(result.contains("A"));
    }
}
