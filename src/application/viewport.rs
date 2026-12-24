use crate::domain::geometry::{Point, Rect, Scale, Size};

pub const ACTUAL_SIZE: i32 = 1000;
pub const PIN_ZOOMS: [i32; 13] = [250, 330, 500, 670, 750, 900, 1000, 1100, 1250, 1500, 2000, 3000, 4000];
pub const SCROLL_AXES: [ScrollAxis; 2] =
    [(Viewport::can_scroll, Viewport::scrolled), (Viewport::can_scroll_across, Viewport::scrolled_across)];

const PAGE_MARGINS: Margins = Margins { side: 20, top: 28, bottom: 28 };
const NO_MARGINS: Margins = Margins { side: 0, top: 0, bottom: 0 };
const SCROLL_STEP: i32 = 120;
const ONLY_ACTUAL_SIZE: [i32; 1] = [ACTUAL_SIZE];
const ZOOMS: [i32; 10] = [200, 330, 500, 670, 750, 1000, 1500, 2000, 3000, 4000];
const AT_THE_CORNER: Centering = Centering { across: 0, down: 0 };
const ACROSS: Centering = Centering { across: 1, down: 0 };
const IN_THE_MIDDLE: Centering = Centering { across: 1, down: 1 };
const SMALLEST_ZOOM: i32 = 1;
const PER_PERCENT: i32 = 10;
const LONG_PAPER_RATIO: i32 = 2;

type ScrollAxis = (fn(Viewport) -> bool, fn(Viewport, i32) -> Viewport);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Margins {
    side: i32,
    top: i32,
    bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Centering {
    across: i32,
    down: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    picture: Size,
    paper: Rect,
    stage: Rect,
    scale: Scale,
    zooms: &'static [i32],
    zoom: i32,
    scroll: Point,
    aside: Point,
    margins: Margins,
    centering: Centering,
}

impl Viewport {
    pub fn new(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport {
            picture,
            paper: Rect::sized(Point::default(), picture),
            stage,
            scale,
            zooms: &ONLY_ACTUAL_SIZE,
            zoom: ACTUAL_SIZE,
            scroll: Point::default(),
            aside: Point::default(),
            margins: NO_MARGINS,
            centering: AT_THE_CORNER,
        }
    }

    pub fn of_a_page(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport {
            zooms: &ZOOMS,
            margins: PAGE_MARGINS,
            centering: ACROSS,
            ..Viewport::new(picture, stage, scale)
        }
    }

    pub fn of_a_pin(picture: Size, stage: Rect, scale: Scale) -> Viewport {
        Viewport {
            zooms: &PIN_ZOOMS,
            centering: IN_THE_MIDDLE,
            ..Viewport::new(picture, stage, scale)
        }
    }

    pub fn at(self, zoom: i32, row: i32) -> Viewport {
        let zoomed = Viewport { zoom, ..self }.in_the_middle();

        Viewport {
            scroll: Point {
                x: 0,
                y: zoomed.zoomed_length(row) - zoomed.zoomed_length(self.paper.top),
            },
            ..zoomed
        }
        .clamped()
    }

    pub fn around(self, paper: Rect) -> Viewport {
        let laid = Viewport { paper, ..self }.in_the_middle();
        let aside = self.origin().translated(laid.origin().opposite());

        Viewport { aside, ..laid }.clamped()
    }

    pub fn holding(self, picture: Size) -> Viewport {
        Viewport { picture, ..self }
    }

    pub fn picture(self) -> Size {
        self.picture
    }

    pub fn in_the_middle(self) -> Viewport {
        Viewport { aside: Point::default(), ..self }
    }

    pub fn paper(self) -> Rect {
        self.paper
    }

    pub fn on_stage(self, stage: Rect) -> Viewport {
        Viewport { stage, ..self }.clamped()
    }

    pub fn framed_on(self, stage: Rect) -> Viewport {
        Viewport { stage, margins: PAGE_MARGINS, ..self }.clamped()
    }

    pub fn bare_on(self, stage: Rect) -> Viewport {
        Viewport { stage, margins: NO_MARGINS, ..self }.clamped()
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

        self.scrolled_to(self.start().translated(shown).translated(middle.opposite()))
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

    pub fn at_actual_size_or_fitted(self) -> Viewport {
        let choices = [Viewport::at_actual_size, Viewport::fitted];

        choices[usize::from(self.zoom == ACTUAL_SIZE)](self)
    }

    pub fn fitted(self) -> Viewport {
        let room = self.room();
        let share = |room: i32, length: i32| room * ACTUAL_SIZE / length.max(1);
        let zoom = share(room.width, self.paper.width()).min(share(room.height, self.paper.height()));

        self.at(zoom.clamp(SMALLEST_ZOOM, ACTUAL_SIZE), self.paper.top)
    }

    pub fn stage_for_the_paper(self) -> Size {
        let around = room_around_a_framed_picture(self.scale);
        let whole = self.paper.height() + around.height;

        Size {
            width: self.stage.width().max(self.paper.width() + around.width),
            height: self.stage.height().max([whole, 0][usize::from(self.has_a_long_paper())]),
        }
    }

    fn has_a_long_paper(self) -> bool {
        self.paper.height() > LONG_PAPER_RATIO * self.paper.width()
    }

    pub fn showing_the_paper(self) -> Viewport {
        if !self.has_a_long_paper() {
            return self.fitted();
        }

        let across = share(self.room().width, ACTUAL_SIZE, self.paper.width());
        let top = self.on_picture(self.stage.origin()).y.max(self.paper.top);

        self.at(across.clamp(SMALLEST_ZOOM, ACTUAL_SIZE), top)
    }

    pub fn scroll(self) -> Point {
        self.scroll
    }

    pub fn scrolled_to(self, scroll: Point) -> Viewport {
        Viewport { scroll, ..self }.clamped()
    }

    fn zoomed_to(self, zoom: i32, at: Point) -> Viewport {
        let zoomed = Viewport { zoom, ..self }.in_the_middle();
        let origin = self.origin();
        let kept = |at: i32, origin: i32| at - share(at - origin, zoom, self.zoom);
        let wanted = Point { x: kept(at.x, origin.x), y: kept(at.y, origin.y) };

        zoomed.scrolled_to(zoomed.start().translated(wanted.opposite()))
    }

    fn first_pixel(self, length: i32) -> i32 {
        (length * ACTUAL_SIZE).div_euclid(self.zoom)
    }

    fn pixels_through(self, length: i32) -> i32 {
        (length * ACTUAL_SIZE + self.zoom - 1).div_euclid(self.zoom)
    }

    pub fn zoomed_length(self, length: i32) -> i32 {
        (length * self.zoom).div_euclid(ACTUAL_SIZE)
    }

    pub fn shown(self) -> Size {
        Size {
            width: self.zoomed_length(self.paper.right) - self.zoomed_length(self.paper.left),
            height: self.zoomed_length(self.paper.bottom) - self.zoomed_length(self.paper.top),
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
        self.start().translated(self.aside).translated(self.scroll.opposite())
    }

    fn start(self) -> Point {
        let (spare, corner) = (self.spare(), self.corner());

        Point {
            x: corner.x + before(spare.x, self.centering.across) - self.zoomed_length(self.paper.left),
            y: corner.y + before(spare.y, self.centering.down) - self.zoomed_length(self.paper.top),
        }
    }

    fn spare(self) -> Point {
        let (shown, room) = (self.shown(), self.room());

        Point { x: room.width - shown.width, y: room.height - shown.height }
    }

    pub fn farthest(self) -> Point {
        let spare = self.spare();

        Point { x: (-spare.x).max(0), y: (-spare.y).max(0) }
    }

    fn clamped(self) -> Viewport {
        let (farthest, spare) = (self.farthest(), self.spare());

        let kept_aside = |aside: i32, spare: i32, centering: i32| {
            let before = before(spare, centering);

            aside.clamp(-before, spare.max(0) - before)
        };

        Viewport {
            scroll: Point {
                x: (self.scroll.x - self.aside.x).clamp(0, farthest.x),
                y: (self.scroll.y - self.aside.y).clamp(0, farthest.y),
            },
            aside: Point {
                x: kept_aside(self.aside.x, spare.x, self.centering.across),
                y: kept_aside(self.aside.y, spare.y, self.centering.down),
            },
            ..self
        }
    }
}

fn before(spare: i32, centering: i32) -> i32 {
    centering * spare.max(0) / 2
}

pub fn room_around_a_framed_picture(scale: Scale) -> Size {
    Size {
        width: 2 * scale.px(PAGE_MARGINS.side),
        height: scale.px(PAGE_MARGINS.top) + scale.px(PAGE_MARGINS.bottom),
    }
}

pub fn share(length: i32, part: i32, whole: i32) -> i32 {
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

    fn room_on_window(viewport: Viewport) -> Rect {
        Rect::sized(viewport.corner(), viewport.room())
    }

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
        assert_eq!(resized.point_on_window(point(0, PAGE.height)).y, 1300 - 28);
    }

    #[test]
    fn a_short_page_sits_at_the_top_centered_across() {
        let short = page(Size { width: 960, height: 600 });

        assert_eq!(short.on_picture(point(240, 28)), point(0, 0));
        assert!(!short.can_scroll());
    }

    #[test]
    fn a_tall_page_scrolls_until_its_end_shows_the_margin_below_it() {
        let tall = page(PAGE);

        assert_eq!(view(tall), Rect { left: -240, top: -28, right: 1200, bottom: 872 });
        assert_eq!(view(tall.scrolled(SCROLL_DOWN)).top, 92);
        assert_eq!(tall.scrolled(SCROLL_UP), tall);
        assert_eq!(view(tall.scrolled(100 * SCROLL_DOWN)).bottom, 2600 + 28);
    }

    #[test]
    fn points_and_areas_move_between_the_window_and_the_picture() {
        let tall = page(PAGE).scrolled(SCROLL_DOWN);
        let corner = Rect { left: 0, top: 0, right: 10, bottom: 10 };

        assert_eq!(tall.on_picture(point(240, 28)), point(0, 120));
        assert_eq!(tall.area_on_window(corner), Rect { left: 240, top: -92, right: 250, bottom: -82 });
        assert_eq!(tall.area_on_picture(tall.area_on_window(corner)), corner);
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
    fn fitting_shows_the_whole_page_inside_its_margins() {
        let fitted = page(PAGE).scrolled(5 * SCROLL_DOWN).fitted();
        let shown = fitted.area_on_window(Rect::sized(Point::default(), PAGE));

        assert_eq!((shown.top, shown.bottom), (28, 870));
        assert_eq!(fitted.percent(), 32);
        assert!(!fitted.can_scroll());
        assert_eq!(fitted.zoomed(1, point(700, 450)).percent(), 33);
        assert_eq!(page(Size { width: 300, height: 200 }).fitted().percent(), 100);
    }

    #[test]
    fn the_percentage_fits_a_page_at_actual_size_and_brings_any_other_zoom_back_to_it() {
        let fitted = page(PAGE).at_actual_size_or_fitted();

        assert_eq!(fitted.percent(), 32);
        assert_eq!(fitted.at_actual_size_or_fitted().percent(), 100);
        assert_eq!(fitted.zoomed(1, point(700, 450)).at_actual_size_or_fitted().percent(), 100);
    }

    #[test]
    fn a_row_of_the_page_can_be_brought_to_the_middle() {
        let tall = page(PAGE).centered_on(point(480, 1300));

        assert_eq!(tall.on_picture(point(720, 450)), point(480, 1300));
        assert_eq!(page(PAGE).centered_on(point(480, 10)), page(PAGE));
    }

    #[test]
    fn a_zoomed_page_wider_than_the_window_scrolls_across() {
        let twice = page(Size { width: 960, height: 600 }).zoomed(2, point(240, 20));

        assert!(twice.can_scroll() && twice.can_scroll_across());
        assert_eq!(twice.on_picture(point(20, 28)), point(0, 0));
        assert_eq!(twice.scrolled_across(SCROLL_DOWN).on_picture(point(20, 28)), point(60, 0));
        assert_eq!(twice.scrolled_across(100 * SCROLL_DOWN).on_picture(point(1420, 28)).x, 960);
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
    fn a_pin_smaller_than_its_window_sits_in_the_middle_of_it() {
        let stage = Rect::sized(point(0, 32), Size { width: 240, height: 130 });
        let shown = Viewport::of_a_pin(Size { width: 100, height: 60 }, stage, Scale::from_dpi(96));

        assert_eq!(shown.point_on_window(point(0, 0)), point(70, 67));
        assert!(!shown.can_scroll() && !shown.can_scroll_across());
    }

    #[test]
    fn a_pin_steps_through_its_own_zooms() {
        let stage = Rect::sized(point(0, 32), Size { width: 960, height: 600 });
        let pin = Viewport::of_a_pin(Size { width: 960, height: 600 }, stage, Scale::from_dpi(96));

        assert_eq!((pin.zoomed(1, point(0, 32)).percent(), pin.zoomed(-1, point(0, 32)).percent()), (110, 90));
    }

    #[test]
    fn a_framed_pin_sits_in_the_middle_of_the_room_left_inside_the_margins_of_a_page() {
        let small = Viewport::of_a_pin(Size { width: 400, height: 200 }, Rect::default(), Scale::from_dpi(96));
        let framed = small.framed_on(Rect { left: 56, top: 32, right: 1536, bottom: 816 });
        let around = room_around_a_framed_picture(Scale::from_dpi(96));

        assert_eq!(
            framed.point_on_window(point(0, 0)),
            point(56 + 20 + (1480 - 40 - 400) / 2, 32 + 28 + (784 - 56 - 200) / 2)
        );
        assert_eq!(room_on_window(framed), Rect { left: 76, top: 60, right: 1516, bottom: 788 });
        assert_eq!(around, Size { width: 40, height: 56 });
    }

    const LEFT_AND_ABOVE: Rect = Rect { left: -60, top: -40, right: 960, bottom: 600 };

    #[test]
    fn paper_around_the_picture_leaves_it_where_it_was_until_the_paper_no_longer_fits() {
        let picture = Size { width: 960, height: 600 };
        let pin = Viewport::of_a_pin(picture, Rect::sized(Point::default(), WINDOW), Scale::from_dpi(96));
        let drawn = pin.around(LEFT_AND_ABOVE);
        let tight = drawn.on_stage(Rect::sized(Point::default(), LEFT_AND_ABOVE.size()));

        assert_eq!(drawn.on_picture(point(700, 300)), pin.on_picture(point(700, 300)));
        assert!(!drawn.can_scroll() && !drawn.can_scroll_across());
        assert_eq!(tight.point_on_window(Point::default()), point(60, 40));
        assert_eq!(drawn.around(Rect::sized(Point::default(), picture)), pin);
    }

    #[test]
    fn paper_above_a_page_that_scrolls_is_reached_by_scrolling_up() {
        let tall = page(PAGE);
        let drawn = tall.around(Rect { left: 0, top: -40, right: 960, bottom: 2600 });

        assert_eq!(view(drawn), view(tall));
        assert_eq!(drawn.scroll().y, 40);
        assert_eq!(view(drawn.scrolled(SCROLL_UP)).top, view(tall).top - 40);
        assert_eq!(view(drawn.scrolled(100 * SCROLL_DOWN)), view(tall.scrolled(100 * SCROLL_DOWN)));
    }

    #[test]
    fn zooming_with_paper_around_keeps_the_pixel_under_the_pointer() {
        let drawn = page(PAGE).around(Rect { left: -60, top: -40, right: 960, bottom: 2600 }).scrolled(SCROLL_DOWN);
        let pointer = point(700, 450);

        assert_eq!(drawn.zoomed(2, pointer).on_picture(pointer), drawn.on_picture(pointer));
        assert_eq!(drawn.centered_on(point(480, 1300)).on_picture(point(720, 450)).y, 1300);
    }

    #[test]
    fn a_bare_pin_taller_than_its_window_scrolls_down_to_its_last_row() {
        let stage = Rect { left: 0, top: 32, right: 960, bottom: 432 };
        let shown = Viewport::of_a_pin(PAGE, stage, Scale::from_dpi(96)).bare_on(stage);

        assert_eq!(room_on_window(shown), stage);
        assert_eq!(shown.scrolled(100 * SCROLL_DOWN).shown_picture().map(|shown| shown.bottom), Some(PAGE.height));
        assert_eq!((shown.scrolled_to(point(0, 700)).scroll().y, shown.farthest().y), (700, 2200));
    }
}
