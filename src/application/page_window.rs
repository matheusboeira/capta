use super::{
    caption::WindowState,
    picture_map::{PictureMap, rail_beside, rail_width},
    viewport::{PAGE_MARGINS, Viewport},
    window_bar::bar_height,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    spine::spine_width,
};

pub const SHORTEST_EDITOR: i32 = 400;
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
    pub narrowest: i32,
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
            width: self.narrowest,
            height: self.scale.px(SHORTEST_EDITOR),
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
            left: spine_width(self.scale),
            right: self.rail(window).left,
            ..self.under_the_bar(window)
        }
    }

    fn width_in(&self, room: i32) -> i32 {
        let around = 2 * self.scale.px(PAGE_MARGINS.width) + spine_width(self.scale) + rail_width(self.scale);
        let wanted = (self.picture.width + around).max(self.narrowest);

        wanted.min(room * WIDEST_SHARE / PERCENT)
    }

    fn height_in(&self, room: i32) -> i32 {
        let wanted = bar_height(self.scale) + self.picture.height + 2 * self.scale.px(PAGE_MARGINS.height);

        wanted.max(self.scale.px(SHORTEST_EDITOR)).min(room * TALLEST_SHARE / PERCENT)
    }

    fn rail(&self, window: Size) -> Rect {
        rail_beside(self.under_the_bar(window), self.scale)
    }

    fn under_the_bar(&self, window: Size) -> Rect {
        Rect {
            top: bar_height(self.scale),
            ..Rect::sized(Point::default(), window)
        }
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
            narrowest: 440,
        }
    }

    #[test]
    fn the_window_opens_as_wide_as_the_page_the_tools_and_its_map_in_the_middle_of_the_screen() {
        assert_eq!(page(820, 2960).opened_in(WORK), Rect { left: 371, top: 61, right: 1365, bottom: 754 });
    }

    #[test]
    fn a_page_too_wide_leaves_a_strip_of_the_screen_at_each_side() {
        let window = page(2400, 2960).opened_in(WORK);

        assert_eq!((window.left, window.width()), (146, 1443));
    }

    #[test]
    fn a_small_page_still_has_room_for_the_tools_and_the_bar() {
        let window = page(200, 150).opened_in(WORK);

        assert_eq!(window.size(), Size { width: 440, height: 400 });
        assert_eq!(page(820, 2960).smallest_window(), window.size());
    }

    #[test]
    fn a_short_page_opens_in_a_window_of_its_height() {
        assert_eq!(page(820, 450).opened_in(WORK).height(), 36 + 28 + 450 + 28);
    }

    #[test]
    fn the_page_stands_between_the_tools_and_the_map_whatever_size_the_window_gets() {
        let page = page(820, 2960);
        let maximized = Size { width: 1536, height: 816 };

        assert_eq!(page.stage(maximized), Rect { left: 56, top: 36, right: 1458, bottom: 816 });
        assert_eq!(page.map(maximized).unwrap().rail(), Rect { left: 1458, top: 36, right: 1536, bottom: 816 });
    }
}
