use crate::domain::{
    assembly::Strip,
    geometry::{Point, Rect, Scale, Size},
    shapes::Color,
};

const RAIL: i32 = 94;
const TOP: i32 = 14;
const SIDE: i32 = 17;
const FRAME_SIDE: i32 = 3;
const FRAME_END: i32 = 3;
const DOT: i32 = 8;
const DOT_PAST_THE_EDGE: i32 = 7;

#[derive(Clone, Copy)]
pub struct PictureMap {
    picture: Size,
    rail: Rect,
    scale: Scale,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub row: i32,
    pub color: Option<Color>,
}

pub fn rail_width(scale: Scale) -> i32 {
    scale.px(RAIL)
}

pub fn rail_beside(window: Rect, scale: Scale) -> Rect {
    Rect { left: window.right - rail_width(scale), ..window }
}

impl PictureMap {
    pub fn new(picture: Size, rail: Rect, scale: Scale) -> PictureMap {
        PictureMap { picture, rail, scale }
    }

    pub fn rail(&self) -> Rect {
        self.rail
    }

    pub fn largest_thumbnail(&self) -> Size {
        let width = self.rail.width() - 2 * self.scale.px(SIDE);

        Size {
            width,
            height: (self.picture.height * width / self.picture.width.max(1)).max(1),
        }
    }

    pub fn thumbnail(&self) -> Rect {
        let largest = self.largest_thumbnail();
        let size = largest.shrunk_to_fit(Size {
            height: self.rail.height() - 2 * self.scale.px(TOP),
            ..largest
        });

        let left = self.rail.left + (self.rail.width() - size.width) / 2;

        Rect::sized(Point { x: left, y: self.rail.top + self.scale.px(TOP) }, size)
    }

    pub fn frame_around(&self, shown: Rect) -> Rect {
        let on_map = self.on_map(shown);
        let (side, end) = (self.scale.px(FRAME_SIDE), self.scale.px(FRAME_END));

        Rect {
            left: on_map.left - side,
            top: on_map.top - end,
            right: on_map.right + side,
            bottom: on_map.bottom + end,
        }
    }

    pub fn dot_at(&self, row: i32) -> Rect {
        let side = self.scale.px(DOT);
        let thumbnail = self.thumbnail();
        let left = thumbnail.right + self.scale.px(DOT_PAST_THE_EDGE) - side;
        let top = self.on_map(Rect { left: 0, top: row, right: 0, bottom: row }).top;

        Rect::sized(Point { x: left, y: top }, Size { width: side, height: side })
    }

    pub fn place_of(&self, strip: Strip) -> Rect {
        self.on_map(strip.across(Rect::sized(Point::default(), self.picture)))
    }

    pub fn on_picture(&self, at: Point) -> Point {
        let thumbnail = self.thumbnail();

        Point {
            x: (at.x - thumbnail.left) * self.picture.width / thumbnail.width(),
            y: (at.y - thumbnail.top) * self.picture.height / thumbnail.height(),
        }
    }

    fn on_map(&self, area: Rect) -> Rect {
        let thumbnail = self.thumbnail();
        let across = |x: i32| thumbnail.left + x * thumbnail.width() / self.picture.width.max(1);
        let down = |y: i32| thumbnail.top + y * thumbnail.height() / self.picture.height.max(1);

        Rect {
            left: across(area.left),
            top: down(area.top),
            right: across(area.right),
            bottom: down(area.bottom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect { left: 0, top: 32, right: 1920, bottom: 1080 };
    const PAGE: Size = Size { width: 1640, height: 5920 };

    fn map_of(picture: Size) -> PictureMap {
        let scale = Scale::from_dpi(96);

        PictureMap::new(picture, rail_beside(WINDOW, scale), scale)
    }

    #[test]
    fn the_map_shows_the_whole_capture_in_a_rail_at_the_right() {
        let map = map_of(PAGE);

        assert_eq!(map.rail(), Rect { left: 1826, ..WINDOW });
        assert_eq!(map.thumbnail(), Rect { left: 1843, top: 46, right: 1903, bottom: 262 });
    }

    #[test]
    fn a_capture_too_tall_for_the_rail_gets_a_narrower_map() {
        let map = map_of(Size { width: 600, height: 20_000 });

        assert!(map.thumbnail().height() <= 1020 && map.thumbnail().width() < 60);
        assert!((map.thumbnail().left - 1826 - (1920 - map.thumbnail().right)).abs() <= 1);
    }

    #[test]
    fn the_frame_surrounds_the_part_shown_and_a_click_finds_it_again() {
        let map = map_of(PAGE);
        let frame = map.frame_around(Rect { left: 0, top: 2960, right: 1640, bottom: 3960 });

        assert_eq!(frame, Rect { left: 1840, top: 151, right: 1906, bottom: 193 });
        assert!((map.on_picture(Point { x: 1872, y: 154 }).y - 2960).abs() < 24);
        assert_eq!(map.dot_at(2960).top, 154);
        assert_eq!(map.dot_at(0).right, 1910);
        assert_eq!(map.place_of(Strip { top: 2960, bottom: 3960 }), Rect { top: 154, bottom: 190, ..map.thumbnail() });
    }
}
