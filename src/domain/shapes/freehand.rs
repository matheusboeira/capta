use std::f32::consts::FRAC_1_SQRT_2;

use super::notation::{Notation, Words, noted};
use super::{
    ANTIALIAS_MARGIN, Canvas, Color, Extra, Extras, Ink, Measure, Shape, Span, Stroke, Thickening, Tool, is_near_path,
    reach,
};
use crate::domain::geometry::{Point, Rect};

const MARKER_WIDTH_FACTOR: i32 = 4;
const MARKER_OPACITY: u8 = 0x66;
const STRAIGHT_POINTS: usize = 2;

const PEN: Nib = Nib {
    stroke: Stroke::Pen,
    widening: 1,
    trace: |canvas, points, ink| canvas.stroke(points, ink),
    reach,
    has_ends: false,
};

const MARKER: Nib = Nib {
    stroke: Stroke::Marker,
    widening: MARKER_WIDTH_FACTOR,
    trace: |canvas, points, ink| canvas.highlight(points, ink),
    reach,
    has_ends: true,
};

const SQUARE_MARKER: Nib = Nib {
    trace: |canvas, points, ink| canvas.highlight_square(points, ink),
    reach: square_end_reach,
    ..MARKER
};

const MARKERS: [Nib; 2] = [MARKER, SQUARE_MARKER];

#[derive(Clone, Copy)]
struct Nib {
    stroke: Stroke,
    widening: i32,
    trace: fn(&mut dyn Canvas, &[Point], Ink),
    reach: fn(Ink) -> i32,
    has_ends: bool,
}

#[derive(Clone)]
pub struct Freehand {
    points: Vec<Point>,
    ink: Ink,
    nib: Nib,
    extras: Extras,
}

impl Freehand {
    pub fn read(stroke: Stroke, words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        let points = Vec::<Point>::read(words).filter(|points| points.len() >= STRAIGHT_POINTS)?;
        let (ink, extras) = (Ink::read(words)?, Extras::read(words)?);
        let nib = [PEN, MARKERS[usize::from(extras.has(Extra::SquareEnds))]][usize::from(stroke == Stroke::Marker)];

        Some(Box::new(Freehand { points, ink, nib, extras }))
    }

    pub fn pen(at: Point, ink: Ink) -> Freehand {
        Freehand { points: vec![at, at], ink, nib: PEN, extras: Extras::NONE }
    }

    pub fn marker(at: Point, ink: Ink) -> Freehand {
        let ink = Ink {
            width: ink.width * MARKER_WIDTH_FACTOR,
            opacity: MARKER_OPACITY,
            ..ink
        };

        Freehand { points: vec![at, at], ink, nib: MARKER, extras: Extras::NONE }
    }

    fn last_point(&self) -> Point {
        self.points[self.points.len() - 1]
    }

    fn reach(&self) -> i32 {
        (self.nib.reach)(self.ink)
    }
}

impl Shape for Freehand {
    fn extend(&mut self, to: Point) -> Rect {
        let last = self.last_point();

        if to != last {
            self.points.push(to);
        }

        Rect::spanning(last, to).inflated(self.reach())
    }

    fn extend_straight(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        let start = self.points[0];
        self.points = vec![start, Span::starting_at(start).angled(to)];

        before.union(self.bounds())
    }

    fn guide(&self) -> Option<Span> {
        let [from, to] = <[Point; STRAIGHT_POINTS]>::try_from(self.points.as_slice()).ok()?;

        Some(Span { from, to })
    }

    fn bounds(&self) -> Rect {
        Rect::around(&self.points).inflated(self.reach())
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        (self.nib.trace)(canvas, &self.points, self.ink);
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        is_near_path(&self.points, at, self.reach() + slop)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Freehand { ink: Ink { color, ..self.ink }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.ink.color)
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(self.nib.stroke)
    }

    fn extras(&self) -> Option<Extras> {
        self.nib.has_ends.then_some(self.extras)
    }

    fn with_extras(&self, extras: Extras) -> Option<Box<dyn Shape>> {
        let nib = self.nib.has_ends.then_some(MARKERS[usize::from(extras.has(Extra::SquareEnds))])?;

        Some(Box::new(Freehand { nib, extras, ..self.clone() }))
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.ink.width / self.nib.widening)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        let width = by.stroke.times(self.nib.widening).stepped(self.ink.width, by.steps);

        Box::new(Freehand { ink: Ink { width, ..self.ink }, ..self.clone() })
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        let (area, onto) = (Rect::around(&self.points), to.deflated(self.reach()));
        let points = self.points.iter().map(|point| area.carry(*point, onto)).collect();

        Box::new(Freehand { points, ..self.clone() })
    }

    fn noted(&self) -> Option<String> {
        let name = ["pen", "marker"][usize::from(self.nib.stroke == Stroke::Marker)];

        noted(name, &[&self.points, &self.ink, &self.extras])
    }
}

fn square_end_reach(ink: Ink) -> i32 {
    (ink.width as f32 * FRAC_1_SQRT_2).ceil() as i32 + ANTIALIAS_MARGIN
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

        assert_eq!(drawing_of(&marker), vec![Drawn::Highlight(vec![point(0, 0), point(0, 0)], expected)]);
    }

    #[test]
    fn a_marker_has_round_ends_until_square_ends_are_chosen_and_a_pen_takes_no_ends() {
        let marker = Freehand::marker(point(0, 0), ink(3));
        let square = marker.with_extras(Extras::NONE.toggled(Extra::SquareEnds)).unwrap();
        let round_again = square.with_extras(Extras::NONE).unwrap();

        assert!(matches!(drawing_of(square.as_ref())[..], [Drawn::SquareHighlight(..)]));
        assert!(matches!(drawing_of(round_again.as_ref())[..], [Drawn::Highlight(..)]));
        assert_eq!(marker.extras(), Some(Extras::NONE));
        assert!(Freehand::pen(point(0, 0), ink(3)).with_extras(Extras::NONE).is_none());
    }

    #[test]
    fn a_straightened_stroke_runs_from_where_it_started_on_the_nearest_eighth_of_a_turn() {
        let mut pen = Freehand::pen(point(10, 10), ink(4));
        pen.extend(point(40, 30));
        pen.extend(point(80, 15));
        pen.extend_straight(point(110, 20));

        assert_eq!(drawing_of(&pen), vec![Drawn::Stroke(vec![point(10, 10), point(110, 10)], ink(4))]);
        assert_eq!(pen.guide(), Some(Span { from: point(10, 10), to: point(110, 10) }));
    }

    #[test]
    fn letting_go_of_the_straight_line_carries_on_by_hand_from_its_end() {
        let mut marker = Freehand::marker(point(0, 0), ink(3));
        marker.extend_straight(point(100, 104));
        marker.extend(point(130, 90));

        let [Drawn::Highlight(points, _)] = &drawing_of(&marker)[..] else { panic!("one highlight") };

        assert_eq!(marker.guide(), None);
        assert_eq!(points, &vec![point(0, 0), point(102, 102), point(130, 90)]);
    }

    #[test]
    fn straightening_repaints_the_hand_drawn_part_it_replaces() {
        let mut pen = Freehand::pen(point(10, 10), ink(4));
        pen.extend(point(10, 200));
        let repainted = pen.extend_straight(point(200, 12));

        assert!(repainted.contains(point(10, 200)));
        assert!(repainted.contains(point(200, 10)));
    }

    #[test]
    fn the_square_ends_of_a_marker_stay_inside_its_bounds_on_a_diagonal() {
        let square = Freehand::marker(point(100, 100), ink(10)).with_extras(Extras::NONE.toggled(Extra::SquareEnds));
        let mut marker = square.unwrap();
        marker.extend_straight(point(200, 0));
        let corner_reach = (40.0 * FRAC_1_SQRT_2).round() as i32;

        assert!(marker.bounds().contains(point(200 + corner_reach, 0)));
        assert!(marker.bounds().contains(point(200, -corner_reach)));
    }
}
