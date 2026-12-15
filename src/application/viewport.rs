use crate::domain::geometry::{Point, Rect, Scale, Size};

const MARGIN: i32 = 40;
const SCROLL_STEP: i32 = 120;
const BAR_WIDTH: i32 = 6;
const BAR_INSET: i32 = 8;
const SMALLEST_BAR: i32 = 24;
const ACTUAL_SIZE: [i32; 1] = [1];
const ZOOMS: [i32; 4] = [1, 2, 3, 4];
const PERCENT: i32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    picture: Size,
    stage: Rect,
    scale: Scale,
    zooms: &'static [i32],
    level: usize,
    scroll: Point,
    margin: i32,
    is_centered: bool,
}

impl Viewport {
    pub fn new(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport {
            picture,
            stage,
            scale,
            zooms: &ACTUAL_SIZE,
            level: 0,
            scroll: Point::default(),
            margin: MARGIN,
            is_centered: true,
        }
    }

    pub fn zoomable(self) -> Viewport {
        Viewport { zooms: &ZOOMS, ..self }
    }

    pub fn in_place(self) -> Viewport {
        Viewport { margin: 0, is_centered: false, ..self }
    }

    pub fn at(self, zoom: i32, row: i32) -> Viewport {
        let level = self.zooms.iter().position(|level| *level == zoom).unwrap_or(self.level);
        let zoomed = Viewport { level, ..self };

        Viewport { scroll: Point { x: 0, y: row * zoomed.zoom() }, ..zoomed }.clamped()
    }

    pub fn scale(self) -> Scale {
        self.scale
    }

    pub fn stage(self) -> Rect {
        self.stage
    }

    pub fn zoom(self) -> i32 {
        self.zooms[self.level]
    }

    pub fn percent(self) -> i32 {
        self.zoom() * PERCENT
    }

    pub fn can_zoom(self) -> bool {
        self.zooms.len() > 1
    }

    pub fn on_picture(self, at: Point) -> Point {
        let (origin, zoom) = (self.origin(), self.zoom());

        Point {
            x: (at.x - origin.x).div_euclid(zoom),
            y: (at.y - origin.y).div_euclid(zoom),
        }
    }

    pub fn area_on_picture(self, area: Rect) -> Rect {
        let (origin, zoom) = (self.origin(), self.zoom());
        let after = |end: i32, start: i32| (end - start + zoom - 1).div_euclid(zoom);

        Rect {
            left: (area.left - origin.x).div_euclid(zoom),
            top: (area.top - origin.y).div_euclid(zoom),
            right: after(area.right, origin.x),
            bottom: after(area.bottom, origin.y),
        }
    }

    pub fn area_on_window(self, area: Rect) -> Rect {
        let (origin, zoom) = (self.origin(), self.zoom());

        Rect {
            left: origin.x + area.left * zoom,
            top: origin.y + area.top * zoom,
            right: origin.x + area.right * zoom,
            bottom: origin.y + area.bottom * zoom,
        }
    }

    pub fn point_on_window(self, at: Point) -> Point {
        let (origin, zoom) = (self.origin(), self.zoom());

        Point { x: origin.x + at.x * zoom, y: origin.y + at.y * zoom }
    }

    pub fn length_on_picture(self, length: i32) -> i32 {
        (length + self.zoom() - 1) / self.zoom()
    }

    pub fn can_scroll(self) -> bool {
        self.farthest().y > 0
    }

    pub fn can_scroll_across(self) -> bool {
        self.farthest().x > 0
    }

    pub fn scrolled(self, steps: i32) -> Viewport {
        let by = Point { x: 0, y: steps * self.scale.px(SCROLL_STEP) };

        Viewport { scroll: self.scroll.translated(by.opposite()), ..self }.clamped()
    }

    pub fn scrolled_across(self, steps: i32) -> Viewport {
        let by = Point { x: steps * self.scale.px(SCROLL_STEP), y: 0 };

        Viewport { scroll: self.scroll.translated(by.opposite()), ..self }.clamped()
    }

    pub fn zoomed(self, steps: i32, at: Point) -> Viewport {
        let level = self.level.saturating_add_signed(steps as isize).min(self.zooms.len() - 1);
        let zoomed = Viewport { level, ..self };
        let (before, after, origin) = (self.zoom(), zoomed.zoom(), self.origin());
        let kept = |at: i32, origin: i32| at - (at - origin) * after / before;
        let wanted = Point { x: kept(at.x, origin.x), y: kept(at.y, origin.y) };
        let margin = Point { x: self.stage.left, y: self.stage.top }.translated(diagonal(self.scale.px(self.margin)));

        Viewport { scroll: margin.translated(wanted.opposite()), ..zoomed }.clamped()
    }

    pub fn scroll_bars(self) -> Vec<Rect> {
        let width = self.scale.px(BAR_WIDTH);
        let inset = self.scale.px(BAR_INSET);
        let (stage, farthest) = (self.stage, self.farthest());

        let down = self.bar(stage.height(), self.scroll.y, farthest.y).map(|(start, length)| {
            let origin = Point { x: stage.right - inset - width, y: stage.top + start };

            Rect::sized(origin, Size { width, height: length })
        });

        let across = self.bar(stage.width(), self.scroll.x, farthest.x).map(|(start, length)| {
            let origin = Point { x: stage.left + start, y: stage.bottom - inset - width };

            Rect::sized(origin, Size { width: length, height: width })
        });

        [down, across].into_iter().flatten().collect()
    }

    fn bar(self, room: i32, scroll: i32, farthest: i32) -> Option<(i32, i32)> {
        let farthest = Some(farthest).filter(|farthest| *farthest > 0)?;
        let inset = self.scale.px(BAR_INSET);
        let track = room - 2 * inset;
        let length = share(track, room, farthest + room).max(self.scale.px(SMALLEST_BAR)).min(track);

        Some((inset + share(track - length, scroll, farthest), length))
    }

    fn shown(self) -> Size {
        Size {
            width: self.picture.width * self.zoom(),
            height: self.picture.height * self.zoom(),
        }
    }

    fn origin(self) -> Point {
        let shown = self.shown();
        let x = self.offset(shown.width, self.stage.width(), self.scroll.x);
        let y = self.offset(shown.height, self.stage.height(), self.scroll.y);

        Point { x: self.stage.left + x, y: self.stage.top + y }
    }

    fn offset(self, shown: i32, room: i32, scroll: i32) -> i32 {
        if shown > room {
            return self.scale.px(self.margin) - scroll;
        }

        if !self.is_centered {
            return 0;
        }

        (room - shown) / 2
    }

    fn farthest(self) -> Point {
        let shown = self.shown();
        let past = |shown: i32, room: i32| Some(shown - room).filter(|overflow| *overflow > 0);
        let farthest = |shown, room| past(shown, room).map_or(0, |overflow| overflow + 2 * self.scale.px(self.margin));

        Point {
            x: farthest(shown.width, self.stage.width()),
            y: farthest(shown.height, self.stage.height()),
        }
    }

    fn clamped(self) -> Viewport {
        let farthest = self.farthest();
        let scroll = Point {
            x: self.scroll.x.clamp(0, farthest.x),
            y: self.scroll.y.clamp(0, farthest.y),
        };

        Viewport { scroll, ..self }
    }
}

fn diagonal(distance: i32) -> Point {
    Point { x: distance, y: distance }
}

fn share(length: i32, part: i32, whole: i32) -> i32 {
    (i64::from(length) * i64::from(part) / i64::from(whole.max(1))) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Size = Size { width: 1920, height: 1080 };
    const WINDOW: Size = Size { width: 1440, height: 900 };
    const PAGE: Size = Size { width: 960, height: 2600 };
    const SCROLL_UP: i32 = 1;
    const SCROLL_DOWN: i32 = -1;

    fn viewport(picture: Size, window: Size) -> Viewport {
        Viewport::new(picture, Rect::sized(Point::default(), window), Scale::from_dpi(96))
    }

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn view(viewport: Viewport) -> Rect {
        viewport.area_on_picture(viewport.stage())
    }

    #[test]
    fn a_picture_the_size_of_the_window_stays_where_it_is() {
        let screen = viewport(SCREEN, SCREEN);

        assert_eq!(view(screen), Rect { left: 0, top: 0, right: 1920, bottom: 1080 });
        assert_eq!(screen.on_picture(point(700, 300)), point(700, 300));
        assert!(!screen.can_scroll());
        assert_eq!(screen.scrolled(SCROLL_DOWN), screen);
        assert_eq!(screen.scroll_bars(), Vec::new());
        assert!(!screen.can_zoom());
        assert_eq!(screen.zoomed(1, point(700, 300)), screen);
    }

    #[test]
    fn a_short_picture_sits_in_the_middle_of_the_window() {
        let short = viewport(Size { width: 960, height: 600 }, WINDOW);

        assert_eq!(short.on_picture(point(240, 150)), point(0, 0));
        assert!(!short.can_scroll());
    }

    #[test]
    fn a_tall_picture_starts_below_a_margin_and_scrolls_to_a_margin_past_its_end() {
        let page = viewport(PAGE, WINDOW);

        assert_eq!(view(page), Rect { left: -240, top: -40, right: 1200, bottom: 860 });
        assert_eq!(view(page.scrolled(SCROLL_DOWN)).top, 80);
        assert_eq!(page.scrolled(SCROLL_UP), page);
        assert_eq!(view(page.scrolled(100 * SCROLL_DOWN)).bottom, 2600 + 40);
    }

    #[test]
    fn points_and_areas_move_between_the_window_and_the_picture() {
        let page = viewport(PAGE, WINDOW).scrolled(SCROLL_DOWN);
        let corner = Rect { left: 0, top: 0, right: 10, bottom: 10 };

        assert_eq!(page.on_picture(point(240, 40)), point(0, 120));
        assert_eq!(page.area_on_window(corner), Rect { left: 240, top: -80, right: 250, bottom: -70 });
        assert_eq!(page.area_on_picture(page.area_on_window(corner)), corner);
    }

    #[test]
    fn the_scroll_bar_shows_how_far_the_picture_has_scrolled() {
        let page = viewport(PAGE, WINDOW);
        let end = page.scrolled(100 * SCROLL_DOWN);

        assert_eq!(page.scroll_bars(), vec![Rect { left: 1426, top: 8, right: 1432, bottom: 304 }]);
        assert_eq!(end.scroll_bars(), vec![Rect { left: 1426, top: 596, right: 1432, bottom: 892 }]);
    }

    #[test]
    fn a_stage_below_a_title_bar_keeps_the_picture_and_its_scroll_bar_under_the_bar() {
        let stage = Rect { left: 0, top: 32, right: 1440, bottom: 900 };
        let page = Viewport::new(PAGE, stage, Scale::from_dpi(96));
        let short = Viewport::new(Size { width: 960, height: 468 }, stage, Scale::from_dpi(96));
        let bar = page.scroll_bars()[0];

        assert_eq!(view(page), Rect { left: -240, top: -40, right: 1200, bottom: 828 });
        assert_eq!(page.on_picture(point(240, 72)), point(0, 0));
        assert_eq!(view(page.scrolled(100 * SCROLL_DOWN)).bottom, 2600 + 40);
        assert_eq!((bar.top, bar.right), (40, 1432));
        assert_eq!(short.on_picture(point(240, 232)), point(0, 0));
    }

    #[test]
    fn zooming_in_keeps_the_pixel_under_the_pointer_where_it_was() {
        let short = viewport(Size { width: 960, height: 600 }, WINDOW).zoomable();
        let pointer = point(700, 450);
        let pixel = short.on_picture(pointer);
        let twice = short.zoomed(1, pointer);
        let four_times = twice.zoomed(2, pointer);

        assert_eq!((twice.percent(), four_times.percent()), (200, 400));
        assert_eq!(twice.on_picture(pointer), pixel);
        assert_eq!(four_times.on_picture(pointer), pixel);
        assert_eq!(four_times.point_on_window(pixel), point(700, 450));
        assert_eq!(four_times.zoomed(1, pointer), four_times);
        assert_eq!(four_times.zoomed(-3, pointer), short);
    }

    #[test]
    fn a_zoomed_picture_wider_than_the_window_scrolls_across_with_its_own_bar() {
        let short = viewport(Size { width: 960, height: 600 }, WINDOW).zoomable();
        let twice = short.zoomed(1, point(240, 150));
        let bars = twice.scroll_bars();

        assert!(twice.can_scroll() && twice.can_scroll_across());
        assert_eq!(twice.on_picture(point(40, 40)), point(0, 0));
        assert_eq!(twice.scrolled_across(SCROLL_DOWN).on_picture(point(40, 40)), point(60, 0));
        assert_eq!(twice.scrolled_across(100 * SCROLL_DOWN).on_picture(point(1400, 40)).x, 960);
        assert_eq!(bars.len(), 2);
        assert_eq!((bars[1].left, bars[1].bottom), (8, 892));
    }

    #[test]
    fn a_zoomed_area_covers_every_window_pixel_it_touches_on_the_picture() {
        let twice = viewport(Size { width: 960, height: 600 }, WINDOW).zoomable().zoomed(1, point(240, 150));
        let picture = Rect { left: 10, top: 20, right: 30, bottom: 40 };
        let on_window = twice.area_on_window(picture);

        assert_eq!(on_window.size(), Size { width: 40, height: 40 });
        assert_eq!(twice.area_on_picture(on_window), picture);
        assert_eq!(twice.area_on_picture(on_window.inflated(1)), picture.inflated(1));
        assert_eq!((twice.length_on_picture(10), twice.length_on_picture(11)), (5, 6));
    }

    #[test]
    fn a_picture_shown_in_place_starts_at_the_row_and_zoom_of_the_pin_with_no_margin() {
        let stage = Rect::sized(point(1, 33), Size { width: 960, height: 400 });
        let shown = Viewport::new(PAGE, stage, Scale::from_dpi(96)).zoomable().in_place().at(2, 100);

        assert_eq!(shown.percent(), 200);
        assert_eq!(shown.on_picture(point(1, 33)), point(0, 100));
        assert_eq!(shown.on_picture(point(961, 433)), point(480, 300));
    }

    #[test]
    fn a_small_picture_shown_in_place_sits_at_the_top_left_corner_instead_of_the_middle() {
        let stage = Rect::sized(point(1, 33), Size { width: 511, height: 136 });
        let shown = Viewport::new(Size { width: 511, height: 125 }, stage, Scale::from_dpi(96)).in_place();

        assert_eq!(
            shown.area_on_window(Rect::sized(Point::default(), Size { width: 511, height: 125 })),
            Rect::sized(point(1, 33), Size { width: 511, height: 125 })
        );
        assert!(shown.scroll_bars().is_empty());
    }
}
