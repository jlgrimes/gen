//! Voice separation for polyphonic MIDI
//!
//! Separates simultaneous notes into chords (same start/duration)
//! or separate voices (overlapping but different rhythms).

use super::parser::MidiNoteEvent;

/// Either a chord (multiple simultaneous notes) or a single note
#[derive(Debug, Clone)]
pub enum ChordOrNote {
    Chord(Vec<MidiNoteEvent>),
    Note(MidiNoteEvent),
}

impl ChordOrNote {
    pub fn start_tick(&self) -> u64 {
        match self {
            ChordOrNote::Chord(notes) => notes.first().map(|n| n.start_tick).unwrap_or(0),
            ChordOrNote::Note(note) => note.start_tick,
        }
    }

    pub fn end_tick(&self) -> u64 {
        match self {
            ChordOrNote::Chord(notes) => notes.first().map(|n| n.end_tick).unwrap_or(0),
            ChordOrNote::Note(note) => note.end_tick,
        }
    }

    pub fn velocity(&self) -> u8 {
        match self {
            ChordOrNote::Chord(notes) => {
                // Average velocity of chord notes
                let sum: u32 = notes.iter().map(|n| n.velocity as u32).sum();
                (sum / notes.len() as u32) as u8
            }
            ChordOrNote::Note(note) => note.velocity,
        }
    }
}

/// A voice is a sequence of non-overlapping notes/chords
#[derive(Debug, Clone)]
pub struct Voice {
    pub elements: Vec<ChordOrNote>,
}

/// Result of voice separation for a track
#[derive(Debug)]
pub struct SeparatedVoices {
    pub voices: Vec<Voice>,
}

/// Tolerance for considering notes as "simultaneous" (in ticks)
const SIMULTANEOUS_TOLERANCE: u64 = 10;

/// Tolerance for considering durations as "similar" (as a ratio)
const DURATION_TOLERANCE: f64 = 0.15; // 15% difference allowed

/// Separate notes into voices
/// Notes that start at the same time with similar durations become chords
/// Notes that overlap but have different rhythms become separate voices
pub fn separate_voices(notes: &[MidiNoteEvent], tpq: u16) -> SeparatedVoices {
    if notes.is_empty() {
        return SeparatedVoices { voices: vec![] };
    }

    // First, group notes that start at the same time
    let mut time_groups: Vec<Vec<&MidiNoteEvent>> = Vec::new();
    let mut current_group: Vec<&MidiNoteEvent> = Vec::new();
    let mut current_start: Option<u64> = None;

    for note in notes {
        match current_start {
            Some(start) if note.start_tick <= start + SIMULTANEOUS_TOLERANCE => {
                current_group.push(note);
            }
            _ => {
                if !current_group.is_empty() {
                    time_groups.push(current_group);
                }
                current_group = vec![note];
                current_start = Some(note.start_tick);
            }
        }
    }
    if !current_group.is_empty() {
        time_groups.push(current_group);
    }

    // Now process each time group to decide if it's a chord or needs voice separation
    let mut primary_voice: Vec<ChordOrNote> = Vec::new();
    let mut secondary_voices: Vec<Vec<ChordOrNote>> = Vec::new();

    for group in time_groups {
        if group.len() == 1 {
            // Single note - add to primary voice
            primary_voice.push(ChordOrNote::Note(group[0].clone()));
        } else {
            // Multiple notes starting at the same time
            // Check if they have similar durations (chord) or different (voices)
            let first_duration = group[0].end_tick - group[0].start_tick;

            let (chord_notes, voice_notes): (Vec<_>, Vec<_>) = group.into_iter().partition(|n| {
                let duration = n.end_tick - n.start_tick;
                let ratio = if first_duration > 0 {
                    (duration as f64 - first_duration as f64).abs() / first_duration as f64
                } else {
                    0.0
                };
                ratio <= DURATION_TOLERANCE
            });

            // Add chord notes to primary voice
            if chord_notes.len() == 1 {
                primary_voice.push(ChordOrNote::Note(chord_notes[0].clone()));
            } else if !chord_notes.is_empty() {
                // Sort chord notes by pitch for consistent output
                let mut chord: Vec<MidiNoteEvent> = chord_notes.into_iter().cloned().collect();
                chord.sort_by_key(|n| n.pitch);
                primary_voice.push(ChordOrNote::Chord(chord));
            }

            // Add voice notes to secondary voices
            for note in voice_notes {
                // Try to find an existing secondary voice where this note fits
                let mut added = false;
                for voice in &mut secondary_voices {
                    if let Some(last) = voice.last() {
                        if note.start_tick >= last.end_tick() {
                            voice.push(ChordOrNote::Note(note.clone()));
                            added = true;
                            break;
                        }
                    }
                }
                if !added {
                    secondary_voices.push(vec![ChordOrNote::Note(note.clone())]);
                }
            }
        }
    }

    // Handle overlapping notes in primary voice by moving them to secondary voices
    let mut final_primary: Vec<ChordOrNote> = Vec::new();
    let mut overflow: Vec<ChordOrNote> = Vec::new();

    for element in primary_voice {
        if let Some(last) = final_primary.last() {
            if element.start_tick() < last.end_tick() {
                // This note overlaps with the previous - move to overflow
                overflow.push(element);
                continue;
            }
        }
        final_primary.push(element);
    }

    // Add overflow to secondary voices
    if !overflow.is_empty() {
        // Try to merge with existing secondary voices or create new one
        for element in overflow {
            let mut added = false;
            for voice in &mut secondary_voices {
                if let Some(last) = voice.last() {
                    if element.start_tick() >= last.end_tick() {
                        voice.push(element.clone());
                        added = true;
                        break;
                    }
                }
            }
            if !added {
                secondary_voices.push(vec![element]);
            }
        }
    }

    // Build final voices list
    let mut voices = vec![Voice { elements: final_primary }];
    for voice_elements in secondary_voices {
        if !voice_elements.is_empty() {
            voices.push(Voice { elements: voice_elements });
        }
    }

    // Fill in rests for secondary voices (implicit in Gen, but we need to track timing)
    // This is handled in gen_generator when we output

    SeparatedVoices { voices }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_note(pitch: u8, start: u64, end: u64) -> MidiNoteEvent {
        MidiNoteEvent {
            pitch,
            velocity: 80,
            start_tick: start,
            end_tick: end,
            channel: 0,
            track: 0,
        }
    }

    #[test]
    fn test_single_voice() {
        let notes = vec![
            make_note(60, 0, 480),
            make_note(62, 480, 960),
            make_note(64, 960, 1440),
        ];

        let result = separate_voices(&notes, 480);
        assert_eq!(result.voices.len(), 1);
        assert_eq!(result.voices[0].elements.len(), 3);
    }

    #[test]
    fn test_chord_detection() {
        // Three notes starting at the same time with same duration = chord
        let notes = vec![
            make_note(60, 0, 480),  // C
            make_note(64, 0, 480),  // E
            make_note(67, 0, 480),  // G
        ];

        let result = separate_voices(&notes, 480);
        assert_eq!(result.voices.len(), 1);
        assert_eq!(result.voices[0].elements.len(), 1);

        match &result.voices[0].elements[0] {
            ChordOrNote::Chord(chord) => {
                assert_eq!(chord.len(), 3);
            }
            _ => panic!("Expected chord"),
        }
    }

    #[test]
    fn test_voice_separation() {
        // Two notes with different durations starting at the same time = voices
        let notes = vec![
            make_note(60, 0, 1920),  // Whole note
            make_note(72, 0, 480),   // Quarter note
            make_note(74, 480, 960), // Another quarter
        ];

        let result = separate_voices(&notes, 480);
        // Should have 2 voices: one with whole note, one with two quarters
        assert!(result.voices.len() >= 2);
    }
}
