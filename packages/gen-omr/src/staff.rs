use crate::binary_image::BinaryImage;
use crate::error::OmrError;

/// A single detected staff line.
#[derive(Debug, Clone)]
pub struct StaffLine {
    /// Center y position (subpixel).
    pub y: f64,
    /// Thickness in pixels.
    pub thickness: f64,
    /// Leftmost x where the line was detected.
    pub x_start: u32,
    /// Rightmost x where the line was detected.
    pub x_end: u32,
}

/// A group of 5 staff lines forming a single staff.
#[derive(Debug, Clone)]
pub struct StaffGroup {
    pub lines: Vec<StaffLine>,
    /// Average distance between adjacent line centers (line thickness + gap).
    pub staff_space: f64,
    /// Y of the top line center.
    pub top_y: f64,
    /// Y of the bottom line center.
    pub bottom_y: f64,
    /// Leftmost x of any line in this group.
    pub x_start: u32,
    /// Rightmost x of any line in this group.
    pub x_end: u32,
}

impl StaffGroup {
    /// Convert a y-coordinate to a staff position.
    /// Position 0 = top line (line 1), 2 = second line, ..., 8 = bottom line (line 5).
    /// Odd positions are spaces between lines.
    /// Negative = above staff, >8 = below staff.
    pub fn y_to_staff_position(&self, y: f64) -> f64 {
        let half_space = self.staff_space / 2.0;
        (y - self.top_y) / half_space
    }

    /// Convert staff position to pitch (note name + octave) for treble clef.
    /// Position 0 = F5, 1 = E5, 2 = D5, 3 = C5, 4 = B4, 5 = A4, 6 = G4, 7 = F4, 8 = E4.
    /// Each position down is one diatonic step lower.
    pub fn staff_position_to_pitch(position: i32) -> (gen::NoteName, gen::Octave) {
        // Treble clef: line 1 (pos 0) = F5, space above (pos -1) = G5, etc.
        // The reference: pos 0 = F5
        // Going down (positive position): E5, D5, C5, B4, A4, G4, F4, E4, D4, ...
        // Going up (negative position): G5, A5, B5, C6, ...

        // Diatonic steps from F5, going down
        // F=3 in C scale (C=0,D=1,E=2,F=3,G=4,A=5,B=6)
        // F5 is at absolute diatonic position: 5*7 + 3 = 38
        let ref_diatonic = 38i32; // F5
        let target = ref_diatonic - position;

        let octave_num = target.div_euclid(7);
        let note_idx = target.rem_euclid(7);

        let name = match note_idx {
            0 => gen::NoteName::C,
            1 => gen::NoteName::D,
            2 => gen::NoteName::E,
            3 => gen::NoteName::F,
            4 => gen::NoteName::G,
            5 => gen::NoteName::A,
            6 => gen::NoteName::B,
            _ => unreachable!(),
        };

        // Map MusicXML octave to Gen octave (4 = Middle)
        let octave = match octave_num {
            n if n <= 2 => gen::Octave::DoubleLow,
            3 => gen::Octave::Low,
            4 => gen::Octave::Middle,
            5 => gen::Octave::High,
            _ => gen::Octave::DoubleHigh,
        };

        (name, octave)
    }

    /// Convert staff position to pitch for bass clef.
    /// Position 0 = A3, 2 = F3, 4 = D3, 6 = B2, 8 = G2.
    pub fn staff_position_to_pitch_bass(position: i32) -> (gen::NoteName, gen::Octave) {
        // Bass clef: line 1 (pos 0) = A3
        // A3 absolute diatonic: 3*7 + 5 = 26
        let ref_diatonic = 26i32;
        let target = ref_diatonic - position;

        let octave_num = target.div_euclid(7);
        let note_idx = target.rem_euclid(7);

        let name = match note_idx {
            0 => gen::NoteName::C,
            1 => gen::NoteName::D,
            2 => gen::NoteName::E,
            3 => gen::NoteName::F,
            4 => gen::NoteName::G,
            5 => gen::NoteName::A,
            6 => gen::NoteName::B,
            _ => unreachable!(),
        };

        let octave = match octave_num {
            n if n <= 2 => gen::Octave::DoubleLow,
            3 => gen::Octave::Low,
            4 => gen::Octave::Middle,
            5 => gen::Octave::High,
            _ => gen::Octave::DoubleHigh,
        };

        (name, octave)
    }
}

/// Detect staff lines using vertical run-length filtering and peak detection.
///
/// Algorithm:
/// 1. Estimate line thickness from vertical black run statistics
/// 2. Build a filtered horizontal projection counting only "staff-line-like" pixels
///    (short vertical runs), which filters out stems, noteheads, etc.
/// 3. Find peaks in the filtered projection (candidate staff line y-positions)
/// 4. Estimate staff spacing from inter-candidate gaps
/// 5. Group candidates into 5-line staves
pub fn detect_staves(img: &BinaryImage) -> Result<Vec<StaffGroup>, OmrError> {
    let w = img.width;
    let h = img.height;

    if w == 0 || h == 0 {
        return Err(OmrError::NoStavesDetected);
    }

    // Step 1: Estimate staff line thickness from vertical run-length statistics
    let est_thickness = estimate_line_thickness(img);
    let max_staff_run = ((est_thickness as f64) * 2.5).ceil() as u32;

    // Step 2: Build filtered horizontal projection.
    // For each row, count columns where the pixel belongs to a short vertical
    // black run (≤ max_staff_run). This isolates staff-line pixels from stems,
    // noteheads, and other tall vertical features.
    let mut filtered_proj = vec![0u32; h as usize];

    for x in 0..w {
        let mut y = 0u32;
        while y < h {
            if img.get(x, y) {
                let run_start = y;
                while y < h && img.get(x, y) {
                    y += 1;
                }
                let run_len = y - run_start;
                if run_len <= max_staff_run {
                    for ry in run_start..y {
                        filtered_proj[ry as usize] += 1;
                    }
                }
            } else {
                y += 1;
            }
        }
    }

    // Step 3: Find peaks (candidate staff line y-positions)
    let max_val = *filtered_proj.iter().max().unwrap_or(&0);
    if max_val == 0 {
        return Err(OmrError::NoStavesDetected);
    }
    let threshold = (max_val as f64 * 0.25) as u32;
    let min_peak_dist = (est_thickness * 2).max(3);
    let candidates = find_peaks(&filtered_proj, threshold, min_peak_dist);

    if candidates.len() < 5 {
        return Err(OmrError::NoStavesDetected);
    }

    // Step 4: Estimate staff spacing from inter-candidate gaps
    let est_space = estimate_staff_spacing(&candidates);

    // Step 5: Group candidates into 5-line staves
    let staves = group_into_staves(&candidates, est_space, &filtered_proj, threshold, img);

    if staves.is_empty() {
        return Err(OmrError::NoStavesDetected);
    }

    Ok(staves)
}

/// Estimate the most common staff line thickness by analyzing vertical black runs.
fn estimate_line_thickness(img: &BinaryImage) -> u32 {
    let w = img.width;
    let h = img.height;

    let num_samples = 50.min(w);
    if num_samples == 0 {
        return 2;
    }
    let step = w / num_samples;

    let max_run = 20usize;
    let mut run_hist = vec![0u32; max_run + 1];

    for i in 0..num_samples {
        let x = i * step + step / 2;
        if x >= w {
            continue;
        }

        let mut y = 0u32;
        while y < h {
            if img.get(x, y) {
                let start = y;
                while y < h && img.get(x, y) {
                    y += 1;
                }
                let len = (y - start) as usize;
                if len <= max_run {
                    run_hist[len] += 1;
                }
            } else {
                y += 1;
            }
        }
    }

    // Mode of run lengths in [1, 8] — typical staff line thickness
    let mut best_len = 2u32;
    let mut best_count = 0u32;
    for len in 1..=8 {
        if run_hist[len] > best_count {
            best_count = run_hist[len];
            best_len = len as u32;
        }
    }

    best_len
}

/// Find peaks in a 1D signal: local maxima above threshold, at least `min_dist` apart.
/// Returns (row_y, value) for each peak.
fn find_peaks(signal: &[u32], threshold: u32, min_dist: u32) -> Vec<(u32, u32)> {
    let n = signal.len();
    if n == 0 {
        return vec![];
    }

    let window = min_dist as usize;
    let mut peaks: Vec<(u32, u32)> = Vec::new();

    for i in 0..n {
        if signal[i] < threshold {
            continue;
        }

        // Check if local maximum within window
        let start = i.saturating_sub(window);
        let end = (i + window + 1).min(n);
        let is_max = (start..end).all(|j| signal[j] <= signal[i]);

        if is_max {
            // Refine position using center of mass
            let refine_start = i.saturating_sub(window);
            let refine_end = (i + window + 1).min(n);
            let mut sum_val = 0f64;
            let mut sum_pos = 0f64;
            for j in refine_start..refine_end {
                if signal[j] >= threshold / 2 {
                    sum_val += signal[j] as f64;
                    sum_pos += j as f64 * signal[j] as f64;
                }
            }
            let refined_y = if sum_val > 0.0 {
                (sum_pos / sum_val).round() as u32
            } else {
                i as u32
            };

            // Merge with previous peak if too close (keep stronger)
            if let Some(last) = peaks.last_mut() {
                if refined_y.abs_diff(last.0) < min_dist {
                    if signal[i] > last.1 {
                        last.0 = refined_y;
                        last.1 = signal[i];
                    }
                    continue;
                }
            }

            peaks.push((refined_y, signal[i]));
        }
    }

    peaks
}

/// Estimate staff spacing from gaps between consecutive peak candidates.
fn estimate_staff_spacing(candidates: &[(u32, u32)]) -> f64 {
    if candidates.len() < 2 {
        return 12.0;
    }

    let mut gaps: Vec<f64> = Vec::new();
    for i in 1..candidates.len() {
        let gap = (candidates[i].0 - candidates[i - 1].0) as f64;
        gaps.push(gap);
    }

    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());

    // Median gap
    let median = gaps[gaps.len() / 2];

    // Average gaps near the median (within 0.5–1.5×) to get a robust estimate.
    // This filters out large inter-staff gaps.
    let near: Vec<f64> = gaps
        .iter()
        .copied()
        .filter(|&g| g >= median * 0.5 && g <= median * 1.5)
        .collect();

    if near.is_empty() {
        median
    } else {
        near.iter().sum::<f64>() / near.len() as f64
    }
}

/// Measure the thickness of a detected line at `peak_y` by expanding up/down
/// while the filtered projection stays above half-threshold.
fn measure_line_thickness(filtered_proj: &[u32], peak_y: u32, threshold: u32) -> f64 {
    let n = filtered_proj.len();
    let y = peak_y as usize;
    if y >= n {
        return 2.0;
    }
    let half_thresh = threshold / 2;

    let mut top = y;
    while top > 0 && filtered_proj[top - 1] > half_thresh {
        top -= 1;
    }

    let mut bottom = y;
    while bottom + 1 < n && filtered_proj[bottom + 1] > half_thresh {
        bottom += 1;
    }

    (bottom - top + 1) as f64
}

/// Find the horizontal extent (x_start, x_end) of a staff line at row `y`.
fn find_line_x_extent(img: &BinaryImage, y: u32, thickness: f64) -> (u32, u32) {
    let w = img.width;
    let h = img.height;
    let half_t = (thickness / 2.0).ceil() as u32;
    let y_start = y.saturating_sub(half_t);
    let y_end = (y + half_t + 1).min(h);

    let mut x_start = w;
    let mut x_end = 0u32;

    for check_y in y_start..y_end {
        for x in 0..w {
            if img.get(x, check_y) {
                x_start = x_start.min(x);
                break;
            }
        }
        for x in (0..w).rev() {
            if img.get(x, check_y) {
                x_end = x_end.max(x);
                break;
            }
        }
    }

    if x_start > x_end {
        (0, w.saturating_sub(1))
    } else {
        (x_start, x_end)
    }
}

/// Group candidate peaks into 5-line staves.
fn group_into_staves(
    candidates: &[(u32, u32)],
    est_space: f64,
    filtered_proj: &[u32],
    threshold: u32,
    img: &BinaryImage,
) -> Vec<StaffGroup> {
    let n = candidates.len();
    if n < 5 {
        return vec![];
    }

    // Split candidates at gaps larger than 2× staff spacing
    let break_thresh = est_space * 2.0;
    let mut segments: Vec<Vec<usize>> = vec![vec![0]];

    for i in 1..n {
        let gap = candidates[i].0 as f64 - candidates[i - 1].0 as f64;
        if gap > break_thresh {
            segments.push(Vec::new());
        }
        segments.last_mut().unwrap().push(i);
    }

    let mut staves = Vec::new();

    for seg in &segments {
        if seg.len() < 5 {
            continue;
        }

        if seg.len() <= 7 {
            // Try all windows of 5, pick the most regularly spaced
            let mut best_var = f64::MAX;
            let mut best_start = 0;
            for start in 0..=(seg.len() - 5) {
                let window = &seg[start..start + 5];
                let var = spacing_variance(window, candidates);
                if var < best_var {
                    best_var = var;
                    best_start = start;
                }
            }
            let window = &seg[best_start..best_start + 5];
            staves.push(build_staff_group(
                window,
                candidates,
                filtered_proj,
                threshold,
                img,
            ));
        } else {
            // Large segment — split into chunks of 5
            for chunk in seg.chunks(5) {
                if chunk.len() == 5 {
                    staves.push(build_staff_group(
                        chunk,
                        candidates,
                        filtered_proj,
                        threshold,
                        img,
                    ));
                }
            }
        }
    }

    staves
}

/// Variance of spacing between 5 consecutive candidates (lower = more regular).
fn spacing_variance(indices: &[usize], candidates: &[(u32, u32)]) -> f64 {
    let mut gaps = Vec::new();
    for i in 1..indices.len() {
        gaps.push((candidates[indices[i]].0 as f64) - (candidates[indices[i - 1]].0 as f64));
    }
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64
}

/// Build a StaffGroup from 5 candidate indices.
fn build_staff_group(
    indices: &[usize],
    candidates: &[(u32, u32)],
    filtered_proj: &[u32],
    threshold: u32,
    img: &BinaryImage,
) -> StaffGroup {
    let lines: Vec<StaffLine> = indices
        .iter()
        .map(|&idx| {
            let y = candidates[idx].0;
            let thickness = measure_line_thickness(filtered_proj, y, threshold);
            let (x_start, x_end) = find_line_x_extent(img, y, thickness);
            StaffLine {
                y: y as f64,
                thickness,
                x_start,
                x_end,
            }
        })
        .collect();

    let top_y = lines[0].y;
    let bottom_y = lines[4].y;
    let x_start = lines.iter().map(|l| l.x_start).min().unwrap();
    let x_end = lines.iter().map(|l| l.x_end).max().unwrap();
    let local_space = (bottom_y - top_y) / 4.0;

    StaffGroup {
        lines,
        staff_space: local_space,
        top_y,
        bottom_y,
        x_start,
        x_end,
    }
}

/// Remove staff lines from image while preserving symbols that cross them.
/// For each pixel on a staff line, check if there are black pixels above AND below
/// the line (beyond its thickness) that indicate a symbol crossing. If so, keep it.
pub fn remove_staff_lines(img: &mut BinaryImage, staves: &[StaffGroup]) {
    for staff in staves {
        for line in &staff.lines {
            let y_start = (line.y - line.thickness / 2.0).floor() as i32;
            let y_end = (line.y + line.thickness / 2.0).ceil() as i32;

            let check_dist = (line.thickness + 2.0) as i32;

            for x in line.x_start..=line.x_end {
                for y in y_start.max(0)..=y_end.min(img.height as i32 - 1) {
                    if !img.get(x, y as u32) {
                        continue;
                    }

                    // Check for symbol pixels above and below
                    let has_above = (1..=check_dist).any(|dy| {
                        let check_y = y - dy;
                        check_y >= 0 && img.get(x, check_y as u32)
                    });
                    let has_below = (1..=check_dist).any(|dy| {
                        let check_y = y + dy;
                        (check_y as u32) < img.height && img.get(x, check_y as u32)
                    });

                    // If the pixel is ONLY on the staff line (no symbol above/below), remove it
                    if !has_above || !has_below {
                        img.set(x, y as u32, false);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_staff_position_to_pitch_treble() {
        // Top line of treble clef = F5
        let (name, octave) = StaffGroup::staff_position_to_pitch(0);
        assert_eq!(name, gen::NoteName::F);
        assert_eq!(octave, gen::Octave::High);

        // Position 2 = D5
        let (name, octave) = StaffGroup::staff_position_to_pitch(2);
        assert_eq!(name, gen::NoteName::D);
        assert_eq!(octave, gen::Octave::High);

        // Position 4 = B4
        let (name, octave) = StaffGroup::staff_position_to_pitch(4);
        assert_eq!(name, gen::NoteName::B);
        assert_eq!(octave, gen::Octave::Middle);

        // Position 6 = G4 (middle of staff)
        let (name, octave) = StaffGroup::staff_position_to_pitch(6);
        assert_eq!(name, gen::NoteName::G);
        assert_eq!(octave, gen::Octave::Middle);

        // Position 8 = E4 (bottom line)
        let (name, octave) = StaffGroup::staff_position_to_pitch(8);
        assert_eq!(name, gen::NoteName::E);
        assert_eq!(octave, gen::Octave::Middle);

        // Position 10 = C4 (below staff)
        let (name, octave) = StaffGroup::staff_position_to_pitch(10);
        assert_eq!(name, gen::NoteName::C);
        assert_eq!(octave, gen::Octave::Middle);
    }

    #[test]
    fn test_five_line_synthetic() {
        // Create a synthetic image with 5 horizontal lines
        let w = 200u32;
        let h = 100u32;
        let mut img = BinaryImage::new_blank(w, h);

        // Draw 5 staff lines at y = 20, 30, 40, 50, 60 (spacing = 10)
        for &y in &[20, 30, 40, 50, 60] {
            for x in 10..190 {
                img.set(x, y, true);
                img.set(x, y + 1, true); // 2px thick
            }
        }

        let staves = detect_staves(&img).unwrap();
        assert_eq!(staves.len(), 1);
        assert_eq!(staves[0].lines.len(), 5);
        // staff_space should be about 10
        assert!((staves[0].staff_space - 10.0).abs() < 2.0);
    }
}
