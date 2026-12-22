use super::notation::{Notation, Words, noted};
use super::{Canvas, Color, Measure, Shape, Stroke, Thickening, Tool, is_near_path, span::Span};
use crate::domain::geometry::{Point, Rect};

#[derive(Clone)]
pub struct Spotlight {
    span: Span,
}

impl Spotlight {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Spotlight { span: Span::read(words)? }))
    }

    pub fn new(at: Point) -> Spotlight {
        Spotlight { span: Span::starting_at(at) }
    }
}

impl Shape for Spotlight {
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

    fn draw(&self, _canvas: &mut dyn Canvas) {}

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        let [top_left, top_right, bottom_right, bottom_left] = self.span.area().corners();
        let outline = [top_left, top_right, bottom_right, bottom_left, top_left];

        is_near_path(&outline, at, slop)
    }

    fn recolored(&self, _color: Color) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn color(&self) -> Option<Color> {
        None
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Spotlight)
    }

    fn thickened(&self, _by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Spotlight { span: self.span.carried(to) })
    }

    fn spotlit(&self) -> Option<Rect> {
        Some(self.span.area())
    }

    fn noted(&self) -> Option<String> {
        noted("spotlight", &[&self.span])
    }
}

pub fn unlit<'a>(area: Rect, shapes: impl Iterator<Item = &'a (dyn Shape + 'static)>) -> Vec<Rect> {
    let lit: Vec<Rect> = shapes.filter_map(Shape::spotlit).collect();

    if lit.is_empty() {
        return Vec::new();
    }

    area.without(&lit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{drawing_of, point};

    fn spotlight() -> Spotlight {
        let mut spotlight = Spotlight::new(point(10, 10));
        spotlight.extend(point(110, 60));

        spotlight
    }

    #[test]
    fn a_spotlight_lights_its_area_and_draws_nothing_over_it() {
        let spotlight = spotlight();

        assert_eq!(spotlight.spotlit(), Some(Rect { left: 10, top: 10, right: 110, bottom: 60 }));
        assert!(drawing_of(&spotlight).is_empty());
    }

    #[test]
    fn a_spotlight_is_picked_by_its_edge_so_shapes_can_be_drawn_inside_it() {
        let spotlight = spotlight();

        assert!(spotlight.is_hit(point(60, 11), 2));
        assert!(!spotlight.is_hit(point(60, 35), 2));
    }
}
