//! Horizontal staff scanner: for each detected staff, scans columns left-to-right
//! using vertical projection to find symbol regions, then classifies each region.

use crate::binary_image::BinaryImage;
use crate::staff::StaffGroup;

/// A contiguous horizontal region containing a potential musical symbol.
#[derive(Debug, Clone)]
pub struct SymbolRegion {
    pub x_start: u32,
    pub x_end: u32,
    pub y_top: u32,
    pub y_bottom: u32,
    pub total_pixels: u32,
}

impl SymbolRegion {
    pub fn width(&self) -> u32 {
        self.x_end - self.x_start + 1
    }

    pub fn height(&self) -> u32 {
        if self.y_bottom >= self.y_top {
            self.y_bottom - self.y_top + 1
        } else {
            0
        }
    }

    pub fn center_x(&self) -> f64 {
        (self.x_start as f64 + self.x_end as f64) / 2.0
    }

    pub fn fill_ratio(&self) -> f64 {
        let a = self.width() as f64 * self.height() as f64;
        if a <= 0.0 {
            0.0
        } else {
            self.total_pixels as f64 / a
        }
    }
}

/// A musical symbol identified by the scanner.
#[derive(Debug, Clone)]
pub enum ScannedSymbol {
    Barline {
        x: u32,
    },
    Note {
        x: f64,
        pitch_position: i32,
        duration: gen::Duration,
        dotted: bool,
    },
    Rest {
        x: f64,
        duration: gen::Duration,
    },
    Chord {
        x: f64,
        pitches: Vec<i32>,
        duration: gen::Duration,
        dotted: bool,
    },
}

/// Scan a single staff horizontally and return detected symbols in reading order.
pub fn scan_staff(img: &BinaryImage, staff: &StaffGroup) -> Vec<ScannedSymbol> {
    let s = staff.staff_space;
    let staff_height = staff.bottom_y - staff.top_y;

    // Vertical scan region: staff ± 1.5 * staff_space
    let scan_top = (staff.top_y - 1.5 * s).max(0.0) as u32;
    let scan_bot = ((staff.bottom_y + 1.5 * s) as u32).min(img.height.saturating_sub(1));

    // Step 1: Vertical projection — count black pixels per column
    let mut vproj = vec![0u32; img.width as usize];
    for x in staff.x_start..=staff.x_end {
        vproj[x as usize] = img.col_black_count_range(x, scan_top, scan_bot + 1);
    }

    // Step 2: Extract symbol regions
    let regions = extract_regions(&vproj, staff.x_start, staff.x_end, s, img, scan_top, scan_bot);

    // Step 3-5: Classify regions into symbols
    classify_regions(&regions, staff, img, s, staff_height)
}

/// Find contiguous runs in the vertical projection, merge close ones, split wide ones.
fn extract_regions(
    vproj: &[u32],
    x_start: u32,
    x_end: u32,
    staff_space: f64,
    img: &BinaryImage,
    scan_top: u32,
    scan_bot: u32,
) -> Vec<SymbolRegion> {
    // Find raw runs where vproj >= 2
    let mut raw_runs: Vec<(u32, u32)> = Vec::new();
    let mut in_run = false;
    let mut run_start = 0u32;

    for x in x_start..=x_end {
        if vproj[x as usize] >= 2 {
            if !in_run {
                in_run = true;
                run_start = x;
            }
        } else if in_run {
            raw_runs.push((run_start, x - 1));
            in_run = false;
        }
    }
    if in_run {
        raw_runs.push((run_start, x_end));
    }

    if raw_runs.is_empty() {
        return Vec::new();
    }

    // Merge runs separated by < 0.3 * staff_space
    let merge_gap = (0.3 * staff_space).max(1.0) as u32;
    let mut merged: Vec<(u32, u32)> = vec![raw_runs[0]];
    for i in 1..raw_runs.len() {
        let last = merged.last_mut().unwrap();
        if raw_runs[i].0.saturating_sub(last.1) <= merge_gap {
            last.1 = raw_runs[i].1;
        } else {
            merged.push(raw_runs[i]);
        }
    }

    // Split wide runs at local minima
    let split_width = (2.5 * staff_space) as u32;
    let mut final_runs: Vec<(u32, u32)> = Vec::new();
    for &(rs, re) in &merged {
        if re - rs + 1 > split_width {
            split_at_minima(vproj, rs, re, staff_space, &mut final_runs);
        } else {
            final_runs.push((rs, re));
        }
    }

    // Build SymbolRegions with actual pixel bounds
    final_runs
        .iter()
        .map(|&(xs, xe)| compute_region(img, xs, xe, scan_top, scan_bot))
        .collect()
}

/// Split a wide run at local minima below 30% of the run's max projection.
fn split_at_minima(
    vproj: &[u32],
    x_start: u32,
    x_end: u32,
    staff_space: f64,
    output: &mut Vec<(u32, u32)>,
) {
    let max_v = (x_start..=x_end)
        .map(|x| vproj[x as usize])
        .max()
        .unwrap_or(0);
    let threshold = (max_v as f64 * 0.3) as u32;
    let min_seg = (0.8 * staff_space) as u32;

    let mut splits: Vec<u32> = Vec::new();
    let mut last_split = x_start;

    for x in (x_start + min_seg)..=(x_end.saturating_sub(min_seg)) {
        let v = vproj[x as usize];
        if v < threshold && x - last_split >= min_seg {
            let left = vproj[(x - 1) as usize];
            let right = vproj[(x + 1).min(x_end) as usize];
            if v <= left && v <= right {
                splits.push(x);
                last_split = x;
            }
        }
    }

    if splits.is_empty() {
        output.push((x_start, x_end));
    } else {
        let mut prev = x_start;
        for &sp in &splits {
            if sp > prev {
                output.push((prev, sp - 1));
            }
            prev = sp + 1;
        }
        if prev <= x_end {
            output.push((prev, x_end));
        }
    }
}

/// Compute actual pixel bounds and count for a horizontal run.
fn compute_region(
    img: &BinaryImage,
    x_start: u32,
    x_end: u32,
    scan_top: u32,
    scan_bot: u32,
) -> SymbolRegion {
    let mut y_top = scan_bot;
    let mut y_bot = scan_top;
    let mut pixels = 0u32;

    for x in x_start..=x_end {
        for y in scan_top..=scan_bot {
            if img.get(x, y) {
                y_top = y_top.min(y);
                y_bot = y_bot.max(y);
                pixels += 1;
            }
        }
    }

    if pixels == 0 {
        y_top = scan_top;
        y_bot = scan_top;
    }

    SymbolRegion {
        x_start,
        x_end,
        y_top,
        y_bottom: y_bot,
        total_pixels: pixels,
    }
}

/// Internal classification tag.
enum RegionClass {
    Barline,
    FilledNote,
    HollowNote,
    WholeNote,
    Rest,
    Dot,
    Skip,
}

/// Classify regions and build ScannedSymbol list.
fn classify_regions(
    regions: &[SymbolRegion],
    staff: &StaffGroup,
    img: &BinaryImage,
    s: f64,
    staff_height: f64,
) -> Vec<ScannedSymbol> {
    let classes: Vec<RegionClass> = regions
        .iter()
        .map(|r| classify_one(r, img, s, staff_height))
        .collect();

    // Mark dots that follow notes
    let mut dot_used = vec![false; regions.len()];
    for i in 1..regions.len() {
        if matches!(classes[i], RegionClass::Dot) {
            if matches!(
                classes[i - 1],
                RegionClass::FilledNote | RegionClass::HollowNote | RegionClass::WholeNote
            ) {
                dot_used[i] = true;
            }
        }
    }

    let mut symbols: Vec<ScannedSymbol> = Vec::new();

    for (i, r) in regions.iter().enumerate() {
        match classes[i] {
            RegionClass::Barline => {
                symbols.push(ScannedSymbol::Barline {
                    x: (r.x_start + r.x_end) / 2,
                });
            }
            RegionClass::FilledNote => {
                let dotted = dot_used.get(i + 1) == Some(&true);
                let head_y = note_head_y(img, r, s);
                let pitch = staff.y_to_staff_position(head_y).round() as i32;
                let beams = count_beams(img, r, s, head_y);
                let duration = match beams {
                    0 => gen::Duration::Quarter,
                    1 => gen::Duration::Eighth,
                    2 => gen::Duration::Sixteenth,
                    _ => gen::Duration::ThirtySecond,
                };
                symbols.push(ScannedSymbol::Note {
                    x: r.center_x(),
                    pitch_position: pitch,
                    duration,
                    dotted,
                });
            }
            RegionClass::HollowNote => {
                let dotted = dot_used.get(i + 1) == Some(&true);
                let head_y = note_head_y(img, r, s);
                let pitch = staff.y_to_staff_position(head_y).round() as i32;
                symbols.push(ScannedSymbol::Note {
                    x: r.center_x(),
                    pitch_position: pitch,
                    duration: gen::Duration::Half,
                    dotted,
                });
            }
            RegionClass::WholeNote => {
                let dotted = dot_used.get(i + 1) == Some(&true);
                let head_y = note_head_y(img, r, s);
                let pitch = staff.y_to_staff_position(head_y).round() as i32;
                symbols.push(ScannedSymbol::Note {
                    x: r.center_x(),
                    pitch_position: pitch,
                    duration: gen::Duration::Whole,
                    dotted,
                });
            }
            RegionClass::Rest => {
                let cy = (r.y_top as f64 + r.y_bottom as f64) / 2.0;
                let staff_mid = (staff.top_y + staff.bottom_y) / 2.0;
                let duration = if r.height() as f64 > 2.5 * s {
                    gen::Duration::Quarter
                } else if cy < staff_mid {
                    gen::Duration::Half
                } else {
                    gen::Duration::Whole
                };
                symbols.push(ScannedSymbol::Rest {
                    x: r.center_x(),
                    duration,
                });
            }
            RegionClass::Dot | RegionClass::Skip => {}
        }
    }

    symbols
}

/// Classify a single region by its dimensions and fill ratio.
fn classify_one(r: &SymbolRegion, img: &BinaryImage, s: f64, staff_height: f64) -> RegionClass {
    let w = r.width() as f64;
    let h = r.height() as f64;
    let fill = r.fill_ratio();

    // 1. Dot: tiny blob
    if w < 0.5 * s && h < 0.5 * s && fill > 0.4 && w > 1.0 && h > 1.0 {
        return RegionClass::Dot;
    }

    // 2. Barline: thin, spans most of staff height
    if w < 0.5 * s && h > 3.5 * s && fill > 0.3 {
        return RegionClass::Barline;
    }

    // 3. Tall region (note with stem, or rest)
    if h > 1.5 * s && w >= 0.3 * s {
        if let Some(head_center) = find_head_band(img, r, s) {
            let head_fill = local_fill(img, r, head_center, s);
            if head_fill > 0.55 {
                return RegionClass::FilledNote;
            } else if head_fill > 0.2 {
                if has_stem(img, r, s) {
                    return RegionClass::HollowNote;
                } else if w > 1.2 * s {
                    return RegionClass::WholeNote;
                } else {
                    return RegionClass::HollowNote;
                }
            }
        }
        if w < 1.2 * s && h < 4.5 * s && fill > 0.15 && fill < 0.6 {
            return RegionClass::Rest;
        }
        return RegionClass::Skip;
    }

    // 4. Short region (standalone note head)
    if h >= 0.3 * s && h <= 1.8 * s && w >= 0.5 * s && w <= 2.5 * s {
        if fill > 0.55 {
            return RegionClass::FilledNote;
        } else if fill > 0.15 {
            if w > 1.2 * s && !has_stem(img, r, s) {
                return RegionClass::WholeNote;
            } else {
                return RegionClass::HollowNote;
            }
        }
    }

    // 5. Small rest block (half/whole rest rectangle)
    if h >= 0.2 * s && h <= 0.8 * s && w >= 0.5 * s && w <= 1.5 * s && fill > 0.5 {
        return RegionClass::Rest;
    }

    let _ = staff_height;
    RegionClass::Skip
}

/// Find the y-center of the note head band (densest horizontal rows) in a region.
fn find_head_band(img: &BinaryImage, r: &SymbolRegion, s: f64) -> Option<f64> {
    let min_width = (s * 0.4) as u32;
    let mut best_y = r.y_top;
    let mut best_count = 0u32;

    for y in r.y_top..=r.y_bottom {
        let count = img.row_black_count_range(y, r.x_start, r.x_end + 1);
        if count > best_count {
            best_count = count;
            best_y = y;
        }
    }

    if best_count < min_width {
        return None;
    }

    // Expand around peak to find the band
    let band_thresh = best_count / 2;
    let mut top = best_y;
    let mut bot = best_y;

    for y in (r.y_top..best_y).rev() {
        if img.row_black_count_range(y, r.x_start, r.x_end + 1) >= band_thresh {
            top = y;
        } else {
            break;
        }
    }
    for y in (best_y + 1)..=r.y_bottom {
        if img.row_black_count_range(y, r.x_start, r.x_end + 1) >= band_thresh {
            bot = y;
        } else {
            break;
        }
    }

    Some((top as f64 + bot as f64) / 2.0)
}

/// Get the y-center of the note head (with fallback to region center).
fn note_head_y(img: &BinaryImage, r: &SymbolRegion, s: f64) -> f64 {
    find_head_band(img, r, s).unwrap_or((r.y_top as f64 + r.y_bottom as f64) / 2.0)
}

/// Compute fill ratio around the note head center (±0.5*S vertical band).
fn local_fill(img: &BinaryImage, r: &SymbolRegion, head_y: f64, s: f64) -> f64 {
    let half = (s * 0.5) as u32;
    let y_top = (head_y as u32).saturating_sub(half);
    let y_bot = ((head_y as u32) + half).min(r.y_bottom);

    let mut pixels = 0u32;
    let mut area = 0u32;
    for y in y_top..=y_bot {
        for x in r.x_start..=r.x_end {
            area += 1;
            if img.get(x, y) {
                pixels += 1;
            }
        }
    }

    if area == 0 {
        0.0
    } else {
        pixels as f64 / area as f64
    }
}

/// Check if a region contains a vertical stem (long vertical run).
fn has_stem(img: &BinaryImage, r: &SymbolRegion, s: f64) -> bool {
    let min_len = (2.0 * s) as u32;
    for x in r.x_start..=r.x_end {
        let mut run = 0u32;
        for y in r.y_top..=r.y_bottom {
            if img.get(x, y) {
                run += 1;
                if run >= min_len {
                    return true;
                }
            } else {
                run = 0;
            }
        }
    }
    false
}

/// Count beam/flag groups at the stem tip (away from the note head).
fn count_beams(img: &BinaryImage, r: &SymbolRegion, s: f64, head_y: f64) -> u32 {
    let min_stem = (2.0 * s) as u32;

    // Find the stem column and its vertical extent
    let mut stem_top = r.y_bottom;
    let mut stem_bot = r.y_top;
    let mut found_stem = false;

    for x in r.x_start..=r.x_end {
        let mut run_start: Option<u32> = None;
        let mut best_len = 0u32;
        let mut best_start = r.y_top;

        for y in r.y_top..=r.y_bottom {
            if img.get(x, y) {
                if run_start.is_none() {
                    run_start = Some(y);
                }
            } else {
                if let Some(rs) = run_start {
                    let len = y - rs;
                    if len > best_len {
                        best_len = len;
                        best_start = rs;
                    }
                }
                run_start = None;
            }
        }
        if let Some(rs) = run_start {
            let len = r.y_bottom - rs + 1;
            if len > best_len {
                best_len = len;
                best_start = rs;
            }
        }

        if best_len >= min_stem {
            stem_top = best_start;
            stem_bot = best_start + best_len - 1;
            found_stem = true;
            break;
        }
    }

    if !found_stem {
        return 0;
    }

    // Tip is the end farther from the head
    let tip_y = if (stem_top as f64 - head_y).abs() > (stem_bot as f64 - head_y).abs() {
        stem_top
    } else {
        stem_bot
    };

    // Search for horizontal bands near the tip, away from the head
    let head_margin = (s * 0.7) as u32;
    let search_extent = (s * 1.5) as u32;

    let (y0, y1) = if tip_y < head_y as u32 {
        // Tip above head
        (
            stem_top.saturating_sub(search_extent),
            (head_y as u32).saturating_sub(head_margin),
        )
    } else {
        // Tip below head
        (
            (head_y as u32) + head_margin,
            (stem_bot + search_extent).min(img.height.saturating_sub(1)),
        )
    };

    if y0 >= y1 {
        return 0;
    }

    let min_beam_w = (s * 0.8) as u32;
    let mut beams = 0u32;
    let mut in_band = false;

    for y in y0..=y1 {
        let row = img.row_black_count_range(y, r.x_start, r.x_end + 1);
        if row >= min_beam_w {
            if !in_band {
                in_band = true;
                beams += 1;
            }
        } else {
            in_band = false;
        }
    }

    beams
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::staff::{StaffGroup, StaffLine};

    fn make_staff() -> StaffGroup {
        let lines: Vec<StaffLine> = [20.0, 30.0, 40.0, 50.0, 60.0]
            .iter()
            .map(|&y| StaffLine {
                y,
                thickness: 2.0,
                x_start: 10,
                x_end: 190,
            })
            .collect();
        StaffGroup {
            lines,
            staff_space: 10.0,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 10,
            x_end: 190,
        }
    }

    #[test]
    fn test_empty_image() {
        let img = BinaryImage::new_blank(200, 100);
        let staff = make_staff();
        let result = scan_staff(&img, &staff);
        assert!(result.is_empty());
    }

    #[test]
    fn test_region_properties() {
        let r = SymbolRegion {
            x_start: 10,
            x_end: 19,
            y_top: 30,
            y_bottom: 39,
            total_pixels: 80,
        };
        assert_eq!(r.width(), 10);
        assert_eq!(r.height(), 10);
        assert!((r.center_x() - 14.5).abs() < 0.01);
        assert!((r.fill_ratio() - 0.8).abs() < 0.01);
    }

    #[test]
    fn test_scan_filled_note() {
        let mut img = BinaryImage::new_blank(200, 100);
        let staff = make_staff();

        // Draw a filled note head at y=40 (3rd line, staff position 4 = B4 in treble)
        for dy in 0..8 {
            for dx in 0..10 {
                img.set(95 + dx, 36 + dy, true);
            }
        }
        // Draw a stem above the head
        for y in 10..37 {
            for dx in 0..2 {
                img.set(104 + dx, y, true);
            }
        }

        let symbols = scan_staff(&img, &staff);
        let notes: Vec<_> = symbols
            .iter()
            .filter(|s| matches!(s, ScannedSymbol::Note { .. }))
            .collect();
        assert!(!notes.is_empty(), "Should detect a note");
    }
}
