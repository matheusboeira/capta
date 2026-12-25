use super::geometry::{Point, Rect, Size};

#[derive(Clone, Copy)]
pub struct Surroundings {
    pub of: Rect,
    pub room: Rect,
    pub gap: i32,
}

impl Surroundings {
    pub fn below(&self, size: Size) -> Option<Rect> {
        self.free_at(Point { x: self.left_of(size), y: self.of.bottom + self.gap }, size)
    }

    pub fn above(&self, size: Size) -> Option<Rect> {
        self.free_at(
            Point {
                x: self.left_of(size),
                y: self.of.top - self.gap - size.height,
            },
            size,
        )
    }

    pub fn beside(&self, size: Size) -> Option<Rect> {
        let y = (self.of.bottom.min(self.room.bottom) - size.height).max(self.room.top);
        let sides = [self.of.right + self.gap, self.of.left - self.gap - size.width];

        sides.into_iter().find_map(|x| self.free_at(Point { x, y }, size))
    }

    pub fn over_the_bottom(&self, size: Size) -> Rect {
        let y = self.of.bottom.min(self.room.bottom) - self.gap - size.height;

        Rect::sized(Point { x: self.left_of(size), y: y.max(self.room.top) }, size)
    }

    pub fn over_the_top(&self, size: Size) -> Rect {
        let y = self.of.top.max(self.room.top) + self.gap;

        Rect::sized(Point { x: self.left_of(size), y }, size)
    }

    fn left_of(&self, size: Size) -> i32 {
        (self.of.right.min(self.room.right) - size.width).max(self.room.left)
    }

    fn free_at(&self, corner: Point, size: Size) -> Option<Rect> {
        let place = Rect::sized(corner, size);

        (place.union(self.room) == self.room).then_some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = Rect { left: 8, top: 8, right: 1912, bottom: 1072 };
    const PILL: Size = Size { width: 160, height: 32 };

    fn around(of: Rect) -> Surroundings {
        Surroundings { of, room: ROOM, gap: 10 }
    }

    #[test]
    fn below_and_above_line_up_with_the_right_edge() {
        let area = around(Rect { left: 400, top: 200, right: 900, bottom: 500 });

        assert_eq!(area.below(PILL), Some(Rect { left: 740, top: 510, right: 900, bottom: 542 }));
        assert_eq!(area.above(PILL), Some(Rect { left: 740, top: 158, right: 900, bottom: 190 }));
    }

    #[test]
    fn a_side_with_no_room_is_not_offered() {
        let low = around(Rect { left: 400, top: 200, right: 900, bottom: 1050 });
        let high = around(Rect { left: 400, top: 30, right: 900, bottom: 500 });

        assert_eq!((low.below(PILL), low.above(PILL).is_some()), (None, true));
        assert_eq!((high.above(PILL), high.below(PILL).is_some()), (None, true));
    }

    #[test]
    fn an_area_leaving_the_screen_keeps_what_is_around_it_inside() {
        let leaving = around(Rect { left: 1800, top: 200, right: 2300, bottom: 500 });
        let narrow = around(Rect { left: 0, top: 200, right: 60, bottom: 500 });

        assert_eq!(leaving.below(PILL).map(|place| place.right), Some(ROOM.right));
        assert_eq!(narrow.below(PILL).map(|place| place.left), Some(ROOM.left));
    }

    #[test]
    fn beside_goes_to_the_right_first_and_ends_with_the_area() {
        let tall = Rect { left: 400, top: 0, right: 900, bottom: 1080 };
        let at_the_right = Rect { left: 1000, right: 1900, ..tall };

        assert_eq!(around(tall).beside(PILL), Some(Rect { left: 910, top: 1040, right: 1070, bottom: 1072 }));
        assert_eq!(around(at_the_right).beside(PILL), Some(Rect { left: 830, top: 1040, right: 990, bottom: 1072 }));
        assert_eq!(around(Rect { left: 0, right: 1920, ..tall }).beside(PILL), None);
    }

    #[test]
    fn what_fits_nowhere_goes_over_an_edge() {
        let whole = around(Rect { left: 0, top: 0, right: 1920, bottom: 1080 });

        assert_eq!(whole.over_the_bottom(PILL), Rect { left: 1752, top: 1030, right: 1912, bottom: 1062 });
        assert_eq!(whole.over_the_top(PILL), Rect { left: 1752, top: 18, right: 1912, bottom: 50 });
    }

    #[test]
    fn what_is_too_tall_to_go_over_the_bottom_keeps_its_top_on_the_screen() {
        let half = around(Rect { left: 0, top: 0, right: 1920, bottom: 410 });
        let tall = Size { width: 460, height: 626 };

        assert_eq!(half.over_the_bottom(tall).top, ROOM.top);
    }
}
