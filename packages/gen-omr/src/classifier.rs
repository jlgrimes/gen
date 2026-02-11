use crate::segments::Component;
use crate::staff::StaffGroup;

/// Classification of a detected component.
#[derive(Debug, Clone, PartialEq)]
pub enum SymbolKind {
    /// Filled (black) note head.
    FilledNoteHead,
    /// Hollow (open) note head (half note or whole note).
    HollowNoteHead,
    /// Whole note (no stem).
    WholeNote,
    /// Vertical stem.
    Stem,
    /// Horizontal beam connecting stems.
    Beam,
    /// Barline (vertical line spanning full staff).
    Barline,
    /// Augmentation dot.
    Dot,
    /// Quarter rest.
    QuarterRest,
    /// Clef symbol (at start of staff).
    Clef,
    /// Unknown / unclassified.
    Unknown,
}

/// A classified symbol with its component data.
#[derive(Debug, Clone)]
pub struct ClassifiedSymbol {
    pub kind: SymbolKind,
    pub component: Component,
}

/// Classify connected components into musical symbols based on their
/// shape properties relative to staff_space.
pub fn classify_components(
    components: &[Component],
    staff: &StaffGroup,
) -> Vec<ClassifiedSymbol> {
    let s = staff.staff_space;

    components
        .iter()
        .map(|comp| {
            let kind = classify_single(comp, s, staff);
            ClassifiedSymbol {
                kind,
                component: comp.clone(),
            }
        })
        .collect()
}

fn classify_single(comp: &Component, s: f64, staff: &StaffGroup) -> SymbolKind {
    let w = comp.width() as f64;
    let h = comp.height() as f64;
    let fill = comp.fill_ratio();
    let aspect = comp.aspect_ratio();

    // Dot: very small, roughly square, high fill
    if w < s * 0.5 && h < s * 0.5 && w > s * 0.1 && h > s * 0.1 && fill > 0.4 {
        return SymbolKind::Dot;
    }

    // Barline: very tall and thin, spans most of staff height
    let staff_height = staff.bottom_y - staff.top_y;
    if w < s * 0.4 && h > staff_height * 0.7 && fill > 0.5 {
        return SymbolKind::Barline;
    }

    // Stem: thin and tall (but not as tall as barline)
    if w < s * 0.4 && h > s * 2.0 && fill > 0.5 && h < staff_height * 0.9 {
        return SymbolKind::Stem;
    }

    // Beam: wide and short
    if w > s * 1.2 && h < s * 0.8 && h > s * 0.1 && fill > 0.5 && aspect > 2.0 {
        return SymbolKind::Beam;
    }

    // Clef: tall, at the left edge of staff, medium fill
    if h > s * 3.0 && comp.center_x() < (staff.x_start as f64 + s * 3.0) && fill > 0.15 && fill < 0.6 {
        return SymbolKind::Clef;
    }

    // Quarter rest: moderate width, tall (2-3 staff spaces), low fill (zigzag)
    if w > s * 0.2 && w < s * 1.0 && h > s * 1.5 && h < s * 4.0 && fill > 0.2 && fill < 0.55 {
        // Check if it's roughly centered on the staff (between lines 2 and 4)
        let cy = comp.center_y();
        if cy > staff.top_y && cy < staff.bottom_y {
            return SymbolKind::QuarterRest;
        }
    }

    // Note heads: roughly elliptical, height about 1 staff space
    let is_note_height = h > s * 0.4 && h < s * 1.5;
    let is_note_width = w > s * 0.5 && w < s * 2.2;

    if is_note_height && is_note_width {
        if fill > 0.5 {
            return SymbolKind::FilledNoteHead;
        } else if fill > 0.15 {
            // Could be hollow or whole note
            // Whole notes tend to be wider and have no stem nearby
            if w > s * 1.3 {
                return SymbolKind::WholeNote;
            }
            return SymbolKind::HollowNoteHead;
        }
    }

    SymbolKind::Unknown
}

/// Merge stems with nearby note heads to determine composite note events.
/// Returns pairs of (note_head_index, stem_index) in the classified symbols list.
pub fn merge_stems_with_heads(symbols: &[ClassifiedSymbol], staff_space: f64) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let merge_dist = staff_space * 0.8;

    let heads: Vec<(usize, &ClassifiedSymbol)> = symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.kind, SymbolKind::FilledNoteHead | SymbolKind::HollowNoteHead))
        .collect();

    let stems: Vec<(usize, &ClassifiedSymbol)> = symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == SymbolKind::Stem)
        .collect();

    for &(hi, head) in &heads {
        let hcx = head.component.center_x();

        // Find closest stem
        let mut best_stem: Option<usize> = None;
        let mut best_dist = f64::MAX;

        for &(si, stem) in &stems {
            let scx = stem.component.center_x();

            // Stem should be close horizontally and overlapping or adjacent vertically
            let dx = (hcx - scx).abs();
            if dx > merge_dist {
                continue;
            }

            // Stem should be above or below the head
            let head_top = head.component.bbox.1 as f64;
            let head_bottom = head.component.bbox.3 as f64;
            let stem_top = stem.component.bbox.1 as f64;
            let stem_bottom = stem.component.bbox.3 as f64;

            let vertically_connected =
                stem_top <= head_bottom + 2.0 && stem_bottom >= head_top - 2.0;

            if vertically_connected && dx < best_dist {
                best_dist = dx;
                best_stem = Some(si);
            }
        }

        if let Some(si) = best_stem {
            pairs.push((hi, si));
        }
    }

    pairs
}

/// Count beams connected to a stem.
pub fn count_beams_for_stem(stem_idx: usize, symbols: &[ClassifiedSymbol], staff_space: f64) -> u32 {
    let stem = &symbols[stem_idx];
    let scx = stem.component.center_x();
    let stem_top = stem.component.bbox.1 as f64;
    let stem_bottom = stem.component.bbox.3 as f64;

    let mut beam_count = 0u32;

    for sym in symbols {
        if sym.kind != SymbolKind::Beam {
            continue;
        }

        let bcy = sym.component.center_y();

        // Beam should overlap horizontally with the stem
        let beam_left = sym.component.bbox.0 as f64;
        let beam_right = sym.component.bbox.2 as f64;

        if scx >= beam_left - staff_space * 0.3 && scx <= beam_right + staff_space * 0.3 {
            // Beam should be near the tip of the stem
            if bcy >= stem_top - staff_space * 0.5 && bcy <= stem_bottom + staff_space * 0.5 {
                beam_count += 1;
            }
        }
    }

    beam_count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_comp(min_x: u32, min_y: u32, max_x: u32, max_y: u32, pixels: u32) -> Component {
        Component {
            id: 0,
            bbox: (min_x, min_y, max_x, max_y),
            pixel_count: pixels,
        }
    }

    #[test]
    fn test_classify_filled_head() {
        let s = 10.0;
        let staff = StaffGroup {
            lines: vec![],
            staff_space: s,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 200,
        };

        // Roughly 10x8, 60 pixels = fill ratio ~0.75 => filled head
        let comp = make_comp(50, 30, 59, 37, 60);
        let kind = classify_single(&comp, s, &staff);
        assert_eq!(kind, SymbolKind::FilledNoteHead);
    }

    #[test]
    fn test_classify_barline() {
        let s = 10.0;
        let staff = StaffGroup {
            lines: vec![],
            staff_space: s,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 200,
        };

        // Thin and tall, spanning most of staff
        let comp = make_comp(100, 18, 102, 62, 130);
        let kind = classify_single(&comp, s, &staff);
        assert_eq!(kind, SymbolKind::Barline);
    }

    #[test]
    fn test_classify_dot() {
        let s = 10.0;
        let staff = StaffGroup {
            lines: vec![],
            staff_space: s,
            top_y: 20.0,
            bottom_y: 60.0,
            x_start: 0,
            x_end: 200,
        };

        // Small square, high fill
        let comp = make_comp(70, 35, 73, 38, 12);
        let kind = classify_single(&comp, s, &staff);
        assert_eq!(kind, SymbolKind::Dot);
    }
}
