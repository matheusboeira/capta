use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{Win32::Foundation::HWND, core::Result};

use super::{editor_window, join_shelf::small_copy};
use crate::{
    application::{caption::WindowState, viewport::Viewport},
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
    },
    infrastructure::frame::Frame,
};

#[derive(Default)]
pub struct SidePanel {
    room: Cell<Size>,
    growth: Cell<Rect>,
    miniature: RefCell<Option<Miniature>>,
}

struct Miniature {
    card: Rect,
    size: Size,
    picture: Rc<Image>,
}

impl SidePanel {
    pub fn make_room(&self, window: HWND, room: Size, viewport: Viewport) -> bool {
        let before = self.room.replace(room);

        if before == room {
            return false;
        }

        if editor_window::state_of(window) == WindowState::Restored {
            let standing = editor_window::standing_of(window);
            let around = standing.work.union(standing.window);
            editor_window::place(window, self.resized(standing.window, before, (viewport, around)));
        }

        true
    }

    pub fn beside(&self, viewport: Viewport, before: Viewport) -> Viewport {
        let stage = viewport.stage();
        let left = stage.left + self.room.get().width;

        viewport.on_stage(Rect { left, ..stage }).scrolled_to(before.scroll())
    }

    pub fn smallest_window(&self, alone: Size, title: i32, tallest: i32) -> Size {
        let room = self.room.get();

        Size {
            width: alone.width + room.width,
            height: alone.height.max((title + room.height).min(tallest)),
        }
    }

    pub fn miniature_of(&self, picture: &Frame, card: Rect, size: Size) -> Option<Rc<Image>> {
        let mut kept = self.miniature.borrow_mut();
        let current = kept.take().filter(|one| (one.card, one.size) == (card, size));
        let drawn = || top_of(picture, card, size).map(|picture| Miniature { card, size, picture });
        *kept = current.or_else(|| drawn().ok());

        kept.as_ref().map(|one| Rc::clone(&one.picture))
    }

    pub fn forget_the_miniature(&self) {
        self.miniature.take();
    }

    pub fn show_the_paper(&self, window: HWND, viewport: Viewport) {
        if editor_window::state_of(window) == WindowState::Restored {
            let standing = editor_window::standing_of(window);
            let around = standing.work.union(standing.window);
            editor_window::place(window, grown_for_the_paper(standing.window, viewport, around));
        }
    }

    fn resized(&self, window: Rect, before: Size, (viewport, around): (Viewport, Rect)) -> Rect {
        let room = self.room.get();

        if room == Size::default() {
            return shifted(window, self.growth.take(), -1);
        }

        let roomy = grown_for_the_paper(window, viewport, around);
        let more = Size { width: room.width - before.width, ..room };
        let grown = grown_for(more, roomy, viewport.stage().top, around);
        self.growth.set(shifted(shifted(grown, roomy, -1), self.growth.get(), 1));

        grown
    }
}

fn grown_for_the_paper(window: Rect, viewport: Viewport, around: Rect) -> Rect {
    let (stage, wanted) = (viewport.stage().size(), viewport.stage_for_the_paper());

    let size = Size {
        width: (window.width() + wanted.width - stage.width).min(around.width()),
        height: (window.height() + wanted.height - stage.height).min(around.height()),
    };

    let corner = Point {
        x: window.left - (size.width - window.width()) / 2,
        y: window.top - (size.height - window.height()) / 2,
    };

    Rect::sized(corner, size).moved_inside(around)
}

fn grown_for(room: Size, window: Rect, title: i32, around: Rect) -> Rect {
    let size = Size {
        width: (window.width() + room.width).min(around.width()),
        height: window.height().max((title + room.height).min(around.height())),
    };

    let corner = Point { x: window.right - size.width, y: window.top };

    Rect::sized(corner, size).moved_inside(around)
}

fn shifted(area: Rect, by: Rect, times: i32) -> Rect {
    Rect {
        left: area.left + times * by.left,
        top: area.top + times * by.top,
        right: area.right + times * by.right,
        bottom: area.bottom + times * by.bottom,
    }
}

fn top_of(picture: &Frame, card: Rect, size: Size) -> Result<Rc<Image>> {
    let whole = Rect::sized(Point::default(), card.size());
    let part = card.size().part_to_fill(size).unwrap_or(whole).translated(card.origin());

    small_copy(picture, part, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Scale;

    const NONE: Size = Size { width: 0, height: 0 };
    const ROOM: Size = Size { width: 211, height: 496 };
    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };
    const WINDOW: Rect = Rect { left: 500, top: 300, right: 1400, bottom: 1000 };

    const PICTURE: Size = Size { width: 800, height: 600 };

    fn shown_in(window: Rect, picture: Size) -> Viewport {
        let stage = Rect {
            left: 56,
            top: 36,
            right: window.width(),
            bottom: window.height(),
        };

        Viewport::of_a_page(picture, stage, Scale::from_dpi(96))
    }

    #[test]
    fn the_window_grows_to_the_left_for_the_panel_and_comes_back_where_it_was() {
        let panel = SidePanel::default();
        panel.room.set(ROOM);
        let grown = panel.resized(WINDOW, NONE, (shown_in(WINDOW, PICTURE), WORK));
        panel.room.set(Size::default());
        let back = panel.resized(grown, ROOM, (shown_in(WINDOW, PICTURE), WORK));

        assert_eq!(grown, Rect { left: 289, ..WINDOW });
        assert_eq!(back, WINDOW);
        assert_eq!(panel.resized(back, NONE, (shown_in(WINDOW, PICTURE), WORK)), WINDOW);
    }

    #[test]
    fn one_panel_in_the_place_of_another_leaves_the_window_as_it_is_and_it_still_comes_back() {
        let panel = SidePanel::default();
        panel.room.set(ROOM);
        let first = panel.resized(WINDOW, NONE, (shown_in(WINDOW, PICTURE), WORK));
        panel.room.set(Size { height: 377, ..ROOM });
        let second = panel.resized(first, ROOM, (shown_in(WINDOW, PICTURE), WORK));
        panel.room.set(NONE);

        assert_eq!(second, first);
        assert_eq!(panel.resized(second, ROOM, (shown_in(WINDOW, PICTURE), WORK)), WINDOW);
    }

    #[test]
    fn the_window_also_grows_from_its_middle_to_show_the_paper_at_actual_size() {
        let paper = Rect { left: -60, top: -40, right: 860, bottom: 640 };
        let panel = SidePanel::default();
        panel.room.set(ROOM);
        let grown = panel.resized(WINDOW, NONE, (shown_in(WINDOW, PICTURE).around(paper), WORK));
        panel.room.set(Size::default());

        assert_eq!(grown, Rect { left: 442 - 211, top: 260, right: 1458, bottom: 1032 });
        assert_eq!(panel.resized(grown, ROOM, (shown_in(WINDOW, PICTURE), WORK)), Rect { left: 442, ..grown });
    }

    #[test]
    fn a_window_at_the_edge_or_too_short_moves_inside_the_screen_and_still_comes_back() {
        let short = Rect { left: 40, top: 700, right: 640, bottom: 1000 };
        let panel = SidePanel::default();
        panel.room.set(ROOM);
        let small = Size { width: 100, height: 60 };
        let grown = panel.resized(short, NONE, (shown_in(short, small), WORK));
        panel.room.set(Size::default());
        let pulled = Rect { right: grown.right + 50, ..grown };

        assert_eq!(grown, Rect { left: 0, top: 500, right: 811, bottom: 1032 });
        assert_eq!(panel.resized(pulled, ROOM, (shown_in(short, small), WORK)), Rect { right: 690, ..short });
    }

    #[test]
    fn a_window_as_wide_as_the_screen_keeps_its_width() {
        assert_eq!(grown_for(ROOM, WORK, 36, WORK), WORK);
    }

    #[test]
    fn the_window_never_gets_shorter_than_the_panel_unless_the_screen_is() {
        let alone = Size { width: 500, height: 441 };
        let panel = SidePanel::default();
        let without = panel.smallest_window(alone, 36, 1032);
        panel.room.set(ROOM);

        assert_eq!(without, alone);
        assert_eq!(panel.smallest_window(alone, 36, 1032), Size { width: 711, height: 532 });
        assert_eq!(panel.smallest_window(alone, 36, 480), Size { width: 711, height: 480 });
    }

    #[test]
    fn the_miniature_shows_the_top_of_a_tall_card_and_is_drawn_once() {
        let mut picture = Frame::blank(Size { width: 100, height: 1000 }).unwrap();
        picture.fill(Rect { left: 0, top: 0, right: 100, bottom: 200 }, Point::default(), 0xFFFF_FFFF);
        let (panel, card) = (SidePanel::default(), picture.bounds());
        let miniature = panel.miniature_of(&picture, card, Size { width: 10, height: 20 }).unwrap();
        let again = panel.miniature_of(&picture, card, Size { width: 10, height: 20 }).unwrap();

        assert_eq!((miniature.width, miniature.height), (10, 20));
        assert!(miniature.bgra_pixels.iter().all(|pixel| *pixel == 0xFFFF_FFFF));
        assert!(Rc::ptr_eq(&miniature, &again));
    }
}
