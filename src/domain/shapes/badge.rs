use super::notation::{Notation, Words, noted};
use super::{ANTIALIAS_MARGIN, Canvas, Color, FULL_OPACITY, Font, Measure, Shape, Span, Thickening, Tool};
use crate::domain::{
    geometry::{Point, Rect, Vector},
    selection::square_around,
};

const HALO_SHARE: i32 = 16;
const RING_SHARE: i32 = 12;
const THINNEST_EDGE: i32 = 1;
const HALO_OPACITY: u8 = 0x60;
const NUMBER_PERCENT: i32 = 65;
const PERCENT: i32 = 100;
const SMALLEST_DIAMETER: i32 = 8;
const TAIL_BASE_SHARE: f32 = 0.25;
const TAIL_REACH_SHARE: i32 = 4;
const HALO: Color = Color { red: 0x00, green: 0x00, blue: 0x00 };
const RING: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };

#[derive(Clone)]
pub struct Badge {
    center: Point,
    number: usize,
    color: Color,
    diameter: i32,
    tip: Option<Point>,
}

impl Badge {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Badge {
            center: Point::read(words)?,
            number: usize::read(words)?,
            color: Color::read(words)?,
            diameter: i32::read(words)?,
            tip: Notation::read(words)?,
        }))
    }

    pub fn new(center: Point, number: usize, color: Color, diameter: i32) -> Badge {
        Badge { center, number, color, diameter, tip: None }
    }

    fn tail(&self) -> Option<[Vector; 3]> {
        let tip = Vector::from(self.tip?);
        let center = Vector::from(self.center);
        let (across, down) = (tip.x - center.x, tip.y - center.y);
        let length = across.hypot(down);
        let half = self.diameter as f32 * TAIL_BASE_SHARE / length;
        let side = Vector { x: -down * half, y: across * half };
        let corner = |sign: f32| Vector { x: center.x + side.x * sign, y: center.y + side.y * sign };

        Some([tip, corner(1.0), corner(-1.0)])
    }

    fn tip_at(&self, at: Point) -> Option<Point> {
        Some(at).filter(|tip| !tip.is_near_segment(self.center, self.center, self.diameter))
    }

    fn area(&self) -> Rect {
        square_around(self.center, self.diameter)
    }

    fn number_font(&self, disc: Rect) -> Font {
        Font {
            color: self.color.contrasting(),
            height: disc.height() * NUMBER_PERCENT / PERCENT,
        }
    }
}

impl Shape for Badge {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.tip = self.tip_at(to);

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        Span::starting_at(self.center).angled(to)
    }

    fn bounds(&self) -> Rect {
        let tip = self.tip.map(|tip| Rect::spanning(tip, tip));

        tip.into_iter().fold(self.area(), Rect::union).inflated(ANTIALIAS_MARGIN)
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        let ring = self.area().deflated(edge(self.diameter, HALO_SHARE));
        let disc = ring.deflated(edge(self.diameter, RING_SHARE));
        self.tail().iter().for_each(|tail| canvas.fill_triangle(*tail, self.color));
        canvas.fill_circle(self.area(), HALO, HALO_OPACITY);
        canvas.fill_circle(ring, RING, FULL_OPACITY);
        canvas.fill_circle(disc, self.color, FULL_OPACITY);
        canvas.write_centered(disc, &self.number.to_string(), self.number_font(disc));
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        let on_the_tail = |tip| at.is_near_segment(self.center, tip, self.diameter / TAIL_REACH_SHARE + slop);

        at.is_near_segment(self.center, self.center, self.diameter / 2 + slop) || self.tip.is_some_and(on_the_tail)
    }

    fn reshaped(&self, to: Rect, measure: Measure<'_>) -> Box<dyn Shape> {
        if let Some(tip) = self.tip {
            let from = self.bounds();
            let carried = |point: Point| from.carry(point, to);
            let scale = (to.width() as f32 / from.width() as f32).min(to.height() as f32 / from.height() as f32);
            let diameter = ((self.diameter as f32 * scale).round() as i32).max(SMALLEST_DIAMETER);

            return Box::new(Badge {
                center: carried(self.center),
                tip: Some(carried(tip)),
                diameter,
                ..self.clone()
            });
        }

        self.framed(to, measure)
    }

    fn frame(&self) -> Rect {
        self.area().inflated(ANTIALIAS_MARGIN)
    }

    fn framed(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        let inside = to.deflated(ANTIALIAS_MARGIN);
        let diameter = inside.width().min(inside.height()).max(SMALLEST_DIAMETER);

        let center = Point {
            x: inside.left + inside.width() / 2,
            y: inside.top + inside.height() / 2,
        };

        Box::new(Badge { center, diameter, ..self.clone() })
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Badge { color, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.color)
    }

    fn tool(&self) -> Tool {
        Tool::Badge
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.diameter)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Badge {
            diameter: by.badge.stepped(self.diameter, by.steps),
            ..self.clone()
        })
    }

    fn pointer(&self) -> Option<Point> {
        self.tip
    }

    fn rim_toward(&self, at: Point, reach: i32) -> Option<Point> {
        let (center, toward) = (Vector::from(self.center), Vector::from(at));
        let (across, down) = (toward.x - center.x, toward.y - center.y);
        let distance = across.hypot(down);
        let radius = self.diameter as f32 / 2.0;
        let is_on_the_rim = self.tip.is_none() && distance > 0.0 && (distance - radius).abs() <= reach as f32;
        let share = radius / distance;

        is_on_the_rim.then(|| Vector { x: center.x + across * share, y: center.y + down * share }.rounded())
    }

    fn with_pointer(&self, at: Point) -> Option<Box<dyn Shape>> {
        Some(Box::new(Badge { tip: self.tip_at(at), ..self.clone() }))
    }

    fn number(&self) -> Option<usize> {
        Some(self.number)
    }

    fn with_number(&self, number: usize) -> Option<Box<dyn Shape>> {
        Some(Box::new(Badge { number, ..self.clone() }))
    }

    fn noted(&self) -> Option<String> {
        noted("badge", &[&self.center, &self.number, &self.color, &self.diameter, &self.tip])
    }
}

fn edge(diameter: i32, share: i32) -> i32 {
    (diameter / share).max(THINNEST_EDGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{
        PALETTE, Sizes,
        tests::{Drawn, drawing_of, no_measure, point},
    };

    const CENTER: Point = Point { x: 100, y: 100 };
    const YELLOW: Color = PALETTE[1];
    const RED: Color = PALETTE[0];

    fn badge(number: usize, color: Color) -> Badge {
        Badge::new(CENTER, number, color, 26)
    }

    fn disc_and_number(badge: &dyn Shape) -> Vec<Drawn> {
        drawing_of(badge).into_iter().skip(2).collect()
    }

    #[test]
    fn a_badge_draws_its_number_inside_a_ringed_disc() {
        let disc = Rect { left: 90, top: 90, right: 110, bottom: 110 };

        assert_eq!(
            drawing_of(&badge(3, RED)),
            vec![
                Drawn::Circle(Rect { left: 87, top: 87, right: 113, bottom: 113 }, HALO, HALO_OPACITY),
                Drawn::Circle(Rect { left: 88, top: 88, right: 112, bottom: 112 }, RING, FULL_OPACITY),
                Drawn::Circle(disc, RED, FULL_OPACITY),
                Drawn::CenteredText(disc, "3".to_owned(), Font { color: RING, height: 13 }),
            ]
        );
    }

    #[test]
    fn recoloring_paints_the_disc_and_darkens_the_number_on_bright_colors() {
        let recolored = badge(7, RED).recolored(YELLOW);
        let disc = Rect { left: 90, top: 90, right: 110, bottom: 110 };
        let dark = Font { color: YELLOW.contrasting(), height: 13 };

        assert_eq!(
            disc_and_number(recolored.as_ref()),
            vec![Drawn::Circle(disc, YELLOW, FULL_OPACITY), Drawn::CenteredText(disc, "7".to_owned(), dark)]
        );
    }

    #[test]
    fn dragging_out_of_the_badge_pulls_a_tail_to_the_pointer_under_the_disc() {
        let mut pointing = badge(1, RED);
        let changed = pointing.extend(point(160, 100));
        let Some(Drawn::Triangle([tip, _, _], color)) = drawing_of(&pointing).into_iter().next() else {
            panic!("the tail first")
        };

        assert_eq!(changed, Rect { left: 85, top: 85, right: 162, bottom: 115 });
        assert_eq!((tip, color), (Vector { x: 160.0, y: 100.0 }, RED));
        assert!(pointing.is_hit(point(150, 102), 0));
        assert!(!pointing.is_hit(point(150, 112), 0));
    }

    #[test]
    fn a_drag_that_stays_on_the_badge_leaves_it_without_a_tail() {
        let mut plain = badge(1, RED);
        plain.extend(point(150, 100));
        plain.extend(point(110, 104));

        assert_eq!(drawing_of(&plain), drawing_of(&badge(1, RED)));
    }

    #[test]
    fn shift_lays_the_tail_on_the_nearest_eighth_of_a_turn() {
        assert_eq!(badge(1, RED).constrained(point(160, 108)), point(160, 100));
    }

    #[test]
    fn the_end_of_the_tail_is_its_pointer_and_dropping_it_on_the_badge_takes_the_tail_off() {
        let mut pointing = badge(1, RED);
        pointing.extend(point(160, 100));
        let moved = pointing.with_pointer(point(100, 170)).unwrap();
        let taken_off = pointing.with_pointer(point(104, 96)).unwrap();

        assert_eq!(pointing.pointer(), Some(point(160, 100)));
        assert_eq!(pointing.ends(), None);
        assert_eq!(moved.pointer(), Some(point(100, 170)));
        assert_eq!(taken_off.pointer(), None);
        assert_eq!(drawing_of(taken_off.as_ref()), drawing_of(&badge(1, RED)));
    }

    #[test]
    fn the_rim_offers_the_point_nearest_the_mouse_only_while_there_is_no_tail() {
        let mut pointing = badge(1, RED);
        pointing.extend(point(160, 100));

        assert_eq!(badge(1, RED).rim_toward(point(100, 85), 3), Some(point(100, 87)));
        assert_eq!(badge(1, RED).rim_toward(point(130, 130), 3), None);
        assert_eq!(badge(1, RED).rim_toward(point(100, 100), 3), None);
        assert_eq!(pointing.rim_toward(point(100, 85), 3), None);
    }

    #[test]
    fn moving_a_badge_with_a_tail_carries_both_and_resizing_scales_the_disc() {
        let mut pointing = badge(1, RED);
        pointing.extend(point(160, 140));
        let moved = pointing.reshaped(pointing.bounds().translated(point(-50, 10)), &no_measure);
        let bounds = pointing.bounds();
        let doubled = Rect {
            right: bounds.left + bounds.width() * 2,
            bottom: bounds.top + bounds.height() * 2,
            ..bounds
        };

        let grown = pointing.reshaped(doubled, &no_measure);

        assert_eq!(moved.bounds(), pointing.bounds().translated(point(-50, 10)));
        assert!(moved.is_hit(point(110, 150), 0));
        assert!(grown.is_hit(point(113, 92), 0));
        assert!(!pointing.is_hit(point(113, 92), 0));
    }

    #[test]
    fn the_frame_holds_only_the_disc_and_resizing_it_leaves_the_tip_in_place() {
        let mut pointing = badge(1, RED);
        pointing.extend(point(160, 140));
        let grown = pointing.framed(Rect { left: 80, top: 80, right: 124, bottom: 124 }, &no_measure);

        assert_eq!(pointing.frame(), badge(1, RED).bounds());
        assert_eq!(grown.frame(), Rect { left: 80, top: 80, right: 124, bottom: 124 });
        assert_eq!(grown.pointer(), Some(point(160, 140)));
    }

    #[test]
    fn moving_keeps_the_size_and_resizing_keeps_it_round_inside_the_box() {
        let original = badge(1, RED);
        let moved = original.reshaped(original.bounds().translated(point(-130, 7)), &no_measure);
        let squeezed = original.reshaped(Rect { left: 0, top: 0, right: 64, bottom: 24 }, &no_measure);

        assert_eq!(moved.bounds(), original.bounds().translated(point(-130, 7)));
        assert_eq!(squeezed.bounds(), Rect { left: 20, top: 0, right: 44, bottom: 24 });
    }

    #[test]
    fn the_wheel_grows_the_badge_and_renumbering_keeps_the_rest() {
        let sizes = Sizes { step: 3, least: 17, most: 74 };
        let stroke = Sizes { step: 1, least: 1, most: 20 };
        let by = Thickening { steps: 2, stroke, text: stroke, badge: sizes, zoom: stroke };
        let grown = badge(1, RED).thickened(by, &no_measure);
        let renumbered = badge(4, RED).with_number(2);

        assert_eq!(grown.bounds(), square_around(CENTER, 32).inflated(ANTIALIAS_MARGIN));
        assert_eq!(renumbered.as_ref().and_then(|badge| badge.number()), Some(2));
        assert_eq!(renumbered.map(|badge| badge.bounds()), Some(badge(4, RED).bounds()));
    }
}
