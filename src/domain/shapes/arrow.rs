use super::{Canvas, Color, Ink, Measure, Shape, Stroke, Thickening, Tool, is_near_path, reach, span::Span, thicker};
use crate::domain::geometry::{Point, Rect, Vector};

const HEAD_LENGTH_PER_WIDTH: f32 = 2.0;
const HEAD_MINIMUM_LENGTH: f32 = 6.0;
const SHAFT_DEPTH_INTO_HEAD: f32 = 0.25;

#[derive(Clone)]
pub struct Arrow {
    span: Span,
    ink: Ink,
}

#[derive(Debug, PartialEq)]
struct Head {
    shaft_end: Vector,
    corners: [Vector; 3],
}

impl Arrow {
    pub fn new(at: Point, ink: Ink) -> Arrow {
        Arrow { span: Span::starting_at(at), ink }
    }
}

impl Arrow {
    fn margin(&self) -> i32 {
        reach(self.ink) + head_length(self.ink.width).ceil() as i32
    }
}

impl Shape for Arrow {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to;

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        self.span.angled(to)
    }

    fn bounds(&self) -> Rect {
        self.span.area().inflated(self.margin())
    }

    fn is_visible(&self) -> bool {
        self.span.has_length()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        let Some(head) = head(self.span.from.into(), self.span.to.into(), self.ink.width) else {
            return;
        };

        canvas.stroke(&[self.span.from, head.shaft_end.rounded()], self.ink);
        canvas.fill_triangle(head.corners, self.ink.color);
    }
    fn is_hit(&self, at: Point, slop: i32) -> bool {
        is_near_path(&[self.span.from, self.span.to], at, reach(self.ink) + slop)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Arrow { ink: Ink { color, ..self.ink }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.ink.color)
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Arrow)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Arrow { ink: thicker(self.ink, by), ..self.clone() })
    }

    fn ends(&self) -> Option<[Point; 2]> {
        Some(self.span.ends())
    }

    fn with_end(&self, end: usize, at: Point) -> Option<Box<dyn Shape>> {
        Some(Box::new(Arrow { span: self.span.with_end(end, at), ..self.clone() }))
    }

    fn constrained_end(&self, end: usize, to: Point) -> Point {
        self.span.angled_end(end, to)
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Arrow {
            span: self.span.carried(to.deflated(self.margin())),
            ..self.clone()
        })
    }
}

fn head_length(width: i32) -> f32 {
    width as f32 * HEAD_LENGTH_PER_WIDTH + HEAD_MINIMUM_LENGTH
}

fn head(from: Vector, to: Vector, width: i32) -> Option<Head> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);

    if length < 1.0 {
        return None;
    }

    let size = head_length(width).min(length);
    let along = Vector { x: dx / length, y: dy / length };
    let base = Vector { x: to.x - along.x * size, y: to.y - along.y * size };
    let half = size / 2.0;
    let left = Vector { x: base.x - along.y * half, y: base.y + along.x * half };
    let right = Vector { x: base.x + along.y * half, y: base.y - along.x * half };
    let depth = size * SHAFT_DEPTH_INTO_HEAD;
    let shaft_end = Vector { x: base.x + along.x * depth, y: base.y + along.y * depth };

    Some(Head { shaft_end, corners: [to, left, right] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, drawing_of, ink, point};

    #[test]
    fn the_head_grows_with_the_width_and_hides_the_end_of_the_shaft() {
        let head = head(Vector { x: 0.0, y: 0.0 }, Vector { x: 100.0, y: 0.0 }, 2).unwrap();
        let corners = [Vector { x: 100.0, y: 0.0 }, Vector { x: 90.0, y: 5.0 }, Vector { x: 90.0, y: -5.0 }];

        assert_eq!(head.corners, corners);
        assert_eq!(head.shaft_end, Vector { x: 92.5, y: 0.0 });
    }

    #[test]
    fn the_round_end_of_the_widest_shaft_stays_inside_the_head() {
        let width = 40;
        let head = head(Vector { x: 0.0, y: 0.0 }, Vector { x: 500.0, y: 0.0 }, width).unwrap();
        let [tip, left, _] = head.corners;
        let side = Vector { x: left.x - tip.x, y: left.y - tip.y };
        let to_shaft_end = Vector { x: head.shaft_end.x - tip.x, y: head.shaft_end.y - tip.y };
        let distance_to_side = (side.x * to_shaft_end.y - side.y * to_shaft_end.x).abs() / side.x.hypot(side.y);

        assert!(distance_to_side >= width as f32 / 2.0);
    }

    #[test]
    fn an_arrow_without_length_draws_nothing() {
        let arrow = Arrow::new(point(5, 5), ink(2));

        assert!(!arrow.is_visible());
        assert!(drawing_of(&arrow).is_empty());
    }

    #[test]
    fn an_arrow_draws_its_shaft_then_its_head() {
        let mut arrow = Arrow::new(point(0, 0), ink(2));
        arrow.extend(point(100, 0));
        let drawn = drawing_of(&arrow);

        assert_eq!(drawn[0], Drawn::Stroke(vec![point(0, 0), point(93, 0)], ink(2)));
        assert!(matches!(drawn[1], Drawn::Triangle(_, color) if color == ink(2).color));
    }
}
