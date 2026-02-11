//! Horizontal staff scanner: for each detected staff, scans columns left-to-right
//! using vertical projection to find symbol regions, then classifies each region.

use std::collections::VecDeque;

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

/// Result of scanning a single staff.
pub struct StaffScanResult {
    pub symbols: Vec<ScannedSymbol>,
    /// Detected time signature as (beats, beat_type), e.g. (3, 4) for 3/4.
    pub time_signature: Option<(u8, u8)>,
}

/// Debug info for a single staff scan — all intermediate data.
pub struct StaffDebugInfo {
    pub regions: Vec<SymbolRegion>,
    pub classifications: Vec<RegionClass>,
    pub time_sig_indices: Vec<usize>,
    pub time_signature: Option<(u8, u8)>,
    pub scan_top: u32,
    pub scan_bot: u32,
}

/// Scan a single staff horizontally and return detected symbols + time signature.
pub fn scan_staff(img: &BinaryImage, staff: &StaffGroup) -> StaffScanResult {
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

    // Step 3: Detect time signature from leftmost regions
    let (time_sig, skip_indices) = detect_time_signature(img, staff, &regions);

    // Step 4: Classify remaining regions into music symbols
    let music_regions: Vec<&SymbolRegion> = regions
        .iter()
        .enumerate()
        .filter(|(i, _)| !skip_indices.contains(i))
        .map(|(_, r)| r)
        .collect();

    let symbols = classify_regions(&music_regions, staff, img, s, staff_height);

    StaffScanResult {
        symbols,
        time_signature: time_sig,
    }
}

/// Scan a staff and return all intermediate debug info (regions, classifications, etc.).
pub fn scan_staff_debug(img: &BinaryImage, staff: &StaffGroup) -> StaffDebugInfo {
    let s = staff.staff_space;
    let staff_height = staff.bottom_y - staff.top_y;

    let scan_top = (staff.top_y - 1.5 * s).max(0.0) as u32;
    let scan_bot = ((staff.bottom_y + 1.5 * s) as u32).min(img.height.saturating_sub(1));

    let mut vproj = vec![0u32; img.width as usize];
    for x in staff.x_start..=staff.x_end {
        vproj[x as usize] = img.col_black_count_range(x, scan_top, scan_bot + 1);
    }

    let regions = extract_regions(&vproj, staff.x_start, staff.x_end, s, img, scan_top, scan_bot);
    let (time_sig, skip_indices) = detect_time_signature(img, staff, &regions);

    let classifications: Vec<RegionClass> = regions
        .iter()
        .map(|r| classify_one(r, img, s, staff_height))
        .collect();

    StaffDebugInfo {
        regions,
        classifications,
        time_sig_indices: skip_indices,
        time_signature: time_sig,
        scan_top,
        scan_bot,
    }
}

// ---------------------------------------------------------------------------
// Region extraction
// ---------------------------------------------------------------------------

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

    final_runs
        .iter()
        .map(|&(xs, xe)| compute_region(img, xs, xe, scan_top, scan_bot))
        .collect()
}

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

// ---------------------------------------------------------------------------
// Time signature detection
// ---------------------------------------------------------------------------

/// Look at the first few regions near the left edge of the staff and try to
/// parse a time signature (two stacked digits). Returns the detected value
/// and the region indices to skip during music classification.
fn detect_time_signature(
    img: &BinaryImage,
    staff: &StaffGroup,
    regions: &[SymbolRegion],
) -> (Option<(u8, u8)>, Vec<usize>) {
    let s = staff.staff_space;
    let left_bound = staff.x_start as f64 + 6.0 * s;
    let staff_mid_y = ((staff.top_y + staff.bottom_y) / 2.0) as u32;

    // Try single-region case: both digits merged into one region
    for (i, r) in regions.iter().enumerate() {
        if r.center_x() > left_bound {
            break;
        }

        let w = r.width() as f64;
        let h = r.height() as f64;

        // Time signature: width ~0.8-2.5S, height spans most of staff
        if w < 0.8 * s || w > 3.0 * s || h < 3.0 * s {
            continue;
        }

        // Should be vertically centered on staff
        let cy = (r.y_top as f64 + r.y_bottom as f64) / 2.0;
        let staff_cy = (staff.top_y + staff.bottom_y) / 2.0;
        if (cy - staff_cy).abs() > s {
            continue;
        }

        // Split into top and bottom digit halves
        let top_digit = classify_digit(img, r.x_start, r.x_end, r.y_top, staff_mid_y);
        let bot_digit = classify_digit(img, r.x_start, r.x_end, staff_mid_y + 1, r.y_bottom);

        if let (Some(top), Some(bot)) = (top_digit, bot_digit) {
            if is_valid_time_sig(top, bot) {
                return (Some((top, bot)), vec![i]);
            }
        }
    }

    // Try two-region case: top and bottom digits in separate regions
    for i in 0..regions.len().saturating_sub(1) {
        if regions[i].center_x() > left_bound {
            break;
        }

        let r1 = &regions[i];
        let r2 = &regions[i + 1];

        // Both should be near the same x and near the left edge
        if (r1.center_x() - r2.center_x()).abs() > s {
            continue;
        }

        // One should be in the top half, other in bottom half
        let r1_cy = (r1.y_top as f64 + r1.y_bottom as f64) / 2.0;
        let r2_cy = (r2.y_top as f64 + r2.y_bottom as f64) / 2.0;

        let (top_r, bot_r, top_i, bot_i) = if r1_cy < r2_cy {
            (r1, r2, i, i + 1)
        } else {
            (r2, r1, i + 1, i)
        };

        // Top region should be in upper staff half, bottom in lower
        if top_r.y_bottom as f64 > staff.top_y + 2.5 * s {
            continue;
        }
        if (bot_r.y_top as f64) < staff.top_y + 1.5 * s {
            continue;
        }

        let top_digit = classify_digit(img, top_r.x_start, top_r.x_end, top_r.y_top, top_r.y_bottom);
        let bot_digit = classify_digit(img, bot_r.x_start, bot_r.x_end, bot_r.y_top, bot_r.y_bottom);

        if let (Some(top), Some(bot)) = (top_digit, bot_digit) {
            if is_valid_time_sig(top, bot) {
                return (Some((top, bot)), vec![top_i, bot_i]);
            }
        }
    }

    (None, vec![])
}

fn is_valid_time_sig(beats: u8, beat_type: u8) -> bool {
    // beat_type must be a power of 2 (2, 4, 8, 16)
    if !matches!(beat_type, 2 | 4 | 8 | 16) {
        return false;
    }
    beats >= 1 && beats <= 12
}

/// Classify a digit in a rectangular region using hole counting + shape features.
fn classify_digit(img: &BinaryImage, x0: u32, x1: u32, y0: u32, y1: u32) -> Option<u8> {
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let w = (x1 - x0 + 1) as f64;
    let h = (y1 - y0 + 1) as f64;
    if w < 2.0 || h < 3.0 {
        return None;
    }

    let total = pixel_count(img, x0, x1, y0, y1);
    let fill = total as f64 / (w * h);
    if fill < 0.1 {
        return None;
    }

    let holes = count_holes(img, x0, x1, y0, y1);

    match holes {
        h if h >= 2 => Some(8),
        1 => {
            // Could be 4, 6, 9, or 0
            let mid_y = (y0 + y1) / 2;
            let top_px = pixel_count(img, x0, x1, y0, mid_y);
            let bot_px = pixel_count(img, x0, x1, mid_y + 1, y1);
            let top_area = w * (mid_y - y0 + 1) as f64;
            let bot_area = w * (y1 - mid_y) as f64;
            let top_fill = top_px as f64 / top_area.max(1.0);
            let bot_fill = bot_px as f64 / bot_area.max(1.0);

            // 6: loop at bottom → bottom is denser
            // 9: loop at top → top is denser
            // 4: roughly balanced, angular
            if bot_fill > top_fill + 0.08 {
                Some(6)
            } else if top_fill > bot_fill + 0.08 {
                Some(9)
            } else {
                Some(4)
            }
        }
        0 => {
            // 1, 2, 3, 5, 7
            if w / h < 0.35 {
                return Some(1);
            }
            if fill < 0.25 {
                return Some(7);
            }

            // Distinguish 2, 3, 5 by bottom-half pixel distribution
            let mid_x = (x0 + x1) / 2;
            let mid_y = (y0 + y1) / 2;

            let bl = pixel_count(img, x0, mid_x, mid_y, y1);
            let br = pixel_count(img, mid_x + 1, x1, mid_y, y1);
            let bl_area = (mid_x - x0 + 1) as f64 * (y1 - mid_y + 1) as f64;
            let br_area = (x1 - mid_x) as f64 * (y1 - mid_y + 1) as f64;
            let bl_fill = bl as f64 / bl_area.max(1.0);
            let br_fill = br as f64 / br_area.max(1.0);

            // 2: horizontal bar at bottom → both sides filled
            // 3: right side dominant
            // 5: left-heavy at top, right-heavy at bottom
            if bl_fill > 0.30 && br_fill > 0.30 {
                Some(2)
            } else if br_fill > bl_fill + 0.12 {
                Some(3)
            } else {
                Some(5)
            }
        }
        _ => None,
    }
}

/// Count black pixels in a rectangular area.
fn pixel_count(img: &BinaryImage, x0: u32, x1: u32, y0: u32, y1: u32) -> u32 {
    let mut n = 0u32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            if img.get(x, y) {
                n += 1;
            }
        }
    }
    n
}

/// Count enclosed white regions (holes) in a rectangular area using flood fill.
fn count_holes(img: &BinaryImage, x0: u32, x1: u32, y0: u32, y1: u32) -> u32 {
    let w = (x1 - x0 + 1) as usize;
    let h = (y1 - y0 + 1) as usize;
    if w == 0 || h == 0 {
        return 0;
    }

    // visited[i] = true means already accounted for (black pixel or reachable from border)
    let mut visited = vec![false; w * h];
    let idx = |x: u32, y: u32| -> usize { ((y - y0) as usize) * w + ((x - x0) as usize) };

    // Mark all black pixels as visited
    for y in y0..=y1 {
        for x in x0..=x1 {
            if img.get(x, y) {
                visited[idx(x, y)] = true;
            }
        }
    }

    // Flood fill from all border white pixels (mark as "outside")
    let mut queue = VecDeque::new();
    for x in x0..=x1 {
        for &y in &[y0, y1] {
            let i = idx(x, y);
            if !visited[i] {
                visited[i] = true;
                queue.push_back((x, y));
            }
        }
    }
    for y in y0..=y1 {
        for &x in &[x0, x1] {
            let i = idx(x, y);
            if !visited[i] {
                visited[i] = true;
                queue.push_back((x, y));
            }
        }
    }

    while let Some((cx, cy)) = queue.pop_front() {
        for &(dx, dy) in &[(-1i32, 0), (1, 0), (0, -1i32), (0, 1)] {
            let nx = cx as i32 + dx;
            let ny = cy as i32 + dy;
            if nx < x0 as i32 || nx > x1 as i32 || ny < y0 as i32 || ny > y1 as i32 {
                continue;
            }
            let (nx, ny) = (nx as u32, ny as u32);
            let i = idx(nx, ny);
            if !visited[i] {
                visited[i] = true;
                queue.push_back((nx, ny));
            }
        }
    }

    // Remaining unvisited pixels are enclosed white — count connected components
    let mut holes = 0u32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = idx(x, y);
            if !visited[i] {
                holes += 1;
                // Flood fill this hole
                let mut q = VecDeque::new();
                visited[i] = true;
                q.push_back((x, y));
                while let Some((hx, hy)) = q.pop_front() {
                    for &(dx, dy) in &[(-1i32, 0), (1, 0), (0, -1i32), (0, 1)] {
                        let nx = hx as i32 + dx;
                        let ny = hy as i32 + dy;
                        if nx < x0 as i32 || nx > x1 as i32 || ny < y0 as i32 || ny > y1 as i32 {
                            continue;
                        }
                        let (nx, ny) = (nx as u32, ny as u32);
                        let i2 = idx(nx, ny);
                        if !visited[i2] {
                            visited[i2] = true;
                            q.push_back((nx, ny));
                        }
                    }
                }
            }
        }
    }

    holes
}

// ---------------------------------------------------------------------------
// Music symbol classification
// ---------------------------------------------------------------------------

/// Classification result for a region.
#[derive(Debug, Clone, Copy)]
pub enum RegionClass {
    Barline,
    FilledNote,
    HollowNote,
    WholeNote,
    Rest,
    Dot,
    Skip,
}

impl RegionClass {
    pub fn label(&self) -> &'static str {
        match self {
            RegionClass::Barline => "BAR",
            RegionClass::FilledNote => "FILLED",
            RegionClass::HollowNote => "HOLLOW",
            RegionClass::WholeNote => "WHOLE",
            RegionClass::Rest => "REST",
            RegionClass::Dot => "DOT",
            RegionClass::Skip => "SKIP",
        }
    }
}

/// Classify regions and build ScannedSymbol list.
fn classify_regions(
    regions: &[&SymbolRegion],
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

pub fn classify_one(r: &SymbolRegion, img: &BinaryImage, s: f64, staff_height: f64) -> RegionClass {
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

// ---------------------------------------------------------------------------
// Note analysis helpers
// ---------------------------------------------------------------------------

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

fn note_head_y(img: &BinaryImage, r: &SymbolRegion, s: f64) -> f64 {
    find_head_band(img, r, s).unwrap_or((r.y_top as f64 + r.y_bottom as f64) / 2.0)
}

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

fn count_beams(img: &BinaryImage, r: &SymbolRegion, s: f64, head_y: f64) -> u32 {
    let min_stem = (2.0 * s) as u32;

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

    let tip_y = if (stem_top as f64 - head_y).abs() > (stem_bot as f64 - head_y).abs() {
        stem_top
    } else {
        stem_bot
    };

    let head_margin = (s * 0.7) as u32;
    let search_extent = (s * 1.5) as u32;

    let (y0, y1) = if tip_y < head_y as u32 {
        (
            stem_top.saturating_sub(search_extent),
            (head_y as u32).saturating_sub(head_margin),
        )
    } else {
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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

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
        assert!(result.symbols.is_empty());
        assert!(result.time_signature.is_none());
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

        let result = scan_staff(&img, &staff);
        let notes: Vec<_> = result
            .symbols
            .iter()
            .filter(|s| matches!(s, ScannedSymbol::Note { .. }))
            .collect();
        assert!(!notes.is_empty(), "Should detect a note");
    }

    #[test]
    fn test_count_holes() {
        // Create a small image with an enclosed white region (like the digit 4 or 0)
        let mut img = BinaryImage::new_blank(10, 10);
        // Draw a box outline: top/bottom rows, left/right columns
        for x in 2..8 {
            img.set(x, 2, true);
            img.set(x, 7, true);
        }
        for y in 2..8 {
            img.set(2, y, true);
            img.set(7, y, true);
        }
        // The interior (3..7, 3..7) is a white hole
        let holes = count_holes(&img, 0, 9, 0, 9);
        assert_eq!(holes, 1, "Box with hollow interior should have 1 hole");
    }

    #[test]
    fn test_valid_time_sigs() {
        assert!(is_valid_time_sig(4, 4));
        assert!(is_valid_time_sig(3, 4));
        assert!(is_valid_time_sig(6, 8));
        assert!(is_valid_time_sig(2, 2));
        assert!(!is_valid_time_sig(3, 3)); // 3 is not a valid beat_type
        assert!(!is_valid_time_sig(0, 4));
    }
}
