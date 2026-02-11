//! # gen-omr: Optical Music Recognition for Gen
//!
//! Processes PNG/JPG images of printed sheet music and outputs Gen notation.
//! Uses image processing heuristics (no ML) to detect staff lines, then scans
//! each staff horizontally left-to-right to find notes, rests, and barlines.

pub mod error;
pub mod binary_image;
pub mod preprocessing;
pub mod staff;
pub mod scanner;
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

    // 4. Scan each staff horizontally L→R
    let mut all_symbols = Vec::new();
    let mut detected_time_sig: Option<(u8, u8)> = None;
    for staff_group in &staves {
        let result = scanner::scan_staff(&bin_img, staff_group);
        all_symbols.extend(result.symbols);
        // Use first detected time signature
        if detected_time_sig.is_none() {
            detected_time_sig = result.time_signature;
        }
    }

    if all_symbols.is_empty() {
        return Err(OmrError::ClassificationError(
            "No musical symbols found after staff removal".to_string(),
        ));
    }

    // 5. Detect clef (default to treble)
    let clef = score_builder::DetectedClef::Treble;

    // 6. Build score
    let title = options.default_title.clone();
    let score = score_builder::build_score(&all_symbols, &staves[0], clef, title, detected_time_sig);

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
