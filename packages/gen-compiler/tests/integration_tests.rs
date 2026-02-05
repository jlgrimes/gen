//! Integration tests for the Gen compiler
//!
//! Tests full compilation pipeline from Gen source to MusicXML output.
//! Also includes contract tests that verify backend output matches frontend expectations.

use gen::compile;
use gen::playback::generate_playback_data;

#[test]
fn test_compile_with_rhythm_groupings() {
    // 8 sixteenth notes = 2 beats, + 2 quarter notes = 4 beats total
    let source = r#"---
title: Rhythm Grouping Test
---
[C D E F]// [G A B ^C]// C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile rhythm groupings successfully");
    let xml = result.unwrap();
    assert!(xml.contains("<duration>"));
    assert!(xml.contains("Rhythm Grouping Test"));
}

#[test]
fn test_compile_with_triplets_new_syntax() {
    // Triplet (3 quarters in time of 2 = 2 beats) + 2 quarter notes = 4 beats
    let source = r#"---
title: Triplet Test
---
[C D E]3 C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile triplets with new syntax");
    let xml = result.unwrap();
    assert!(xml.contains("<time-modification>"));
    assert!(xml.contains("<actual-notes>3</actual-notes>"));
    assert!(xml.contains("<normal-notes>2</normal-notes>"));
}

#[test]
fn test_compile_with_eighth_note_triplet() {
    // Eighth triplet (3 eighths in time of 2 eighths = 1 beat) + 3 quarters = 4 beats
    let source = r#"---
title: Eighth Note Triplet Test
---
[C D E]3/ C C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile eighth note triplets");
    let xml = result.unwrap();
    assert!(xml.contains("<time-modification>"));
    assert!(xml.contains("<type>eighth</type>"));
}

#[test]
fn test_compile_mixed_rhythm_grouping_and_triplets() {
    let source = r#"---
title: Mixed Test
---
[C D E F]// [G A B ^C]// C C
[C D E]3/ C C C
[C D E]3 C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile mixed rhythm groupings and triplets");
}

#[test]
fn test_compile_quintuplet() {
    // 5 quarters in time of 4 = 4 beats, + 1 quarter = 5 beats (5/4 time)
    let source = r#"---
title: Quintuplet Test
time-signature: 5/4
---
[C D E F G]5 C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile quintuplets");
    let xml = result.unwrap();
    assert!(xml.contains("<actual-notes>5</actual-notes>"));
    assert!(xml.contains("<normal-notes>4</normal-notes>"));
}

#[test]
fn test_compile_sextuplet() {
    // 6 quarters in time of 4 = 4 beats
    let source = r#"---
title: Sextuplet Test
---
[C D E F G A]6
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile sextuplets");
    let xml = result.unwrap();
    assert!(xml.contains("<actual-notes>6</actual-notes>"));
    assert!(xml.contains("<normal-notes>4</normal-notes>"));
}

#[test]
fn test_rhythm_grouping_with_rests() {
    // 4 sixteenths (1 beat) + 2 quarters (2 beats) = 3 beats, need one more
    let source = r#"---
title: Rhythm Grouping with Rests
---
[C D $ F]// C C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile rhythm groupings with rests");
    let xml = result.unwrap();
    assert!(xml.contains("<rest"));
}

#[test]
fn test_triplet_with_accidentals() {
    // Triplet (2 beats) + 2 quarters = 4 beats
    let source = r#"---
title: Triplet with Accidentals
---
[C# Eb F#]3 C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile triplets with accidentals");
    let xml = result.unwrap();
    assert!(xml.contains("<alter>1</alter>")); // Sharp
    assert!(xml.contains("<alter>-1</alter>")); // Flat
}

#[test]
fn test_rhythm_grouping_with_ties() {
    // Test ties within rhythm groupings (e.g., /[C D E+] with tie on last note)
    // 3 eighths (1.5 beats) + tie + 1 eighth (0.5 beat) + 2 quarters (2 beats) = 4 beats total
    let source = r#"---
title: Rhythm Grouping with Ties
---
[C D E+]/ E/ C C
"#;
    let result = compile(source);
    assert!(result.is_ok(), "Should compile rhythm groupings with ties");
    let xml = result.unwrap();
    assert!(xml.contains("<tied type=\"start\"/>")); // Tie start
    assert!(xml.contains("<tied type=\"stop\"/>")); // Tie stop
}

// =============================================================================
// BACKEND-FRONTEND CONTRACT TESTS
// =============================================================================
// These tests verify that the backend produces output in formats that the
// frontend expects. They act as a contract between the two systems.
//
// The frontend's OSMDNoteMapper (osmdNoteMapper.ts) generates keys in this format:
//   makeKeyWithPart(staffIdx, midiNote, timestamp) -> "{staffIdx}_{midiNote}_{timestamp:.3}"
//
// The backend MUST produce osmdMatchKey values that match this format.
// =============================================================================

/// Verifies osmdMatchKey format matches frontend OSMDNoteMapper expectations.
///
/// The frontend ALWAYS includes a staff/part index prefix, even for single-part scores.
/// Format: "{partIdx}_{midiNote}_{timestamp:.3}"
///
/// This test would have caught the bug where single-part scores were missing the "0_" prefix.
#[test]
fn test_contract_osmd_match_key_format_single_part() {
    let source = r#"---
tempo: 120
---
C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Contract: All osmdMatchKey values MUST start with a part index
    // For single-part scores, this is always "0_"
    for (i, note) in data.notes.iter().enumerate() {
        assert!(
            note.osmd_match_key.starts_with("0_0_"),
            "Contract violation: Note {} osmdMatchKey '{}' must start with '0_0_' for single-part scores. \
             Frontend OSMDNoteMapper expects format '{{partIdx}}_{{staffIdx}}_{{midiNote}}_{{timestamp}}'",
            i, note.osmd_match_key
        );

        // Verify full format: "0_0_{midi}_{timestamp:.3}"
        let parts: Vec<&str> = note.osmd_match_key.split('_').collect();
        assert_eq!(
            parts.len(), 4,
            "Contract violation: osmdMatchKey '{}' must have exactly 4 parts separated by '_'",
            note.osmd_match_key
        );

        // Part 0: part index (should be "0" for single-part)
        assert_eq!(parts[0], "0", "Part index must be '0' for single-part scores");

        // Part 1: staff index (should be "0" for single-staff)
        assert_eq!(parts[1], "0", "Staff index must be '0' for single-staff scores");

        // Part 2: MIDI note number (should be parseable as u8)
        let _midi: u8 = parts[2].parse().expect(
            &format!("MIDI note '{}' in osmdMatchKey must be a valid u8", parts[2])
        );

        // Part 3: timestamp with 3 decimal places
        let timestamp_str = parts[3];
        assert!(
            timestamp_str.contains('.'),
            "Timestamp '{}' must contain a decimal point", timestamp_str
        );
        let decimal_places = timestamp_str.split('.').nth(1).unwrap_or("").len();
        assert_eq!(
            decimal_places, 3,
            "Timestamp '{}' must have exactly 3 decimal places", timestamp_str
        );
    }
}

/// Verifies osmdMatchKey format for multi-part scores.
///
/// Multi-part scores should have different part indices for different instruments.
#[test]
fn test_contract_osmd_match_key_format_multi_part() {
    let source = r#"---
title: Multi-Part Test
time-signature: 4/4
---
@part:trumpet C D E F
@part:trombone G A B ^C
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Collect all part indices seen
    let mut seen_part_indices: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for (i, note) in data.notes.iter().enumerate() {
        let parts: Vec<&str> = note.osmd_match_key.split('_').collect();
        assert_eq!(
            parts.len(), 4,
            "Contract violation: Note {} osmdMatchKey '{}' must have exactly 4 parts",
            i, note.osmd_match_key
        );

        seen_part_indices.insert(parts[0]);

        // Verify part index is a valid number
        let _part_idx: usize = parts[0].parse().expect(
            &format!("Part index '{}' must be a valid number", parts[0])
        );
    }

    // Multi-part scores should have multiple distinct part indices
    assert!(
        seen_part_indices.len() >= 2,
        "Contract violation: Multi-part score should have at least 2 distinct part indices, found {:?}",
        seen_part_indices
    );

    // Should have indices 0 and 1 for two parts
    assert!(seen_part_indices.contains("0"), "Should have part index 0");
    assert!(seen_part_indices.contains("1"), "Should have part index 1");
}

/// Verifies that swungStartTime is always present and valid.
///
/// Frontend playback.ts uses swungStartTime for audio scheduling.
/// This field must always be present, even when swing is disabled.
#[test]
fn test_contract_swung_start_time_always_present() {
    // Test without swing
    let source_no_swing = "C D E F";
    let result = generate_playback_data(source_no_swing, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    for (i, note) in data.notes.iter().enumerate() {
        // swung_start_time must be finite and non-negative
        assert!(
            note.swung_start_time.is_finite() && note.swung_start_time >= 0.0,
            "Contract violation: Note {} swung_start_time {} must be finite and non-negative",
            i, note.swung_start_time
        );

        // Without swing, swung_start_time should equal start_time
        assert!(
            (note.swung_start_time - note.start_time).abs() < 0.001,
            "Contract violation: Note {} swung_start_time {} should equal start_time {} when no swing",
            i, note.swung_start_time, note.start_time
        );
    }

    // Test with swing
    let source_with_swing = r#"---
swing: /
---
[C D E F]/
"#;
    let result = generate_playback_data(source_with_swing, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    for (i, note) in data.notes.iter().enumerate() {
        assert!(
            note.swung_start_time.is_finite() && note.swung_start_time >= 0.0,
            "Contract violation: Note {} swung_start_time {} must be finite and non-negative (with swing)",
            i, note.swung_start_time
        );
    }
}

/// Verifies that instrument field follows the contract.
///
/// - Single-part scores: instrument must be None
/// - Multi-part scores: instrument must be Some(soundfont_id)
#[test]
fn test_contract_instrument_field() {
    // Single-part: instrument must be None
    let source_single = "C D E F";
    let result = generate_playback_data(source_single, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    for (i, note) in data.notes.iter().enumerate() {
        assert!(
            note.instrument.is_none(),
            "Contract violation: Single-part note {} should have instrument=None, got {:?}",
            i, note.instrument
        );
    }

    // Multi-part: instrument must be Some
    let source_multi = r#"---
time-signature: 4/4
---
@part:trumpet C D E F
@part:trombone G A B ^C
"#;
    let result = generate_playback_data(source_multi, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    for (i, note) in data.notes.iter().enumerate() {
        assert!(
            note.instrument.is_some(),
            "Contract violation: Multi-part note {} should have instrument=Some(...), got None",
            i
        );

        // Instrument should be a non-empty string
        let instrument = note.instrument.as_ref().unwrap();
        assert!(
            !instrument.is_empty(),
            "Contract violation: Note {} instrument should be non-empty",
            i
        );
    }
}
