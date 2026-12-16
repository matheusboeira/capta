use crate::domain::geometry::{Point, Rect, Scale, Size};

const PAGE_MARGINS: Margins = Margins { side: 12, top: 20, bottom: 96 };
const NO_MARGINS: Margins = Margins { side: 0, top: 0, bottom: 0 };
const SCROLL_STEP: i32 = 120;
const BAR_WIDTH: i32 = 6;
const BAR_INSET: i32 = 8;
const SMALLEST_BAR: i32 = 24;
pub const ACTUAL_SIZE: i32 = 1000;
const ONLY_ACTUAL_SIZE: [i32; 1] = [ACTUAL_SIZE];
const ZOOMS: [i32; 10] = [200, 330, 500, 670, 750, 1000, 1500, 2000, 3000, 4000];
const SMALLEST_ZOOM: i32 = 1;
const PER_PERCENT: i32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Margins {
    side: i32,
    top: i32,
    bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    picture: Size,
    stage: Rect,
    scale: Scale,
    zooms: &'static [i32],
    zoom: i32,
    scroll: Point,
    margins: Margins,
}

impl Viewport {
    pub fn new(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport {
            picture,
            stage,
            scale,
            zooms: &ONLY_ACTUAL_SIZE,
            zoom: ACTUAL_SIZE,
            scroll: Point::default(),
            margins: NO_MARGINS,
        }
    }

    pub fn of_a_page(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport {
            zooms: &ZOOMS,
            margins: PAGE_MARGINS,
            ..Viewport::new(picture, stage, scale)
        }
    }

    pub fn of_a_pin(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport { zooms: &ZOOMS, ..Viewport::new(picture, stage, scale) }
    }

    pub fn at(self, zoom: i32, row: i32) -> Viewport {
        let zoomed = Viewport { zoom, ..self };

        Viewport {
            scroll: Point { x: 0, y: zoomed.zoomed_length(row) },
            ..zoomed
        }
        .clamped()
    }

    pub fn on_stage(self, stage: Rect) -> Viewport {
        Viewport { stage, ..self }.clamped()
    }

    pub fn scale(self) -> Scale {
        self.scale
    }

    pub fn stage(self) -> Rect {
        self.stage
    }

    pub fn zoom(self) -> i32 {
        self.zoom
    }

    pub fn percent(self) -> i32 {
        (self.zoom + PER_PERCENT / 2) / PER_PERCENT
    }

    pub fn can_zoom(self) -> bool {
        self.zooms.len() > 1
    }

    pub fn on_picture(self, at: Point) -> Point {
        let origin = self.origin();

        Point {
            x: self.first_pixel(at.x - origin.x),
            y: self.first_pixel(at.y - origin.y),
        }
    }

    pub fn area_on_picture(self, area: Rect) -> Rect {
        let origin = self.origin();

        Rect {
            left: self.first_pixel(area.left - origin.x),
            top: self.first_pixel(area.top - origin.y),
            right: self.pixels_through(area.right - origin.x),
            bottom: self.pixels_through(area.bottom - origin.y),
        }
    }

    pub fn area_on_window(self, area: Rect) -> Rect {
        let from = self.point_on_window(area.origin());
        let to = self.point_on_window(Point { x: area.right, y: area.bottom });

        Rect { left: from.x, top: from.y, right: to.x, bottom: to.y }
    }

    pub fn shown_picture(self) -> Option<Rect> {
        self.area_on_picture(self.stage).intersection(Rect::sized(Point::default(), self.picture))
    }

    pub fn point_on_window(self, at: Point) -> Point {
        self.origin().translated(Point { x: self.zoomed_length(at.x), y: self.zoomed_length(at.y) })
    }

    pub fn length_on_picture(self, length: i32) -> i32 {
        self.pixels_through(length)
    }

    pub fn can_scroll(self) -> bool {
        self.farthest().y > 0
    }

    pub fn can_scroll_across(self) -> bool {
        self.farthest().x > 0
    }

    pub fn scrolled(self, steps: i32) -> Viewport {
        let by = Point { x: 0, y: -steps * self.scale.px(SCROLL_STEP) };

        self.scrolled_to(self.scroll.translated(by))
    }

    pub fn scrolled_across(self, steps: i32) -> Viewport {
        let by = Point { x: -steps * self.scale.px(SCROLL_STEP), y: 0 };

        self.scrolled_to(self.scroll.translated(by))
    }

    pub fn centered_on(self, at: Point) -> Viewport {
        let middle = self.stage.center();
        let shown = Point { x: self.zoomed_length(at.x), y: self.zoomed_length(at.y) };

        self.scrolled_to(self.corner().translated(shown).translated(middle.opposite()))
    }

    pub fn zoomed(self, steps: i32, at: Point) -> Viewport {
        let count = steps.unsigned_abs() as usize;

        let next = match steps.signum() {
            1 => self.zooms.iter().filter(|zoom| **zoom > self.zoom).take(count).last(),
            -1 => self.zooms.iter().rev().filter(|zoom| **zoom < self.zoom).take(count).last(),
            _ => None,
        };

        next.map_or(self, |zoom| self.zoomed_to(*zoom, at))
    }

    pub fn at_actual_size(self) -> Viewport {
        self.zoomed_to(ACTUAL_SIZE, self.stage.center())
    }

    pub fn fitted(self) -> Viewport {
        let room = self.room();
        let share = |room: i32, length: i32| room * ACTUAL_SIZE / length.max(1);
        let zoom = share(room.width, self.picture.width).min(share(room.height, self.picture.height));

        self.at(zoom.clamp(SMALLEST_ZOOM, ACTUAL_SIZE), 0)
    }

    pub fn scroll_bars(self) -> Vec<Rect> {
        [self.bar_down(), self.bar_across()].into_iter().flatten().collect()
    }

    fn bar_down(self) -> Option<Rect> {
        let (start, length) = self.bar(self.stage.height(), self.scroll.y, self.farthest().y)?;
        let width = self.scale.px(BAR_WIDTH);
        let x = self.stage.right - self.scale.px(BAR_INSET) - width;

        Some(Rect::sized(Point { x, y: self.stage.top + start }, Size { width, height: length }))
    }

    pub fn bar_across(self) -> Option<Rect> {
        let (start, length) = self.bar(self.stage.width(), self.scroll.x, self.farthest().x)?;
        let height = self.scale.px(BAR_WIDTH);
        let y = self.stage.bottom - self.scale.px(BAR_INSET) - height;

        Some(Rect::sized(Point { x: self.stage.left + start, y }, Size { width: length, height }))
    }

    fn bar(self, room: i32, scroll: i32, farthest: i32) -> Option<(i32, i32)> {
        let farthest = Some(farthest).filter(|farthest| *farthest > 0)?;
        let inset = self.scale.px(BAR_INSET);
        let track = room - 2 * inset;
        let length = share(track, room, farthest + room).max(self.scale.px(SMALLEST_BAR)).min(track);

        Some((inset + share(track - length, scroll, farthest), length))
    }

    fn zoomed_to(self, zoom: i32, at: Point) -> Viewport {
        let zoomed = Viewport { zoom, ..self };
        let origin = self.origin();
        let kept = |at: i32, origin: i32| at - share(at - origin, zoom, self.zoom);
        let wanted = Point { x: kept(at.x, origin.x), y: kept(at.y, origin.y) };

        zoomed.scrolled_to(self.corner().translated(wanted.opposite()))
    }

    fn first_pixel(self, length: i32) -> i32 {
        (length * ACTUAL_SIZE).div_euclid(self.zoom)
    }

    fn pixels_through(self, length: i32) -> i32 {
        (length * ACTUAL_SIZE + self.zoom - 1).div_euclid(self.zoom)
    }

    fn zoomed_length(self, length: i32) -> i32 {
        (length * self.zoom).div_euclid(ACTUAL_SIZE)
    }

    fn shown(self) -> Size {
        Size {
            width: self.zoomed_length(self.picture.width),
            height: self.zoomed_length(self.picture.height),
        }
    }

    fn corner(self) -> Point {
        Point {
            x: self.stage.left + self.scale.px(self.margins.side),
            y: self.stage.top + self.scale.px(self.margins.top),
        }
    }

    fn room(self) -> Size {
        Size {
            width: self.stage.width() - 2 * self.scale.px(self.margins.side),
            height: self.stage.height() - self.scale.px(self.margins.top) - self.scale.px(self.margins.bottom),
        }
    }

    fn origin(self) -> Point {
        let spare = (self.room().width - self.shown().width).max(0);
        let centering = [0, spare / 2][usize::from(self.margins != NO_MARGINS)];

        self.corner().translated(Point { x: centering, y: 0 }).translated(self.scroll.opposite())
    }

    fn farthest(self) -> Point {
        let (shown, room) = (self.shown(), self.room());

        Point {
            x: (shown.width - room.width).max(0),
            y: (shown.height - room.height).max(0),
        }
    }

    fn scrolled_to(self, scroll: Point) -> Viewport {
        Viewport { scroll, ..self }.clamped()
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

    fn page(picture: Size) -> Viewport {
        Viewport::of_a_page(picture, Rect::sized(Point::default(), WINDOW), Scale::from_dpi(96))
    }

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn view(viewport: Viewport) -> Rect {
        viewport.area_on_picture(viewport.stage())
    }

    #[test]
    fn the_frozen_screen_stays_where_it_is() {
        let screen = Viewport::new(SCREEN, Rect::sized(Point::default(), SCREEN), Scale::from_dpi(96));

        assert_eq!(view(screen), Rect { left: 0, top: 0, right: 1920, bottom: 1080 });
        assert_eq!(screen.on_picture(point(700, 300)), point(700, 300));
        assert!(!screen.can_scroll());
        assert_eq!(screen.scrolled(SCROLL_DOWN), screen);
        assert_eq!(screen.scroll_bars(), Vec::new());
        assert!(!screen.can_zoom());
        assert_eq!(screen.zoomed(1, point(700, 300)), screen);
    }

    #[test]
    fn a_window_that_changes_size_keeps_the_zoom_and_the_row_at_its_top() {
        let scrolled = page(PAGE).zoomed(1, point(720, 450)).scrolled(-5 * SCROLL_UP);
        let smaller = Rect { left: 0, top: 0, right: 1000, bottom: 600 };
        let resized = scrolled.on_stage(smaller);

        assert_eq!((resized.stage(), resized.percent()), (smaller, scrolled.percent()));
        assert_eq!(view(resized).top, view(scrolled).top);
    }

    #[test]
    fn a_window_that_grows_at_the_end_of_the_page_never_shows_past_it() {
        let end = page(PAGE).scrolled(SCROLL_DOWN * 100);
        let taller = Rect { left: 0, top: 0, right: 1440, bottom: 1300 };
        let resized = end.on_stage(taller);

        assert_eq!(resized, resized.scrolled(SCROLL_DOWN));
        assert_eq!(resized.point_on_window(point(0, PAGE.height)).y, 1300 - 96);
    }

    #[test]
    fn a_short_page_sits_at_the_top_centered_across() {
        let short = page(Size { width: 960, height: 600 });

        assert_eq!(short.on_picture(point(240, 20)), point(0, 0));
        assert!(!short.can_scroll());
    }

    #[test]
    fn a_tall_page_scrolls_until_its_end_clears_the_toolbar() {
        let tall = page(PAGE);

        assert_eq!(view(tall), Rect { left: -240, top: -20, right: 1200, bottom: 880 });
        assert_eq!(view(tall.scrolled(SCROLL_DOWN)).top, 100);
        assert_eq!(tall.scrolled(SCROLL_UP), tall);
        assert_eq!(view(tall.scrolled(100 * SCROLL_DOWN)).bottom, 2600 + 96);
    }

    #[test]
    fn points_and_areas_move_between_the_window_and_the_picture() {
        let tall = page(PAGE).scrolled(SCROLL_DOWN);
        let corner = Rect { left: 0, top: 0, right: 10, bottom: 10 };

        assert_eq!(tall.on_picture(point(240, 20)), point(0, 120));
        assert_eq!(tall.area_on_window(corner), Rect { left: 240, top: -100, right: 250, bottom: -90 });
        assert_eq!(tall.area_on_picture(tall.area_on_window(corner)), corner);
    }

    #[test]
    fn the_scroll_bar_shows_how_far_the_picture_has_scrolled() {
        let stage = Rect::sized(Point::default(), WINDOW);
        let pin = Viewport::of_a_pin(PAGE, stage, Scale::from_dpi(96));
        let end = pin.scrolled(100 * SCROLL_DOWN);

        assert_eq!(pin.scroll_bars(), vec![Rect { left: 1426, top: 8, right: 1432, bottom: 314 }]);
        assert_eq!(end.scroll_bars()[0].bottom, 892);
        assert_eq!(pin.bar_across(), None);
    }

    #[test]
    fn zooming_in_keeps_the_pixel_under_the_pointer_where_it_was() {
        let tall = page(PAGE).scrolled(3 * SCROLL_DOWN);
        let pointer = point(700, 450);
        let pixel = tall.on_picture(pointer);
        let twice = tall.zoomed(2, pointer);
        let four_times = twice.zoomed(2, pointer);

        assert_eq!((twice.percent(), four_times.percent()), (200, 400));
        assert_eq!(twice.on_picture(pointer), pixel);
        assert_eq!(four_times.on_picture(pointer), pixel);
        assert_eq!(four_times.zoomed(1, pointer), four_times);
        assert_eq!(four_times.zoomed(-4, pointer), tall);
    }

    #[test]
    fn a_page_zooms_below_its_actual_size_down_to_a_fifth() {
        let small = page(PAGE).zoomed(-1, point(700, 450));

        assert_eq!(small.percent(), 75);
        assert_eq!(small.zoomed(-20, point(700, 450)).percent(), 20);
        assert_eq!(small.at_actual_size().percent(), 100);
    }

    #[test]
    fn fitting_shows_the_whole_page_above_the_toolbar() {
        let fitted = page(PAGE).scrolled(5 * SCROLL_DOWN).fitted();
        let shown = fitted.area_on_window(Rect::sized(Point::default(), PAGE));

        assert_eq!((shown.top, shown.bottom), (20, 802));
        assert_eq!(fitted.percent(), 30);
        assert!(!fitted.can_scroll());
        assert_eq!(fitted.zoomed(1, point(700, 450)).percent(), 33);
        assert_eq!(page(Size { width: 300, height: 200 }).fitted().percent(), 100);
    }

    #[test]
    fn a_row_of_the_page_can_be_brought_to_the_middle() {
        let tall = page(PAGE).centered_on(point(480, 1300));

        assert_eq!(tall.on_picture(point(720, 450)), point(480, 1300));
        assert_eq!(page(PAGE).centered_on(point(480, 10)), page(PAGE));
    }

    #[test]
    fn a_zoomed_page_wider_than_the_window_scrolls_across_with_its_own_bar() {
        let twice = page(Size { width: 960, height: 600 }).zoomed(2, point(240, 20));

        assert!(twice.can_scroll() && twice.can_scroll_across());
        assert_eq!(twice.on_picture(point(12, 20)), point(0, 0));
        assert_eq!(twice.scrolled_across(SCROLL_DOWN).on_picture(point(12, 20)), point(60, 0));
        assert_eq!(twice.scrolled_across(100 * SCROLL_DOWN).on_picture(point(1428, 20)).x, 960);
        assert_eq!(twice.bar_across().map(|bar| (bar.left, bar.bottom)), Some((8, 892)));
    }

    #[test]
    fn a_zoomed_area_covers_every_window_pixel_it_touches_on_the_picture() {
        let twice = page(Size { width: 960, height: 600 }).zoomed(2, point(240, 20));
        let picture = Rect { left: 10, top: 20, right: 30, bottom: 40 };
        let on_window = twice.area_on_window(picture);

        assert_eq!(on_window.size(), Size { width: 40, height: 40 });
        assert_eq!(twice.area_on_picture(on_window), picture);
        assert_eq!(twice.area_on_picture(on_window.inflated(1)), picture.inflated(1));
        assert_eq!((twice.length_on_picture(10), twice.length_on_picture(11)), (5, 6));
    }

    #[test]
    fn a_shrunk_area_covers_every_picture_pixel_under_its_window_pixels() {
        let third = page(PAGE).zoomed(-4, point(700, 450));
        let on_picture = third.area_on_picture(Rect { left: 700, top: 400, right: 701, bottom: 401 });

        assert_eq!(third.percent(), 33);
        assert!((4..=5).contains(&on_picture.width()) && (4..=5).contains(&on_picture.height()));
    }

    #[test]
    fn a_picture_shown_in_place_starts_at_the_row_and_zoom_of_the_pin_with_no_margin() {
        let stage = Rect::sized(point(1, 33), Size { width: 960, height: 400 });
        let shown = Viewport::of_a_pin(PAGE, stage, Scale::from_dpi(96)).at(2000, 100);

        assert_eq!(shown.percent(), 200);
        assert_eq!(shown.on_picture(point(1, 33)), point(0, 100));
        assert_eq!(shown.on_picture(point(961, 433)), point(480, 300));
    }

    #[test]
    fn a_small_picture_shown_in_place_sits_at_the_top_left_corner_instead_of_the_middle() {
        let stage = Rect::sized(point(1, 33), Size { width: 600, height: 136 });
        let shown = Viewport::of_a_pin(Size { width: 511, height: 125 }, stage, Scale::from_dpi(96));

        assert_eq!(
            shown.area_on_window(Rect::sized(Point::default(), Size { width: 511, height: 125 })),
            Rect::sized(point(1, 33), Size { width: 511, height: 125 })
        );
        assert!(shown.scroll_bars().is_empty());
    }
}
