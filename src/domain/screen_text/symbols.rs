use std::ops::Range;

use super::{ink::Ink, letter_grid::LetterGrid};
use crate::domain::geometry::Rect;

const LEAST_INK: f32 = 0.03;
const THINNEST_STROKE: f32 = 0.3;
const BAR_WIDTH: f32 = 0.27;
const WIDEST_BRACKET: f32 = 0.65;
const FULL_BAR: f32 = 0.95;
const FULL_EDGE: f32 = 0.8;
const POINTED_EDGE: f32 = 0.3;
const WIDEST_DOT: f32 = 0.35;
const DOT_BOTTOM: Range<f32> = -0.45..0.15;
const BELOW_THE_LINE: f32 = -0.05;
const ON_THE_LINE: f32 = 0.15;
const HALFWAY_UP: Range<f32> = 0.25..0.95;
const LOWEST_BACKTICK: f32 = 0.6;
const TALLEST_BACKTICK: f32 = 0.37;
const WIDEST_BACKTICK: f32 = 0.56;

pub struct Glyphs<'a> {
    pub ink: &'a Ink,
    pub grid: LetterGrid,
    pub baseline: f32,
}

struct Outline {
    area: Rect,
    width: f32,
    above: f32,
    below: f32,
}

struct Stroke {
    thickness: f32,
    length: f32,
}

impl Stroke {
    fn is_dot(&self) -> bool {
        self.thickness <= WIDEST_DOT && self.length <= WIDEST_DOT
    }
}

impl Glyphs<'_> {
    pub fn is_written(&self, cell: i32) -> bool {
        let least = (LEAST_INK * self.grid.width.powi(2)).ceil() as usize;

        self.ink.amount_in(self.grid.core_of(cell, self.baseline)) >= least
    }

    pub fn symbol(&self, cell: i32) -> Option<char> {
        let outline = self.outline(cell, 1)?;
        let strokes = self.strokes(outline.area);
        let are_thin = strokes.iter().all(|stroke| stroke.thickness <= THINNEST_STROKE);

        match &strokes[..] {
            [_] if self.upright(&outline).is_some() => self.upright(&outline),
            [line] if are_thin && line.length >= 0.75 && outline.above <= ON_THE_LINE => Some('_'),
            [line] if are_thin && line.length >= 0.4 && HALFWAY_UP.contains(&outline.above) => Some('-'),
            [upper, lower] if are_thin && upper.length.min(lower.length) >= 0.55 && is_between(&outline) => Some('='),
            [_] if is_dot(&outline) => Some(if outline.below < -ON_THE_LINE / 2.0 { ',' } else { '.' }),
            [upper, lower] if upper.is_dot() && lower.is_dot() && is_colon(&outline) => Some(':'),
            [_] if is_backtick(&outline) => Some('`'),
            _ => None,
        }
    }

    pub fn is_slanted_backtick(&self, cell: i32) -> bool {
        self.outline(cell, 1).filter(is_backtick).is_some_and(|Outline { area, .. }| {
            let middle = |y: i32| self.ink.outline_in(Rect { top: y, bottom: y + 1, ..area }).map(Rect::center);
            let ends = middle(area.top).zip(middle(area.bottom - 1));

            ends.is_some_and(|(top, bottom)| bottom.x > top.x)
        })
    }

    pub fn is_arrow(&self, cell: i32) -> bool {
        let Some(Outline { area, width, .. }) = self.outline(cell, 2) else {
            return false;
        };

        let height = |left: i32, right: i32| self.height(Rect { left, right, ..area });
        let is_whole = (area.left..area.right).all(|x| height(x, x + 1) > 0.0);
        let Some(shaft) = self.ink.outline_in(Rect { right: area.left + area.width() / 3, ..area }) else {
            return false;
        };

        let head = (area.center().x..area.right - 1).map(|x| height(x, x + 1)).fold(0.0, f32::max);
        let point = height(area.right - 1, area.right);

        let is_level =
            shaft.height() as f32 <= THINNEST_STROKE * self.grid.width && HALFWAY_UP.contains(&self.above(shaft.top));

        width >= 1.2 && is_whole && is_level && head >= 0.45 && point <= head / 2.0
    }

    pub fn opening(&self, cell: i32) -> Option<char> {
        let outline = self.outline(cell, 1)?;
        let is_pointed = self.share(&outline, 0) <= POINTED_EDGE && self.fullest_share(&outline) >= FULL_EDGE;

        (outline.below <= BELOW_THE_LINE).then_some(if is_pointed { '{' } else { '(' })
    }

    pub fn top(&self, cell: i32) -> Option<f32> {
        self.outline(cell, 1).map(|outline| outline.above)
    }

    pub fn top_away_from_the_neighbors(&self, cell: i32) -> Option<f32> {
        let core = self.ink.outline_in(self.grid.core_of(cell, self.baseline))?;

        Some(self.above(core.top))
    }

    fn upright(&self, outline: &Outline) -> Option<char> {
        if outline.above - outline.below < 1.0 || outline.below > BELOW_THE_LINE || outline.width > WIDEST_BRACKET {
            return None;
        }

        if outline.width <= BAR_WIDTH && self.fullest_share(outline) >= FULL_BAR {
            return Some('|');
        }

        let last = outline.area.width() - 1;

        match (self.share(outline, 0) >= FULL_EDGE, self.share(outline, last) >= FULL_EDGE) {
            (true, false) => Some('['),
            (false, true) => Some(']'),
            _ => None,
        }
    }

    fn share(&self, outline: &Outline, column: i32) -> f32 {
        let left = outline.area.left + column;
        let marked = self.ink.amount_in(Rect { left, right: left + 1, ..outline.area });

        marked as f32 / outline.area.height() as f32
    }

    fn fullest_share(&self, outline: &Outline) -> f32 {
        (0..outline.area.width()).map(|column| self.share(outline, column)).fold(0.0, f32::max)
    }

    fn outline(&self, cell: i32, cells: i32) -> Option<Outline> {
        let area = self.ink.outline_in(self.grid.area(cell, cells, self.baseline))?;

        Some(Outline {
            area,
            width: area.width() as f32 / self.grid.width,
            above: self.above(area.top),
            below: self.above(area.bottom),
        })
    }

    fn above(&self, y: i32) -> f32 {
        (self.baseline - y as f32) / self.grid.width
    }

    fn height(&self, area: Rect) -> f32 {
        self.ink.outline_in(area).map_or(0.0, |outline| outline.height() as f32 / self.grid.width)
    }

    fn strokes(&self, area: Rect) -> Vec<Stroke> {
        let length = |y: i32| self.ink.outline_in(Rect { top: y, bottom: y + 1, ..area }).map_or(0, Rect::width);
        let lengths: Vec<i32> = (area.top..area.bottom).map(length).collect();
        let runs = lengths.chunk_by(|one, next| (*one > 0) == (*next > 0)).filter(|run| run[0] > 0);

        let stroke_of = |run: &[i32]| Stroke {
            thickness: run.len() as f32 / self.grid.width,
            length: run.iter().max().copied().unwrap_or(0) as f32 / self.grid.width,
        };

        runs.map(stroke_of).collect()
    }
}

fn is_dot(outline: &Outline) -> bool {
    outline.width <= WIDEST_DOT && outline.above <= WIDEST_DOT + ON_THE_LINE && DOT_BOTTOM.contains(&outline.below)
}

fn is_colon(outline: &Outline) -> bool {
    outline.width <= WIDEST_DOT && outline.above < 1.15 && outline.below.abs() <= ON_THE_LINE
}

fn is_backtick(outline: &Outline) -> bool {
    let height = outline.above - outline.below;

    outline.below >= LOWEST_BACKTICK && height <= TALLEST_BACKTICK && outline.width <= WIDEST_BACKTICK
}

fn is_between(outline: &Outline) -> bool {
    outline.above < 1.15 && outline.below > ON_THE_LINE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::image::Image;

    const WIDTH: i32 = 8;
    const BASELINE: i32 = 14;

    fn inked(marks: &[(i32, i32, i32, i32)]) -> Ink {
        let is_marked = |x: i32, y: i32| {
            marks.iter().any(|(left, top, right, bottom)| (*left..*right).contains(&x) && (*top..*bottom).contains(&y))
        };
        let pixels = (0..22).flat_map(|y| (0..4 * WIDTH).map(move |x| (x, y)));
        let bgra_pixels = pixels.map(|(x, y)| if is_marked(x, y) { 0xFF00_0000 } else { 0xFFFF_FFFF }).collect();

        Ink::of(&Image { width: 4 * WIDTH, height: 22, bgra_pixels })
    }

    fn glyphs(ink: &Ink) -> Glyphs<'_> {
        let grid = LetterGrid { width: WIDTH as f32, origin: 0.0, pitch: 24.0 };

        Glyphs { ink, grid, baseline: BASELINE as f32 }
    }

    fn symbol(marks: &[(i32, i32, i32, i32)]) -> Option<char> {
        glyphs(&inked(marks)).symbol(0)
    }

    #[test]
    fn simple_symbols_are_told_by_their_shape() {
        assert_eq!(symbol(&[(3, 2, 5, 17)]), Some('|'));
        assert_eq!(symbol(&[(2, 2, 3, 17), (2, 2, 6, 3), (2, 16, 6, 17)]), Some('['));
        assert_eq!(symbol(&[(5, 2, 6, 17), (2, 2, 6, 3), (2, 16, 6, 17)]), Some(']'));
        assert_eq!(symbol(&[(0, 15, 8, 16)]), Some('_'));
        assert_eq!(symbol(&[(1, 9, 7, 10)]), Some('-'));
        assert_eq!(symbol(&[(1, 7, 7, 8), (1, 11, 7, 12)]), Some('='));
        assert_eq!(symbol(&[(3, 12, 5, 14)]), Some('.'));
        assert_eq!(symbol(&[(3, 12, 5, 17)]), Some(','));
        assert_eq!(symbol(&[(3, 6, 5, 8), (3, 12, 5, 14)]), Some(':'));
    }

    #[test]
    fn a_short_mark_high_in_the_cell_is_a_backtick_and_a_taller_one_is_not() {
        assert_eq!(symbol(&[(3, 5, 5, 7)]), Some('`'));
        assert_eq!(symbol(&[(3, 4, 4, 9)]), None);
    }

    #[test]
    fn only_a_mark_that_leans_is_a_backtick_read_as_a_quote() {
        assert!(glyphs(&inked(&[(3, 5, 4, 6), (4, 6, 6, 7)])).is_slanted_backtick(0));
        assert!(!glyphs(&inked(&[(3, 5, 5, 7)])).is_slanted_backtick(0));
    }

    #[test]
    fn letters_and_blank_cells_are_not_symbols() {
        assert_eq!(symbol(&[]), None);
        assert_eq!(symbol(&[(3, 2, 5, 14), (1, 13, 7, 14)]), None);
        assert_eq!(symbol(&[(1, 5, 7, 14)]), None);
    }

    #[test]
    fn an_arrow_drawn_as_one_glyph_takes_two_cells() {
        let head = [(11, 7, 12, 12), (12, 8, 13, 11), (13, 9, 14, 10)];
        let arrow = [&[(1, 9, 12, 10)][..], &head].concat();
        let under_the_line = [&[(1, 15, 12, 16)][..], &head].concat();

        assert!(glyphs(&inked(&arrow)).is_arrow(0));
        assert!(!glyphs(&inked(&under_the_line)).is_arrow(0));
        assert!(!glyphs(&inked(&[(1, 9, 14, 10)])).is_arrow(0));
    }
}
