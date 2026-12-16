use std::rc::Rc;

use super::{
    caption::{CaptionAction, PAGE_TOOLS, PIN_TOOLS, TitleBar, WindowState},
    chrome::Label,
    notice::discard_notice,
    page_window::Room,
    picture_map::{PictureMap, rail_beside, rail_width},
    ports::TextMeasure,
    viewport::{ACTUAL_SIZE, PIN_ZOOMS, SCROLL_AXES, Viewport, share},
    window_bar::WindowBar,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    input::{Cursor, Modifiers},
    selection::{Handle, Side, handle_at},
    texts::Texts,
};

const GRIP_REACH: i32 = 8;
const NARROWEST_WINDOW: i32 = 240;
const ROOM_FOR_THE_TOOLBAR: Size = Size { width: 48, height: 98 };
const SMALLEST_SIDE: i32 = 1;
const BAR_WIDTHS: [i32; 2] = [5, 9];
const BAR_REACH: i32 = 14;
const BAR_INSET: i32 = 3;
const SMALLEST_BAR: i32 = 24;
const SMALLEST_WHOLE_PREVIEW: i32 = 50;
const NOTICE_GAP: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinAction {
    Copy,
    CopyText,
    Save,
    Close,
}

pub const PIN_MENU: [PinAction; 4] = [PinAction::Copy, PinAction::CopyText, PinAction::Save, PinAction::Close];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPress {
    Thumb { grab: i32 },
    Paged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinKind {
    Capture,
    Scrolling,
}

impl PinKind {
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy)]
pub struct PinLook {
    pub kind: PinKind,
    pub words: &'static Texts,
}

impl PinLook {
    pub fn title(self) -> &'static str {
        [self.words.pinned, self.words.scroll][self.kind.index()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub window: Rect,
    pub work: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mooring {
    wanted: Point,
    shown: Point,
    window: Rect,
}

impl Mooring {
    fn wanted_in(self, window: Rect) -> Point {
        let moved = window.origin().translated(self.window.origin().opposite());

        if moved == Point::default() {
            return self.wanted;
        }

        self.shown.translated(moved)
    }
}

#[derive(Clone, Copy)]
struct Fittings {
    narrowest: i32,
    footer: i32,
    rail: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldCorner {
    corner: Handle,
    start: Rect,
    view: Size,
}

pub struct PinRoom {
    picture: Size,
    scale: Scale,
    title_bar: i32,
    footer: i32,
    has_map: bool,
}

impl Room for PinRoom {
    fn settled(&self, viewport: Viewport, window: Size, state: WindowState) -> Viewport {
        let right = self.map(window).map_or(window.width, |map| map.rail().left);
        let stage = Rect { right, ..self.under_the_title(window) };

        match state {
            WindowState::Restored => {
                viewport.bare_on(Rect { bottom: stage.bottom - self.footer, ..stage }, self.footer)
            }
            WindowState::Maximized => viewport.framed_on(stage),
        }
    }

    fn map(&self, window: Size) -> Option<PictureMap> {
        let rail = rail_beside(self.under_the_title(window), self.scale);

        self.has_map.then(|| PictureMap::new(self.picture, rail, self.scale))
    }
}

impl PinRoom {
    fn under_the_title(&self, window: Size) -> Rect {
        Rect { top: self.title_bar, ..Rect::sized(Point::default(), window) }
    }
}

pub struct Pin {
    picture: Size,
    look: PinLook,
    viewport: Viewport,
    state: WindowState,
    tallest: Option<i32>,
    mooring: Mooring,
    bar: WindowBar,
    is_scroll_bar_hovered: bool,
    notice: Option<Label>,
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
}

impl Pin {
    pub fn new(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> Pin {
        Pin {
            picture,
            look,
            viewport: Viewport::of_a_pin(picture, Rect::default(), scale),
            state: WindowState::Restored,
            tallest: None,
            mooring: Mooring {
                wanted: Point::default(),
                shown: Point::default(),
                window: Rect::default(),
            },
            bar: WindowBar::of_a_pin(picture, look, scale, Rc::clone(&measure)),
            is_scroll_bar_hovered: false,
            notice: None,
            scale,
            measure,
        }
    }

    pub fn over(self, place: Rect, work: Rect) -> Pin {
        self.fitted(place.size()).within(work.size()).moored_at(place.origin(), work)
    }

    pub fn previewed_in(self, work: Rect) -> Pin {
        let whole = self.within(work.size());

        let pin = match whole.viewport.percent() >= SMALLEST_WHOLE_PREVIEW {
            true => whole,
            false => whole.at_actual_size_in(work.size()),
        };

        let view = pin.view_in(work.size(), pin.while_viewing());

        let corner = Point {
            x: work.left + (work.width() - view.width) / 2,
            y: work.top + (work.height() - view.height - pin.title_height()) / 2 + pin.title_height(),
        };

        pin.moored_at(corner, work)
    }

    pub fn window(&self) -> Rect {
        self.mooring.window
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    pub fn window_for_viewing(&mut self, standing: Standing) -> Rect {
        self.moor(self.while_viewing(), standing)
    }

    pub fn starts_drawing_as(&self, state: WindowState) -> bool {
        (self.state, state) == (WindowState::Restored, WindowState::Maximized)
    }

    pub fn window_for_drawing(&mut self, standing: Standing, toolbar: i32) -> Rect {
        if self.state == WindowState::Maximized {
            return self.window_for_viewing(standing);
        }

        let fittings = Fittings {
            narrowest: toolbar + self.scale.px(ROOM_FOR_THE_TOOLBAR.width),
            footer: self.scale.px(ROOM_FOR_THE_TOOLBAR.height),
            rail: [0, rail_width(self.scale)][usize::from(self.is_cut())],
        };

        self.moor(fittings, standing)
    }

    pub fn room_for_drawing(&self) -> PinRoom {
        PinRoom {
            footer: self.scale.px(ROOM_FOR_THE_TOOLBAR.height),
            has_map: self.is_cut(),
            ..self.room()
        }
    }

    pub fn bar_for_drawing(&self) -> WindowBar {
        let tools: [&'static [CaptionAction]; 2] = [&PIN_TOOLS, &PAGE_TOOLS];

        self.bar.while_drawing(tools[usize::from(self.is_cut())])
    }

    pub fn come_back_from(&mut self, drawn_through: Viewport) {
        self.viewport = match drawn_through.zoom() == self.viewport.zoom() {
            true => drawn_through,
            false => {
                let top = drawn_through.shown_picture().map_or(0, |shown| shown.top);
                self.viewport.at(self.viewport.zoom(), top)
            }
        };
    }

    pub fn settle(&mut self, window: Size, state: WindowState) {
        let viewport = self.room().settled(self.viewport, window, state);

        if (self.viewport, self.state) == (viewport, state) {
            return;
        }

        self.viewport = viewport;
        self.state = state;
        self.bar.stretch(window.width, state);
        self.notice = None;
    }

    pub fn turn_wheel(&mut self, steps: i32, modifiers: Modifiers) {
        let (can_scroll, scrolled) = SCROLL_AXES[usize::from(modifiers.is_shift)];

        if modifiers.is_control || !can_scroll(self.viewport) {
            self.zoom_by(steps);
            return;
        }

        self.viewport = scrolled(self.viewport, steps);
    }

    pub fn zoom_by(&mut self, steps: i32) {
        self.look_through(self.viewport.zoomed(steps, self.viewport.stage().center()));
    }

    pub fn zoom_to_actual_size(&mut self) {
        self.look_through(self.viewport.at_actual_size());
    }

    pub fn corner_at(&self, at: Point) -> Option<Handle> {
        let window = Rect::sized(Point::default(), self.window_size());
        let handle = handle_at(window, at, self.scale.px(GRIP_REACH))?;
        let is_corner = handle.horizontal.is_some() && handle.vertical.is_some();
        let is_free = self.state == WindowState::Restored && self.action_at(at).is_none();

        (is_corner && is_free).then_some(handle)
    }

    pub fn hold_corner(&self, corner: Handle, standing: Standing) -> HeldCorner {
        HeldCorner {
            corner,
            start: standing.window,
            view: self.view_in(standing.work.size(), self.while_viewing()),
        }
    }

    pub fn resize(&mut self, held: HeldCorner, pull: Point, work: Rect) -> Rect {
        let HeldCorner { corner, start, view } = held;

        let (Some(horizontal), Some(vertical)) = (corner.horizontal, corner.vertical) else {
            return start;
        };

        let across = Axis::of(start.left, start.right, horizontal);
        let down = Axis::of(start.top, start.bottom, vertical);
        let wide = zoom_to_fill(view.width + across.reach(pull.x) - start.width(), self.picture.width);
        let tall = zoom_to_fill(view.height + down.reach(pull.y) - start.height(), self.picture.height);
        self.look_through(self.viewport.magnified(wide.max(tall)));
        let size = self.window_size_in(work.size(), self.while_viewing());
        let origin = Point { x: across.origin(size.width), y: down.origin(size.height) };
        let window = Rect::sized(origin, size);
        self.mooring = self.mooring_of(window, self.while_viewing(), work.size());

        window
    }

    pub fn hover(&mut self, pointer: Option<Point>) -> bool {
        let is_on_scroll_bar = pointer.is_some_and(|at| self.is_on_scroll_bar(at));
        let has_changed = std::mem::replace(&mut self.is_scroll_bar_hovered, is_on_scroll_bar) != is_on_scroll_bar;

        self.bar.hover(pointer) || has_changed
    }

    pub fn light(&mut self, is_active: bool) {
        self.bar.light(is_active);
    }

    pub fn action_at(&self, at: Point) -> Option<CaptionAction> {
        self.bar.action_at(at)
    }

    pub fn moves_natively_at(&self, at: Point) -> bool {
        self.bar.is_bare_at(at) && self.corner_at(at).is_none()
    }

    pub fn is_held_by_the_picture_at(&self, at: Point) -> bool {
        self.state == WindowState::Restored && self.viewport.stage().contains(at)
    }

    pub fn closes_on_double_click(&self, at: Point) -> bool {
        self.viewport.stage().contains(at) && !self.is_on_scroll_bar(at)
    }

    pub fn press_scroll_bar(&mut self, at: Point) -> Option<BarPress> {
        if !self.is_on_scroll_bar(at) {
            return None;
        }

        let thumb = self.thumb();

        if (thumb.top..thumb.bottom).contains(&at.y) {
            return Some(BarPress::Thumb { grab: at.y - thumb.top });
        }

        let direction = [1, -1][usize::from(at.y < thumb.top)];
        let page = direction * self.viewport.stage().height();
        self.viewport = self.viewport.scrolled_down_to(self.viewport.scrolled_down() + page);

        Some(BarPress::Paged)
    }

    pub fn drag_scroll_bar(&mut self, pointer_y: i32, grab: i32) {
        let offset = pointer_y - grab - self.track().top;
        self.viewport =
            self.viewport.scrolled_down_to(share(self.viewport.farthest_down(), offset, self.room_for_the_thumb()));
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        if let Some(corner) = self.corner_at(at) {
            return corner.cursor();
        }

        let is_body = self.is_held_by_the_picture_at(at) && !self.is_on_scroll_bar(at);

        [Cursor::Arrow, Cursor::Move][usize::from(is_body)]
    }

    pub fn warn_of(&mut self, drawings: usize) -> bool {
        if drawings == 0 || self.notice.is_some() {
            return false;
        }

        let notice = discard_notice(drawings, self.look.words.pin_discards, self.measure.as_ref(), self.scale);
        let size = notice.area.size();
        let stage = self.viewport.stage();

        let origin = Point {
            x: stage.left + (stage.width() - size.width) / 2,
            y: (stage.bottom - self.scale.px(NOTICE_GAP) - size.height).max(0),
        };

        self.notice = Some(Label { area: Rect::sized(origin, size), ..notice });

        true
    }

    pub fn withdraw_the_warning(&mut self) -> bool {
        self.notice.take().is_some()
    }

    pub fn notice(&self) -> Option<&Label> {
        self.notice.as_ref()
    }

    pub fn title_bar(&self) -> TitleBar {
        self.bar.title_bar()
    }

    pub fn scroll_bars(&self) -> Vec<Rect> {
        let down = self.viewport.can_scroll().then(|| self.thumb());

        down.into_iter().chain(self.viewport.bar_across()).collect()
    }

    fn look_through(&mut self, viewport: Viewport) {
        self.viewport = viewport;
        self.bar.zoom_to(viewport.percent());
    }

    fn fitted(mut self, view: Size) -> Pin {
        let across = zoom_to_fill(view.width, self.picture.width).min(ACTUAL_SIZE);
        self.look_through(self.viewport.at(across, 0));
        let is_taller = self.viewport.shown().height > view.height;

        Pin {
            tallest: is_taller.then_some(view.height.max(SMALLEST_SIDE)),
            ..self
        }
    }

    fn within(mut self, room: Size) -> Pin {
        for _ in PIN_ZOOMS {
            if self.fits(room) {
                break;
            }

            self.zoom_by(-1);
        }

        self
    }

    fn at_actual_size_in(mut self, room: Size) -> Pin {
        self.zoom_to_actual_size();
        let view = Size { height: room.height - self.title_height(), ..room };

        self.fitted(view)
    }

    fn moored_at(mut self, wanted: Point, work: Rect) -> Pin {
        self.mooring = Mooring { wanted, shown: wanted, window: work };
        self.window_for_viewing(Standing { window: work, work });

        self
    }

    fn moor(&mut self, fittings: Fittings, standing: Standing) -> Rect {
        let wanted = self.mooring.wanted_in(standing.window);
        let size = self.window_size_in(standing.work.size(), fittings);
        let beside = self.beside_the_picture(standing.work.size(), fittings);
        let loose = Rect::sized(wanted.translated(beside.opposite()), size);
        let window = loose.moved_inside(standing.work.union(standing.window));

        self.mooring = Mooring {
            wanted,
            ..self.mooring_of(window, fittings, standing.work.size())
        };

        window
    }

    fn mooring_of(&self, window: Rect, fittings: Fittings, room: Size) -> Mooring {
        let shown = window.origin().translated(self.beside_the_picture(room, fittings));

        Mooring { wanted: shown, shown, window }
    }

    fn beside_the_picture(&self, room: Size, fittings: Fittings) -> Point {
        let window = self.window_size_in(room, fittings);
        let view = self.view_in(room, fittings);

        Point {
            x: (window.width - fittings.rail - view.width) / 2,
            y: self.title_height(),
        }
    }

    fn while_viewing(&self) -> Fittings {
        Fittings {
            narrowest: self.scale.px(NARROWEST_WINDOW),
            footer: 0,
            rail: 0,
        }
    }

    fn fits(&self, room: Size) -> bool {
        let shown = self.viewport.shown();
        let height = shown.height.min(self.tallest.unwrap_or(i32::MAX)) + self.title_height();

        shown.width <= room.width && height <= room.height
    }

    fn view_in(&self, room: Size, fittings: Fittings) -> Size {
        let shown = self.viewport.shown();
        let room_below = room.height - self.title_height() - fittings.footer;

        Size {
            width: shown.width.min(room.width - fittings.rail).max(SMALLEST_SIDE),
            height: shown.height.min(self.tallest.unwrap_or(i32::MAX)).min(room_below).max(SMALLEST_SIDE),
        }
    }

    fn window_size_in(&self, room: Size, fittings: Fittings) -> Size {
        let view = self.view_in(room, fittings);

        Size {
            width: view.width.max(fittings.narrowest) + fittings.rail,
            height: self.title_height() + view.height + fittings.footer,
        }
    }

    fn window_size(&self) -> Size {
        let stage = self.viewport.stage();

        Size { width: stage.right, height: stage.bottom }
    }

    fn room(&self) -> PinRoom {
        PinRoom {
            picture: self.picture,
            scale: self.scale,
            title_bar: self.title_height(),
            footer: 0,
            has_map: false,
        }
    }

    fn is_cut(&self) -> bool {
        self.tallest.is_some()
    }

    fn title_height(&self) -> i32 {
        self.bar.area().height()
    }

    fn track(&self) -> Rect {
        let stage = self.viewport.stage();
        let inset = self.scale.px(BAR_INSET);

        Rect {
            left: stage.right - self.scale.px(BAR_REACH),
            top: stage.top + inset,
            right: stage.right,
            bottom: stage.bottom - inset,
        }
    }

    fn is_on_scroll_bar(&self, at: Point) -> bool {
        self.viewport.can_scroll() && self.track().contains(at)
    }

    fn thumb_length(&self) -> i32 {
        let (track, stage) = (self.track().height(), self.viewport.stage().height());

        share(track, stage, self.viewport.farthest_down() + stage).max(self.scale.px(SMALLEST_BAR)).min(track)
    }

    fn room_for_the_thumb(&self) -> i32 {
        self.track().height() - self.thumb_length()
    }

    fn thumb(&self) -> Rect {
        let track = self.track();
        let offset = share(self.room_for_the_thumb(), self.viewport.scrolled_down(), self.viewport.farthest_down());
        let width = self.scale.px(BAR_WIDTHS[usize::from(self.is_scroll_bar_hovered)]);

        let origin = Point {
            x: track.right - self.scale.px(BAR_INSET) - width,
            y: track.top + offset,
        };

        Rect::sized(origin, Size { width, height: self.thumb_length() })
    }
}

fn zoom_to_fill(length: i32, whole: i32) -> i32 {
    share(ACTUAL_SIZE, length, whole)
}

struct Axis {
    anchor: i32,
    dragged: i32,
    direction: i32,
}

impl Axis {
    fn of(start: i32, end: i32, side: Side) -> Axis {
        match side {
            Side::Start => Axis { anchor: end, dragged: start, direction: -1 },
            Side::End => Axis { anchor: start, dragged: end, direction: 1 },
        }
    }

    fn reach(&self, pull: i32) -> i32 {
        (self.dragged + pull - self.anchor) * self.direction
    }

    fn origin(&self, length: i32) -> i32 {
        self.anchor + self.direction.min(0) * length
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::PORTUGUESE;

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 7 * text.chars().count() as i32, height }
        }
    }

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };
    const PLACE: Rect = Rect { left: 500, top: 300, right: 1300, bottom: 700 };
    const PAGE: Size = Size { width: 800, height: 5000 };
    const PAGE_PLACE: Rect = Rect { left: 500, top: 100, right: 1300, bottom: 616 };
    const TOOLBAR: i32 = 440;
    const PLAIN: Modifiers = Modifiers { is_shift: false, is_control: false };
    const CONTROL: Modifiers = Modifiers { is_shift: false, is_control: true };

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn new_pin(picture: Size, kind: PinKind) -> Pin {
        Pin::new(picture, PinLook { kind, words: &PORTUGUESE }, Scale::from_dpi(96), Rc::new(FixedMeasure))
    }

    fn pin_over(place: Rect) -> Pin {
        shown(new_pin(place.size(), PinKind::Capture).over(place, WORK))
    }

    fn page_pin() -> Pin {
        shown(new_pin(PAGE, PinKind::Scrolling).over(PAGE_PLACE, WORK))
    }

    fn shown(mut pin: Pin) -> Pin {
        pin.settle(pin.window().size(), WindowState::Restored);

        pin
    }

    fn standing(pin: &Pin) -> Standing {
        Standing { window: pin.window(), work: WORK }
    }

    fn viewed(mut pin: Pin) -> Pin {
        pin.window_for_viewing(standing(&pin));

        shown(pin)
    }

    fn corner_on_screen(window: Rect, viewport: Viewport) -> Point {
        window.origin().translated(viewport.point_on_window(Point::default()))
    }

    fn drawn_on(pin: &mut Pin, standing: Standing) -> (Rect, Viewport) {
        let window = pin.window_for_drawing(standing, TOOLBAR);

        (window, pin.room_for_drawing().settled(pin.viewport(), window.size(), WindowState::Restored))
    }

    #[test]
    fn the_window_is_the_size_of_the_picture_with_the_title_above_it() {
        let pin = pin_over(PLACE);

        assert_eq!(pin.window(), Rect { top: 268, ..PLACE });
        assert_eq!(corner_on_screen(pin.window(), pin.viewport()), PLACE.origin());
        assert_eq!(pin.viewport().percent(), 100);
    }

    #[test]
    fn a_narrow_picture_sits_in_the_middle_of_a_window_that_still_fits_its_buttons() {
        let pin = pin_over(Rect { right: 600, bottom: 360, ..PLACE });

        assert_eq!(pin.window(), Rect { left: 430, top: 268, right: 670, bottom: 360 });
        assert_eq!(corner_on_screen(pin.window(), pin.viewport()), PLACE.origin());
    }

    #[test]
    fn a_picture_taken_at_the_edge_of_the_screen_is_pushed_in_by_the_title() {
        let pin = pin_over(Rect { left: 0, top: 0, right: 800, bottom: 400 });

        assert_eq!(pin.window(), Rect { left: 0, top: 0, right: 800, bottom: 432 });
    }

    #[test]
    fn a_picture_as_large_as_the_screen_is_made_smaller_until_it_fits() {
        let pin = pin_over(WORK);

        assert_eq!(pin.viewport().percent(), 90);
        assert!(WORK.intersection(pin.window()) == Some(pin.window()));
    }

    #[test]
    fn drawing_adds_the_toolbar_below_and_leaves_the_picture_where_it_was() {
        let narrow = Rect { right: 600, bottom: 360, ..PLACE };

        for place in [PLACE, narrow] {
            let mut pin = pin_over(place);
            let before = pin.window();
            let (window, viewport) = drawn_on(&mut pin, Standing { window: before, work: WORK });

            assert_eq!(corner_on_screen(window, viewport), place.origin(), "{place:?}");
            assert_eq!((window.top, window.bottom), (before.top, before.bottom + 98));
            assert_eq!(window.width(), place.width().max(TOOLBAR + 48));
            assert_eq!(viewport.stage_and_footer().bottom, window.height());
        }
    }

    #[test]
    fn a_pin_low_on_the_screen_goes_up_to_fit_the_toolbar_and_comes_back_down() {
        let mut pin = pin_over(Rect { top: 600, bottom: 1000, ..PLACE });
        let before = pin.window();
        let (drawing, _) = drawn_on(&mut pin, Standing { window: before, work: WORK });

        assert_eq!(drawing.bottom, WORK.bottom);
        assert_eq!(pin.window_for_viewing(Standing { window: drawing, work: WORK }), before);
    }

    #[test]
    fn a_window_moved_while_drawing_leaves_the_pin_where_it_was_taken() {
        let mut pin = pin_over(PLACE);
        let before = pin.window();
        let (drawing, _) = drawn_on(&mut pin, Standing { window: before, work: WORK });
        let by = point(-120, 45);
        let moved = Standing { window: drawing.translated(by), work: WORK };

        assert_eq!(pin.window_for_viewing(moved), before.translated(by));
    }

    #[test]
    fn a_long_page_is_cut_and_only_its_drawing_mode_has_a_map_and_fits_the_page() {
        let mut pin = page_pin();
        let has_fit = |bar: &TitleBar| bar.buttons.iter().any(|button| button.action == CaptionAction::Fit);

        assert_eq!(pin.window(), Rect { top: 68, ..PAGE_PLACE });
        assert!(pin.viewport().can_scroll() && !has_fit(&pin.title_bar()));

        let (window, viewport) = drawn_on(&mut pin, standing(&page_pin()));
        let mut bar = pin.bar_for_drawing();
        bar.stretch(window.width(), WindowState::Restored);

        assert_eq!(window.width(), 800 + 96);
        assert_eq!(corner_on_screen(window, viewport), PAGE_PLACE.origin());
        assert_eq!(pin.room_for_drawing().map(window.size()).map(|map| map.rail().left), Some(800));
        assert!(has_fit(&bar.title_bar()));
        assert!(pin_over(PLACE).room_for_drawing().map(window.size()).is_none());
    }

    #[test]
    fn the_zoom_chosen_while_drawing_stays_in_the_drawing_and_the_row_on_screen_is_kept() {
        let mut pin = page_pin();
        let (window, viewport) = drawn_on(&mut pin, standing(&page_pin()));
        let far = viewport.scrolled(-10).zoomed(-2, point(0, 32));
        let row = far.shown_picture().map(|shown| shown.top);
        pin.come_back_from(far);
        pin.window_for_viewing(Standing { window, work: WORK });
        let pin = shown(pin);

        assert_eq!((pin.viewport().percent(), pin.window()), (100, page_pin().window()));
        assert_eq!(pin.viewport().shown_picture().map(|shown| shown.top), row);
    }

    #[test]
    fn the_wheel_zooms_a_picture_shown_whole_and_the_window_follows_it() {
        let mut pin = pin_over(PLACE);
        pin.turn_wheel(1, PLAIN);
        let pin = viewed(pin);

        assert_eq!(pin.viewport().percent(), 110);
        assert_eq!(pin.window(), Rect { top: 268, right: 1380, bottom: 740, ..PLACE });
        assert!(!pin.viewport().can_scroll());
    }

    #[test]
    fn the_wheel_scrolls_a_long_page_and_zooms_it_only_with_control() {
        let mut pin = page_pin();
        pin.turn_wheel(-1, PLAIN);

        assert_eq!((pin.viewport().scrolled_down(), pin.viewport().percent()), (120, 100));

        pin.turn_wheel(-1, CONTROL);
        let pin = viewed(pin);

        assert_eq!((pin.viewport().percent(), pin.window().width()), (90, 720));
        assert_eq!(pin.window().height(), page_pin().window().height());
    }

    #[test]
    fn pulling_a_corner_zooms_with_the_opposite_corner_still() {
        let mut pin = pin_over(PLACE);
        let start = standing(&pin);
        let corner = pin.corner_at(point(1, 1)).unwrap();
        let held = pin.hold_corner(corner, start);
        let window = pin.resize(held, point(-80, 0), WORK);

        assert_eq!(pin.viewport().percent(), 110);
        assert_eq!((window.right, window.bottom), (start.window.right, start.window.bottom));
        assert_eq!(window.size(), Size { width: 880, height: 472 });
    }

    #[test]
    fn a_maximized_pin_is_not_resized_by_its_corners_nor_dragged_by_its_picture() {
        let mut pin = pin_over(PLACE);
        pin.settle(WORK.size(), WindowState::Maximized);

        assert_eq!(pin.corner_at(point(1, 1031)), None);
        assert!(!pin.is_held_by_the_picture_at(point(900, 500)));
        assert!(pin.moves_natively_at(point(900, 10)));
    }

    #[test]
    fn a_pin_starts_drawing_only_at_the_moment_it_is_maximized() {
        let mut pin = pin_over(PLACE);

        assert!(pin.starts_drawing_as(WindowState::Maximized));
        assert!(!pin.starts_drawing_as(WindowState::Restored));

        pin.settle(WORK.size(), WindowState::Maximized);

        assert!(!pin.starts_drawing_as(WindowState::Maximized));
    }

    #[test]
    fn a_maximized_pin_drawn_on_is_restored_to_the_window_it_had() {
        let mut pin = pin_over(PLACE);
        let standing = Standing { window: pin.window(), work: WORK };
        pin.settle(WORK.size(), WindowState::Maximized);

        assert_eq!(pin.window_for_drawing(standing, TOOLBAR), standing.window);
    }

    #[test]
    fn the_pencil_does_not_move_the_picture_of_a_maximized_pin() {
        let mut pin = pin_over(PLACE);
        pin.settle(WORK.size(), WindowState::Maximized);
        let drawing = pin.room_for_drawing().settled(pin.viewport(), WORK.size(), WindowState::Maximized);

        assert_eq!(drawing.point_on_window(Point::default()), pin.viewport().point_on_window(Point::default()));
    }

    #[test]
    fn the_title_moves_the_window_except_on_its_buttons_and_corners() {
        let pin = pin_over(PLACE);

        assert!(pin.moves_natively_at(point(500, 10)));
        assert!(!pin.moves_natively_at(point(780, 10)));
        assert!(!pin.moves_natively_at(point(2, 2)));
        assert!(!pin.moves_natively_at(point(500, 200)));
        assert!(pin.is_held_by_the_picture_at(point(500, 200)) && pin.closes_on_double_click(point(500, 200)));
        assert!(!pin.closes_on_double_click(point(500, 10)));
    }

    #[test]
    fn the_cursor_shows_what_a_drag_would_do() {
        let pin = pin_over(PLACE);

        assert_eq!(pin.cursor_at(point(400, 200)), Cursor::Move);
        assert_eq!(pin.cursor_at(point(400, 10)), Cursor::Arrow);
        assert_eq!(pin.cursor_at(point(799, 431)), pin.corner_at(point(799, 431)).unwrap().cursor());
        assert_eq!(page_pin().cursor_at(point(795, 300)), Cursor::Arrow);
    }

    #[test]
    fn closing_asks_once_when_there_are_drawings() {
        let mut pin = pin_over(PLACE);

        assert!(!pin.warn_of(0));
        assert!(pin.warn_of(2));
        assert_eq!(pin.notice().map(|notice| notice.text.as_str()), Some("Fechar de novo descarta 2 desenhos"));
        assert!(!pin.warn_of(2));
        assert!(pin.withdraw_the_warning() && pin.warn_of(1));
    }

    #[test]
    fn a_warning_in_the_shortest_pin_stays_inside_its_window() {
        let mut pin = pin_over(Rect { right: 600, bottom: 310, ..PLACE });
        pin.warn_of(1);
        let notice = pin.notice().unwrap().area;

        assert!(notice.top >= 0 && notice.height() < pin.window().height(), "{notice:?}");
    }

    #[test]
    fn the_scroll_bar_is_dragged_by_its_thumb_and_turns_a_page_on_its_track() {
        let mut pin = page_pin();
        let thumb = pin.scroll_bars()[0];

        assert_eq!(pin.press_scroll_bar(point(794, thumb.top + 4)), Some(BarPress::Thumb { grab: 4 }));

        pin.drag_scroll_bar(10_000, 4);

        assert_eq!(pin.viewport().scrolled_down(), pin.viewport().farthest_down());
        assert_eq!(pin.press_scroll_bar(point(794, 60)), Some(BarPress::Paged));
        assert_eq!(pin.viewport().scrolled_down(), pin.viewport().farthest_down() - 516);
        assert_eq!(pin.press_scroll_bar(point(400, 60)), None);
        assert!(pin.hover(Some(point(794, 300))));
        assert_eq!(pin.scroll_bars()[0].width(), 9);
    }

    #[test]
    fn each_kind_of_pin_has_its_own_name() {
        let name = |pin: &Pin| pin.title_bar().title.map(|title| title.text);

        assert_eq!(name(&pin_over(PLACE)).as_deref(), Some("Captura fixada"));
        assert_eq!(name(&page_pin()).as_deref(), Some("Captura com rolagem"));
    }

    #[test]
    fn a_preview_opens_whole_in_the_middle_or_scrolls_when_it_would_be_too_small() {
        let whole = new_pin(Size { width: 2400, height: 1200 }, PinKind::Capture).previewed_in(WORK);
        let long = shown(new_pin(PAGE, PinKind::Capture).previewed_in(WORK));

        assert_eq!(whole.viewport().percent(), 75);
        assert_eq!(whole.window(), Rect { left: 60, top: 50, right: 1860, bottom: 982 });
        assert_eq!((long.viewport().percent(), long.window().height()), (100, WORK.height()));
        assert!(long.viewport().can_scroll());
    }
}
