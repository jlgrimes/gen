use crate::binary_image::BinaryImage;

/// A connected component (blob) found in the binary image.
#[derive(Debug, Clone)]
pub struct Component {
    pub id: u32,
    /// Bounding box: (min_x, min_y, max_x, max_y).
    pub bbox: (u32, u32, u32, u32),
    /// Number of black pixels in this component.
    pub pixel_count: u32,
}

impl Component {
    /// Width of bounding box.
    pub fn width(&self) -> u32 {
        self.bbox.2 - self.bbox.0 + 1
    }

    /// Height of bounding box.
    pub fn height(&self) -> u32 {
        self.bbox.3 - self.bbox.1 + 1
    }

    /// Center x of bounding box.
    pub fn center_x(&self) -> f64 {
        (self.bbox.0 as f64 + self.bbox.2 as f64) / 2.0
    }

    /// Center y of bounding box.
    pub fn center_y(&self) -> f64 {
        (self.bbox.1 as f64 + self.bbox.3 as f64) / 2.0
    }

    /// Fill ratio: pixel_count / bbox_area.
    pub fn fill_ratio(&self) -> f64 {
        let area = self.width() as f64 * self.height() as f64;
        if area == 0.0 {
            0.0
        } else {
            self.pixel_count as f64 / area
        }
    }

    /// Aspect ratio: width / height.
    pub fn aspect_ratio(&self) -> f64 {
        if self.height() == 0 {
            0.0
        } else {
            self.width() as f64 / self.height() as f64
        }
    }
}

/// Union-Find data structure for connected component labeling.
struct UnionFind {
    parent: Vec<u32>,
    rank: Vec<u32>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n as u32).collect(),
            rank: vec![0; n],
        }
    }

    fn find(&mut self, x: u32) -> u32 {
        if self.parent[x as usize] != x {
            self.parent[x as usize] = self.find(self.parent[x as usize]);
        }
        self.parent[x as usize]
    }

    fn union(&mut self, a: u32, b: u32) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        if self.rank[ra as usize] < self.rank[rb as usize] {
            self.parent[ra as usize] = rb;
        } else if self.rank[ra as usize] > self.rank[rb as usize] {
            self.parent[rb as usize] = ra;
        } else {
            self.parent[rb as usize] = ra;
            self.rank[ra as usize] += 1;
        }
    }
}

/// Find connected components using 8-connectivity and union-find.
/// Returns components filtered by minimum size.
pub fn find_connected_components(img: &BinaryImage, min_pixels: u32) -> Vec<Component> {
    let w = img.width;
    let h = img.height;

    if w == 0 || h == 0 {
        return Vec::new();
    }

    // Label image: 0 = background, >0 = component label
    let mut labels = vec![0u32; (w * h) as usize];
    let mut next_label = 1u32;
    let max_labels = (w * h / 4 + 1) as usize;
    let mut uf = UnionFind::new(max_labels.min(1_000_000));

    // First pass: assign labels and union neighbors
    for y in 0..h {
        for x in 0..w {
            if !img.get(x, y) {
                continue;
            }

            let idx = (y * w + x) as usize;

            // Check 8-connected neighbors that have already been visited
            let mut neighbor_labels: Vec<u32> = Vec::with_capacity(4);

            // (x-1, y-1), (x, y-1), (x+1, y-1), (x-1, y)
            if x > 0 && y > 0 && img.get(x - 1, y - 1) {
                let l = labels[((y - 1) * w + x - 1) as usize];
                if l > 0 {
                    neighbor_labels.push(l);
                }
            }
            if y > 0 && img.get(x, y - 1) {
                let l = labels[((y - 1) * w + x) as usize];
                if l > 0 {
                    neighbor_labels.push(l);
                }
            }
            if x + 1 < w && y > 0 && img.get(x + 1, y - 1) {
                let l = labels[((y - 1) * w + x + 1) as usize];
                if l > 0 {
                    neighbor_labels.push(l);
                }
            }
            if x > 0 && img.get(x - 1, y) {
                let l = labels[(y * w + x - 1) as usize];
                if l > 0 {
                    neighbor_labels.push(l);
                }
            }

            if neighbor_labels.is_empty() {
                // New component
                if (next_label as usize) < uf.parent.len() {
                    labels[idx] = next_label;
                    next_label += 1;
                }
            } else {
                // Use smallest label, union all
                let min_label = *neighbor_labels.iter().min().unwrap();
                labels[idx] = min_label;
                for &nl in &neighbor_labels {
                    if nl != min_label && (nl as usize) < uf.parent.len() && (min_label as usize) < uf.parent.len() {
                        uf.union(min_label, nl);
                    }
                }
            }
        }
    }

    // Second pass: path-compress all labels
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if labels[idx] > 0 && (labels[idx] as usize) < uf.parent.len() {
                labels[idx] = uf.find(labels[idx]);
            }
        }
    }

    // Collect components
    let mut comp_map: std::collections::HashMap<u32, (u32, u32, u32, u32, u32)> = std::collections::HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let label = labels[idx];
            if label == 0 {
                continue;
            }

            let entry = comp_map.entry(label).or_insert((x, y, x, y, 0));
            entry.0 = entry.0.min(x);
            entry.1 = entry.1.min(y);
            entry.2 = entry.2.max(x);
            entry.3 = entry.3.max(y);
            entry.4 += 1;
        }
    }

    let mut components: Vec<Component> = comp_map
        .into_iter()
        .filter(|(_, (_, _, _, _, count))| *count >= min_pixels)
        .map(|(id, (min_x, min_y, max_x, max_y, count))| Component {
            id,
            bbox: (min_x, min_y, max_x, max_y),
            pixel_count: count,
        })
        .collect();

    // Sort by x position (left to right)
    components.sort_by(|a, b| a.bbox.0.cmp(&b.bbox.0));

    components
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_blob() {
        let mut img = BinaryImage::new_blank(20, 20);
        // Draw a 5x5 filled square at (5,5)
        for y in 5..10 {
            for x in 5..10 {
                img.set(x, y, true);
            }
        }

        let comps = find_connected_components(&img, 1);
        assert_eq!(comps.len(), 1);
        assert_eq!(comps[0].pixel_count, 25);
        assert_eq!(comps[0].width(), 5);
        assert_eq!(comps[0].height(), 5);
    }

    #[test]
    fn test_two_separate_blobs() {
        let mut img = BinaryImage::new_blank(40, 20);
        // Blob 1: at (2,2)
        for y in 2..6 {
            for x in 2..6 {
                img.set(x, y, true);
            }
        }
        // Blob 2: at (20,10) - far enough apart
        for y in 10..14 {
            for x in 20..24 {
                img.set(x, y, true);
            }
        }

        let comps = find_connected_components(&img, 1);
        assert_eq!(comps.len(), 2);
    }

    #[test]
    fn test_min_pixel_filter() {
        let mut img = BinaryImage::new_blank(20, 20);
        // Small blob (4 pixels)
        for y in 0..2 {
            for x in 0..2 {
                img.set(x, y, true);
            }
        }
        // Large blob (25 pixels)
        for y in 10..15 {
            for x in 10..15 {
                img.set(x, y, true);
            }
        }

        let comps = find_connected_components(&img, 10);
        assert_eq!(comps.len(), 1);
        assert_eq!(comps[0].pixel_count, 25);
    }
}
