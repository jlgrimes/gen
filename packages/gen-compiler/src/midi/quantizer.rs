//! Timing quantization for MIDI to Gen conversion
//!
//! Quantizes MIDI tick timing to Gen's discrete duration values.

use crate::ast::Duration;

/// Quantize a tick position to the nearest grid point
pub fn quantize_tick(tick: u64, tpq: u16, resolution: QuantizeResolution) -> u64 {
    let grid_ticks = resolution.grid_ticks(tpq);
    let grid_position = (tick + grid_ticks / 2) / grid_ticks;
    grid_position * grid_ticks
}

/// Quantization grid resolution
#[derive(Debug, Clone, Copy)]
pub enum QuantizeResolution {
    ThirtySecond,   // 32nd notes
    Sixteenth,      // 16th notes
    EighthTriplet,  // 8th note triplets
    Eighth,         // 8th notes
    Quarter,        // Quarter notes
}

impl QuantizeResolution {
    /// Get the grid size in ticks for this resolution
    pub fn grid_ticks(&self, tpq: u16) -> u64 {
        let tpq = tpq as u64;
        match self {
            QuantizeResolution::ThirtySecond => tpq / 8,
            QuantizeResolution::Sixteenth => tpq / 4,
            QuantizeResolution::EighthTriplet => tpq / 3,
            QuantizeResolution::Eighth => tpq / 2,
            QuantizeResolution::Quarter => tpq,
        }
    }
}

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

/// Get the tick duration for a quantized duration
pub fn duration_to_ticks(duration: &Duration, dotted: bool, tpq: u16) -> u64 {
    let tpq = tpq as u64;
    let base = match duration {
        Duration::Whole => 4 * tpq,
        Duration::Half => 2 * tpq,
        Duration::Quarter => tpq,
        Duration::Eighth => tpq / 2,
        Duration::Sixteenth => tpq / 4,
        Duration::ThirtySecond => tpq / 8,
    };

    if dotted {
        base + base / 2
    } else {
        base
    }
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
    fn test_quantize_tick() {
        let tpq = 480;

        // Quantize to sixteenth grid (120 ticks)
        // Grid points: 0, 120, 240, 360, ...
        assert_eq!(quantize_tick(115, tpq, QuantizeResolution::Sixteenth), 120); // 115 closer to 120 than 0
        assert_eq!(quantize_tick(125, tpq, QuantizeResolution::Sixteenth), 120); // 125 closer to 120 than 240
        assert_eq!(quantize_tick(185, tpq, QuantizeResolution::Sixteenth), 240); // 185 closer to 240 than 120

        // Quantize to eighth grid (240 ticks)
        // Grid points: 0, 240, 480, ...
        assert_eq!(quantize_tick(100, tpq, QuantizeResolution::Eighth), 0);   // 100 closer to 0 than 240
        assert_eq!(quantize_tick(150, tpq, QuantizeResolution::Eighth), 240); // 150 closer to 240 than 0
    }
}
