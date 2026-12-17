use super::{
    caption::WindowState,
    picture_map::{PictureMap, rail_beside, rail_width},
    viewport::Viewport,
};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const ROOM_AROUND_THE_PAGE: Size = Size { width: 40, height: 116 };
const SHORTEST: i32 = 400;
const WIDEST_SHARE: i32 = 94;
const TALLEST_SHARE: i32 = 85;
const PERCENT: i32 = 100;

pub trait Room {
    fn settled(&self, viewport: Viewport, window: Size, state: WindowState) -> Viewport;
    fn map(&self, window: Size) -> Option<PictureMap>;
    fn smallest_window(&self) -> Size;
}

#[derive(Clone, Copy)]
pub struct PageWindow {
    pub picture: Size,
    pub scale: Scale,
    pub title_bar: i32,
    pub narrowest_toolbar: i32,
}

impl Room for PageWindow {
    fn settled(&self, viewport: Viewport, window: Size, _state: WindowState) -> Viewport {
        viewport.on_stage(self.stage(window))
    }

    fn map(&self, window: Size) -> Option<PictureMap> {
        Some(PictureMap::new(self.picture, self.rail(window), self.scale))
    }

    fn smallest_window(&self) -> Size {
        Size {
            width: self.narrowest_toolbar + self.beside_the_page(),
            height: self.scale.px(SHORTEST),
        }
    }
}

impl PageWindow {
    pub fn opened_in(&self, work: Rect) -> Rect {
        let size = Size {
            width: self.width_in(work.width()),
            height: self.height_in(work.height()),
        };

        let origin = Point {
            x: work.left + (work.width() - size.width) / 2,
            y: work.top + (work.height() - size.height) / 2,
        };

        Rect::sized(origin, size)
    }

    fn stage(&self, window: Size) -> Rect {
        Rect {
            right: self.rail(window).left,
            ..self.under_the_title(window)
        }
    }

    fn width_in(&self, room: i32) -> i32 {
        let wanted = self.picture.width.max(self.narrowest_toolbar) + self.beside_the_page();

        wanted.min(room * WIDEST_SHARE / PERCENT)
    }

    fn beside_the_page(&self) -> i32 {
        self.scale.px(ROOM_AROUND_THE_PAGE.width) + rail_width(self.scale)
    }

    fn height_in(&self, room: i32) -> i32 {
        let wanted = self.title_bar + self.picture.height + self.scale.px(ROOM_AROUND_THE_PAGE.height);

        wanted.max(self.scale.px(SHORTEST)).min(room * TALLEST_SHARE / PERCENT)
    }

    fn rail(&self, window: Size) -> Rect {
        rail_beside(self.under_the_title(window), self.scale)
    }

    fn under_the_title(&self, window: Size) -> Rect {
        Rect { top: self.title_bar, ..Rect::sized(Point::default(), window) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect { left: 100, top: 0, right: 1636, bottom: 816 };

    fn page(width: i32, height: i32) -> PageWindow {
        PageWindow {
            picture: Size { width, height },
            scale: Scale::from_dpi(96),
            title_bar: 32,
            narrowest_toolbar: 440,
        }
    }

    #[test]
    fn the_window_opens_as_wide_as_the_page_and_its_map_in_the_middle_of_the_screen() {
        assert_eq!(page(820, 2960).opened_in(WORK), Rect { left: 390, top: 61, right: 1346, bottom: 754 });
    }

    #[test]
    fn a_page_too_wide_leaves_a_strip_of_the_screen_at_each_side() {
        let window = page(2400, 2960).opened_in(WORK);

        assert_eq!((window.left, window.width()), (146, 1443));
    }

    #[test]
    fn a_small_page_still_has_room_for_the_toolbar_and_the_map() {
        let window = page(200, 150).opened_in(WORK);

        assert_eq!(window.size(), Size { width: 576, height: 400 });
        assert_eq!(page(820, 2960).smallest_window(), window.size());
    }

    #[test]
    fn a_short_page_opens_in_a_window_of_its_height() {
        assert_eq!(page(820, 450).opened_in(WORK).height(), 32 + 450 + 116);
    }

    #[test]
    fn the_page_and_the_map_share_whatever_size_the_window_gets() {
        let page = page(820, 2960);
        let maximized = Size { width: 1536, height: 816 };

        assert_eq!(page.stage(maximized), Rect { left: 0, top: 32, right: 1440, bottom: 816 });
        assert_eq!(page.map(maximized).unwrap().rail(), Rect { left: 1440, top: 32, right: 1536, bottom: 816 });
    }
}
