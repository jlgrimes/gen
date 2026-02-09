use super::*;
use crate::{compile, parse};

#[test]
fn test_playback_basic_timing() {
    let source = r#"---
tempo: 120
---
C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    assert_eq!(data.tempo, 120);
    assert_eq!(data.notes.len(), 4);

    // Each quarter note should be 1 beat
    assert_eq!(data.notes[0].start_time, 0.0);
    assert_eq!(data.notes[0].duration, 1.0);
    assert_eq!(data.notes[1].start_time, 1.0);
    assert_eq!(data.notes[1].duration, 1.0);
    assert_eq!(data.notes[2].start_time, 2.0);
    assert_eq!(data.notes[3].start_time, 3.0);
}

#[test]
fn test_playback_midi_notes() {
    let source = r#"---
key-signature: C
---
C D E F G A B ^C
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // C4=60, D4=62, E4=64, F4=65, G4=67, A4=69, B4=71, C5=72
    assert_eq!(data.notes[0].midi_note, 60); // C4
    assert_eq!(data.notes[1].midi_note, 62); // D4
    assert_eq!(data.notes[2].midi_note, 64); // E4
    assert_eq!(data.notes[3].midi_note, 65); // F4
    assert_eq!(data.notes[4].midi_note, 67); // G4
    assert_eq!(data.notes[5].midi_note, 69); // A4
    assert_eq!(data.notes[6].midi_note, 71); // B4
    assert_eq!(data.notes[7].midi_note, 72); // C5
}

#[test]
fn test_playback_with_ties() {
    let source = r#"---
tempo: 120
---
C+ C $p
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 3 notes: C (tied), tied C (continuation), and half rest (midi_note=0)
    // Note: tied notes and rests are now emitted as PlaybackNote with midi_note=0 for editor highlighting
    assert_eq!(data.notes.len(), 3);
    assert_eq!(data.notes[0].midi_note, 60); // C4
    assert_eq!(data.notes[0].start_time, 0.0);
    assert_eq!(data.notes[0].duration, 1.0); // Visual duration is just the first quarter note
    assert_eq!(data.notes[0].audio_duration, 2.0); // Audio duration includes tied note (2 quarters)
}

#[test]
fn test_playback_different_rhythms() {
    let source = r#"---
tempo: 120
---
Cp C/ C/ C
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.notes[0].duration, 2.0); // Half note
    assert_eq!(data.notes[1].duration, 0.5); // Eighth note
    assert_eq!(data.notes[2].duration, 0.5); // Eighth note
    assert_eq!(data.notes[3].duration, 1.0); // Quarter note

    // Check timing
    assert_eq!(data.notes[0].start_time, 0.0);
    assert_eq!(data.notes[1].start_time, 2.0);
    assert_eq!(data.notes[2].start_time, 2.5);
    assert_eq!(data.notes[3].start_time, 3.0);
}

#[test]
fn test_playback_ode_to_joy() {
    let source = r#"---
title: Ode to Joy
tempo: 160
time-signature: 4/4
---
E E F G
G F E D
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // First 8 notes: E E F G G F E D
    assert_eq!(data.notes.len(), 8);

    // E4=64, F4=65, G4=67, D4=62
    assert_eq!(data.notes[0].midi_note, 64); // E4
    assert_eq!(data.notes[0].start_time, 0.0);

    assert_eq!(data.notes[1].midi_note, 64); // E4
    assert_eq!(data.notes[1].start_time, 1.0);

    assert_eq!(data.notes[2].midi_note, 65); // F4
    assert_eq!(data.notes[2].start_time, 2.0);

    assert_eq!(data.notes[3].midi_note, 67); // G4
    assert_eq!(data.notes[3].start_time, 3.0);

    assert_eq!(data.notes[4].midi_note, 67); // G4
    assert_eq!(data.notes[4].start_time, 4.0);

    assert_eq!(data.notes[5].midi_note, 65); // F4
    assert_eq!(data.notes[5].start_time, 5.0);

    assert_eq!(data.notes[6].midi_note, 64); // E4
    assert_eq!(data.notes[6].start_time, 6.0);

    assert_eq!(data.notes[7].midi_note, 62); // D4
    assert_eq!(data.notes[7].start_time, 7.0);
}

#[test]
fn test_playback_with_rests() {
    let source = r#"---
tempo: 120
---
C $ C $
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 4 notes: 2 actual notes + 2 rests (midi_note=0 for editor highlighting)
    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.notes[0].start_time, 0.0);  // C note
    assert_eq!(data.notes[1].start_time, 1.0);  // Rest
    assert_eq!(data.notes[2].start_time, 2.0);  // C note
    assert_eq!(data.notes[3].start_time, 3.0);  // Rest
}

#[test]
fn test_playback_default_tempo() {
    let source = "C D E F";
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should default to 120 BPM
    assert_eq!(data.tempo, 120);
}

#[test]
fn test_tempo_quarter_note() {
    let source = r#"---
tempo: 160
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Quarter note at 160 BPM
    assert_eq!(data.tempo, 160);
}

#[test]
fn test_tempo_half_note() {
    let source = r#"---
tempo: 160p
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Half note at 160 BPM = quarter note at 320 BPM
    assert_eq!(data.tempo, 320);
}

#[test]
fn test_tempo_whole_note() {
    let source = r#"---
tempo: 60o
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Whole note at 60 BPM = quarter note at 240 BPM
    assert_eq!(data.tempo, 240);
}

#[test]
fn test_tempo_eighth_note() {
    let source = r#"---
tempo: 120/
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Eighth note at 120 BPM = quarter note at 60 BPM
    assert_eq!(data.tempo, 60);
}

#[test]
fn test_tempo_sixteenth_note() {
    let source = r#"---
tempo: 240//
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Sixteenth note at 240 BPM = quarter note at 60 BPM
    assert_eq!(data.tempo, 60);
}

#[test]
fn test_tempo_dotted_quarter() {
    let source = r#"---
tempo: "120*"
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Dotted quarter at 120 BPM = quarter note at 180 BPM
    // (dotted quarter = 1.5 quarter notes, so 120 * 1.5 = 180)
    assert_eq!(data.tempo, 180);
}

#[test]
fn test_tempo_dotted_half() {
    let source = r#"---
tempo: "160p*"
---
C D E F"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Dotted half note at 160 BPM = quarter note at 480 BPM
    // (dotted half = 3 quarter notes, so 160 * 3 = 480)
    assert_eq!(data.tempo, 480);
}

#[test]
fn test_tempo_change_mid_score() {
    // Test mid-score tempo change via @tempo: annotation
    let source = r#"---
tempo: 120
---
C D E F
@tempo:180 G A B ^C"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Initial tempo should be 120 BPM
    assert_eq!(data.tempo, 120);

    // Should have one tempo change
    assert_eq!(data.tempo_changes.len(), 1);

    // Tempo change should occur at beat 4 (after first measure of 4 quarter notes)
    let change = &data.tempo_changes[0];
    assert!((change.beat - 4.0).abs() < 0.001, "Tempo change should be at beat 4, got {}", change.beat);
    assert_eq!(change.tempo, 180);
}

#[test]
fn test_tempo_change_half_note() {
    // Test @tempo:108p (half note = 108) which should convert to quarter = 216
    let source = r#"---
tempo: 120
---
C D E F
@tempo:108p G A B ^C"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Initial tempo should be 120 BPM
    assert_eq!(data.tempo, 120);

    // Should have one tempo change
    assert_eq!(data.tempo_changes.len(), 1);

    // Tempo change: half note = 108 means quarter note = 216
    let change = &data.tempo_changes[0];
    assert_eq!(change.tempo, 216);
}

#[test]
fn test_playback_bass_clef() {
    let source = "C D E";
    let result = generate_playback_data(source, "bass", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // With no octave shift, playback should be at base pitch: C4=60, D4=62, E4=64
    assert_eq!(data.notes[0].midi_note, 60);
    assert_eq!(data.notes[1].midi_note, 62);
    assert_eq!(data.notes[2].midi_note, 64);
    // Display MIDI should include bass clef offset (-2 octaves): C2=36, D2=38, E2=40
    assert_eq!(data.notes[0].display_midi_note, 36);
    assert_eq!(data.notes[1].display_midi_note, 38);
    assert_eq!(data.notes[2].display_midi_note, 40);
}

#[test]
fn test_playback_octave_shift() {
    let source = "C D E";
    let result = generate_playback_data(source, "treble", 1, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // C5=72, D5=74, E5=76 (one octave up) - playback should reflect the shift
    assert_eq!(data.notes[0].midi_note, 72);
    assert_eq!(data.notes[1].midi_note, 74);
    assert_eq!(data.notes[2].midi_note, 76);
    // Display MIDI should match playback MIDI when there's no clef offset
    assert_eq!(data.notes[0].display_midi_note, 72);
    assert_eq!(data.notes[1].display_midi_note, 74);
    assert_eq!(data.notes[2].display_midi_note, 76);
}

#[test]
fn test_playback_key_signature() {
    let source = r#"---
key-signature: G
---
F G A
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // In G major, F is F# (66), G is natural (67), A is natural (69)
    assert_eq!(data.notes[0].midi_note, 66); // F#4
    assert_eq!(data.notes[1].midi_note, 67); // G4
    assert_eq!(data.notes[2].midi_note, 69); // A4
}

#[test]
fn test_playback_with_chords() {
    let source = r#"---
tempo: 120
---
C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have melody notes but no chords (no chord symbols in source)
    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.chords.len(), 0);
}

#[test]
fn test_playback_chord_extraction() {
    let source = r#"---
tempo: 120
---
{C} C {G} D {Am} E {F} F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 4 melody notes and 4 chords
    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.chords.len(), 4);

    // Verify first chord (C major: C3, E3, G3)
    assert_eq!(data.chords[0].midi_notes, vec![48, 52, 55]);
    assert_eq!(data.chords[0].start_time, 0.0);
    assert_eq!(data.chords[0].duration, 4.0); // Whole note (default)

    // Verify second chord (G major: G3, B3, D4)
    assert_eq!(data.chords[1].midi_notes, vec![55, 59, 62]);
    assert_eq!(data.chords[1].start_time, 1.0);

    // Verify third chord (A minor: A3, C4, E4)
    assert_eq!(data.chords[2].midi_notes, vec![57, 60, 64]);
    assert_eq!(data.chords[2].start_time, 2.0);

    // Verify fourth chord (F major: F3, A3, C4)
    assert_eq!(data.chords[3].midi_notes, vec![53, 57, 60]);
    assert_eq!(data.chords[3].start_time, 3.0);
}

#[test]
fn test_playback_chord_with_duration() {
    // Test chord with explicit half note duration: {C}p
    let source = r#"---
tempo: 120
---
{C}p C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    assert_eq!(data.chords.len(), 1);
    assert_eq!(data.chords[0].midi_notes, vec![48, 52, 55]); // C major
    assert_eq!(data.chords[0].duration, 2.0); // Half note duration
}

#[test]
fn test_playback_chord_on_rest() {
    let source = r#"---
tempo: 120
---
{C} $ C C C
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 4 notes: 3 melody notes + 1 rest (midi_note=0 for editor highlighting), and 1 chord
    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.chords.len(), 1);

    // Chord should be at start (during the rest)
    assert_eq!(data.chords[0].start_time, 0.0);
    assert_eq!(data.chords[0].midi_notes, vec![48, 52, 55]); // C major
}

#[test]
fn test_chord_parsing() {
    // Test major chord
    let c_major = parse_chord_symbol("C");
    assert_eq!(c_major, vec![48, 52, 55]); // C3, E3, G3

    // Test minor chord
    let d_minor = parse_chord_symbol("Dm");
    assert_eq!(d_minor, vec![50, 53, 57]); // D3, F3, A3

    // Test dominant 7th
    let g7 = parse_chord_symbol("G7");
    assert_eq!(g7, vec![55, 59, 62, 65]); // G3, B3, D4, F4

    // Test major 7th
    let cmaj7 = parse_chord_symbol("Cmaj7");
    assert_eq!(cmaj7, vec![48, 52, 55, 59]); // C3, E3, G3, B3

    // Test with accidentals
    let f_sharp_major = parse_chord_symbol("F#");
    assert_eq!(f_sharp_major, vec![54, 58, 61]); // F#3, A#3, C#4

    let b_flat_minor = parse_chord_symbol("Bbm");
    assert_eq!(b_flat_minor, vec![58, 61, 65]); // Bb3, Db4, F4
}

#[test]
fn test_playback_triplets() {
    let source = r#"---
tempo: 120
---
C [D E F]3/ G
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // C, D, E, F (triplet), G
    assert_eq!(data.notes.len(), 5);

    println!("\n=== Triplet Playback Data ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: MIDI {} at beat {:.4}, duration {:.4}",
            i, note.midi_note, note.start_time, note.duration
        );
    }

    // C at beat 0
    assert_eq!(data.notes[0].midi_note, 60);
    assert_eq!(data.notes[0].start_time, 0.0);
    assert_eq!(data.notes[0].duration, 1.0);

    // Triplet notes: 3 eighth notes in the space of 2 eighth notes (1 beat)
    // Duration of each = 1.0 / 3 = 0.333...
    assert_eq!(data.notes[1].midi_note, 62); // D
    assert!((data.notes[1].start_time - 1.0).abs() < 0.0001);
    assert!((data.notes[1].duration - 0.3333333333333333).abs() < 0.0001);

    assert_eq!(data.notes[2].midi_note, 64); // E
    assert!((data.notes[2].start_time - 1.3333333333333333).abs() < 0.0001);

    assert_eq!(data.notes[3].midi_note, 65); // F
    assert!((data.notes[3].start_time - 1.6666666666666667).abs() < 0.0001);

    // G at beat 2 (triplet takes 1 beat total: from 1.0 to 2.0)
    assert_eq!(data.notes[4].midi_note, 67);
    assert!((data.notes[4].start_time - 2.0).abs() < 0.0001);
}

#[test]
fn test_osmd_match_keys() {
    let source = r#"---
tempo: 120
---
C D E
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // C4 = MIDI 60, display 60 (OSMD uses display MIDI directly)
    // Single-part scores use part index 0, staff index 0 to match OSMD mapper format
    // Format: {part_idx}_{staff_idx}_{midi}_{time}
    assert_eq!(data.notes[0].osmd_match_key, "0_0_60_0.000");

    // D4 = MIDI 62, display 62
    assert_eq!(data.notes[1].osmd_match_key, "0_0_62_1.000");

    // E4 = MIDI 64, display 64
    assert_eq!(data.notes[2].osmd_match_key, "0_0_64_2.000");
}

#[test]
fn test_osmd_match_keys_triplets() {
    let source = r#"---
tempo: 120
---
C [D E F]3 G
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== OSMD Match Keys for Triplets ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: playback={:.3}, osmd={:.3}, key=\"{}\"",
            i, note.start_time, note.osmd_timestamp, note.osmd_match_key
        );
    }

    // C at beat 0 (both playback and OSMD) - C4 = MIDI 60
    // Single-part scores use part index 0, staff index 0 to match OSMD mapper format
    // Format: {part_idx}_{staff_idx}_{midi}_{time}
    assert_eq!(data.notes[0].start_time, 0.0);
    assert_eq!(data.notes[0].osmd_timestamp, 0.0);
    assert_eq!(data.notes[0].osmd_match_key, "0_0_60_0.000");

    // D: playback 1.0, OSMD 1.0 (start of triplet) - D4 = MIDI 62
    assert_eq!(data.notes[1].start_time, 1.0);
    assert_eq!(data.notes[1].osmd_timestamp, 1.0);
    assert_eq!(data.notes[1].osmd_match_key, "0_0_62_1.000");

    // E: second triplet note at 1 + 2/3 = 1.667 - E4 = MIDI 64
    // With DIVISIONS=840, triplets are exact (840/3 = 280 divisions per triplet eighth)
    assert!((data.notes[2].start_time - 1.6666666666666667).abs() < 0.0001);
    assert!((data.notes[2].osmd_timestamp - 1.6666666666666667).abs() < 0.0001);
    assert_eq!(data.notes[2].osmd_match_key, "0_0_64_1.667");

    // F: third triplet note at 1 + 4/3 = 2.333 - F4 = MIDI 65
    assert!((data.notes[3].start_time - 2.3333333333333335).abs() < 0.0001);
    assert!((data.notes[3].osmd_timestamp - 2.3333333333333335).abs() < 0.0001);
    assert_eq!(data.notes[3].osmd_match_key, "0_0_65_2.333");

    // G: after triplet ends at beat 3.0 - G4 = MIDI 67
    assert!((data.notes[4].start_time - 3.0).abs() < 0.0001);
    assert!((data.notes[4].osmd_timestamp - 3.0).abs() < 0.0001);
    assert_eq!(data.notes[4].osmd_match_key, "0_0_67_3.000");
}

#[test]
fn test_osmd_match_keys_with_octave_shift() {
    let source = r#"---
tempo: 120
---
C D E
"#;

    // Octave shift up (+1 octave = +12 semitones)
    let result = generate_playback_data(source, "treble", 1, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // C4 shifted up 1 octave = C5 = MIDI 72 (both playback and display)
    // Single-part scores use part index 0, staff index 0 to match OSMD mapper format
    // Format: {part_idx}_{staff_idx}_{midi}_{time}
    assert_eq!(data.notes[0].midi_note, 72); // Playback includes octave shift
    assert_eq!(data.notes[0].display_midi_note, 72); // Display shifted up
    assert_eq!(data.notes[0].osmd_match_key, "0_0_72_0.000");

    // D4 shifted up 1 octave = D5 = MIDI 74
    assert_eq!(data.notes[1].midi_note, 74);
    assert_eq!(data.notes[1].display_midi_note, 74);
    assert_eq!(data.notes[1].osmd_match_key, "0_0_74_1.000");
}

#[test]
fn test_swing_eighth_notes() {
    // Test swing timing is correctly calculated in swung_start_time
    let source = r#"---
swing: /
---
[C D E F]/
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Swing type should be set
    assert_eq!(data.swing, Some(crate::playback::types::SwingType::Eighth));

    // start_time should be straight (unswung)
    assert!((data.notes[0].start_time - 0.0).abs() < 0.01);
    assert!((data.notes[1].start_time - 0.5).abs() < 0.01);
    assert!((data.notes[2].start_time - 1.0).abs() < 0.01);
    assert!((data.notes[3].start_time - 1.5).abs() < 0.01);

    // swung_start_time should have swing applied to off-beats (0.5 and 1.5)
    // Swing ratio 2:1 means off-beats move to 2/3 of the beat pair
    // Beat 0.5 -> 0.667 (2/3 of 1.0)
    // Beat 1.5 -> 1.667 (1.0 + 2/3 of 1.0)
    assert!((data.notes[0].swung_start_time - 0.0).abs() < 0.01);     // on-beat, no change
    assert!((data.notes[1].swung_start_time - 0.667).abs() < 0.01);   // off-beat, swung
    assert!((data.notes[2].swung_start_time - 1.0).abs() < 0.01);     // on-beat, no change
    assert!((data.notes[3].swung_start_time - 1.667).abs() < 0.01);   // off-beat, swung
}

#[test]
fn test_swing_sixteenth_notes() {
    // Test sixteenth note swing timing
    let source = r#"---
swing: //
---
[C D E F]//
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Swing type should be set to sixteenth
    assert_eq!(data.swing, Some(crate::playback::types::SwingType::Sixteenth));

    // start_time should be straight
    assert!((data.notes[0].start_time - 0.0).abs() < 0.01);
    assert!((data.notes[1].start_time - 0.25).abs() < 0.01);
    assert!((data.notes[2].start_time - 0.5).abs() < 0.01);
    assert!((data.notes[3].start_time - 0.75).abs() < 0.01);

    // swung_start_time should have swing applied to off-beats (0.25 and 0.75)
    // For sixteenth swing, pair length is 0.5, so off-beats move to 2/3 of 0.5 = 0.333
    // Beat 0.25 -> 0.333
    // Beat 0.75 -> 0.833
    assert!((data.notes[0].swung_start_time - 0.0).abs() < 0.01);     // on-beat
    assert!((data.notes[1].swung_start_time - 0.333).abs() < 0.01);   // off-beat, swung
    assert!((data.notes[2].swung_start_time - 0.5).abs() < 0.01);     // on-beat
    assert!((data.notes[3].swung_start_time - 0.833).abs() < 0.01);   // off-beat, swung
}

#[test]
fn test_no_swing_by_default() {
    // Verify no swing is set when not specified in metadata
    let source = r#"---
tempo: 120
---
[C D E F]/
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // No swing should be set
    assert_eq!(data.swing, None);

    // Notes should be at straight timing
    assert!((data.notes[0].start_time - 0.0).abs() < 0.01);
    assert!((data.notes[1].start_time - 0.5).abs() < 0.01);
    assert!((data.notes[2].start_time - 1.0).abs() < 0.01);
    assert!((data.notes[3].start_time - 1.5).abs() < 0.01);
}

#[test]
fn test_swing_with_complex_pattern() {
    // Test that swing is correctly set with complex patterns
    // (swing timing applied by frontend, not here)
    let source = r#"---
title: Test Pattern
time-signature: 4/4
swing: /
---
Cp [B F]/
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Verify swing is set
    assert_eq!(data.swing, Some(crate::playback::types::SwingType::Eighth));

    // Verify notes are at straight timing (swing applied by frontend)
    assert_eq!(data.notes.len(), 3);
    assert!((data.notes[0].start_time - 0.0).abs() < 0.01); // C half
    assert!((data.notes[1].start_time - 2.0).abs() < 0.01); // B eighth
    assert!((data.notes[2].start_time - 2.5).abs() < 0.01); // F eighth
}

// ==================== REPEAT TESTS ====================

#[test]
fn test_playback_simple_repeat() {
    // <repeat> C D E F </repeat> should play C D E F C D E F
    let source = r#"---
tempo: 120
time-signature: 4/4
---
<repeat> C D E F </repeat>
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // 4 notes * 2 repetitions = 8 notes
    assert_eq!(data.notes.len(), 8, "Expected 8 notes (repeat), got {}", data.notes.len());

    // First pass: C D E F at beats 0, 1, 2, 3
    assert_eq!(data.notes[0].midi_note, 60); // C
    assert_eq!(data.notes[0].start_time, 0.0);
    assert_eq!(data.notes[1].midi_note, 62); // D
    assert_eq!(data.notes[1].start_time, 1.0);
    assert_eq!(data.notes[2].midi_note, 64); // E
    assert_eq!(data.notes[2].start_time, 2.0);
    assert_eq!(data.notes[3].midi_note, 65); // F
    assert_eq!(data.notes[3].start_time, 3.0);

    // Second pass: C D E F at beats 4, 5, 6, 7
    assert_eq!(data.notes[4].midi_note, 60); // C
    assert_eq!(data.notes[4].start_time, 4.0);
    assert_eq!(data.notes[5].midi_note, 62); // D
    assert_eq!(data.notes[5].start_time, 5.0);
    assert_eq!(data.notes[6].midi_note, 64); // E
    assert_eq!(data.notes[6].start_time, 6.0);
    assert_eq!(data.notes[7].midi_note, 65); // F
    assert_eq!(data.notes[7].start_time, 7.0);
}

#[test]
fn test_playback_repeat_multiple_measures() {
    // <repeat> C D E F
    //          G A B ^C </repeat>
    // Should play both measures twice
    let source = r#"---
tempo: 120
time-signature: 4/4
---
<repeat> C D E F
G A B ^C </repeat>
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // 8 notes * 2 repetitions = 16 notes
    assert_eq!(data.notes.len(), 16, "Expected 16 notes, got {}", data.notes.len());

    // Verify the sequence plays twice
    // First measure first time: C D E F at 0, 1, 2, 3
    assert_eq!(data.notes[0].midi_note, 60); // C
    assert_eq!(data.notes[3].midi_note, 65); // F

    // Second measure first time: G A B ^C at 4, 5, 6, 7
    assert_eq!(data.notes[4].midi_note, 67); // G
    assert_eq!(data.notes[7].midi_note, 72); // ^C

    // First measure second time: C D E F at 8, 9, 10, 11
    assert_eq!(data.notes[8].midi_note, 60); // C
    assert_eq!(data.notes[8].start_time, 8.0);

    // Second measure second time: G A B ^C at 12, 13, 14, 15
    assert_eq!(data.notes[12].midi_note, 67); // G
    assert_eq!(data.notes[15].midi_note, 72); // ^C
}

#[test]
fn test_playback_with_intro_and_repeat() {
    // Intro, then repeated section
    let source = r#"---
tempo: 120
time-signature: 4/4
---
A B C D
<repeat> E F G A </repeat>
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // 4 intro notes + 4 repeated notes * 2 = 12 notes
    assert_eq!(data.notes.len(), 12, "Expected 12 notes, got {}", data.notes.len());

    // Intro: A B C D at beats 0-3
    assert_eq!(data.notes[0].midi_note, 69); // A
    assert_eq!(data.notes[3].midi_note, 62); // D

    // First pass of repeat: E F G A at beats 4-7
    assert_eq!(data.notes[4].midi_note, 64); // E
    assert_eq!(data.notes[4].start_time, 4.0);

    // Second pass of repeat: E F G A at beats 8-11
    assert_eq!(data.notes[8].midi_note, 64); // E
    assert_eq!(data.notes[8].start_time, 8.0);
}

#[test]
fn test_playback_volta_endings() {
    // <repeat> C D E F <end:1> G A B ^C </repeat> </end:1> <end:2> ^D ^E ^F ^G </end:2>
    // Should play: C D E F G A B ^C, C D E F ^D ^E ^F ^G
    let source = r#"---
tempo: 120
time-signature: 4/4
---
<repeat> C D E F
<end:1> G A B ^C </repeat> </end:1>
<end:2> ^D ^E ^F ^G </end:2>
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Volta Endings Playback ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!("Note {}: MIDI {} at beat {:.1}", i, note.midi_note, note.start_time);
    }

    // First pass: C D E F (main) + G A B ^C (1st ending) = 8 notes
    // Second pass: C D E F (main) + ^D ^E ^F ^G (2nd ending) = 8 notes
    // Total: 16 notes
    assert_eq!(data.notes.len(), 16, "Expected 16 notes with volta, got {}", data.notes.len());

    // First time through: main section + 1st ending
    // C D E F at 0, 1, 2, 3
    assert_eq!(data.notes[0].midi_note, 60); // C
    assert_eq!(data.notes[3].midi_note, 65); // F

    // 1st ending: G A B ^C at 4, 5, 6, 7
    assert_eq!(data.notes[4].midi_note, 67); // G
    assert_eq!(data.notes[7].midi_note, 72); // ^C

    // Second time through: main section + 2nd ending
    // C D E F at 8, 9, 10, 11
    assert_eq!(data.notes[8].midi_note, 60); // C
    assert_eq!(data.notes[8].start_time, 8.0);

    // 2nd ending: ^D ^E ^F ^G at 12, 13, 14, 15
    assert_eq!(data.notes[12].midi_note, 74); // ^D
    assert_eq!(data.notes[15].midi_note, 79); // ^G
}

#[test]
fn test_playback_no_repeat() {
    // No repeat markers - should play through once
    let source = r#"---
tempo: 120
---
C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Just 4 notes, no repetition
    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.notes[0].midi_note, 60);
    assert_eq!(data.notes[3].midi_note, 65);
}

#[test]
fn test_multi_part_playback() {
    // Simple two-part score
    let source = r#"---
title: Test Multi-Part
time-signature: 4/4
---
@part:trumpet C C C C
@part:trombone G G G G
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Debug: Print all notes
    println!("\n=== MULTI-PART PLAYBACK DEBUG ===");
    println!("Tempo: {} BPM", data.tempo);
    println!("Total notes: {}", data.notes.len());
    for (i, note) in data.notes.iter().enumerate() {
        println!("  [{}] start_time: {:.2}, midi: {}, measure: {}",
                 i, note.start_time, note.midi_note, note.measure_number);
    }
    println!("=================================\n");

    // Should have 8 notes total (4 from each part)
    assert_eq!(data.notes.len(), 8);

    // Trumpet plays C (MIDI 60) - notes 0-3
    assert_eq!(data.notes[0].midi_note, 60); // C4
    assert_eq!(data.notes[1].midi_note, 60);
    assert_eq!(data.notes[2].midi_note, 60);
    assert_eq!(data.notes[3].midi_note, 60);

    // Trombone plays G with octave shift (-1 for bass clef = -12 semitones) - notes 4-7
    // G4 = 67, with -1 octave = 55
    assert_eq!(data.notes[4].midi_note, 55); // G3 (trombone octave shift)
    assert_eq!(data.notes[5].midi_note, 55);
    assert_eq!(data.notes[6].midi_note, 55);
    assert_eq!(data.notes[7].midi_note, 55);

    // CRITICAL: Both parts should have the SAME start times (playing simultaneously)
    // Trumpet note 0 and Trombone note 0 (index 4) should both start at time 0
    assert_eq!(data.notes[0].start_time, 0.0); // Trumpet beat 1
    assert_eq!(data.notes[4].start_time, 0.0); // Trombone beat 1 - SAME TIME

    assert_eq!(data.notes[1].start_time, 1.0); // Trumpet beat 2
    assert_eq!(data.notes[5].start_time, 1.0); // Trombone beat 2 - SAME TIME

    assert_eq!(data.notes[2].start_time, 2.0); // Trumpet beat 3
    assert_eq!(data.notes[6].start_time, 2.0); // Trombone beat 3 - SAME TIME

    assert_eq!(data.notes[3].start_time, 3.0); // Trumpet beat 4
    assert_eq!(data.notes[7].start_time, 3.0); // Trombone beat 4 - SAME TIME
}

#[test]
fn test_multi_part_playback_with_continuation() {
    // Multi-part score with measure continuations
    let source = r#"---
title: Test Multi-Part Continuation
time-signature: 4/4
---
@part:trumpet C C C C
@part:trombone G G G G

D E F G
A B ^C ^D
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 16 notes total (8 from each part, 2 measures each)
    assert_eq!(data.notes.len(), 16);

    // First part (trumpet): C C C C D E F G
    assert_eq!(data.notes[0].midi_note, 60); // C4
    assert_eq!(data.notes[4].midi_note, 62); // D4
    assert_eq!(data.notes[5].midi_note, 64); // E4
    assert_eq!(data.notes[6].midi_note, 65); // F4
    assert_eq!(data.notes[7].midi_note, 67); // G4

    // Second part (trombone with -1 octave): G G G G A B ^C ^D
    // A4=69 -> A3=57, B4=71 -> B3=59, ^C=C5=72 -> C4=60, ^D=D5=74 -> D4=62
    assert_eq!(data.notes[8].midi_note, 55);  // G3
    assert_eq!(data.notes[12].midi_note, 57); // A3
    assert_eq!(data.notes[13].midi_note, 59); // B3
    assert_eq!(data.notes[14].midi_note, 60); // C4 (was ^C shifted down)
    assert_eq!(data.notes[15].midi_note, 62); // D4 (was ^D shifted down)
}

#[test]
fn test_multi_part_playback_instrument_field() {
    // Test that the instrument field is populated for multi-part scores
    let source = r#"---
title: Test Instrument Field
time-signature: 4/4
---
@part:trumpet C D E F
@part:trombone G A B ^C
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 8 notes total (4 from each part)
    assert_eq!(data.notes.len(), 8);

    // Trumpet notes (0-3) should have instrument = "trumpet"
    assert_eq!(data.notes[0].instrument, Some("trumpet".to_string()));
    assert_eq!(data.notes[1].instrument, Some("trumpet".to_string()));
    assert_eq!(data.notes[2].instrument, Some("trumpet".to_string()));
    assert_eq!(data.notes[3].instrument, Some("trumpet".to_string()));

    // Trombone notes (4-7) should have instrument = "trombone"
    assert_eq!(data.notes[4].instrument, Some("trombone".to_string()));
    assert_eq!(data.notes[5].instrument, Some("trombone".to_string()));
    assert_eq!(data.notes[6].instrument, Some("trombone".to_string()));
    assert_eq!(data.notes[7].instrument, Some("trombone".to_string()));

    // osmdMatchKey should include part index (0 for trumpet, 1 for trombone)
    // Format: "{partIdx}_{midiNote}_{timestamp}"
    assert!(data.notes[0].osmd_match_key.starts_with("0_")); // Part 0 (trumpet)
    assert!(data.notes[4].osmd_match_key.starts_with("1_")); // Part 1 (trombone)
}

#[test]
fn test_single_part_playback_no_instrument_field() {
    // Test that single-part scores have instrument = None
    let source = r#"---
tempo: 120
---
C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // All notes should have instrument = None for single-part scores
    for note in &data.notes {
        assert_eq!(note.instrument, None);
    }
}

#[test]
fn test_osmd_match_keys_32nd_notes() {
    // Test that 32nd notes get unique osmd_match_keys with correct timestamps
    // 32nd note = 0.125 quarter note beats
    let source = r#"---
tempo: 120
time-signature: 4/4
---
[C C C C]///
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== 32nd Note OSMD Match Keys ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: midi={}, osmd_timestamp={:.3}, osmd_match_key=\"{}\"",
            i, note.midi_note, note.osmd_timestamp, note.osmd_match_key
        );
    }

    assert_eq!(data.notes.len(), 4);

    // All notes are C4 = MIDI 60
    // 32nd note duration = 0.125 beats
    // Timestamps should be: 0.000, 0.125, 0.250, 0.375
    // Single-part scores use part index 0, staff index 0 to match OSMD mapper format
    // Format: {part_idx}_{staff_idx}_{midi}_{time}
    assert_eq!(data.notes[0].osmd_match_key, "0_0_60_0.000");
    assert_eq!(data.notes[1].osmd_match_key, "0_0_60_0.125");
    assert_eq!(data.notes[2].osmd_match_key, "0_0_60_0.250");
    assert_eq!(data.notes[3].osmd_match_key, "0_0_60_0.375");
}

#[test]
fn test_osmd_match_keys_32nd_notes_multi_part() {
    // Test 32nd notes in multi-part scores (like star-wars.gen)
    let source = r#"---
title: Test 32nd Multi-Part
time-signature: 4/4
tempo: 108
---
@part:trumpet [C C C C]///
@part:trombone Gp*
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Multi-Part 32nd Note OSMD Match Keys ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: instrument={:?}, midi={}, osmd_timestamp={:.3}, osmd_match_key=\"{}\"",
            i, note.instrument, note.midi_note, note.osmd_timestamp, note.osmd_match_key
        );
    }

    // Trumpet: 4 x 32nd notes of C (MIDI 60)
    // Trombone: 1 x dotted half G (MIDI 55 with -1 octave shift)
    assert_eq!(data.notes.len(), 5);

    // Trumpet 32nd notes should have part index 0, staff index 0
    // Timestamps: 0.000, 0.125, 0.250, 0.375
    // Format: {part_idx}_{staff_idx}_{midi}_{time}
    assert_eq!(data.notes[0].osmd_match_key, "0_0_60_0.000");
    assert_eq!(data.notes[1].osmd_match_key, "0_0_60_0.125");
    assert_eq!(data.notes[2].osmd_match_key, "0_0_60_0.250");
    assert_eq!(data.notes[3].osmd_match_key, "0_0_60_0.375");

    // Trombone note at time 0 with part index 1, staff index 0
    assert_eq!(data.notes[4].osmd_match_key, "1_0_55_0.000");
}

#[test]
fn test_star_wars_osmd_keys() {
    // Print all osmd_match_keys for star wars to compare with OSMD output
    let source = r#"@part:trumpet   ^^C-^^C/ $/ $p
@part:trombone  Bb* [Bb Bb Bb Bb]/// Bb* [Bb Bb Bb Bb]///

$/ ^[C C C C]/// [^C G ^F]3/ [^G ^F ^C]3/ [^C G ^F]3/
[Bb F ^Eb]3/ [^F Eb Bb]3/ [Bb F ^Eb]3/ [^F Eb Bb]3/

[^G ^F ^C]3/ [^C G ^F]3/ [^G ^C ^C]3/ [G G G]3/
[^Eb Bb ^F]3/ ^Ab-^Ab/ $/ [F F F]3/
---
title: Star Wars
time-signature: 4/4
tempo: 108
written-notation: transposed
---"#;

    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Star Wars All OSMD Match Keys ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "[{}] {} -> \"{}\"",
            i, note.instrument.as_deref().unwrap_or("?"), note.osmd_match_key
        );
    }
}

#[test]
fn test_consecutive_triplets_osmd_keys() {
    // Test consecutive eighth note triplets - like Star Wars measure 2
    let source = r#"---
tempo: 120
time-signature: 4/4
---
[C D E]3/ [F G A]3/ [B ^C ^D]3/ [^E ^F ^G]3/
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Consecutive Triplets OSMD Match Keys ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: osmd_timestamp={:.6}, osmd_match_key=\"{}\"",
            i, note.osmd_timestamp, note.osmd_match_key
        );
    }
}

#[test]
fn test_playback_triplets_with_chord_symbols() {
    // Lead sheet scenario: triplets with chord symbols
    let source = r#"---
tempo: 120
---
{C} [C D E]3/ {G} [F G A]3/ B ^C
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Lead Sheet Triplet Playback Data ===");
    println!("Notes: {}", data.notes.len());
    println!("Chords: {}", data.chords.len());
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: MIDI {} at beat {:.4}, duration {:.4}",
            i, note.midi_note, note.start_time, note.duration
        );
    }
    for (i, chord) in data.chords.iter().enumerate() {
        println!(
            "Chord {}: {:?} at beat {:.4}, duration {:.4}",
            i, chord.midi_notes, chord.start_time, chord.duration
        );
    }

    // Should have 8 notes: C D E (triplet) + F G A (triplet) + B + ^C
    assert_eq!(data.notes.len(), 8);
    assert_eq!(data.chords.len(), 2);

    // First triplet: C D E at 0, 0.333, 0.667
    assert_eq!(data.notes[0].midi_note, 60); // C
    assert!((data.notes[0].start_time - 0.0).abs() < 0.001);
    assert!((data.notes[0].duration - 0.3333).abs() < 0.01);

    assert_eq!(data.notes[1].midi_note, 62); // D
    assert!((data.notes[1].start_time - 0.3333).abs() < 0.01);

    assert_eq!(data.notes[2].midi_note, 64); // E
    assert!((data.notes[2].start_time - 0.6666).abs() < 0.01);

    // Second triplet: F G A at 1.0, 1.333, 1.667
    assert_eq!(data.notes[3].midi_note, 65); // F
    assert!((data.notes[3].start_time - 1.0).abs() < 0.001);

    assert_eq!(data.notes[4].midi_note, 67); // G
    assert!((data.notes[4].start_time - 1.3333).abs() < 0.01);

    assert_eq!(data.notes[5].midi_note, 69); // A
    assert!((data.notes[5].start_time - 1.6666).abs() < 0.01);

    // B and ^C after triplets, at 2.0 and 3.0
    assert_eq!(data.notes[6].midi_note, 71); // B
    assert!((data.notes[6].start_time - 2.0).abs() < 0.001);

    assert_eq!(data.notes[7].midi_note, 72); // ^C
    assert!((data.notes[7].start_time - 3.0).abs() < 0.001);
}

#[test]
fn test_playback_quarter_note_triplets_lead_sheet() {
    // Quarter note triplets in lead sheet
    let source = r#"---
tempo: 120
---
{Am} [C D E]3 {Dm} G
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Quarter Note Triplet Lead Sheet ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: MIDI {} at beat {:.4}, duration {:.4}",
            i, note.midi_note, note.start_time, note.duration
        );
    }

    // Quarter note triplet: 3 notes in the space of 2 quarter notes (2 beats)
    // Each note = 2/3 beat duration
    assert_eq!(data.notes.len(), 4);

    // C at 0, duration 2/3
    assert_eq!(data.notes[0].midi_note, 60);
    assert!((data.notes[0].start_time - 0.0).abs() < 0.001);
    assert!((data.notes[0].duration - 0.6666).abs() < 0.01);

    // D at 2/3
    assert_eq!(data.notes[1].midi_note, 62);
    assert!((data.notes[1].start_time - 0.6666).abs() < 0.01);

    // E at 4/3
    assert_eq!(data.notes[2].midi_note, 64);
    assert!((data.notes[2].start_time - 1.3333).abs() < 0.01);

    // G at 2.0 (after the triplet)
    assert_eq!(data.notes[3].midi_note, 67);
    assert!((data.notes[3].start_time - 2.0).abs() < 0.001);
}

#[test]
fn test_swing_does_not_affect_triplets() {
    // Triplets should NOT be swung, even when swing is enabled
    // This is because triplets don't fall on the off-beat grid positions
    let source = r#"---
swing: /
---
C/ D/ [E F G]3/ A/
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Swing + Triplets Test ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: MIDI {} start={:.4} swung={:.4} (diff={:.4})",
            i, note.midi_note, note.start_time, note.swung_start_time,
            note.swung_start_time - note.start_time
        );
    }

    // Note layout:
    // C/ at 0.0, D/ at 0.5, triplet E F G at 1.0/1.333/1.667, A/ at 2.0
    assert_eq!(data.notes.len(), 6);

    // C at 0.0 - on-beat, no swing
    assert!((data.notes[0].start_time - 0.0).abs() < 0.01);
    assert!((data.notes[0].swung_start_time - 0.0).abs() < 0.01);

    // D at 0.5 - off-beat, SHOULD be swung to 0.667
    assert!((data.notes[1].start_time - 0.5).abs() < 0.01);
    assert!((data.notes[1].swung_start_time - 0.667).abs() < 0.01);

    // Triplet E at 1.0 - on-beat, no swing
    assert!((data.notes[2].start_time - 1.0).abs() < 0.01);
    assert!((data.notes[2].swung_start_time - 1.0).abs() < 0.01);

    // Triplet F at 1.333 - NOT on the swing grid, should NOT be swung
    assert!((data.notes[3].start_time - 0.333).abs() < 0.01 || (data.notes[3].start_time - 1.333).abs() < 0.01);
    // swung_start_time should equal start_time (no swing applied)
    assert!((data.notes[3].swung_start_time - data.notes[3].start_time).abs() < 0.01);

    // Triplet G at 1.667 - NOT on the swing grid, should NOT be swung
    assert!((data.notes[4].swung_start_time - data.notes[4].start_time).abs() < 0.01);

    // A at 2.0 - on-beat, no swing
    assert!((data.notes[5].start_time - 2.0).abs() < 0.01);
    assert!((data.notes[5].swung_start_time - 2.0).abs() < 0.01);
}

#[test]
fn test_single_part_playback_generates_valid_data() {
    // Test that single-part (solo) scores generate all required fields
    // for playback, including swungStartTime
    let source = r#"---
tempo: 120
---
C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Basic checks
    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.tempo, 120);

    // All notes should have:
    // 1. Valid MIDI note numbers
    // 2. Valid start_time
    // 3. Valid swung_start_time (equal to start_time when no swing)
    // 4. Valid duration
    // 5. instrument = None (single-part uses frontend selection)
    for (i, note) in data.notes.iter().enumerate() {
        // MIDI note should be reasonable
        assert!(note.midi_note >= 21 && note.midi_note <= 108,
            "Note {} has invalid midi_note: {}", i, note.midi_note);

        // start_time should be non-negative and finite
        assert!(note.start_time >= 0.0 && note.start_time.is_finite(),
            "Note {} has invalid start_time: {}", i, note.start_time);

        // swung_start_time should equal start_time when no swing
        assert!((note.swung_start_time - note.start_time).abs() < 0.001,
            "Note {} has mismatched swung_start_time: {} vs start_time: {}",
            i, note.swung_start_time, note.start_time);

        // duration should be positive and finite
        assert!(note.duration > 0.0 && note.duration.is_finite(),
            "Note {} has invalid duration: {}", i, note.duration);

        // Single-part should have no instrument field
        assert!(note.instrument.is_none(),
            "Note {} should have instrument=None for single-part, got {:?}",
            i, note.instrument);
    }

    // Verify specific timing
    assert!((data.notes[0].start_time - 0.0).abs() < 0.001);
    assert!((data.notes[1].start_time - 1.0).abs() < 0.001);
    assert!((data.notes[2].start_time - 2.0).abs() < 0.001);
    assert!((data.notes[3].start_time - 3.0).abs() < 0.001);
}

#[test]
fn test_single_part_with_swing_generates_valid_swung_time() {
    // Test single-part playback WITH swing to ensure swungStartTime differs
    let source = r#"---
tempo: 120
swing: /
---
[C D E F]/
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    assert_eq!(data.notes.len(), 4);
    assert_eq!(data.swing, Some(crate::playback::types::SwingType::Eighth));

    // Single-part should have instrument = None
    for note in &data.notes {
        assert!(note.instrument.is_none());
    }

    // On-beat notes (0.0, 1.0) should NOT be swung
    assert!((data.notes[0].start_time - 0.0).abs() < 0.01);
    assert!((data.notes[0].swung_start_time - 0.0).abs() < 0.01);

    assert!((data.notes[2].start_time - 1.0).abs() < 0.01);
    assert!((data.notes[2].swung_start_time - 1.0).abs() < 0.01);

    // Off-beat notes (0.5, 1.5) SHOULD be swung
    assert!((data.notes[1].start_time - 0.5).abs() < 0.01);
    assert!((data.notes[1].swung_start_time - 0.667).abs() < 0.01);  // Swung!

    assert!((data.notes[3].start_time - 1.5).abs() < 0.01);
    assert!((data.notes[3].swung_start_time - 1.667).abs() < 0.01);  // Swung!
}

#[test]
fn test_single_part_lead_sheet_playback() {
    // Test single-part lead sheet (solo with chords) - the scenario that was broken
    let source = r#"---
tempo: 120
---
{C} C E G {G7} B D F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Single-Part Lead Sheet ===");
    println!("Notes: {}", data.notes.len());
    println!("Chords: {}", data.chords.len());
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: MIDI {} at {:.3}, swung {:.3}, dur {:.3}, instrument={:?}",
            i, note.midi_note, note.start_time, note.swung_start_time, note.duration, note.instrument
        );
    }
    for (i, chord) in data.chords.iter().enumerate() {
        println!(
            "Chord {}: {:?} at {:.3}, dur {:.3}",
            i, chord.midi_notes, chord.start_time, chord.duration
        );
    }

    // Should have 6 melody notes and 2 chord symbols
    assert_eq!(data.notes.len(), 6);
    assert_eq!(data.chords.len(), 2);

    // All notes should have valid swung_start_time (no swing = equal to start_time)
    for note in &data.notes {
        assert!((note.swung_start_time - note.start_time).abs() < 0.001,
            "swung_start_time {} should equal start_time {} (no swing)",
            note.swung_start_time, note.start_time);
    }

    // All notes should have instrument = None
    for note in &data.notes {
        assert!(note.instrument.is_none());
    }
}

#[test]
fn test_bass_clarinet_transposition() {
    // Bass clarinet sounds an octave + M2 lower than written
    // Written ^C (C5, MIDI 72) should sound as Bb3 (MIDI 58)
    let source = r#"@part:bass-clarinet  ^C
---
written-notation: transposed
---"#;
    
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();
    
    println!("\n=== Bass Clarinet Transposition Test ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: midi_note={}, display_midi={}, instrument={:?}",
            i, note.midi_note, note.display_midi_note, note.instrument
        );
    }
    
    // Bass clarinet transposition is -14 semitones
    // Written ^C (72) should play as Bb3 (58)
    assert_eq!(data.notes[0].midi_note, 58, "Written ^C on bass clarinet should sound as Bb3 (MIDI 58)");
}

#[test]
fn test_star_wars_bass_clarinet() {
    // Test the actual star wars bass clarinet line
    let source = r#"@part:bass-clarinet  \sffz:^C+^C/ $/ $p
---
title: Star Wars
time-signature: 4/4
tempo: 108
written-notation: transposed
---"#;
    
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();
    
    println!("\n=== Star Wars Bass Clarinet ===");
    for (i, note) in data.notes.iter().enumerate() {
        println!(
            "Note {}: midi_note={}, display_midi={}, start={:.3}, duration={:.3}, audio_duration={:.3}",
            i, note.midi_note, note.display_midi_note, note.start_time, note.duration, note.audio_duration
        );
    }
}

#[test]
fn test_bass_clarinet_is_multi_part() {
    let source = r#"@part:bass-clarinet  \sffz:^C+^C/ $/ $p
---
written-notation: transposed
---"#;
    
    let score = crate::parse(source).unwrap();
    println!("is_multi_part: {}", score.is_multi_part());
    println!("parts.len: {}", score.parts.len());
    if !score.parts.is_empty() {
        println!("First part instrument: {:?}", score.parts[0].instrument);
    }
    
    assert!(score.is_multi_part(), "Score should be recognized as multi-part");
    assert_eq!(score.parts.len(), 1);
}

#[test]
fn test_chord_playback_transposition_multi_part() {
    // Test that chord symbols in multi-part scores with transposing instruments
    // are transposed correctly for playback
    //
    // Scenario: Bb instrument with written-notation: transposed
    // A chord symbol {C} in the written part should actually play back as Bb major
    // because when written-notation is transposed, a Bb instrument reading "C"
    // is actually playing concert Bb (-2 semitones)
    let source = r#"---
title: Chord Transposition Test
time-signature: 4/4
written-notation: transposed
---
@part:trumpet {C}:C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Chord Playback Transposition (Bb instrument, transposed notation) ===");
    println!("Chords: {}", data.chords.len());
    for (i, chord) in data.chords.iter().enumerate() {
        println!(
            "Chord {}: MIDI notes {:?} at beat {:.3}",
            i, chord.midi_notes, chord.start_time
        );
    }

    // Should have 1 chord
    assert_eq!(data.chords.len(), 1);

    // Trumpet is a Bb instrument: transposition = -2 semitones
    // When written-notation: transposed, a {C} chord (C=48, E=52, G=55)
    // should be transposed down by 2 semitones to Bb major (Bb=46, D=50, F=53)
    //
    // C major at MIDI C3: 48, 52, 55
    // Transposed down 2: Bb major at MIDI Bb2: 46, 50, 53
    assert_eq!(data.chords[0].midi_notes, vec![46, 50, 53],
        "C chord on Bb instrument (transposed notation) should play as Bb major");
}

#[test]
fn test_chord_playback_concert_pitch() {
    // Test that chord symbols with concert pitch notation are NOT transposed
    // since they already represent the actual sounding pitch
    let source = r#"---
title: Chord Concert Pitch Test
time-signature: 4/4
written-notation: concert
---
@part:trumpet {C}:C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Chord Playback Concert Pitch ===");
    println!("Chords: {}", data.chords.len());
    for (i, chord) in data.chords.iter().enumerate() {
        println!(
            "Chord {}: MIDI notes {:?} at beat {:.3}",
            i, chord.midi_notes, chord.start_time
        );
    }

    // Should have 1 chord
    assert_eq!(data.chords.len(), 1);

    // With concert pitch notation, {C} should stay as C major
    // No transposition applied
    assert_eq!(data.chords[0].midi_notes, vec![48, 52, 55],
        "C chord in concert pitch notation should remain as C major");
}

#[test]
fn test_chord_playback_single_part_no_transposition() {
    // Test that single-part scores (no instrument specified) don't transpose chords
    let source = r#"---
tempo: 120
---
{C} C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    // Should have 1 chord at C major (no transposition)
    assert_eq!(data.chords.len(), 1);
    assert_eq!(data.chords[0].midi_notes, vec![48, 52, 55],
        "Single-part chord should be untransposed C major");
}

#[test]
fn test_chord_playback_eb_instrument() {
    // Test chord transposition for Eb instrument (alto sax)
    // Eb instruments have transposition = -9 semitones (major 6th down)
    let source = r#"---
title: Chord Eb Transposition Test
time-signature: 4/4
written-notation: transposed
---
@part:alto-sax {C}:C D E F
"#;
    let result = generate_playback_data(source, "treble", 0, None, None, None);
    assert!(result.is_ok());
    let data = result.unwrap();

    println!("\n=== Chord Playback Transposition (Eb instrument, transposed notation) ===");
    for (i, chord) in data.chords.iter().enumerate() {
        println!(
            "Chord {}: MIDI notes {:?}",
            i, chord.midi_notes
        );
    }

    assert_eq!(data.chords.len(), 1);

    // Alto sax transposition = -9 semitones
    // C major: 48, 52, 55
    // Transposed down 9: Eb major one octave down: 39, 43, 46
    assert_eq!(data.chords[0].midi_notes, vec![39, 43, 46],
        "C chord on Eb instrument (transposed notation) should play a major 6th lower");
}
