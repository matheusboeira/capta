use super::notation::{Notation, Words, noted};
use super::{Canvas, Color, Ink, Measure, Shape, Stroke, Thickening, Tool, is_near_path, reach, span::Span, thicker};
use crate::domain::geometry::{Point, Rect};

#[derive(Clone)]
pub struct Line {
    span: Span,
    ink: Ink,
}

impl Line {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Line { span: Span::read(words)?, ink: Ink::read(words)? }))
    }

    pub fn new(at: Point, ink: Ink) -> Line {
        Line { span: Span::starting_at(at), ink }
    }
}

impl Shape for Line {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to;

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        self.span.angled(to)
    }

    fn bounds(&self) -> Rect {
        self.span.area().inflated(reach(self.ink))
    }

    fn is_visible(&self) -> bool {
        self.span.has_length()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        canvas.stroke(&[self.span.from, self.span.to], self.ink);
    }
    fn is_hit(&self, at: Point, slop: i32) -> bool {
        is_near_path(&[self.span.from, self.span.to], at, reach(self.ink) + slop)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Line { ink: Ink { color, ..self.ink }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.ink.color)
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Line)
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.ink.width)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Line { ink: thicker(self.ink, by), ..self.clone() })
    }

    fn ends(&self) -> Option<Vec<Point>> {
        Some(self.span.ends().to_vec())
    }

    fn with_end(&self, end: usize, at: Point) -> Option<Box<dyn Shape>> {
        Some(Box::new(Line { span: self.span.with_end(end, at), ..self.clone() }))
    }

    fn constrained_end(&self, end: usize, to: Point) -> Point {
        self.span.angled_end(end, to)
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Line {
            span: self.span.carried(to.deflated(reach(self.ink))),
            ..self.clone()
        })
    }

    fn noted(&self) -> Option<String> {
        noted("line", &[&self.span, &self.ink])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{ink, point};

    #[test]
    fn a_line_repaints_where_it_was_and_where_it_is() {
        let mut line = Line::new(point(0, 0), ink(2));
        line.extend(point(100, 0));
        let repainted = line.extend(point(0, 100));

        assert_eq!(repainted, Rect { left: 0, top: 0, right: 100, bottom: 100 }.inflated(3));
    }

    #[test]
    fn a_line_without_length_is_not_kept() {
        assert!(!Line::new(point(3, 3), ink(2)).is_visible());
    }
}
