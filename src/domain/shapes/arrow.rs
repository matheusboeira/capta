use super::notation::{Notation, Words, noted};
use super::{
    Canvas, Color, Extra, Extras, Ink, Measure, Shape, Stroke, Thickening, Tool, is_near_path, reach, span::Span,
    thicker,
};
use crate::domain::geometry::{Point, Rect, Vector};

const HEAD_LENGTH_PER_WIDTH: f32 = 2.0;
const HEAD_MINIMUM_LENGTH: f32 = 6.0;
const SHAFT_DEPTH_INTO_HEAD: f32 = 0.25;
const CURVE_SEGMENTS: u16 = 32;
const BEND_HANDLE: usize = 2;
const HALF: f32 = 0.5;
const HEADS_SHARING_THE_LENGTH: [f32; 2] = [1.0, 2.0];

#[derive(Clone)]
pub struct Arrow {
    span: Span,
    bend: Point,
    ink: Ink,
    extras: Extras,
}

#[derive(Debug, PartialEq)]
struct Head {
    shaft_end: Vector,
    corners: [Vector; 3],
}

impl Arrow {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Arrow {
            span: Span::read(words)?,
            bend: Point::read(words)?,
            ink: Ink::read(words)?,
            extras: Extras::read(words)?,
        }))
    }

    pub fn new(at: Point, ink: Ink) -> Arrow {
        Arrow {
            span: Span::starting_at(at),
            bend: Point::default(),
            ink,
            extras: Extras::default(),
        }
    }

    fn margin(&self) -> i32 {
        reach(self.ink) + head_length(self.ink.width).ceil() as i32
    }

    fn is_bent(&self) -> bool {
        self.bend != Point::default()
    }

    fn through(&self) -> Point {
        middle(self.span).translated(self.bend)
    }

    fn control(&self) -> Vector {
        let [through, from, to] = [self.through(), self.span.from, self.span.to].map(Vector::from);

        Vector {
            x: 2.0 * through.x - (from.x + to.x) * HALF,
            y: 2.0 * through.y - (from.y + to.y) * HALF,
        }
    }

    fn area(&self) -> Rect {
        Rect::around(&[self.span.from, self.span.to, self.control().rounded()])
    }

    fn path(&self) -> Vec<Vector> {
        let (from, to) = (Vector::from(self.span.from), Vector::from(self.span.to));

        if !self.is_bent() {
            return vec![from, to];
        }

        let control = self.control();
        let steps = 0..=CURVE_SEGMENTS;

        steps.map(|step| on_curve([from, control, to], f32::from(step) / f32::from(CURVE_SEGMENTS))).collect()
    }

    fn heads(&self) -> Vec<Head> {
        let (from, to) = (Vector::from(self.span.from), Vector::from(self.span.to));
        let bent_aims = [self.control(), self.control()];
        let [toward_end, toward_start] = if self.is_bent() { bent_aims } else { [from, to] };
        let has_two = self.extras.has(Extra::TwoHeads);
        let room = distance(from, to) / HEADS_SHARING_THE_LENGTH[usize::from(has_two)];
        let end = head(toward_end, to, self.ink.width, room);
        let start = head(toward_start, from, self.ink.width, room).filter(|_| has_two);

        end.into_iter().chain(start).collect()
    }

    fn with_span(&self, span: Span) -> Arrow {
        Arrow { span, ..self.clone() }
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
        self.area().inflated(self.margin())
    }

    fn is_visible(&self) -> bool {
        self.span.has_length()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        let heads = self.heads();

        if heads.is_empty() {
            return;
        }

        let shaft = heads.iter().fold(self.path(), trimmed);
        let points: Vec<Point> = shaft.into_iter().map(Vector::rounded).collect();
        canvas.stroke(&points, self.ink);
        heads.iter().for_each(|head| canvas.fill_triangle(head.corners, self.ink.color));
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        let points: Vec<Point> = self.path().into_iter().map(Vector::rounded).collect();

        is_near_path(&points, at, reach(self.ink) + slop)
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

    fn thickness(&self) -> Option<i32> {
        Some(self.ink.width)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Arrow { ink: thicker(self.ink, by), ..self.clone() })
    }

    fn ends(&self) -> Option<Vec<Point>> {
        Some(vec![self.span.from, self.span.to, self.through()])
    }

    fn with_end(&self, end: usize, at: Point) -> Option<Box<dyn Shape>> {
        if end == BEND_HANDLE {
            return Some(Box::new(Arrow { bend: offset(middle(self.span), at), ..self.clone() }));
        }

        Some(Box::new(self.with_span(self.span.with_end(end, at))))
    }

    fn constrained_end(&self, end: usize, to: Point) -> Point {
        if end == BEND_HANDLE {
            return middle(self.span);
        }

        self.span.angled_end(end, to)
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        let (area, onto) = (self.area(), to.deflated(self.margin()));
        let span = Span {
            from: area.carry(self.span.from, onto),
            to: area.carry(self.span.to, onto),
        };

        if !self.is_bent() {
            return Box::new(self.with_span(span));
        }

        let (control, center) = (area.carry(self.control().rounded(), onto), middle(span));
        let through = Point { x: (control.x + center.x) / 2, y: (control.y + center.y) / 2 };

        Box::new(Arrow { span, bend: offset(center, through), ..self.clone() })
    }

    fn extras(&self) -> Option<Extras> {
        Some(self.extras)
    }

    fn with_extras(&self, extras: Extras) -> Option<Box<dyn Shape>> {
        Some(Box::new(Arrow { extras, ..self.clone() }))
    }

    fn noted(&self) -> Option<String> {
        noted("arrow", &[&self.span, &self.bend, &self.ink, &self.extras])
    }
}

fn middle(span: Span) -> Point {
    Point {
        x: (span.from.x + span.to.x) / 2,
        y: (span.from.y + span.to.y) / 2,
    }
}

fn offset(from: Point, to: Point) -> Point {
    Point { x: to.x - from.x, y: to.y - from.y }
}

fn on_curve([from, control, to]: [Vector; 3], along: f32) -> Vector {
    let rest = 1.0 - along;
    let weights = [rest * rest, 2.0 * rest * along, along * along];

    Vector {
        x: weights[0] * from.x + weights[1] * control.x + weights[2] * to.x,
        y: weights[0] * from.y + weights[1] * control.y + weights[2] * to.y,
    }
}

fn trimmed(path: Vec<Vector>, head: &Head) -> Vec<Vector> {
    let tip = head.corners[0];

    if path.last() == Some(&tip) {
        return trimmed_at_the_end(path, head);
    }

    let reversed: Vec<Vector> = path.into_iter().rev().collect();

    trimmed_at_the_end(reversed, head).into_iter().rev().collect()
}

fn trimmed_at_the_end(path: Vec<Vector>, head: &Head) -> Vec<Vector> {
    let tip = head.corners[0];
    let inside_the_head = distance(tip, head.shaft_end);
    let kept = path.iter().rposition(|point| distance(*point, tip) > inside_the_head).map_or(0, |last| last + 1);

    path.into_iter().take(kept).chain([head.shaft_end]).collect()
}

fn distance(one: Vector, other: Vector) -> f32 {
    (one.x - other.x).hypot(one.y - other.y)
}

fn head_length(width: i32) -> f32 {
    width as f32 * HEAD_LENGTH_PER_WIDTH + HEAD_MINIMUM_LENGTH
}

fn head(from: Vector, to: Vector, width: i32, room: f32) -> Option<Head> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);

    if length < 1.0 {
        return None;
    }

    let size = head_length(width).min(room);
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
    use crate::domain::shapes::tests::{Drawn, drawing_of, ink, no_measure, point};

    fn arrow(from: Point, to: Point) -> Arrow {
        let mut arrow = Arrow::new(from, ink(2));
        arrow.extend(to);

        arrow
    }

    fn bent() -> Box<dyn Shape> {
        arrow(point(0, 0), point(100, 0)).with_end(BEND_HANDLE, point(50, -40)).unwrap()
    }

    fn with_two_heads(arrow: &Arrow) -> Box<dyn Shape> {
        arrow.with_extras(Extras::default().toggled(Extra::TwoHeads)).unwrap()
    }

    #[test]
    fn the_head_grows_with_the_width_and_hides_the_end_of_the_shaft() {
        let head = head(Vector { x: 0.0, y: 0.0 }, Vector { x: 100.0, y: 0.0 }, 2, 100.0).unwrap();
        let corners = [Vector { x: 100.0, y: 0.0 }, Vector { x: 90.0, y: 5.0 }, Vector { x: 90.0, y: -5.0 }];

        assert_eq!(head.corners, corners);
        assert_eq!(head.shaft_end, Vector { x: 92.5, y: 0.0 });
    }

    #[test]
    fn the_round_end_of_the_widest_shaft_stays_inside_the_head() {
        let width = 40;
        let head = head(Vector { x: 0.0, y: 0.0 }, Vector { x: 500.0, y: 0.0 }, width, 500.0).unwrap();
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
        let drawn = drawing_of(&arrow(point(0, 0), point(100, 0)));

        assert_eq!(drawn[0], Drawn::Stroke(vec![point(0, 0), point(93, 0)], ink(2)));
        assert!(matches!(drawn[1], Drawn::Triangle(_, color) if color == ink(2).color));
    }

    #[test]
    fn with_two_heads_the_shaft_stops_short_of_both_tips() {
        let drawn = drawing_of(with_two_heads(&arrow(point(0, 0), point(100, 0))).as_ref());

        assert_eq!(drawn[0], Drawn::Stroke(vec![point(8, 0), point(93, 0)], ink(2)));
        assert_eq!(drawn.iter().filter(|drawn| matches!(drawn, Drawn::Triangle(..))).count(), 2);
    }

    #[test]
    fn two_heads_on_a_short_arrow_share_its_length() {
        let drawn = drawing_of(with_two_heads(&arrow(point(0, 0), point(12, 0))).as_ref());

        let bases: Vec<f32> = drawn
            .into_iter()
            .filter_map(|drawn| match drawn {
                Drawn::Triangle([_, left, _], _) => Some(left.x),
                _ => None,
            })
            .collect();

        assert_eq!(bases, vec![6.0, 6.0]);
    }

    #[test]
    fn the_middle_handle_bends_the_arrow_through_it() {
        let bent = bent();

        assert_eq!(bent.ends(), Some(vec![point(0, 0), point(100, 0), point(50, -40)]));
        assert!(bent.is_hit(point(50, -40), 1));
        assert!(!bent.is_hit(point(50, 0), 1));
        assert!(bent.bounds().contains(point(50, -79)));
    }

    #[test]
    fn a_bent_arrow_points_its_head_along_the_curve() {
        let drawn = drawing_of(bent().as_ref());
        let Some(Drawn::Triangle([tip, left, right], _)) = drawn.last() else { panic!("a head") };
        let base = Vector { x: (left.x + right.x) / 2.0, y: (left.y + right.y) / 2.0 };

        assert_eq!(*tip, Vector { x: 100.0, y: 0.0 });
        assert!(base.x < tip.x && base.y < tip.y);
    }

    #[test]
    fn shift_on_the_middle_handle_straightens_the_arrow_again() {
        assert_eq!(bent().constrained_end(BEND_HANDLE, point(70, -60)), point(50, 0));
    }

    #[test]
    fn moving_a_bent_arrow_keeps_its_bend() {
        let bent = bent();
        let moved = bent.reshaped(bent.bounds().translated(point(10, 20)), &no_measure);

        assert_eq!(moved.ends(), Some(vec![point(10, 20), point(110, 20), point(60, -20)]));
    }
}
