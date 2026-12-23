use super::notation::{Notation, Words, noted};
use super::{Canvas, Color, Ink, Measure, Shape, Stroke, Thickening, Tool, span::Span};
use crate::domain::geometry::{Point, Rect};

const BLOCK_PER_WIDTH: i32 = 4;
const MINIMUM_BLOCK: i32 = 4;

#[derive(Clone)]
pub struct Pixelation {
    span: Span,
    block: i32,
}

impl Pixelation {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Pixelation { span: Span::read(words)?, block: i32::read(words)? }))
    }

    pub fn new(at: Point, ink: Ink) -> Pixelation {
        Pixelation {
            span: Span::starting_at(at),
            block: (ink.width * BLOCK_PER_WIDTH).max(MINIMUM_BLOCK),
        }
    }
}

impl Shape for Pixelation {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to;

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        self.span.squared(to)
    }

    fn bounds(&self) -> Rect {
        self.span.area()
    }

    fn is_visible(&self) -> bool {
        !self.span.area().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        canvas.pixelate(self.span.area(), self.block);
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        self.bounds().inflated(slop).contains(at)
    }

    fn recolored(&self, _color: Color) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn color(&self) -> Option<Color> {
        None
    }

    fn hides(&self) -> bool {
        true
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Pixelate)
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.block / BLOCK_PER_WIDTH)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        let block = by.stroke.times(BLOCK_PER_WIDTH).stepped(self.block, by.steps);

        Box::new(Pixelation { block, ..self.clone() })
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Pixelation { span: self.span.carried(to), ..self.clone() })
    }

    fn noted(&self) -> Option<String> {
        noted("pixelate", &[&self.span, &self.block])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, drawing_of, ink, point};

    #[test]
    fn the_block_grows_with_the_thickness_and_never_vanishes() {
        let mut thick = Pixelation::new(point(30, 10), ink(5));
        thick.extend(point(10, 40));

        assert_eq!(drawing_of(&thick), vec![Drawn::Pixelated(Rect { left: 10, top: 10, right: 30, bottom: 40 }, 20)]);
        assert_eq!(Pixelation::new(point(0, 0), ink(0)).block, MINIMUM_BLOCK);
    }

    #[test]
    fn an_area_without_height_is_not_kept() {
        let mut flat = Pixelation::new(point(10, 10), ink(3));
        flat.extend(point(90, 10));

        assert!(!flat.is_visible());
    }
}
