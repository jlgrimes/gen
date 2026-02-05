//! # Semantic Validation Module
//!
//! This module validates the semantic correctness of a parsed Gen score.
//!
//! ## Purpose
//! After parsing, the AST may be syntactically valid but semantically incorrect.
//! This module checks for logical errors that would make the score invalid:
//! - Measure durations that don't match the time signature
//! - Unmatched repeat markers
//! - Incorrectly structured first/second endings
//!
//! ## Validation Rules
//!
//! ### Measure Duration
//! - Each measure's total duration (sum of all note/rest durations) must match the time signature
//! - Example: In 4/4 time, each measure must have exactly 4 beats
//! - Dotted notes and tuplets are correctly calculated
//!
//! ### Repeat Markers
//! - `<repeat>` (repeat start) must be paired with `</repeat>` (repeat end)
//! - No nested repeats without closing the previous one
//! - No repeat end without a matching repeat start
//!
//! ### Endings
//! - First ending (`<end:1>`) must come before second ending (`<end:2>`)
//! - Second ending must exist if first ending exists
//! - Endings must be within a repeat structure
//!
//! ## Entry Point
//! `validate(score: &Score) -> Result<(), GenError>`
//!
//! ## Example
//! ```rust
//! use gen::{parse, validate};
//!
//! let source = "C D E F";  // 4 quarter notes = 4 beats (valid in 4/4)
//! let score = parse(source).unwrap();
//! validate(&score).unwrap();  // Passes validation
//! ```
//!
//! ## Related Modules
//! - `ast` - Defines Score and Measure types
//! - `error` - Returns GenError::SemanticError with measure numbers

use crate::ast::*;
use crate::error::GenError;

/// Validate a score for semantic correctness
///
/// Checks three main validation rules:
/// 1. Measure durations match time signature
/// 2. Repeat markers are properly matched
/// 3. Endings are correctly structured
///
/// For multi-part scores, also validates:
/// 4. All parts have the same number of measures
pub fn validate(score: &Score) -> Result<(), GenError> {
    // Check if this is a multi-part score
    if score.is_multi_part() {
        return validate_multi_part(score);
    }

    for (i, measure) in score.measures.iter().enumerate() {
        // Skip duration validation for pickup measures (@pickup annotation)
        if !measure.is_pickup {
            validate_measure(measure, &score.metadata.time_signature, i + 1)?;
        } else if score.metadata.swing.is_some() {
            // Validate pickup measure has whole-beat duration when swing is enabled
            validate_pickup_with_swing(measure, &score.metadata.time_signature, i + 1)?;
        }
    }
    validate_repeats(score)?;
    validate_endings(score)?;
    Ok(())
}

/// Validate a multi-part score
fn validate_multi_part(score: &Score) -> Result<(), GenError> {
    if score.parts.is_empty() {
        return Ok(());
    }

    // Check all parts have the same number of measures
    let first_part_measures = score.parts[0].measures.len();
    for (part_idx, part) in score.parts.iter().enumerate().skip(1) {
        if part.measures.len() != first_part_measures {
            return Err(GenError::SemanticError {
                measure: 0,
                message: format!(
                    "Part {} ({}) has {} measures, but Part 1 ({}) has {} measures. All parts must have the same number of measures.",
                    part_idx + 1,
                    part.instrument.name(),
                    part.measures.len(),
                    score.parts[0].instrument.name(),
                    first_part_measures
                ),
            });
        }
    }

    // Validate each part's measures
    for (part_idx, part) in score.parts.iter().enumerate() {
        for (i, measure) in part.measures.iter().enumerate() {
            // Skip duration validation for pickup measures
            if !measure.is_pickup {
                validate_measure_for_part(
                    measure,
                    &score.metadata.time_signature,
                    i + 1,
                    part_idx + 1,
                    part.instrument.name(),
                )?;
            } else if score.metadata.swing.is_some() {
                // Validate pickup measure has whole-beat duration when swing is enabled
                validate_pickup_with_swing(measure, &score.metadata.time_signature, i + 1)?;
            }
        }
    }

    Ok(())
}

/// Validate that a pickup measure has whole-beat duration when swing is enabled
///
/// Swing timing calculations use modulo on beat positions, which doesn't work
/// correctly with fractional beat pickups (e.g., a half-beat pickup would have
/// notes at -0.5, which breaks the swing grid alignment).
fn validate_pickup_with_swing(
    measure: &Measure,
    time_sig: &TimeSignature,
    measure_number: usize,
) -> Result<(), GenError> {
    let total_duration = calculate_measure_duration(measure);

    // Convert duration from fraction of whole note to beats
    // e.g., in 4/4: beat_type=4, so 1 beat = 0.25 whole note
    let beat_duration = 1.0 / time_sig.beat_type as f64;
    let beats = total_duration / beat_duration;

    // Check if beats is a whole number (within tolerance)
    let tolerance = 0.001;
    let rounded_beats = beats.round();
    if (beats - rounded_beats).abs() > tolerance {
        return Err(GenError::SemanticError {
            measure: measure_number,
            message: format!(
                "Pickup measure with swing must have a whole number of beats. \
                 Got {} beats. When using swing, pickups like a single eighth note \
                 don't work correctly - use a full beat or more.",
                beats
            ),
        });
    }

    Ok(())
}

/// Validate a single measure for a specific part (with part info in error messages)
fn validate_measure_for_part(
    measure: &Measure,
    time_sig: &TimeSignature,
    measure_number: usize,
    part_number: usize,
    part_name: &str,
) -> Result<(), GenError> {
    let expected_duration = time_signature_duration(time_sig);
    let tolerance = 0.001;

    // For grand staff measures, validate both staves
    if measure.treble_elements.is_some() || measure.bass_elements.is_some() {
        // Validate treble staff
        if let Some(ref treble_elements) = measure.treble_elements {
            let treble_duration: f64 = treble_elements.iter().map(|e| element_duration(e)).sum();
            if (treble_duration - expected_duration).abs() > tolerance {
                return Err(GenError::SemanticError {
                    measure: measure_number,
                    message: format!(
                        "Part {} ({}) treble staff: Measure {} does not match time signature {}/{}. Expected {} beats, got {} beats.",
                        part_number,
                        part_name,
                        measure_number,
                        time_sig.beats,
                        time_sig.beat_type,
                        expected_duration,
                        treble_duration
                    ),
                });
            }
        }

        // Validate bass staff
        if let Some(ref bass_elements) = measure.bass_elements {
            let bass_duration: f64 = bass_elements.iter().map(|e| element_duration(e)).sum();
            if (bass_duration - expected_duration).abs() > tolerance {
                return Err(GenError::SemanticError {
                    measure: measure_number,
                    message: format!(
                        "Part {} ({}) bass staff: Measure {} does not match time signature {}/{}. Expected {} beats, got {} beats.",
                        part_number,
                        part_name,
                        measure_number,
                        time_sig.beats,
                        time_sig.beat_type,
                        expected_duration,
                        bass_duration
                    ),
                });
            }
        }

        return Ok(());
    }

    // Regular single-staff measure
    let total_duration = calculate_measure_duration(measure);

    if (total_duration - expected_duration).abs() > tolerance {
        return Err(GenError::SemanticError {
            measure: measure_number,
            message: format!(
                "Part {} ({}): Measure duration {} does not match time signature {}/{}. Expected {} beats, got {} beats.",
                part_number,
                part_name,
                measure_number,
                time_sig.beats,
                time_sig.beat_type,
                expected_duration,
                total_duration
            ),
        });
    }

    Ok(())
}

/// Validate that repeat markers are properly matched
fn validate_repeats(score: &Score) -> Result<(), GenError> {
    let mut repeat_start_measure: Option<usize> = None;

    for (i, measure) in score.measures.iter().enumerate() {
        let measure_number = i + 1;

        if measure.repeat_start {
            if repeat_start_measure.is_some() {
                // Nested repeat start without closing the previous one
                return Err(GenError::SemanticError {
                    measure: measure_number,
                    message: "Repeat start (<repeat>) found without closing the previous repeat. Close the previous repeat with </repeat> first.".to_string(),
                });
            }
            repeat_start_measure = Some(measure_number);
        }

        if measure.repeat_end {
            if repeat_start_measure.is_none() {
                return Err(GenError::SemanticError {
                    measure: measure_number,
                    message: "Repeat end (</repeat>) found without a matching repeat start (<repeat>)".to_string(),
                });
            }
            repeat_start_measure = None;
        }
    }

    // Check if there's an unclosed repeat
    if let Some(start_measure) = repeat_start_measure {
        return Err(GenError::SemanticError {
            measure: start_measure,
            message: "Repeat start (<repeat>) at this measure has no matching repeat end (</repeat>)".to_string(),
        });
    }

    Ok(())
}

/// Validate that first/second endings are properly used
fn validate_endings(score: &Score) -> Result<(), GenError> {
    for (i, measure) in score.measures.iter().enumerate() {
        let measure_number = i + 1;

        match measure.ending {
            Some(Ending::First) => {
                // 1st ending must have a repeat end, unless the next measure is also a 1st ending
                let next_is_also_first = score
                    .measures
                    .get(i + 1)
                    .map(|m| m.ending == Some(Ending::First))
                    .unwrap_or(false);

                if !measure.repeat_end && !next_is_also_first {
                    return Err(GenError::SemanticError {
                        measure: measure_number,
                        message: "First ending (<end:1>) must end with </repeat>".to_string(),
                    });
                }
            }
            Some(Ending::Second) => {
                // 2nd ending must be immediately preceded by a </repeat> (i.e., previous measure has repeat_end)
                if i == 0 {
                    return Err(GenError::SemanticError {
                        measure: measure_number,
                        message: "Second ending (<end:2>) must be immediately preceded by </repeat>".to_string(),
                    });
                }

                let prev_measure = &score.measures[i - 1];
                if !prev_measure.repeat_end {
                    return Err(GenError::SemanticError {
                        measure: measure_number,
                        message: "Second ending (<end:2>) must be immediately preceded by </repeat>".to_string(),
                    });
                }
            }
            None => {}
        }
    }

    Ok(())
}

/// Validate a single measure
fn validate_measure(
    measure: &Measure,
    time_signature: &TimeSignature,
    measure_number: usize,
) -> Result<(), GenError> {
    let total_duration = calculate_measure_duration(measure);
    let expected_duration = time_signature_duration(time_signature);

    // Allow some floating point tolerance
    let tolerance = 0.001;
    if (total_duration - expected_duration).abs() > tolerance {
        return Err(GenError::SemanticError {
            measure: measure_number,
            message: format!(
                "Measure duration mismatch: expected {} beats, got {} beats",
                expected_duration * (time_signature.beat_type as f64),
                total_duration * (time_signature.beat_type as f64)
            ),
        });
    }

    // Validate additional voices (voice 2, 3, etc.)
    for (voice_idx, voice_elements) in measure.voices.iter().enumerate() {
        let voice_num = voice_idx + 2; // voice 2, 3, etc.
        let voice_duration: f64 = voice_elements.iter().map(|e| element_duration(e)).sum();

        if (voice_duration - expected_duration).abs() > tolerance {
            return Err(GenError::SemanticError {
                measure: measure_number,
                message: format!(
                    "Voice {} duration mismatch: expected {} beats, got {} beats",
                    voice_num,
                    expected_duration * (time_signature.beat_type as f64),
                    voice_duration * (time_signature.beat_type as f64)
                ),
            });
        }
    }

    Ok(())
}

/// Calculate the total duration of a measure as a fraction of a whole note
fn calculate_measure_duration(measure: &Measure) -> f64 {
    // For grand staff measures, use treble_elements (both staves should have same duration)
    if let Some(ref treble_elements) = measure.treble_elements {
        return treble_elements.iter().map(|e| element_duration(e)).sum();
    }

    // Regular single-staff measure
    measure
        .elements
        .iter()
        .map(|e| element_duration(e))
        .sum()
}

/// Get the duration of an element as a fraction of a whole note
fn element_duration(element: &Element) -> f64 {
    // Check for two-note tremolo ornaments
    // Each note in a two-note tremolo contributes HALF its notated duration
    // (because MusicXML uses time-modification 2:1 on both notes)
    let ornaments = match element {
        Element::Note(note) => &note.ornaments,
        Element::Rest { .. } => return rest_duration(element),
        Element::Chord { ornaments, .. } => ornaments,
    };

    let is_two_note_tremolo = ornaments.iter().any(|o| {
        matches!(o, Ornament::TremoloStart(_) | Ornament::TremoloStop(_))
    });

    let (duration, dotted, tuplet) = match element {
        Element::Note(note) => (note.duration, note.dotted, note.tuplet),
        Element::Rest { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
        Element::Chord { duration, dotted, tuplet, .. } => (*duration, *dotted, *tuplet),
    };

    let mut base = duration.as_fraction();
    if dotted {
        base *= 1.5;
    }

    // Apply tuplet ratio: actual duration = base * (normal_notes / actual_notes)
    // e.g., triplet eighth = eighth * (2/3)
    if let Some(tuplet_info) = tuplet {
        base *= tuplet_info.normal_notes as f64 / tuplet_info.actual_notes as f64;
    }

    // Two-note tremolo: each note contributes half its notated duration
    // Combined, the pair equals the notated duration of one note
    if is_two_note_tremolo {
        base *= 0.5;
    }

    base
}

/// Get the duration of a rest element (helper for element_duration)
fn rest_duration(element: &Element) -> f64 {
    if let Element::Rest { duration, dotted, tuplet, .. } = element {
        let mut base = duration.as_fraction();
        if *dotted {
            base *= 1.5;
        }
        if let Some(tuplet_info) = tuplet {
            base *= tuplet_info.normal_notes as f64 / tuplet_info.actual_notes as f64;
        }
        base
    } else {
        0.0
    }
}

/// Get the expected duration of a measure based on time signature
/// Returns duration as a fraction of a whole note
fn time_signature_duration(ts: &TimeSignature) -> f64 {
    // beats / beat_type gives us the fraction of a whole note
    // e.g., 4/4 = 4/4 = 1.0 whole note
    // e.g., 3/4 = 3/4 = 0.75 whole note
    // e.g., 6/8 = 6/8 = 0.75 whole note
    (ts.beats as f64) / (ts.beat_type as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn test_valid_4_4_measure() {
        let score = parse("C C C C").unwrap(); // 4 quarter notes
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_invalid_measure_too_long() {
        let score = parse("C C C C C").unwrap(); // 5 quarter notes
        assert!(validate(&score).is_err());
    }

    #[test]
    fn test_valid_with_different_durations() {
        // New syntax: 'p' for half note, rhythm AFTER note
        let score = parse("Cp Cp").unwrap(); // 2 half notes
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_triplet_duration() {
        // Quarter note triplet (3 quarters in the time of 2) + 2 regular quarters = 4 beats
        // New syntax: tuplet number AFTER bracket
        let score = parse("[C D E]3 C C").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_eighth_note_triplet_duration() {
        // Eighth note triplet (3 eighths in time of 2 eighths = 1 quarter) + 3 regular quarters = 4 beats
        // New syntax: tuplet and rhythm AFTER bracket
        let score = parse("[C D E]3/ C C C").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_valid_repeat() {
        // Valid repeat: start and end markers
        let score = parse("<repeat> C C C C\nD D D D </repeat>").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_repeat_same_measure() {
        // Valid: repeat start and end in same measure
        let score = parse("<repeat> C C C C </repeat>").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_repeat_missing_end() {
        // Invalid: repeat start without end
        let score = parse("<repeat> C C C C\nD D D D").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
        if let Err(GenError::SemanticError { message, .. }) = result {
            assert!(message.contains("no matching repeat end"));
        }
    }

    #[test]
    fn test_repeat_missing_start() {
        // Invalid: repeat end without start
        let score = parse("C C C C\nD D D D </repeat>").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
        if let Err(GenError::SemanticError { message, .. }) = result {
            assert!(message.contains("without a matching repeat start"));
        }
    }

    #[test]
    fn test_nested_repeat_error() {
        // Invalid: nested repeat (start without closing previous)
        let score = parse("<repeat> C C C C\n<repeat> D D D D </repeat>").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
    }

    #[test]
    fn test_valid_endings() {
        // Valid: 1st ending with repeat, followed by 2nd ending without repeat
        let score = parse("<repeat> C C C C\n<end:1> D D D D </repeat>\n<end:2> E E E E </end:2>").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_first_ending_without_repeat() {
        // Invalid: 1st ending must end with </repeat>
        let score = parse("<end:1> C C C C </end:1>").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
        if let Err(GenError::SemanticError { message, .. }) = result {
            assert!(message.contains("must end with </repeat>"));
        }
    }

    #[test]
    fn test_second_ending_without_preceding_repeat_end() {
        // Invalid: 2nd ending must be immediately preceded by </repeat>
        let score = parse("C C C C\n<end:2> D D D D </end:2>").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
        if let Err(GenError::SemanticError { message, .. }) = result {
            assert!(message.contains("must be immediately preceded by </repeat>"));
        }
    }

    #[test]
    fn test_quintuplet_duration() {
        // Eighth note quintuplet (5 eighths in time of 4) = 2 beats
        // Plus 4 eighth notes = 2 beats
        // Total = 4 beats in 4/4 = valid
        let score = parse("[$ D C C-]/ [C C D E C]5/").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_quarter_quintuplet_duration() {
        // Quarter note quintuplet (5 quarters in time of 4) = 4 beats
        // This alone fills a 4/4 measure
        let score = parse("[C C D E C]5").unwrap();
        assert!(validate(&score).is_ok());
    }

    // Voice continuation tests

    #[test]
    fn test_valid_voice_continuation() {
        // Two voices, both filling the measure correctly
        // Voice 1: 2 half notes = 4 beats
        // Voice 2: 8 eighth notes = 4 beats
        let score = parse("Cp Cp\n&& G/ G/ G/ G/ G/ G/ G/ G/").unwrap();
        assert!(validate(&score).is_ok());
    }

    #[test]
    fn test_invalid_voice_too_short() {
        // Voice 1: 4 quarter notes = 4 beats (valid)
        // Voice 2: 2 eighth notes = 1 beat (invalid)
        let score = parse("C D E F\n&& G/ G/").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
        if let Err(GenError::SemanticError { message, .. }) = result {
            assert!(message.contains("Voice 2"), "Error should mention Voice 2");
        }
    }

    #[test]
    fn test_invalid_voice_too_long() {
        // Voice 1: whole note = 4 beats (valid)
        // Voice 2: 5 quarter notes = 5 beats (invalid)
        let score = parse("Co\n&& G G G G G").unwrap();
        let result = validate(&score);
        assert!(result.is_err());
        if let Err(GenError::SemanticError { message, .. }) = result {
            assert!(message.contains("Voice 2"), "Error should mention Voice 2");
        }
    }

    #[test]
    fn test_multiple_valid_voices() {
        // Three voices, all valid
        // Voice 1: whole note = 4 beats
        // Voice 2: 2 half notes = 4 beats
        // Voice 3: 4 quarter notes = 4 beats
        let score = parse("Co\n&& Gp Gp\n&& A A A A").unwrap();
        assert!(validate(&score).is_ok());
    }
}
