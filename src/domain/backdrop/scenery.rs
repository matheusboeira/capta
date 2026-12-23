use super::{
    Backdrop,
    shade::{Card, Shade},
    wash::Wash,
};
use crate::domain::geometry::{Point, Rect, Size};

const CHANNEL: u32 = 0xFF;
const OPAQUE: u32 = 0xFF00_0000;
const COLOR_SHIFTS: [u32; 3] = [0, 8, 16];
const HALF_A_SHADE: f32 = 0.5;

pub struct Scenery {
    area: Rect,
    canvas: Rect,
    card: Card,
    wash: Wash,
    shade: Shade,
}

impl Scenery {
    pub fn new(backdrop: Backdrop, area: Rect) -> Scenery {
        let canvas = backdrop.canvas(area);
        let card = Card::new(area, backdrop.corner);

        Scenery {
            area,
            canvas,
            card,
            wash: Wash::new(backdrop.paint(), canvas),
            shade: Shade::new(card, backdrop.force(), canvas),
        }
    }

    pub fn canvas(&self) -> Rect {
        self.canvas
    }

    pub fn pixel(&self, at: Point) -> u32 {
        let (pixel, light) = (self.wash.pixel(at), self.shade.light_left(at));

        by_channel(|shift| channel(pixel, shift) * light)
    }

    pub fn laid_over(&self, at: Point, behind: u32, picture: u32) -> u32 {
        let covered = self.card.coverage(at);

        by_channel(|shift| channel(picture, shift) * covered + channel(behind, shift) * (1.0 - covered))
    }

    pub fn beside_the_card(&self, area: Rect) -> Vec<Rect> {
        area.intersection(self.canvas).map(|shown| shown.without(&[self.area])).unwrap_or_default()
    }

    pub fn round_corners(&self, area: Rect) -> Vec<Rect> {
        let side = self.card.radius();
        let Rect { left, top, right, bottom } = self.area;
        let corners = [(left, top), (right - side, top), (left, bottom - side), (right - side, bottom - side)];
        let squares = corners.map(|(x, y)| Rect::sized(Point { x, y }, Size { width: side, height: side }));

        squares.into_iter().filter_map(|square| square.intersection(area)).collect()
    }
}

fn channel(pixel: u32, shift: u32) -> f32 {
    ((pixel >> shift) & CHANNEL) as f32
}

fn by_channel(value: impl Fn(u32) -> f32) -> u32 {
    COLOR_SHIFTS.iter().fold(OPAQUE, |pixel, shift| pixel | ((value(*shift) + HALF_A_SHADE) as u32) << shift)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        backdrop::{Format, Kind},
        shapes::Color,
    };

    const AREA: Rect = Rect { left: 0, top: 0, right: 400, bottom: 200 };

    fn plain() -> Backdrop {
        Backdrop {
            kind: Kind::Plain,
            swatches: [3, 0],
            format: Format::Square,
            ..Backdrop::default()
        }
    }

    #[test]
    fn what_shows_beside_the_card_and_in_its_corners_covers_the_canvas_once() {
        let scenery = Scenery::new(plain(), AREA);
        let bands = scenery.beside_the_card(scenery.canvas());
        let covered: i64 = bands.iter().map(|band| band.pixel_count()).sum();

        assert_eq!(covered + AREA.pixel_count(), scenery.canvas().pixel_count());
        assert!(bands.iter().all(|band| band.intersection(AREA).is_none()));
        assert_eq!(scenery.round_corners(AREA).len(), 4);
        assert!(scenery.round_corners(Rect { left: 100, right: 300, ..AREA }).is_empty());
        assert!(scenery.beside_the_card(Rect { left: 100, top: 50, right: 300, bottom: 100 }).is_empty());
    }

    #[test]
    fn a_piece_past_the_edge_of_the_canvas_shows_only_what_is_inside_it() {
        let scenery = Scenery::new(plain(), AREA);
        let Rect { left, top, .. } = scenery.canvas();
        let past_the_corner = Rect {
            left: left - 20,
            top: top - 20,
            right: left + 10,
            bottom: top + 10,
        };
        let corner = Rect { left, top, right: left + 10, bottom: top + 10 };

        assert_eq!(scenery.beside_the_card(past_the_corner), [corner]);
    }

    #[test]
    fn the_background_is_darker_by_the_card_and_the_card_hides_it() {
        let scenery = Scenery::new(plain(), AREA);
        let brightness = |at: Point| Color::from_bgra(scenery.pixel(at)).red;
        let picture = 0xFF12_3456;

        assert!(brightness(Point { x: 200, y: 203 }) < brightness(scenery.canvas().origin()));
        assert_eq!(scenery.laid_over(Point { x: 200, y: 100 }, 0xFFFF_FFFF, picture), picture);
        assert_eq!(scenery.laid_over(Point { x: 0, y: 0 }, 0xFFFF_FFFF, picture), 0xFFFF_FFFF);
    }

    #[test]
    fn without_a_shadow_the_background_keeps_its_color() {
        let scenery = Scenery::new(Backdrop { shadow: 0, ..plain() }, AREA);

        assert_eq!(scenery.pixel(Point { x: 200, y: 201 }), 0xFFFF_FFFF);
    }
}
