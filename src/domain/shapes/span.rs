use std::f32::consts::FRAC_PI_4;

use crate::domain::geometry::{Point, Rect};

const SNAP_ANGLE: f32 = FRAC_PI_4;
const HALF_TURN_DEGREES: i32 = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: Point,
    pub to: Point,
}

impl Span {
    pub fn starting_at(at: Point) -> Span {
        Span { from: at, to: at }
    }

    pub fn has_length(self) -> bool {
        self.from != self.to
    }

    pub fn area(self) -> Rect {
        Rect::spanning(self.from, self.to)
    }

    pub fn ends(self) -> [Point; 2] {
        [self.from, self.to]
    }

    pub fn with_end(self, end: usize, at: Point) -> Span {
        let mut ends = self.ends();

        if let Some(point) = ends.get_mut(end) {
            *point = at;
        }

        Span { from: ends[0], to: ends[1] }
    }

    pub fn angled_end(self, end: usize, to: Point) -> Point {
        let opposite = self.ends()[usize::from(end == 0)];

        Span::starting_at(opposite).angled(to)
    }

    pub fn squared(self, to: Point) -> Point {
        let (width, height) = (to.x - self.from.x, to.y - self.from.y);
        let side = width.abs().max(height.abs());

        Point {
            x: self.from.x + side * direction(width),
            y: self.from.y + side * direction(height),
        }
    }

    pub fn angled(self, to: Point) -> Point {
        let (across, down) = ((to.x - self.from.x) as f32, (to.y - self.from.y) as f32);
        let angle = (down.atan2(across) / SNAP_ANGLE).round() * SNAP_ANGLE;
        let length = across * angle.cos() + down * angle.sin();

        Point {
            x: self.from.x + (length * angle.cos()).round() as i32,
            y: self.from.y + (length * angle.sin()).round() as i32,
        }
    }

    pub fn degrees(self) -> u32 {
        let (across, up) = ((self.to.x - self.from.x) as f32, (self.from.y - self.to.y) as f32);

        (up.atan2(across).to_degrees().round() as i32).rem_euclid(HALF_TURN_DEGREES) as u32
    }

    pub fn translated(self, by: Point) -> Span {
        Span { from: self.from.translated(by), to: self.to.translated(by) }
    }

    pub fn stretched(self, by: i32) -> Span {
        let (across, down) = ((self.to.x - self.from.x) as f32, (self.to.y - self.from.y) as f32);
        let length = across.hypot(down);

        if length == 0.0 {
            return self;
        }

        let to = Point {
            x: self.to.x + (across / length * by as f32).round() as i32,
            y: self.to.y + (down / length * by as f32).round() as i32,
        };

        Span { to, ..self }
    }

    pub fn carried(self, onto: Rect) -> Span {
        let area = self.area();

        Span {
            from: area.carry(self.from, onto),
            to: area.carry(self.to, onto),
        }
    }
}

fn direction(distance: i32) -> i32 {
    [1, -1][usize::from(distance < 0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Point = Point { x: 10, y: 10 };

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn squaring_follows_the_longer_side_toward_the_pointer() {
        let span = Span::starting_at(START);

        assert_eq!(span.squared(point(40, 20)), point(40, 40));
        assert_eq!(span.squared(point(-20, 5)), point(-20, -20));
        assert_eq!(span.squared(point(10, 50)), point(50, 50));
    }

    #[test]
    fn angling_keeps_the_end_on_the_nearest_eighth_of_a_turn() {
        let span = Span::starting_at(START);

        assert_eq!(span.angled(point(110, 20)), point(110, 10));
        assert_eq!(span.angled(point(110, 100)), point(105, 105));
        assert_eq!(span.angled(point(5, -70)), point(10, -70));
    }

    #[test]
    fn the_angle_reads_counterclockwise_from_the_right_and_ignores_the_direction() {
        let angle = |x, y| Span { from: START, to: point(x, y) }.degrees();

        assert_eq!([angle(110, 10), angle(-90, 10), angle(10, -90), angle(10, 110)], [0, 0, 90, 90]);
        assert_eq!([angle(60, -40), angle(-40, 60), angle(-40, -40)], [45, 45, 135]);
    }

    #[test]
    fn stretching_runs_on_past_the_end_in_the_same_direction() {
        let span = Span { from: START, to: point(40, 50) };

        assert_eq!(span.stretched(25), Span { from: START, to: point(55, 70) });
        assert_eq!(Span::starting_at(START).stretched(25), Span::starting_at(START));
    }

    #[test]
    fn a_dragged_end_is_angled_around_the_other_end() {
        let span = Span { from: START, to: point(110, 10) };

        assert_eq!(span.angled_end(1, point(110, 100)), point(105, 105));
        assert_eq!(span.angled_end(0, point(30, 100)), point(25, 95));
    }
}
