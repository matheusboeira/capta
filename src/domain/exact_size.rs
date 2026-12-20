use super::geometry::{Rect, Size};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ratio {
    #[default]
    Free,
    Square,
    Classic,
    Wide,
    Cinema,
}

pub const RATIOS: [Ratio; 5] = [Ratio::Free, Ratio::Square, Ratio::Classic, Ratio::Wide, Ratio::Cinema];

pub const PRESETS: [Size; 4] = [
    Size { width: 1280, height: 720 },
    Size { width: 1920, height: 1080 },
    Size { width: 1080, height: 1080 },
    Size { width: 800, height: 600 },
];

impl Ratio {
    pub fn sides(self) -> Option<Size> {
        let sides = |width, height| Some(Size { width, height });

        match self {
            Ratio::Free => None,
            Ratio::Square => sides(1, 1),
            Ratio::Classic => sides(4, 3),
            Ratio::Wide => sides(16, 9),
            Ratio::Cinema => sides(21, 9),
        }
    }

    pub fn name(self) -> Option<&'static str> {
        match self {
            Ratio::Free => None,
            Ratio::Square => Some("1:1"),
            Ratio::Classic => Some("4:3"),
            Ratio::Wide => Some("16:9"),
            Ratio::Cinema => Some("21:9"),
        }
    }

    pub fn matching(size: Size) -> Ratio {
        let is_exact = |sides: Size| {
            i64::from(size.width) * i64::from(sides.height) == i64::from(size.height) * i64::from(sides.width)
        };

        RATIOS.into_iter().find(|ratio| ratio.sides().is_some_and(is_exact)).unwrap_or_default()
    }

    pub fn height_for(self, width: i32) -> Option<i32> {
        self.sides().map(|sides| scaled(width, sides.height, sides.width))
    }

    pub fn width_for(self, height: i32) -> Option<i32> {
        self.sides().map(|sides| scaled(height, sides.width, sides.height))
    }
}

pub fn placed(area: Rect, size: Size, bounds: Rect) -> Rect {
    let fitted = size.shrunk_to_fit(bounds.size());

    Rect::sized(area.origin(), fitted).moved_inside(bounds)
}

pub fn covering(wanted: Size, sides: Size, room: Size) -> Size {
    let width = wanted.width.max(scaled(wanted.height, sides.width, sides.height));
    let covered = Size { width, height: scaled(width, sides.height, sides.width) };

    shrunk_into(covered, sides, room)
}

fn shrunk_into(size: Size, sides: Size, room: Size) -> Size {
    let size = match size.width > room.width {
        true => Size {
            width: room.width,
            height: scaled(room.width, sides.height, sides.width),
        },
        false => size,
    };

    match size.height > room.height {
        true => Size {
            width: scaled(room.height, sides.width, sides.height),
            height: room.height,
        },
        false => size,
    }
}

fn scaled(length: i32, times: i32, over: i32) -> i32 {
    let over = i64::from(over.max(1));
    let product = i64::from(length) * i64::from(times);

    ((product + over / 2) / over) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Point;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn size(width: i32, height: i32) -> Size {
        Size { width, height }
    }

    #[test]
    fn a_ratio_gives_the_other_side_rounded_and_free_gives_none() {
        assert_eq!(Ratio::Wide.height_for(1190), Some(669));
        assert_eq!(Ratio::Wide.width_for(669), Some(1189));
        assert_eq!(Ratio::Square.height_for(803), Some(803));
        assert_eq!(Ratio::Classic.height_for(1024), Some(768));
        assert_eq!(Ratio::Free.height_for(1190), None);
    }

    #[test]
    fn only_an_exact_size_matches_a_ratio() {
        assert_eq!(Ratio::matching(size(1920, 1080)), Ratio::Wide);
        assert_eq!(Ratio::matching(size(1080, 1080)), Ratio::Square);
        assert_eq!(Ratio::matching(size(800, 600)), Ratio::Classic);
        assert_eq!(Ratio::matching(size(2520, 1080)), Ratio::Cinema);
        assert_eq!(Ratio::matching(size(1282, 721)), Ratio::Free);
    }

    #[test]
    fn a_placed_size_keeps_its_corner_and_moves_back_inside_the_screen() {
        let area = Rect { left: 412, top: 188, right: 1602, bottom: 464 };

        assert_eq!(placed(area, size(800, 600), SCREEN), Rect { left: 412, top: 188, right: 1212, bottom: 788 });
        assert_eq!(placed(area, size(1280, 720), SCREEN), Rect { left: 412, top: 188, right: 1692, bottom: 908 });
        assert_eq!(placed(area, size(1920, 1080), SCREEN), SCREEN);
    }

    #[test]
    fn a_size_larger_than_the_screen_shrinks_and_keeps_its_ratio() {
        let small = Rect { left: 0, top: 0, right: 1366, bottom: 768 };
        let placed = placed(Rect::sized(Point { x: 100, y: 100 }, size(10, 10)), size(1920, 1080), small);

        assert_eq!(placed, Rect { left: 1, top: 0, right: 1366, bottom: 768 });
    }

    #[test]
    fn covering_grows_the_short_side_and_shrinks_into_the_room() {
        let wide = size(16, 9);

        assert_eq!(covering(size(320, 10), wide, size(1000, 1000)), size(320, 180));
        assert_eq!(covering(size(10, 180), wide, size(1000, 1000)), size(320, 180));
        assert_eq!(covering(size(1600, 900), wide, size(800, 1000)), size(800, 450));
        assert_eq!(covering(size(1600, 900), wide, size(2000, 300)), size(533, 300));
    }
}
