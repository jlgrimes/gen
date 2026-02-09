//! Timing quantization for MIDI to Gen conversion
//!
//! Quantizes MIDI tick timing to Gen's discrete duration values.

use crate::ast::Duration;

/// Result of duration quantization
#[derive(Debug, Clone)]
pub struct QuantizedDuration {
    pub duration: Duration,
    pub dotted: bool,
    pub tuplet: Option<u8>, // e.g., 3 for triplet
}

/// Convert tick duration to Gen Duration enum
/// Returns (base_duration, is_dotted, tuplet)
pub fn ticks_to_duration(ticks: u64, tpq: u16) -> QuantizedDuration {
    let tpq = tpq as u64;

    // Define duration thresholds (in ticks)
    // We'll find the closest match

    // Standard durations (in terms of tpq):
    // Whole = 4 * tpq = 1920 (at tpq=480)
    // Half = 2 * tpq = 960
    // Quarter = tpq = 480
    // Eighth = tpq/2 = 240
    // Sixteenth = tpq/4 = 120
    // 32nd = tpq/8 = 60

    // Dotted versions add 50%:
    // Dotted half = 3 * tpq = 1440
    // Dotted quarter = 3 * tpq/2 = 720
    // Dotted eighth = 3 * tpq/4 = 360
    // Dotted sixteenth = 3 * tpq/8 = 180

    // Triplet durations (2/3 of normal):
    // Quarter triplet = 2 * tpq/3 = 320
    // Eighth triplet = tpq/3 = 160

    let candidates: Vec<(u64, Duration, bool, Option<u8>)> = vec![
        // (ticks, duration, dotted, tuplet)
        (4 * tpq, Duration::Whole, false, None),
        (3 * tpq, Duration::Half, true, None),  // dotted half
        (2 * tpq, Duration::Half, false, None),
        (3 * tpq / 2, Duration::Quarter, true, None),  // dotted quarter
        (tpq, Duration::Quarter, false, None),
        (2 * tpq / 3, Duration::Quarter, false, Some(3)),  // quarter triplet
        (3 * tpq / 4, Duration::Eighth, true, None),  // dotted eighth
        (tpq / 2, Duration::Eighth, false, None),
        (tpq / 3, Duration::Eighth, false, Some(3)),  // eighth triplet
        (3 * tpq / 8, Duration::Sixteenth, true, None),  // dotted sixteenth
        (tpq / 4, Duration::Sixteenth, false, None),
        (tpq / 6, Duration::Sixteenth, false, Some(3)),  // sixteenth triplet
        (tpq / 8, Duration::ThirtySecond, false, None),
    ];

    // Find closest match, but strongly prefer non-triplet durations
    // Triplets should only match if the tick count is very close (within 5%)
    let mut best_match = (Duration::Quarter, false, None);
    let mut best_diff = u64::MAX;

    for (target_ticks, duration, dotted, tuplet) in candidates {
        let diff = if ticks > target_ticks {
            ticks - target_ticks
        } else {
            target_ticks - ticks
        };

        // For triplets, require a much tighter match (within 5% of target)
        // This prevents regular notes from being incorrectly quantized as triplets
        if tuplet.is_some() {
            let threshold = target_ticks / 20; // 5% tolerance
            if diff > threshold {
                continue; // Skip this triplet candidate
            }
        }

        if diff < best_diff {
            best_diff = diff;
            best_match = (duration, dotted, tuplet);
        }
    }

    QuantizedDuration {
        duration: best_match.0,
        dotted: best_match.1,
        tuplet: best_match.2,
    }
}

impl QuantizedDuration {
    /// Convert this duration to ticks given ticks per quarter note
    pub fn to_ticks(&self, tpq: u16) -> u64 {
        let tpq = tpq as u64;
        let base_ticks = match self.duration {
            Duration::Whole => 4 * tpq,
            Duration::Half => 2 * tpq,
            Duration::Quarter => tpq,
            Duration::Eighth => tpq / 2,
            Duration::Sixteenth => tpq / 4,
            Duration::ThirtySecond => tpq / 8,
        };
        let dotted_ticks = if self.dotted { base_ticks * 3 / 2 } else { base_ticks };

        match self.tuplet {
            Some(3) => dotted_ticks * 2 / 3,
            Some(5) => dotted_ticks * 4 / 5,
            Some(n) => dotted_ticks * 2 / n as u64,
            None => dotted_ticks,
        }
    }
}

/// Generate a sequence of rests that sum to exactly the given number of ticks.
/// This ensures measures add up to exactly the correct duration.
pub fn generate_exact_rest_sequence(ticks: u64, tpq: u16) -> Vec<QuantizedDuration> {
    if ticks == 0 {
        return vec![];
    }

    let tpq64 = tpq as u64;

    // Available rest durations in descending order (ticks, Duration, dotted)
    // We don't use tuplets for rests to keep it simple
    let rest_options: Vec<(u64, Duration, bool)> = vec![
        (4 * tpq64, Duration::Whole, false),
        (3 * tpq64, Duration::Half, true),           // dotted half
        (2 * tpq64, Duration::Half, false),
        (3 * tpq64 / 2, Duration::Quarter, true),    // dotted quarter
        (tpq64, Duration::Quarter, false),
        (3 * tpq64 / 4, Duration::Eighth, true),     // dotted eighth
        (tpq64 / 2, Duration::Eighth, false),
        (3 * tpq64 / 8, Duration::Sixteenth, true),  // dotted sixteenth
        (tpq64 / 4, Duration::Sixteenth, false),
        (3 * tpq64 / 16, Duration::ThirtySecond, true), // dotted 32nd
        (tpq64 / 8, Duration::ThirtySecond, false),
    ];

    let mut remaining = ticks;
    let mut result = vec![];

    // Greedy algorithm: take the largest rest that fits
    while remaining > 0 {
        let mut found = false;
        for (rest_ticks, duration, dotted) in &rest_options {
            if *rest_ticks <= remaining {
                result.push(QuantizedDuration {
                    duration: duration.clone(),
                    dotted: *dotted,
                    tuplet: None,
                });
                remaining -= rest_ticks;
                found = true;
                break;
            }
        }

        if !found {
            // No standard rest fits - this shouldn't happen with reasonable MIDI files
            // Fall back to smallest rest and accept the error
            result.push(QuantizedDuration {
                duration: Duration::ThirtySecond,
                dotted: false,
                tuplet: None,
            });
            break;
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ticks_to_duration_standard() {
        let tpq = 480;

        // Whole note
        let result = ticks_to_duration(1920, tpq);
        assert!(matches!(result.duration, Duration::Whole));
        assert!(!result.dotted);

        // Half note
        let result = ticks_to_duration(960, tpq);
        assert!(matches!(result.duration, Duration::Half));
        assert!(!result.dotted);

        // Quarter note
        let result = ticks_to_duration(480, tpq);
        assert!(matches!(result.duration, Duration::Quarter));
        assert!(!result.dotted);

        // Eighth note
        let result = ticks_to_duration(240, tpq);
        assert!(matches!(result.duration, Duration::Eighth));
        assert!(!result.dotted);

        // Sixteenth note
        let result = ticks_to_duration(120, tpq);
        assert!(matches!(result.duration, Duration::Sixteenth));
        assert!(!result.dotted);
    }

    #[test]
    fn test_ticks_to_duration_dotted() {
        let tpq = 480;

        // Dotted half
        let result = ticks_to_duration(1440, tpq);
        assert!(matches!(result.duration, Duration::Half));
        assert!(result.dotted);

        // Dotted quarter
        let result = ticks_to_duration(720, tpq);
        assert!(matches!(result.duration, Duration::Quarter));
        assert!(result.dotted);

        // Dotted eighth
        let result = ticks_to_duration(360, tpq);
        assert!(matches!(result.duration, Duration::Eighth));
        assert!(result.dotted);
    }

    #[test]
    fn test_ticks_to_duration_triplet() {
        let tpq = 480;

        // Eighth note triplet (3 in the time of 2 eighths = tpq/3 each)
        let result = ticks_to_duration(160, tpq);
        assert!(matches!(result.duration, Duration::Eighth));
        assert_eq!(result.tuplet, Some(3));
    }

    #[test]
    fn test_exact_rest_sequence_3_8_time() {
        let tpq: u16 = 480;
        // 3/8 time has 3 eighth notes = 3 * (tpq/2) = 720 ticks per measure
        let ticks_per_measure = 720u64;

        let rests = generate_exact_rest_sequence(ticks_per_measure, tpq);

        // Calculate total ticks
        let total: u64 = rests.iter().map(|r| r.to_ticks(tpq)).sum();
        assert_eq!(total, ticks_per_measure, "Rest sequence should sum to exactly 720 ticks (3/8 measure)");
    }

    #[test]
    fn test_exact_rest_sequence_various_durations() {
        let tpq: u16 = 480;

        // Test various durations that might be tricky
        let test_cases = [
            (240, "eighth note"),       // tpq/2
            (360, "dotted eighth"),     // 3*tpq/4
            (180, "dotted sixteenth"),  // 3*tpq/8
            (120, "sixteenth"),         // tpq/4
            (720, "dotted quarter"),    // 3*tpq/2
            (960, "half note"),         // 2*tpq
        ];

        for (ticks, name) in test_cases {
            let rests = generate_exact_rest_sequence(ticks, tpq);
            let total: u64 = rests.iter().map(|r| r.to_ticks(tpq)).sum();
            assert_eq!(total, ticks, "Rest sequence for {} should sum to exactly {} ticks", name, ticks);
        }
    }

    #[test]
    fn test_to_ticks_roundtrip() {
        let tpq: u16 = 480;

        // Verify that to_ticks produces expected values
        let quarter = QuantizedDuration {
            duration: Duration::Quarter,
            dotted: false,
            tuplet: None,
        };
        assert_eq!(quarter.to_ticks(tpq), 480);

        let dotted_eighth = QuantizedDuration {
            duration: Duration::Eighth,
            dotted: true,
            tuplet: None,
        };
        assert_eq!(dotted_eighth.to_ticks(tpq), 360);

        let dotted_sixteenth = QuantizedDuration {
            duration: Duration::Sixteenth,
            dotted: true,
            tuplet: None,
        };
        assert_eq!(dotted_sixteenth.to_ticks(tpq), 180);
    }
}
