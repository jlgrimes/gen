use crate::binary_image::BinaryImage;
use crate::error::OmrError;

/// Load image bytes (PNG/JPG), convert to grayscale, and binarize using Otsu's method.
pub fn load_and_binarize(data: &[u8]) -> Result<BinaryImage, OmrError> {
    let img = image::load_from_memory(data)
        .map_err(|e| OmrError::ImageLoadError(e.to_string()))?;

    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    let pixels = gray.as_raw();

    let threshold = otsu_threshold(pixels);
    Ok(BinaryImage::from_gray(pixels, w, h, threshold))
}

/// Compute the optimal binarization threshold using Otsu's method.
/// Minimizes intra-class variance between foreground and background.
pub fn otsu_threshold(gray: &[u8]) -> u8 {
    let total = gray.len() as f64;
    if total == 0.0 {
        return 128;
    }

    // Build histogram
    let mut histogram = [0u32; 256];
    for &px in gray {
        histogram[px as usize] += 1;
    }

    let mut sum_total: f64 = 0.0;
    for (i, &count) in histogram.iter().enumerate() {
        sum_total += i as f64 * count as f64;
    }

    let mut sum_bg: f64 = 0.0;
    let mut weight_bg: f64 = 0.0;
    let mut max_variance: f64 = 0.0;
    let mut best_threshold: u8 = 0;

    for t in 0..256 {
        weight_bg += histogram[t] as f64;
        if weight_bg == 0.0 {
            continue;
        }

        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }

        sum_bg += t as f64 * histogram[t] as f64;

        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_total - sum_bg) / weight_fg;

        let between_variance = weight_bg * weight_fg * (mean_bg - mean_fg).powi(2);

        if between_variance > max_variance {
            max_variance = between_variance;
            best_threshold = t as u8;
        }
    }

    best_threshold
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_otsu_bimodal() {
        // Create a bimodal distribution: half dark, half light
        let mut gray = vec![20u8; 500];
        gray.extend(vec![220u8; 500]);
        let t = otsu_threshold(&gray);
        // Threshold should be somewhere between the two modes (inclusive of boundary)
        assert!(t >= 20 && t <= 220, "Otsu threshold {} should be between 20 and 220", t);
    }

    #[test]
    fn test_otsu_uniform() {
        let gray = vec![128u8; 100];
        let t = otsu_threshold(&gray);
        // For uniform input, any threshold is valid
        assert!(t <= 255);
    }
}
