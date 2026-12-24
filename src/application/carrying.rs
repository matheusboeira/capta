use std::rc::Rc;

use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    joint::{Landing, Piece},
    layers::Layer,
};

pub const LIFT_SLOP: i32 = 5;

const REMOVE_SIZE: i32 = 26;
const REMOVE_INSET: i32 = 6;
const LANDING_THICKNESS: i32 = 4;
const CARRIED_SHARE: f32 = 0.6;

#[derive(Clone)]
pub struct Carry {
    pub piece: Piece,
    pub spot: Rect,
    pub shapes: Vec<Layer>,
    pub landing: Option<Landing>,
    from: Point,
    at: Point,
    is_lifted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct JoinedChrome {
    pub outlined: Option<Rect>,
    pub remove: Option<RemoveButton>,
    pub hole: Option<Rect>,
    pub line: Option<Rect>,
    pub carried: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoveButton {
    pub area: Rect,
    pub is_hovered: bool,
}

impl Carry {
    pub fn of((piece, spot): (Piece, Rect), shapes: Vec<Layer>, at: Point) -> Carry {
        Carry {
            piece,
            spot,
            shapes,
            landing: None,
            from: at,
            at,
            is_lifted: false,
        }
    }

    pub fn pull(&mut self, at: Point, slop: i32) {
        let (across, down) = (at.x - self.from.x, at.y - self.from.y);
        self.at = at;
        self.is_lifted |= across.abs().max(down.abs()) > slop;
    }

    pub fn is_lifted(&self) -> bool {
        self.is_lifted
    }

    pub fn holds(&self, shape: &Layer) -> bool {
        self.is_lifted && self.shapes.iter().any(|one| Rc::ptr_eq(one, shape))
    }

    pub fn place(&self, shown: Rect) -> Rect {
        let smaller = |length: i32| (length as f32 * CARRIED_SHARE).round() as i32;

        let corner = Point {
            x: self.at.x - smaller(self.from.x - shown.left),
            y: self.at.y - smaller(self.from.y - shown.top),
        };

        let size = Size {
            width: smaller(shown.width()).max(1),
            height: smaller(shown.height()).max(1),
        };

        Rect::sized(corner, size)
    }
}

impl RemoveButton {
    pub fn on(piece: Rect, scale: Scale, pointer: Point) -> Option<RemoveButton> {
        let (side, inset) = (scale.px(REMOVE_SIZE), scale.px(REMOVE_INSET));
        let corner = Point { x: piece.right - inset - side, y: piece.top + inset };
        let area = Rect::sized(corner, Size { width: side, height: side });
        let has_room = piece.width().min(piece.height()) >= side + 2 * inset;

        has_room.then(|| RemoveButton { area, is_hovered: area.contains(pointer) })
    }
}

impl JoinedChrome {
    pub fn changed_since(&self, before: &JoinedChrome, reach: i32) -> Vec<Rect> {
        let areas = |chrome: &JoinedChrome| [chrome.outlined, chrome.hole, chrome.line, chrome.carried];
        let buttons = [before.remove, self.remove].map(|button| button.map(|button| button.area));
        let is_new_button = before.remove != self.remove;

        let moved = areas(before).into_iter().zip(areas(self)).filter(|(before, now)| before != now);
        let changed = moved.flat_map(|(before, now)| [before, now]);
        let all = changed.chain(buttons.into_iter().filter(|_| is_new_button));

        all.flatten().map(|area| area.inflated(reach)).collect()
    }
}

pub fn landing_line(line: Rect, scale: Scale, room: Rect) -> Rect {
    let half = scale.px(LANDING_THICKNESS).max(2) / 2;

    let thick = match line.width() == 0 {
        true => Rect { left: line.left - half, right: line.right + half, ..line },
        false => Rect { top: line.top - half, bottom: line.bottom + half, ..line },
    };

    thick.moved_inside(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPOT: Rect = Rect { left: 100, top: 50, right: 300, bottom: 150 };
    const PLAIN: Scale = Scale::from_dpi(96);

    #[test]
    fn a_capture_is_lifted_only_past_the_slop_and_shrinks_around_the_pointer() {
        let mut carry = Carry::of((Piece::default(), SPOT), Vec::new(), Point { x: 150, y: 100 });
        carry.pull(Point { x: 155, y: 104 }, LIFT_SLOP);
        let was_lifted = carry.is_lifted();
        carry.pull(Point { x: 400, y: 200 }, LIFT_SLOP);

        assert!(!was_lifted && carry.is_lifted());
        assert_eq!(carry.place(SPOT), Rect { left: 370, top: 170, right: 490, bottom: 230 });
    }

    #[test]
    fn the_x_stands_in_the_corner_of_a_capture_and_not_on_one_too_small_for_it() {
        let button = RemoveButton::on(SPOT, PLAIN, Point { x: 280, y: 70 }).unwrap();

        assert_eq!(button.area, Rect { left: 268, top: 56, right: 294, bottom: 82 });
        assert!(button.is_hovered);
        assert_eq!(RemoveButton::on(Rect { right: 130, ..SPOT }, PLAIN, Point::default()), None);
    }

    #[test]
    fn the_landing_line_stays_whole_inside_the_picture() {
        let room = Rect { left: 0, top: 0, right: 300, bottom: 200 };
        let line = Rect { left: 0, right: 0, ..SPOT };

        assert_eq!(landing_line(line, PLAIN, room), Rect { left: 0, right: 4, ..SPOT });
    }
}
