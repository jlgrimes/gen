/// Bit-packed binary image (1 bit per pixel, black=1, white=0).
/// Stored as a flat Vec<u8> where each byte holds 8 pixels.
#[derive(Clone)]
pub struct BinaryImage {
    data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    row_bytes: u32,
}

impl BinaryImage {
    /// Create a binary image from grayscale pixels using a threshold.
    /// Pixels <= threshold become black (1), pixels > threshold become white (0).
    pub fn from_gray(gray: &[u8], width: u32, height: u32, threshold: u8) -> Self {
        let row_bytes = (width + 7) / 8;
        let total = (row_bytes * height) as usize;
        let mut data = vec![0u8; total];

        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                if gray[idx] <= threshold {
                    let byte_idx = (y * row_bytes + x / 8) as usize;
                    let bit = 7 - (x % 8);
                    data[byte_idx] |= 1 << bit;
                }
            }
        }

        Self {
            data,
            width,
            height,
            row_bytes,
        }
    }

    /// Create a blank (all white) image.
    pub fn new_blank(width: u32, height: u32) -> Self {
        let row_bytes = (width + 7) / 8;
        let total = (row_bytes * height) as usize;
        Self {
            data: vec![0u8; total],
            width,
            height,
            row_bytes,
        }
    }

    /// Get pixel value (true = black, false = white).
    #[inline]
    pub fn get(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let byte_idx = (y * self.row_bytes + x / 8) as usize;
        let bit = 7 - (x % 8);
        (self.data[byte_idx] >> bit) & 1 == 1
    }

    /// Set pixel value (true = black, false = white).
    #[inline]
    pub fn set(&mut self, x: u32, y: u32, black: bool) {
        if x >= self.width || y >= self.height {
            return;
        }
        let byte_idx = (y * self.row_bytes + x / 8) as usize;
        let bit = 7 - (x % 8);
        if black {
            self.data[byte_idx] |= 1 << bit;
        } else {
            self.data[byte_idx] &= !(1 << bit);
        }
    }

    /// Count black pixels in an entire row.
    pub fn row_black_count(&self, y: u32) -> u32 {
        if y >= self.height {
            return 0;
        }
        let start = (y * self.row_bytes) as usize;
        let end = start + self.row_bytes as usize;

        let mut count = 0u32;
        for &byte in &self.data[start..end] {
            count += byte.count_ones();
        }

        // Subtract any padding bits in the last byte
        let padding = (self.row_bytes * 8 - self.width) as u32;
        if padding > 0 {
            let last_byte = self.data[end - 1];
            // The padding bits are the lowest `padding` bits
            let padding_mask = (1u8 << padding) - 1;
            count -= (last_byte & padding_mask).count_ones();
        }
        count
    }

    /// Count black pixels in a column.
    pub fn col_black_count(&self, x: u32) -> u32 {
        if x >= self.width {
            return 0;
        }
        let mut count = 0u32;
        for y in 0..self.height {
            if self.get(x, y) {
                count += 1;
            }
        }
        count
    }

    /// Count black pixels in a range of a row [x_start, x_end).
    pub fn row_black_count_range(&self, y: u32, x_start: u32, x_end: u32) -> u32 {
        let x_end = x_end.min(self.width);
        let mut count = 0u32;
        for x in x_start..x_end {
            if self.get(x, y) {
                count += 1;
            }
        }
        count
    }

    /// Count black pixels in a range of a column [y_start, y_end).
    pub fn col_black_count_range(&self, x: u32, y_start: u32, y_end: u32) -> u32 {
        let y_end = y_end.min(self.height);
        let mut count = 0u32;
        for y in y_start..y_end {
            if self.get(x, y) {
                count += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_operations() {
        let mut img = BinaryImage::new_blank(16, 8);
        assert!(!img.get(0, 0));

        img.set(5, 3, true);
        assert!(img.get(5, 3));
        assert!(!img.get(4, 3));

        img.set(5, 3, false);
        assert!(!img.get(5, 3));
    }

    #[test]
    fn test_from_gray() {
        // 4x2 grayscale: top row dark, bottom row light
        let gray = vec![10, 20, 30, 40, 200, 210, 220, 230];
        let img = BinaryImage::from_gray(&gray, 4, 2, 128);
        assert!(img.get(0, 0)); // 10 <= 128 => black
        assert!(img.get(3, 0)); // 40 <= 128 => black
        assert!(!img.get(0, 1)); // 200 > 128 => white
    }

    #[test]
    fn test_row_black_count() {
        // 8x1 image, all black
        let gray = vec![0, 0, 0, 0, 0, 0, 0, 0];
        let img = BinaryImage::from_gray(&gray, 8, 1, 128);
        assert_eq!(img.row_black_count(0), 8);
    }

    #[test]
    fn test_row_black_count_partial() {
        // 10x1 image, first 5 black, last 5 white
        let mut gray = vec![0u8; 10];
        for i in 5..10 {
            gray[i] = 255;
        }
        let img = BinaryImage::from_gray(&gray, 10, 1, 128);
        assert_eq!(img.row_black_count(0), 5);
    }
}
