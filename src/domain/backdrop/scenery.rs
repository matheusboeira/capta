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
    canvas: Rect,
    wash: Wash,
    cards: Vec<Card>,
    shades: Vec<Shade>,
}

impl Scenery {
    pub fn new(backdrop: Backdrop, area: Rect, cards: &[Rect]) -> Scenery {
        let canvas = backdrop.canvas(area);
        let cards: Vec<Card> = cards.iter().map(|card| Card::new(*card, backdrop.corner)).collect();

        Scenery {
            canvas,
            wash: Wash::new(backdrop.paint(), canvas),
            shades: cards.iter().map(|card| Shade::new(*card, backdrop.force(), canvas)).collect(),
            cards,
        }
    }

    pub fn canvas(&self) -> Rect {
        self.canvas
    }

    pub fn pixel(&self, at: Point) -> u32 {
        let pixel = self.wash.pixel(at);
        let light: f32 = self.shades.iter().map(|shade| shade.light_left(at)).product();

        dimmed(pixel, light)
    }

    pub fn laid_over(&self, at: Point, behind: u32, picture: u32) -> u32 {
        let covered = self.cards.iter().map(|card| card.coverage(at)).fold(0.0, f32::max);

        by_channel(|shift| channel(picture, shift) * covered + channel(behind, shift) * (1.0 - covered))
    }

    pub fn around_the_cards(&self) -> Rect {
        self.cards.iter().map(|card| card.area()).reduce(Rect::union).unwrap_or(self.canvas)
    }

    pub fn on_the_cards(&self, area: Rect) -> Vec<Rect> {
        self.cards.iter().filter_map(|card| card.area().intersection(area)).collect()
    }

    pub fn beside_the_cards(&self, area: Rect) -> Vec<Rect> {
        let cards: Vec<Rect> = self.cards.iter().map(|card| card.area()).collect();

        area.intersection(self.canvas).map(|shown| shown.without(&cards)).unwrap_or_default()
    }

    pub fn round_corners(&self, area: Rect) -> Vec<Rect> {
        self.cards.iter().flat_map(|card| corners_of(*card)).filter_map(|corner| corner.intersection(area)).collect()
    }
}

fn corners_of(card: Card) -> [Rect; 4] {
    let side = card.radius();
    let Rect { left, top, right, bottom } = card.area();
    let corners = [(left, top), (right - side, top), (left, bottom - side), (right - side, bottom - side)];

    corners.map(|(x, y)| Rect::sized(Point { x, y }, Size { width: side, height: side }))
}

fn dimmed(pixel: u32, light: f32) -> u32 {
    let channels = pixel.to_le_bytes().map(|level| (f32::from(level) * light + HALF_A_SHADE) as u8);

    u32::from_le_bytes(channels) | OPAQUE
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
        let scenery = Scenery::new(plain(), AREA, &[AREA]);
        let bands = scenery.beside_the_cards(scenery.canvas());
        let covered: i64 = bands.iter().map(|band| band.pixel_count()).sum();

        assert_eq!(covered + AREA.pixel_count(), scenery.canvas().pixel_count());
        assert!(bands.iter().all(|band| band.intersection(AREA).is_none()));
        assert_eq!(scenery.round_corners(AREA).len(), 4);
        assert!(scenery.round_corners(Rect { left: 100, right: 300, ..AREA }).is_empty());
        assert!(scenery.beside_the_cards(Rect { left: 100, top: 50, right: 300, bottom: 100 }).is_empty());
    }

    #[test]
    fn each_joined_capture_has_its_corners_and_its_shadow_never_falls_on_the_others() {
        let cards = [Rect { right: 190, ..AREA }, Rect { left: 210, ..AREA }];
        let scenery = Scenery::new(plain(), AREA, &cards);
        let alone = Scenery::new(plain(), AREA, &cards[..1]);
        let brightness = |scenery: &Scenery| Color::from_bgra(scenery.pixel(Point { x: 200, y: 100 })).red;
        let between = scenery.beside_the_cards(AREA);

        assert_eq!(scenery.round_corners(AREA).len(), 8);
        assert_eq!(between, [Rect { left: 190, right: 210, ..AREA }]);
        assert!(brightness(&scenery) < brightness(&alone));
        assert_eq!(scenery.laid_over(Point { x: 215, y: 100 }, 0xFFFF_FFFF, 0xFF12_3456), 0xFF12_3456);
    }

    #[test]
    fn a_piece_past_the_edge_of_the_canvas_shows_only_what_is_inside_it() {
        let scenery = Scenery::new(plain(), AREA, &[AREA]);
        let Rect { left, top, .. } = scenery.canvas();
        let past_the_corner = Rect {
            left: left - 20,
            top: top - 20,
            right: left + 10,
            bottom: top + 10,
        };
        let corner = Rect { left, top, right: left + 10, bottom: top + 10 };

        assert_eq!(scenery.beside_the_cards(past_the_corner), [corner]);
    }

    #[test]
    fn the_background_is_darker_by_the_card_and_the_card_hides_it() {
        let scenery = Scenery::new(plain(), AREA, &[AREA]);
        let brightness = |at: Point| Color::from_bgra(scenery.pixel(at)).red;
        let picture = 0xFF12_3456;

        assert!(brightness(Point { x: 200, y: 203 }) < brightness(scenery.canvas().origin()));
        assert_eq!(scenery.laid_over(Point { x: 200, y: 100 }, 0xFFFF_FFFF, picture), picture);
        assert_eq!(scenery.laid_over(Point { x: 0, y: 0 }, 0xFFFF_FFFF, picture), 0xFFFF_FFFF);
    }

    #[test]
    fn without_a_shadow_the_background_keeps_its_color() {
        let scenery = Scenery::new(Backdrop { shadow: 0, ..plain() }, AREA, &[AREA]);

        assert_eq!(scenery.pixel(Point { x: 200, y: 201 }), 0xFFFF_FFFF);
    }
}
