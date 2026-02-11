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

/// Detect staff lines using horizontal projection.
pub fn detect_staves(img: &BinaryImage) -> Result<Vec<StaffGroup>, OmrError> {
    let w = img.width;
    let h = img.height;

    if w == 0 || h == 0 {
        return Err(OmrError::NoStavesDetected);
    }

    // 1. Horizontal projection: count black pixels per row
    let mut h_proj = vec![0u32; h as usize];
    for y in 0..h {
        h_proj[y as usize] = img.row_black_count(y);
    }

    // 2. Find threshold for staff line rows (percentage of width)
    let threshold = (w as f64 * 0.15) as u32;

    // 3. Find candidate runs of rows exceeding threshold
    let mut line_runs: Vec<(u32, u32)> = Vec::new(); // (start_y, end_y)
    let mut in_run = false;
    let mut run_start = 0u32;

    for y in 0..h {
        if h_proj[y as usize] >= threshold {
            if !in_run {
                in_run = true;
                run_start = y;
            }
        } else {
            if in_run {
                line_runs.push((run_start, y - 1));
                in_run = false;
            }
        }
    }
    if in_run {
        line_runs.push((run_start, h - 1));
    }

    if line_runs.is_empty() {
        return Err(OmrError::NoStavesDetected);
    }

    // 4. Convert runs to StaffLine objects
    let mut staff_lines: Vec<StaffLine> = Vec::new();
    for &(start, end) in &line_runs {
        let thickness = (end - start + 1) as f64;
        // Filter out very thick runs (likely not staff lines)
        if thickness > 15.0 {
            continue;
        }
        let center_y = (start as f64 + end as f64) / 2.0;

        // Find x extent of this line
        let mut x_start = w;
        let mut x_end = 0u32;
        for y in start..=end {
            for x in 0..w {
                if img.get(x, y) {
                    x_start = x_start.min(x);
                    x_end = x_end.max(x);
                    break;
                }
            }
            for x in (0..w).rev() {
                if img.get(x, y) {
                    x_end = x_end.max(x);
                    break;
                }
            }
        }

        staff_lines.push(StaffLine {
            y: center_y,
            thickness,
            x_start,
            x_end,
        });
    }

    if staff_lines.len() < 5 {
        return Err(OmrError::NoStavesDetected);
    }

    // 5. Compute gaps between consecutive lines
    let mut gaps: Vec<f64> = Vec::new();
    for i in 1..staff_lines.len() {
        gaps.push(staff_lines[i].y - staff_lines[i - 1].y);
    }

    // Median gap is the typical staff-space distance
    let mut sorted_gaps = gaps.clone();
    sorted_gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median_gap = if sorted_gaps.is_empty() {
        10.0
    } else {
        sorted_gaps[sorted_gaps.len() / 2]
    };

    // Median thickness
    let mut thicknesses: Vec<f64> = staff_lines.iter().map(|l| l.thickness).collect();
    thicknesses.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let _median_thickness = thicknesses[thicknesses.len() / 2];

    let staff_space = median_gap;

    // 6. Group lines into 5-line staves
    // Lines with gap > 1.5× staff_space belong to different staves
    let break_threshold = staff_space * 1.8;

    let mut groups: Vec<Vec<StaffLine>> = Vec::new();
    let mut current_group: Vec<StaffLine> = vec![staff_lines[0].clone()];

    for i in 1..staff_lines.len() {
        let gap = staff_lines[i].y - staff_lines[i - 1].y;
        if gap > break_threshold {
            groups.push(current_group);
            current_group = Vec::new();
        }
        current_group.push(staff_lines[i].clone());
    }
    if !current_group.is_empty() {
        groups.push(current_group);
    }

    // 7. Convert to StaffGroup (only groups with exactly 5 lines)
    let mut staves: Vec<StaffGroup> = Vec::new();
    for group in groups {
        if group.len() == 5 {
            let top_y = group[0].y;
            let bottom_y = group[4].y;
            let x_start = group.iter().map(|l| l.x_start).min().unwrap_or(0);
            let x_end = group.iter().map(|l| l.x_end).max().unwrap_or(w);

            // Calculate actual staff_space from this group
            let local_space = (bottom_y - top_y) / 4.0;

            staves.push(StaffGroup {
                lines: group,
                staff_space: local_space,
                top_y,
                bottom_y,
                x_start,
                x_end,
            });
        } else if group.len() > 5 {
            // Try to split into groups of 5
            let chunks: Vec<Vec<StaffLine>> = group.chunks(5).map(|c| c.to_vec()).collect();
            for chunk in chunks {
                if chunk.len() == 5 {
                    let top_y = chunk[0].y;
                    let bottom_y = chunk[4].y;
                    let x_start = chunk.iter().map(|l| l.x_start).min().unwrap_or(0);
                    let x_end = chunk.iter().map(|l| l.x_end).max().unwrap_or(w);
                    let local_space = (bottom_y - top_y) / 4.0;

                    staves.push(StaffGroup {
                        lines: chunk,
                        staff_space: local_space,
                        top_y,
                        bottom_y,
                        x_start,
                        x_end,
                    });
                }
            }
        }
    }

    if staves.is_empty() {
        return Err(OmrError::NoStavesDetected);
    }

    Ok(staves)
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
