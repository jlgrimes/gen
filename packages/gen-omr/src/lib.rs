//! # gen-omr: Optical Music Recognition for Gen
//!
//! Processes PNG/JPG images of printed sheet music and outputs Gen notation.
//! Uses image processing heuristics (no ML) to detect staff lines, note heads,
//! stems, beams, and rests, then builds a gen::Score AST.

pub mod error;
pub mod binary_image;
pub mod preprocessing;
pub mod staff;
pub mod segments;
pub mod classifier;
pub mod assembly;
pub mod score_builder;

use error::OmrError;
use gen::musicxml_import::generate_gen;

/// Options for OMR recognition.
#[derive(Debug, Clone, Default)]
pub struct OmrOptions {
    /// Default title if none detected.
    pub default_title: Option<String>,
}

/// Recognize sheet music in an image and return Gen source code.
pub fn recognize(data: &[u8]) -> Result<String, OmrError> {
    recognize_with_options(data, &OmrOptions::default())
}

/// Recognize sheet music with options.
pub fn recognize_with_options(data: &[u8], options: &OmrOptions) -> Result<String, OmrError> {
    let score = recognize_to_score_with_options(data, options)?;
    Ok(generate_gen(&score))
}

/// Recognize sheet music and return the raw Score AST.
pub fn recognize_to_score(data: &[u8]) -> Result<gen::Score, OmrError> {
    recognize_to_score_with_options(data, &OmrOptions::default())
}

/// Core recognition pipeline.
fn recognize_to_score_with_options(
    data: &[u8],
    options: &OmrOptions,
) -> Result<gen::Score, OmrError> {
    // 1. Load and binarize
    let mut bin_img = preprocessing::load_and_binarize(data)?;

    // 2. Detect staff lines
    let staves = staff::detect_staves(&bin_img)?;

    // 3. Remove staff lines (preserving symbols)
    staff::remove_staff_lines(&mut bin_img, &staves);

    // 4. Find connected components
    let min_pixels = {
        let s = staves[0].staff_space;
        ((s * 0.1) * (s * 0.1)).max(4.0) as u32
    };
    let components = segments::find_connected_components(&bin_img, min_pixels);

    if components.is_empty() {
        return Err(OmrError::ClassificationError(
            "No musical symbols found after staff removal".to_string(),
        ));
    }

    // 5. Process each staff independently
    let mut all_events = Vec::new();
    let mut measure_offset = 0usize;

    for staff_group in &staves {
        // Filter components that belong to this staff (within vertical extent + margin)
        let margin = staff_group.staff_space * 2.0;
        let staff_top = staff_group.top_y - margin;
        let staff_bottom = staff_group.bottom_y + margin;

        let staff_components: Vec<_> = components
            .iter()
            .filter(|c| {
                let cy = c.center_y();
                cy >= staff_top && cy <= staff_bottom
            })
            .cloned()
            .collect();

        // 6. Classify
        let classified = classifier::classify_components(&staff_components, staff_group);

        // 7. Assemble events
        let mut events = assembly::assemble_events(&classified, staff_group);

        // Offset measure indices for multi-staff
        for event in &mut events {
            event.measure_idx += measure_offset;
        }

        let max_measure = events.iter().map(|e| e.measure_idx).max().unwrap_or(0);
        measure_offset = max_measure + 1;

        all_events.extend(events);
    }

    // 8. Detect clef (default to treble)
    let clef = score_builder::DetectedClef::Treble;

    // 9. Build score
    let title = options.default_title.clone();
    let score = score_builder::build_score(&all_events, &staves[0], clef, title);

    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recognize_invalid_data() {
        let result = recognize(b"not an image");
        assert!(result.is_err());
    }

    #[test]
    fn test_recognize_synthetic_image() {
        // Create a synthetic 400x120 grayscale image with 5 staff lines
        // This tests the full pipeline end-to-end
        let w = 400u32;
        let h = 120u32;
        let mut gray = vec![255u8; (w * h) as usize];

        // Draw 5 staff lines at y = 30, 42, 54, 66, 78 (spacing = 12)
        for &y in &[30u32, 42, 54, 66, 78] {
            for x in 10..390 {
                for dy in 0..2 {
                    gray[((y + dy) * w + x) as usize] = 0;
                }
            }
        }

        // Draw a filled note head at x=150, y=54 (on middle line, B4)
        // Elliptical shape roughly 12x10
        for dy in 0..10 {
            for dx in 0..12 {
                let y = 49 + dy;
                let x = 144 + dx;
                if y < h && x < w {
                    gray[(y * w + x) as usize] = 0;
                }
            }
        }

        // Draw a stem above the note head
        for y in 20..50 {
            for dx in 0..3 {
                let x = 155 + dx;
                if x < w {
                    gray[(y * w + x) as usize] = 0;
                }
            }
        }

        // Encode as PNG
        let mut png_data = Vec::new();
        {
            let encoder = image::codecs::png::PngEncoder::new(&mut png_data);
            use image::ImageEncoder;
            encoder
                .write_image(&gray, w, h, image::ExtendedColorType::L8)
                .unwrap();
        }

        // Test the pipeline succeeds
        let score = recognize_to_score(&png_data);
        assert!(score.is_ok(), "Pipeline failed: {:?}", score.err());
        let score = score.unwrap();
        // Should have at least one measure
        assert!(!score.measures.is_empty(), "No measures produced");
    }
}
