use super::{Canvas, Color, Ink, Measure, Shape, Stroke, Thickening, Tool, is_near_path, reach};
use crate::domain::geometry::{Point, Rect};

const PEN_WIDTH_FACTOR: i32 = 1;
const MARKER_WIDTH_FACTOR: i32 = 4;
const MARKER_OPACITY: u8 = 0x66;

#[derive(Clone)]
pub struct Freehand {
    points: Vec<Point>,
    ink: Ink,
    widening: i32,
    stroke: Stroke,
}

impl Freehand {
    pub fn pen(at: Point, ink: Ink) -> Freehand {
        Freehand {
            points: vec![at, at],
            ink,
            widening: PEN_WIDTH_FACTOR,
            stroke: Stroke::Pen,
        }
    }

    pub fn marker(at: Point, ink: Ink) -> Freehand {
        let ink = Ink {
            width: ink.width * MARKER_WIDTH_FACTOR,
            opacity: MARKER_OPACITY,
            ..ink
        };

        Freehand {
            points: vec![at, at],
            ink,
            widening: MARKER_WIDTH_FACTOR,
            stroke: Stroke::Marker,
        }
    }

    fn last_point(&self) -> Point {
        self.points[self.points.len() - 1]
    }
}

impl Shape for Freehand {
    fn extend(&mut self, to: Point) -> Rect {
        let last = self.last_point();

        if to != last {
            self.points.push(to);
        }

        Rect::spanning(last, to).inflated(reach(self.ink))
    }

    fn bounds(&self) -> Rect {
        Rect::around(&self.points).inflated(reach(self.ink))
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        canvas.stroke(&self.points, self.ink);
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        is_near_path(&self.points, at, reach(self.ink) + slop)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Freehand { ink: Ink { color, ..self.ink }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.ink.color)
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(self.stroke)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        let width = by.stroke.times(self.widening).stepped(self.ink.width, by.steps);

        Box::new(Freehand { ink: Ink { width, ..self.ink }, ..self.clone() })
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        let (area, onto) = (Rect::around(&self.points), to.deflated(reach(self.ink)));
        let points = self.points.iter().map(|point| area.carry(*point, onto)).collect();

        Box::new(Freehand { points, ..self.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, drawing_of, ink, point};

    #[test]
    fn a_stroke_repaints_only_its_newest_segment() {
        let mut pen = Freehand::pen(point(10, 10), ink(4));
        pen.extend(point(500, 10));
        let repainted = pen.extend(point(510, 20));

        assert_eq!(repainted, Rect { left: 500, top: 10, right: 510, bottom: 20 }.inflated(4));
        assert_eq!(pen.bounds(), Rect { left: 10, top: 10, right: 510, bottom: 20 }.inflated(4));
    }

    #[test]
    fn a_marker_is_wide_and_see_through() {
        let marker = Freehand::marker(point(0, 0), ink(3));
        let expected = Ink { width: 12, opacity: MARKER_OPACITY, ..ink(3) };

        assert_eq!(drawing_of(&marker), vec![Drawn::Stroke(vec![point(0, 0), point(0, 0)], expected)]);
    }
}
