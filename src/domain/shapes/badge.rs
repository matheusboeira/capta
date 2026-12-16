use super::{ANTIALIAS_MARGIN, Canvas, Color, FULL_OPACITY, Font, Measure, Shape, Thickening, Tool};
use crate::domain::{
    geometry::{Point, Rect},
    selection::square_around,
};

const HALO_SHARE: i32 = 16;
const RING_SHARE: i32 = 12;
const THINNEST_EDGE: i32 = 1;
const HALO_OPACITY: u8 = 0x60;
const NUMBER_PERCENT: i32 = 65;
const PERCENT: i32 = 100;
const SMALLEST_DIAMETER: i32 = 8;
const HALO: Color = Color { red: 0x00, green: 0x00, blue: 0x00 };
const RING: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const NUMBER_COLORS: [Color; 2] = [RING, Color { red: 0x11, green: 0x11, blue: 0x11 }];
const LUMA_WEIGHTS: [u32; 3] = [299, 587, 114];
const BRIGHT_LUMA: u32 = 160_000;

#[derive(Clone)]
pub struct Badge {
    center: Point,
    number: usize,
    color: Color,
    diameter: i32,
}

impl Badge {
    pub fn new(center: Point, number: usize, color: Color, diameter: i32) -> Badge {
        Badge { center, number, color, diameter }
    }

    fn area(&self) -> Rect {
        square_around(self.center, self.diameter)
    }

    fn number_font(&self, disc: Rect) -> Font {
        Font {
            color: number_color(self.color),
            height: disc.height() * NUMBER_PERCENT / PERCENT,
        }
    }
}

impl Shape for Badge {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.center = to;

        before.union(self.bounds())
    }

    fn bounds(&self) -> Rect {
        self.area().inflated(ANTIALIAS_MARGIN)
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        let ring = self.area().deflated(edge(self.diameter, HALO_SHARE));
        let disc = ring.deflated(edge(self.diameter, RING_SHARE));
        canvas.fill_circle(self.area(), HALO, HALO_OPACITY);
        canvas.fill_circle(ring, RING, FULL_OPACITY);
        canvas.fill_circle(disc, self.color, FULL_OPACITY);
        canvas.write_centered(disc, &self.number.to_string(), self.number_font(disc));
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        at.is_near_segment(self.center, self.center, self.diameter / 2 + slop)
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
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

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Badge {
            diameter: by.badge.stepped(self.diameter, by.steps),
            ..self.clone()
        })
    }

    fn number(&self) -> Option<usize> {
        Some(self.number)
    }

    fn with_number(&self, number: usize) -> Option<Box<dyn Shape>> {
        Some(Box::new(Badge { number, ..self.clone() }))
    }
}

fn edge(diameter: i32, share: i32) -> i32 {
    (diameter / share).max(THINNEST_EDGE)
}

fn number_color(color: Color) -> Color {
    let channels = [color.red, color.green, color.blue].map(u32::from);
    let luma: u32 = channels.into_iter().zip(LUMA_WEIGHTS).map(|(channel, weight)| channel * weight).sum();

    NUMBER_COLORS[usize::from(luma > BRIGHT_LUMA)]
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
        let dark = Font { color: NUMBER_COLORS[1], height: 13 };

        assert_eq!(
            disc_and_number(recolored.as_ref()),
            vec![Drawn::Circle(disc, YELLOW, FULL_OPACITY), Drawn::CenteredText(disc, "7".to_owned(), dark)]
        );

        assert_eq!(PALETTE.map(number_color), [RING, NUMBER_COLORS[1], RING, RING, RING, NUMBER_COLORS[1], RING]);
    }

    #[test]
    fn dragging_carries_the_badge_and_reports_both_places() {
        let mut moved = badge(1, RED);
        let changed = moved.extend(point(150, 100));

        assert_eq!(changed, Rect { left: 85, top: 85, right: 165, bottom: 115 });
        assert!(moved.is_hit(point(160, 100), 0));
        assert!(!moved.is_hit(point(100, 100), 0));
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
        let by = Thickening { steps: 2, stroke, text: stroke, badge: sizes };
        let grown = badge(1, RED).thickened(by, &no_measure);
        let renumbered = badge(4, RED).with_number(2);

        assert_eq!(grown.bounds(), square_around(CENTER, 32).inflated(ANTIALIAS_MARGIN));
        assert_eq!(renumbered.as_ref().and_then(|badge| badge.number()), Some(2));
        assert_eq!(renumbered.map(|badge| badge.bounds()), Some(badge(4, RED).bounds()));
    }
}
