use std::rc::Rc;

use super::{
    caption::{CaptionAction, TitleBar, WindowState},
    chrome::{Label, editor_tip},
    notice::{Notice, NoticeWriter, discarding},
    page_window::Room,
    picture_map::{PictureMap, rail_beside, rail_width},
    pill::{Pill, PillButtons},
    ports::TextMeasure,
    scroll_bars::{BOTH_AXES, ScrollBars},
    session::Ending,
    viewport::{ACTUAL_SIZE, PIN_ZOOMS, SCROLL_AXES, Viewport, room_around_a_framed_picture, share},
    window_bar::WindowBar,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    input::{Cursor, Modifiers},
    picture::Drawings,
    selection::{Handle, Side},
    spine::{compact_height, snug_height, spine_width},
    texts::Texts,
};

const SHORTEST_VIEW: i32 = 48;
const SMALLEST_SIDE: i32 = 1;
const SMALLEST_WHOLE_PREVIEW: i32 = 50;
const NOTICE_GAP: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinAction {
    Draw,
    Copy,
    CopyWithShadow,
    CopyText,
    Save,
    BringBackTheWhole,
    DrawInFullScreen,
    Close,
}

pub const PIN_MENU: [PinAction; 8] = [
    PinAction::Draw,
    PinAction::Copy,
    PinAction::CopyWithShadow,
    PinAction::CopyText,
    PinAction::Save,
    PinAction::BringBackTheWhole,
    PinAction::DrawInFullScreen,
    PinAction::Close,
];

impl PinAction {
    pub fn has_a_button(self) -> bool {
        matches!(self, PinAction::Draw | PinAction::Copy | PinAction::Close)
    }

    pub fn group(self) -> usize {
        match self {
            PinAction::Draw | PinAction::Copy | PinAction::CopyWithShadow | PinAction::CopyText | PinAction::Save => 0,
            PinAction::BringBackTheWhole | PinAction::DrawInFullScreen => 1,
            PinAction::Close => 2,
        }
    }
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
    inside: Point,
    window: Rect,
}

impl Mooring {
    fn at(inside: Point, window: Rect) -> Mooring {
        Mooring { wanted: window.origin().translated(inside), inside, window }
    }

    fn wanted_in(self, window: Rect) -> Point {
        if window.origin() == self.window.origin() {
            return self.wanted;
        }

        window.origin().translated(self.inside)
    }
}

#[derive(Clone, Copy)]
struct PullStart {
    window: Rect,
    view: Size,
    zoom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Header {
    Hidden,
    TitleBar,
    Pill,
}

#[derive(Clone, Copy)]
struct Fittings {
    title: i32,
    narrowest: i32,
    shortest: i32,
    column: Size,
    shortest_column: i32,
    around: Size,
    rail: i32,
}

pub struct PinRoom {
    smallest_window: Size,
    scale: Scale,
    title_bar: i32,
    column: i32,
    restored: fn(Viewport, Rect) -> Viewport,
    has_map: bool,
}

impl Room for PinRoom {
    fn settled(&self, viewport: Viewport, window: Size, state: WindowState) -> Viewport {
        let right = self.rail(window).map_or(window.width, |rail| rail.left);
        let room = Rect { right, ..self.under_the_title(window) };

        match state {
            WindowState::Restored => (self.restored)(viewport, Rect { left: self.column, ..room }),
            WindowState::Maximized => viewport.framed_on(Rect { left: spine_width(self.scale), ..room }),
        }
    }

    fn map(&self, picture: Size, window: Size) -> Option<PictureMap> {
        self.rail(window).map(|rail| PictureMap::new(picture, rail, self.scale))
    }

    fn smallest_window(&self) -> Size {
        self.smallest_window
    }
}

impl PinRoom {
    fn rail(&self, window: Size) -> Option<Rect> {
        self.has_map.then(|| rail_beside(self.under_the_title(window), self.scale))
    }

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
    pull_start: Option<PullStart>,
    mooring: Mooring,
    bar: WindowBar,
    is_pointed_at: bool,
    pill: Pill,
    scroll_bars: ScrollBars,
    warning: Option<Notice>,
    report: Option<Notice>,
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
            pull_start: None,
            mooring: Mooring::at(Point::default(), Rect::default()),
            bar: WindowBar::of_a_pin(picture, look, scale, Rc::clone(&measure)),
            is_pointed_at: false,
            pill: Pill::new(scale),
            scroll_bars: ScrollBars::new(BOTH_AXES, scale),
            warning: None,
            report: None,
            scale,
            measure,
        }
    }

    pub fn cut_to(&self, picture: Size) -> Pin {
        Pin::new(picture, self.look, self.scale, Rc::clone(&self.measure))
    }

    pub fn picture(&self) -> Size {
        self.picture
    }

    pub fn around(mut self, paper: Rect) -> Pin {
        self.show_on(self.viewport.around(paper));

        self
    }

    pub fn over(self, place: Rect, work: Rect) -> Pin {
        let paper = self.viewport.paper();

        let size = Size {
            width: place.width() + paper.width() - self.picture.width,
            height: place.height() + paper.height() - self.picture.height,
        };

        self.over_the_whole(Rect::sized(place.origin().translated(paper.origin()), size), work)
    }

    pub fn over_the_whole(self, place: Rect, work: Rect) -> Pin {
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
            y: work.top + (work.height() - view.height) / 2,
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

    pub fn window_for_drawing(&mut self, standing: Standing) -> Rect {
        if self.state == WindowState::Maximized {
            return self.window_for_viewing(standing);
        }

        self.is_pointed_at = false;
        let size = self.window_size_in(standing.work.size(), self.while_drawing());
        let middle = standing.work.center().translated(Point { x: -size.width / 2, y: -size.height / 2 });
        let window = Rect::sized(middle, size).moved_inside(standing.work);
        self.mooring = Mooring {
            wanted: self.mooring.wanted_in(standing.window),
            inside: Point::default(),
            window,
        };

        window
    }

    pub fn place_of(&self, part: Rect) -> Rect {
        let (paper, length) = (self.viewport.paper(), |length| self.viewport.zoomed_length(length));
        let offset = Point {
            x: length(part.left - paper.left),
            y: length(part.top - paper.top),
        };
        let size = Size { width: length(part.width()), height: length(part.height()) };

        Rect::sized(self.mooring.wanted.translated(offset), size)
    }

    pub fn smallest_window(&self) -> Size {
        self.smallest_with(self.while_viewing())
    }

    pub fn room_for_drawing(&self) -> PinRoom {
        PinRoom {
            smallest_window: self.smallest_with(self.while_drawing()),
            column: spine_width(self.scale),
            title_bar: self.bar_height(),
            restored: Viewport::framed_on,
            has_map: self.is_cut(),
            ..self.room()
        }
    }

    pub fn bar_for_drawing(&self) -> WindowBar {
        self.bar.while_drawing()
    }

    pub fn go_back_to_its_place(&mut self, drawn_through: Viewport, window: Rect) {
        let (before, after) = (self.viewport.paper(), drawn_through.paper());
        let length = |length| self.viewport.zoomed_length(length);
        let grown = Point {
            x: length(after.left - before.left),
            y: length(after.top - before.top),
        };
        let wanted = self.mooring.wanted.translated(grown);
        self.mooring = Mooring { wanted, inside: Point::default(), window };
    }

    pub fn come_back_from(&mut self, drawn_through: Viewport) {
        let top = drawn_through.shown_picture().map_or(0, |shown| shown.top);
        let zoom = self.viewport.zoom();

        let viewport = match drawn_through.zoom() == zoom {
            true => drawn_through,
            false => drawn_through.at(zoom, top),
        };

        self.show_on(viewport.in_the_middle());
    }

    pub fn pull(&mut self, edge: Handle, proposed: Rect, work: Rect) -> Rect {
        let start = self.pull_start.unwrap_or_else(|| self.pull_starting(work.size()));
        self.pull_start = Some(start);

        let view = Size {
            width: start.view.width + proposed.width() - start.window.width(),
            height: start.view.height + proposed.height() - start.window.height(),
        };

        let top = self.viewport.shown_picture().map_or(self.viewport.paper().top, |shown| shown.top);
        self.look_through(self.viewport.at(self.zoom_pulled(edge, view, start.zoom), top));
        self.tallest = self.tallest_pulled(edge, view.height);
        let fittings = self.while_viewing();
        let window = anchored(proposed, self.window_size_in(work.size(), fittings), edge);
        self.mooring = Mooring::at(self.beside_the_picture(work.size(), fittings), window);

        window
    }

    pub fn let_go_of_the_edge(&mut self) {
        self.pull_start = None;
    }

    pub fn settle(&mut self, window: Size, state: WindowState) {
        let before = (self.viewport, self.state);
        self.state = state;
        let viewport = self.room().settled(self.viewport, window, state);

        if before == (viewport, state) {
            return;
        }

        self.viewport = viewport;
        self.bar.stretch(window.width, state);
        self.warning = None;
        self.report = None;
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

    pub fn reveal(&mut self, standing: Standing) {
        self.is_pointed_at = self.state == WindowState::Restored;
        self.settle_the_pill(standing);
    }

    pub fn tuck_away(&mut self) {
        self.is_pointed_at = false;
        self.pill.hover(None);
    }

    pub fn is_near_the_pill(&self, at: Point) -> bool {
        self.has_the_pill() && self.pill.is_near(at)
    }

    pub fn hover(&mut self, pointer: Option<Point>) -> bool {
        let has_changed = self.scroll_bars.hover(self.viewport, pointer);

        self.bar.hover(pointer.filter(|_| self.header() == Header::TitleBar)) || has_changed
    }

    pub fn hover_the_pill(&mut self, pointer: Option<Point>) -> bool {
        self.pill.hover(pointer.filter(|_| self.has_the_pill()))
    }

    pub fn light(&mut self, is_active: bool) {
        self.bar.light(is_active);
    }

    pub fn confirm(&mut self, done: Option<CaptionAction>) {
        self.bar.confirm(done);
        self.pill.confirm(done);
    }

    pub fn action_at(&self, at: Point) -> Option<CaptionAction> {
        match self.header() {
            Header::Hidden => None,
            Header::TitleBar => self.bar.action_at(at),
            Header::Pill => self.pill.action_at(at),
        }
    }

    pub fn moves_natively_at(&self, at: Point) -> bool {
        self.header() == Header::TitleBar && self.bar.is_bare_at(at)
    }

    pub fn is_held_by_the_picture_at(&self, at: Point) -> bool {
        self.state == WindowState::Restored && self.viewport.stage().contains(at)
    }

    pub fn maximizes_on_double_click(&self, at: Point) -> bool {
        self.is_bare_picture_at(at)
    }

    pub fn press_scroll_bar(&mut self, at: Point) -> bool {
        let scrolled = self.scroll_bars.press(self.viewport, at);

        self.follow(scrolled)
    }

    pub fn drag_scroll_bar(&mut self, at: Point) -> bool {
        self.follow(self.scroll_bars.drag(self.viewport, at))
    }

    pub fn let_go_of_the_scroll_bar(&mut self) {
        self.scroll_bars.let_go();
    }

    pub fn tilt_wheel(&mut self, steps: i32) {
        self.viewport = self.viewport.scrolled_across(steps);
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        if self.is_on_the_warning(at) {
            return Cursor::Arrow;
        }

        let is_body = self.state == WindowState::Restored && self.is_bare_picture_at(at);

        [Cursor::Arrow, Cursor::Move][usize::from(is_body)]
    }

    pub fn warn_of(&mut self, drawings: &Drawings, standing: Standing) -> bool {
        if self.is_warning() {
            return false;
        }

        let words = self.look.words;
        let [backdrop, one, many] = words.pin_discards;
        let of_the_picture = [words.strip.discards, backdrop][usize::from(drawings.backdrop.is_some())];
        let text = discarding(drawings.shapes.len(), [of_the_picture, one, many]);
        let notice = self.notice_writer().closing(text, (words.keep_and_close[0], Ending::Save));
        self.settle_the_pill(standing);
        self.warning = Some(self.placed(notice));

        true
    }

    pub fn report(&mut self, text: String, standing: Standing) {
        self.settle_the_pill(standing);
        self.report = Some(self.placed(self.notice_writer().done(text)));
    }

    pub fn end_report(&mut self) {
        self.report = None;
    }

    pub fn is_warning(&self) -> bool {
        self.warning.is_some()
    }

    pub fn withdraw_the_warning(&mut self) -> bool {
        self.warning.take().is_some()
    }

    pub fn is_on_the_warning(&self, at: Point) -> bool {
        self.warning.as_ref().is_some_and(|warning| warning.ending_at(at).is_some())
    }

    pub fn hover_the_warning(&mut self, at: Option<Point>) -> bool {
        self.warning.as_mut().is_some_and(|warning| warning.hover(at))
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.warning.as_ref().or(self.report.as_ref())
    }

    pub fn notice_inside(&self) -> Option<&Notice> {
        self.notice().filter(|notice| self.viewport.stage().union(notice.area) == self.viewport.stage())
    }

    pub fn title_bar(&self) -> Option<TitleBar> {
        (self.header() == Header::TitleBar).then(|| self.bar.title_bar())
    }

    pub fn has_the_pill(&self) -> bool {
        self.header() == Header::Pill
    }

    pub fn may_have_the_pill(&self) -> bool {
        self.header() == Header::Hidden
    }

    pub fn pill(&self) -> Option<PillButtons> {
        self.has_the_pill().then(|| self.pill.buttons())
    }

    pub fn menu_anchor(&self) -> Option<Rect> {
        self.pill.menu_anchor().filter(|_| self.has_the_pill())
    }

    pub fn show_tip(&mut self) -> bool {
        self.has_the_pill() && self.pill.show_tip()
    }

    pub fn hide_tip(&mut self) {
        self.pill.hide_tip();
    }

    pub fn tip(&self) -> Option<Label> {
        let action = self.pill.tip_on()?;
        let text = tip_text(action, self.look.words)?;
        let middle = self.pill.place_of(action)?.center().x;
        let tip = editor_tip(text.into(), self.measure.as_ref(), self.scale);

        Some(Label { area: self.pill.place_beyond(tip.area.size(), middle), ..tip })
    }

    pub fn size_and_zoom(&self) -> [String; 2] {
        self.bar.size_and_zoom()
    }

    pub fn scroll_bars(&self) -> Vec<Rect> {
        self.scroll_bars.thumbs(self.viewport)
    }

    fn settle_the_pill(&mut self, Standing { window, work }: Standing) {
        let pin = Rect::sized(Point::default(), window.size());
        self.pill.settle(pin, work.translated(window.origin().opposite()));
    }

    fn notice_writer(&self) -> NoticeWriter<'_> {
        NoticeWriter { measure: self.measure.as_ref(), scale: self.scale }
    }

    fn placed(&self, notice: Notice) -> Notice {
        let place = self.place_of_a_notice(notice.area.size());

        notice.at(place.origin())
    }

    fn place_of_a_notice(&self, size: Size) -> Rect {
        let stage = self.viewport.stage();
        let gap = self.scale.px(NOTICE_GAP);

        let origin = Point {
            x: stage.left + (stage.width() - size.width) / 2,
            y: stage.bottom - gap - size.height,
        };

        let inside = Rect::sized(origin, size);

        if stage.union(inside) == stage {
            return inside;
        }

        self.pill.place_across_the_pin(size)
    }

    fn header(&self) -> Header {
        if self.state == WindowState::Maximized {
            return Header::TitleBar;
        }

        [Header::Hidden, Header::Pill][usize::from(self.is_pointed_at)]
    }

    fn is_bare_picture_at(&self, at: Point) -> bool {
        let is_free = self.action_at(at).is_none() && !self.scroll_bars.contains(self.viewport, at);

        self.viewport.stage().contains(at) && is_free
    }

    fn look_through(&mut self, viewport: Viewport) {
        self.viewport = viewport;
        self.bar.zoom_to(viewport.percent());
    }

    fn show_on(&mut self, viewport: Viewport) {
        self.look_through(viewport);
        self.bar.resize_picture_to(viewport.paper().size());
    }

    fn pull_starting(&self, room: Size) -> PullStart {
        PullStart {
            window: self.mooring.window,
            view: self.view_in(room, self.while_viewing()),
            zoom: self.viewport.zoom(),
        }
    }

    fn zoom_pulled(&self, edge: Handle, view: Size, zoom: i32) -> i32 {
        let paper = self.viewport.paper();
        let across = edge.horizontal.map(|_| share(ACTUAL_SIZE, view.width, paper.width()));
        let down = edge.vertical.filter(|_| !self.is_cut()).map(|_| share(ACTUAL_SIZE, view.height, paper.height()));
        let farthest = [across, down].into_iter().flatten().max_by_key(|pulled| (pulled - zoom).abs());

        farthest.unwrap_or(zoom).clamp(PIN_ZOOMS[0], PIN_ZOOMS[PIN_ZOOMS.len() - 1])
    }

    fn tallest_pulled(&self, edge: Handle, height: i32) -> Option<i32> {
        let pulled = height.max(self.shortest_view());

        self.tallest.map(|tallest| edge.vertical.map_or(tallest, |_| pulled))
    }

    fn shortest_view(&self) -> i32 {
        self.scale.px(SHORTEST_VIEW)
    }

    fn fitted(mut self, view: Size) -> Pin {
        let paper = self.viewport.paper();
        let across = share(ACTUAL_SIZE, view.width, paper.width()).min(ACTUAL_SIZE);
        self.look_through(self.viewport.at(across, paper.top));
        let is_taller = self.viewport.shown().height > view.height;

        Pin {
            tallest: is_taller.then_some(view.height.max(SMALLEST_SIDE)),
            ..self
        }
    }

    pub fn within(mut self, room: Size) -> Pin {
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
        self.fitted(room)
    }

    fn moored_at(mut self, wanted: Point, work: Rect) -> Pin {
        self.mooring = Mooring { wanted, inside: Point::default(), window: work };
        self.window_for_viewing(Standing { window: work, work });

        self
    }

    fn moor(&mut self, fittings: Fittings, standing: Standing) -> Rect {
        let wanted = self.mooring.wanted_in(standing.window);
        let size = self.window_size_in(standing.work.size(), fittings);
        let beside = self.beside_the_picture(standing.work.size(), fittings);
        let loose = Rect::sized(wanted.translated(beside.opposite()), size);
        let window = loose.moved_inside(standing.work.union(standing.window));

        self.mooring = Mooring { wanted, inside: beside, window };

        window
    }

    fn beside_the_picture(&self, room: Size, fittings: Fittings) -> Point {
        let window = self.window_size_in(room, fittings);
        let (view, shown, around) = (self.view_in(room, fittings), self.viewport.shown(), fittings.around);
        let corner = Point {
            x: fittings.column.width + around.width / 2,
            y: fittings.title + around.height / 2,
        };

        let spare = Size {
            width: window.width - corner.x - around.width / 2 - fittings.rail - view.width,
            height: window.height - corner.y - around.height / 2 - view.height,
        };

        Point {
            x: corner.x + centered(spare.width, view.width, shown.width),
            y: corner.y + centered(spare.height, view.height, shown.height),
        }
    }

    fn while_drawing(&self) -> Fittings {
        Fittings {
            title: self.bar_height(),
            narrowest: self.bar.while_drawing().narrowest(),
            shortest: 0,
            column: Size {
                width: spine_width(self.scale),
                height: snug_height(self.scale),
            },
            shortest_column: compact_height(self.scale),
            around: room_around_a_framed_picture(self.scale),
            rail: [0, rail_width(self.scale)][usize::from(self.is_cut())],
        }
    }

    fn while_viewing(&self) -> Fittings {
        Fittings {
            title: 0,
            narrowest: SMALLEST_SIDE,
            shortest: SMALLEST_SIDE,
            column: Size::default(),
            shortest_column: 0,
            around: Size::default(),
            rail: 0,
        }
    }

    fn fits(&self, room: Size) -> bool {
        let shown = self.viewport.shown();
        let height = shown.height.min(self.tallest.unwrap_or(i32::MAX));

        shown.width <= room.width && height <= room.height
    }

    fn view_in(&self, room: Size, fittings: Fittings) -> Size {
        let wanted = self.as_large_as_the_picture();
        let beside = fittings.column.width + fittings.around.width + fittings.rail;
        let below = fittings.title + fittings.around.height;

        Size {
            width: wanted.width.min(room.width - beside).max(SMALLEST_SIDE),
            height: wanted.height.min(room.height - below).max(SMALLEST_SIDE),
        }
    }

    fn as_large_as_the_picture(&self) -> Size {
        let shown = self.viewport.shown();

        Size {
            height: shown.height.min(self.tallest.unwrap_or(i32::MAX)),
            ..shown
        }
    }

    fn smallest_with(&self, fittings: Fittings) -> Size {
        let view = self.shortest_view().min(self.as_large_as_the_picture().height);

        Size {
            width: fittings.narrowest + fittings.rail,
            height: (fittings.title + (view + fittings.around.height).max(fittings.shortest_column))
                .max(fittings.shortest),
        }
    }

    fn window_size_in(&self, room: Size, fittings: Fittings) -> Size {
        let view = self.view_in(room, fittings);
        let beside = fittings.column.width + view.width + fittings.around.width;
        let column = fittings.column.height.min(room.height - fittings.title);

        Size {
            width: beside.max(fittings.narrowest) + fittings.rail,
            height: (fittings.title + (view.height + fittings.around.height).max(column)).max(fittings.shortest),
        }
    }

    fn room(&self) -> PinRoom {
        PinRoom {
            smallest_window: self.smallest_window(),
            scale: self.scale,
            title_bar: self.header_height(),
            column: 0,
            restored: Viewport::bare_on,
            has_map: false,
        }
    }

    fn is_cut(&self) -> bool {
        self.tallest.is_some()
    }

    fn bar_height(&self) -> i32 {
        self.bar.area().height()
    }

    fn header_height(&self) -> i32 {
        [0, self.bar_height()][usize::from(self.header() == Header::TitleBar)]
    }

    fn follow(&mut self, scrolled: Option<Viewport>) -> bool {
        self.viewport = scrolled.unwrap_or(self.viewport);

        scrolled.is_some()
    }
}

fn anchored(proposed: Rect, size: Size, edge: Handle) -> Rect {
    let (left, right) = along(proposed.left, proposed.right, size.width, edge.horizontal);
    let (top, bottom) = along(proposed.top, proposed.bottom, size.height, edge.vertical);

    Rect { left, top, right, bottom }
}

fn along(start: i32, end: i32, length: i32, pulled: Option<Side>) -> (i32, i32) {
    [(start, start + length), (end - length, end)][usize::from(pulled == Some(Side::Start))]
}

fn centered(spare: i32, view: i32, shown: i32) -> i32 {
    [spare / 2, 0][usize::from(shown > view)]
}

fn tip_text(action: CaptionAction, words: &'static Texts) -> Option<&'static str> {
    match action {
        CaptionAction::Finish => None,
        CaptionAction::Draw => Some(words.pin_tips[0]),
        CaptionAction::Copy => Some(words.copy),
        CaptionAction::More => Some(words.pin_tips[1]),
        CaptionAction::Minimize => Some(words.pin_tips[2]),
        CaptionAction::Close => Some(words.close),
        CaptionAction::ZoomOut
        | CaptionAction::ActualSize
        | CaptionAction::ZoomIn
        | CaptionAction::CopyText
        | CaptionAction::Pin
        | CaptionAction::Save
        | CaptionAction::Maximize
        | CaptionAction::Restore => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        backdrop::Backdrop,
        shapes::{Ink, PALETTE, Stroke},
        texts::PORTUGUESE,
    };

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 7 * text.chars().count() as i32, height }
        }
    }

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };
    const PLACE: Rect = Rect { left: 500, top: 300, right: 1300, bottom: 700 };
    const STANDING: Standing = Standing { window: PLACE, work: WORK };
    const PAGE: Size = Size { width: 800, height: 5000 };
    const PAGE_PLACE: Rect = Rect { left: 500, top: 100, right: 1300, bottom: 616 };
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

    fn revealed(mut pin: Pin) -> Pin {
        pin.reveal(standing(&pin));

        pin
    }

    fn drawn_on(pin: &mut Pin, standing: Standing) -> (Rect, Viewport) {
        let window = pin.window_for_drawing(standing);

        (window, pin.room_for_drawing().settled(pin.viewport(), window.size(), WindowState::Restored))
    }

    #[test]
    fn at_rest_the_window_is_the_picture_and_the_pointer_brings_the_buttons_out_above_it() {
        let pin = pin_over(PLACE);
        let mut hovered = revealed(pin_over(PLACE));
        let pill = hovered.pill().unwrap();
        let draw = pill.buttons[0].area;

        assert_eq!((pin.window(), pin.title_bar().is_none(), pin.pill().is_none()), (PLACE, true, true));
        assert_eq!(corner_on_screen(pin.window(), pin.viewport()), PLACE.origin());
        assert_eq!(pin.viewport().percent(), 100);
        assert_eq!((hovered.window(), hovered.title_bar().is_none()), (PLACE, true));
        assert_eq!((pill.panel.right, pill.panel.bottom), (PLACE.width(), -8));
        assert_eq!(hovered.action_at(draw.center()), Some(CaptionAction::Draw));
        assert_eq!(pin.action_at(draw.center()), None);
        assert!(!hovered.maximizes_on_double_click(draw.center()) && !hovered.moves_natively_at(draw.center()));

        hovered.tuck_away();

        assert!(hovered.pill().is_none() && hovered.action_at(draw.center()).is_none());
    }

    #[test]
    fn the_buttons_follow_the_pin_to_the_side_that_has_room() {
        let mut pin = pin_over(PLACE);
        let mut pill_at = |top: i32| {
            let window = PLACE.translated(point(0, top - PLACE.top));
            pin.reveal(Standing { window, work: WORK });

            pin.pill().unwrap().panel.top
        };

        assert_eq!([pill_at(300), pill_at(20), pill_at(632)], [-42, 408, -42]);
    }

    #[test]
    fn a_button_held_under_the_pointer_shows_its_name_and_key_beyond_the_buttons() {
        let mut pin = revealed(pin_over(PLACE));
        let pill = pin.pill().unwrap();
        pin.hover_the_pill(Some(pill.buttons[1].area.center()));
        let before = pin.tip();
        let has_shown = pin.show_tip();
        let tip = pin.tip().unwrap();
        pin.hover_the_pill(Some(point(10, 300)));

        assert_eq!((before, has_shown), (None, true));
        assert_eq!((tip.text.as_str(), tip.area.bottom), ("Copiar (Ctrl+C)", pill.panel.top - 6));
        assert_eq!(pin.tip(), None);
    }

    #[test]
    fn a_small_picture_has_a_window_of_its_own_size_and_the_buttons_beside_it() {
        let small = Rect { right: 600, bottom: 320, ..PLACE };
        let pin = revealed(pin_over(small));
        let panel = pin.pill().unwrap().panel;

        assert_eq!((pin.window(), pin.viewport().stage().size()), (small, small.size()));
        assert_eq!((panel.right, panel.bottom), (small.width(), -8));
    }

    #[test]
    fn the_menu_opens_clear_of_the_buttons_and_only_while_they_show() {
        let pin = revealed(pin_over(PLACE));
        let (pill, anchor) = (pin.pill().unwrap(), pin.menu_anchor().unwrap());
        let more = pill.buttons[2].area;

        assert_eq!((anchor.left, anchor.right), (more.left, more.right));
        assert_eq!((anchor.top, anchor.bottom), (pill.panel.top - 6, pill.panel.bottom + 6));
        assert_eq!(pin_over(PLACE).menu_anchor(), None);
    }

    #[test]
    fn the_strip_before_the_buttons_counts_as_near_them_only_while_they_show() {
        let (at_rest, pin) = (pin_over(PLACE), revealed(pin_over(PLACE)));
        let between = point(PLACE.width() - 20, -5);

        assert!(!at_rest.is_near_the_pill(between));
        assert!(pin.is_near_the_pill(between) && !pin.is_near_the_pill(point(10, -5)));
    }

    #[test]
    fn a_maximized_pin_shows_its_title_bar_and_has_no_buttons_outside() {
        let mut pin = revealed(pin_over(PLACE));
        pin.settle(WORK.size(), WindowState::Maximized);

        assert!(pin.title_bar().is_some() && pin.pill().is_none() && !pin.may_have_the_pill());

        pin.settle(PLACE.size(), WindowState::Restored);

        assert!(pin.title_bar().is_none() && pin.pill().is_some());
        assert_eq!(corner_on_screen(PLACE, pin.viewport()), PLACE.origin());
        assert_eq!(pin.viewport().percent(), 100);
    }

    #[test]
    fn a_picture_as_large_as_the_screen_stays_whole_and_a_larger_one_is_made_smaller() {
        let whole = pin_over(WORK);
        let larger = pin_over(Rect { right: 2400, bottom: 1300, ..WORK });

        assert_eq!((whole.viewport().percent(), whole.window()), (100, WORK));
        assert!(larger.viewport().percent() < 100);
        assert!(WORK.intersection(larger.window()) == Some(larger.window()));
    }

    #[test]
    fn drawing_opens_in_the_middle_of_the_screen_with_the_column_at_the_left_and_a_margin_around() {
        let place = Rect { bottom: 960, ..PLACE };
        let mut pin = pin_over(place);
        let (window, viewport) = drawn_on(&mut pin, standing(&pin_over(place)));
        let size = Size { width: 56 + 20 + 800 + 20, height: 36 + 28 + 660 + 28 };

        assert_eq!(window, Rect::sized(point((1920 - size.width) / 2, (1032 - size.height) / 2), size));
        assert_eq!(pin.window_for_viewing(Standing { window, work: WORK }), place);
        assert_eq!(
            viewport.stage(),
            Rect {
                left: 56,
                top: 36,
                right: window.width(),
                bottom: window.height()
            }
        );
    }

    #[test]
    fn a_small_pin_grows_around_its_picture_until_the_whole_column_and_the_title_bar_fit() {
        let place = Rect { right: 600, bottom: 360, ..PLACE };
        let mut pin = pin_over(place);
        let (window, _) = drawn_on(&mut pin, standing(&pin_over(place)));
        let scale = Scale::from_dpi(96);
        let narrowest = pin.bar_for_drawing().narrowest();
        let off_center = window.center().translated(WORK.center().opposite());

        assert!(off_center.x.abs() <= 1 && off_center.y.abs() <= 1);
        assert_eq!(window.size(), Size { width: narrowest, height: 36 + snug_height(scale) });
        assert_eq!(pin.room_for_drawing().smallest_window().height, 36 + compact_height(scale));
    }

    #[test]
    fn a_short_screen_gives_the_column_only_the_room_it_has() {
        let work = Rect { bottom: 500, ..WORK };
        let place = Rect { right: 600, bottom: 360, ..PLACE };
        let mut pin = new_pin(place.size(), PinKind::Capture).over(place, work);
        let before = Standing { window: pin.window(), work };
        let (window, _) = drawn_on(&mut pin, before);

        assert_eq!((window.top, window.bottom), (work.top, work.bottom));
    }

    #[test]
    fn a_part_cut_while_drawing_is_placed_where_it_was_in_the_pin() {
        let mut pin = pin_over(PLACE);
        drawn_on(&mut pin, standing(&pin_over(PLACE)));
        let part = Rect { left: 100, top: 50, right: 300, bottom: 150 };

        assert_eq!(pin.place_of(part), Rect { left: 600, top: 350, right: 800, bottom: 450 });
    }

    #[test]
    fn a_pin_at_the_edge_of_the_screen_comes_back_there_after_drawing() {
        let mut pin = pin_over(Rect { left: 0, right: 800, ..PLACE });
        let before = pin.window();
        let (drawing, _) = drawn_on(&mut pin, Standing { window: before, work: WORK });

        assert!(drawing.left > WORK.left);
        assert_eq!(pin.window_for_viewing(Standing { window: drawing, work: WORK }), before);
    }

    #[test]
    fn a_window_moved_while_drawing_still_brings_the_pin_back_where_it_was() {
        let mut pin = pin_over(PLACE);
        let before = pin.window();
        let (drawing, viewport) = drawn_on(&mut pin, Standing { window: before, work: WORK });
        let moved = drawing.translated(point(-120, 45));
        pin.go_back_to_its_place(viewport, moved);

        assert_eq!(pin.window_for_viewing(Standing { window: moved, work: WORK }), before);
    }

    #[test]
    fn a_long_page_is_cut_and_only_its_drawing_mode_has_a_map() {
        let mut pin = page_pin();

        assert_eq!(pin.window(), PAGE_PLACE);
        assert!(pin.viewport().can_scroll());

        let (window, viewport) = drawn_on(&mut pin, standing(&page_pin()));

        assert_eq!(window.width(), 56 + 20 + 800 + 20 + 94);
        assert_eq!(corner_on_screen(window, viewport).x, window.left + 56 + 20);
        assert_eq!(pin.room_for_drawing().map(window.size(), window.size()).map(|map| map.rail().left), Some(896));
        assert!(pin_over(PLACE).room_for_drawing().map(window.size(), window.size()).is_none());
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
        assert_eq!(pin.window(), Rect { right: 1380, bottom: 740, ..PLACE });
        assert!(!pin.viewport().can_scroll());
    }

    #[test]
    fn the_wheel_scrolls_a_long_page_and_zooms_it_only_with_control() {
        let mut pin = page_pin();
        pin.turn_wheel(-1, PLAIN);

        assert_eq!((pin.viewport().scroll().y, pin.viewport().percent()), (120, 100));

        pin.turn_wheel(-1, CONTROL);
        let pin = viewed(pin);

        assert_eq!((pin.viewport().percent(), pin.window().width()), (90, 720));
        assert_eq!(pin.window().height(), page_pin().window().height());
    }

    const RIGHT: Handle = Handle { horizontal: Some(Side::End), vertical: None };
    const BOTTOM: Handle = Handle { horizontal: None, vertical: Some(Side::End) };
    const TOP_LEFT: Handle = Handle { horizontal: Some(Side::Start), vertical: Some(Side::Start) };

    fn pulled(mut pin: Pin, edge: Handle, proposed: Rect) -> (Pin, Rect) {
        let window = pin.pull(edge, proposed, WORK);
        pin.let_go_of_the_edge();

        (shown(pin), window)
    }

    #[test]
    fn pulling_a_side_zooms_the_picture_to_the_window_and_keeps_its_proportions() {
        let (mut pin, window) = pulled(pin_over(PLACE), RIGHT, Rect { right: 1700, ..PLACE });

        assert_eq!(window, Rect { left: 500, top: 300, right: 1700, bottom: 900 });
        assert_eq!((pin.window(), pin.viewport().percent()), (window, 150));
        assert_eq!(corner_on_screen(window, pin.viewport()), PLACE.origin());
        assert!(pin.scroll_bars().is_empty());

        pin.zoom_to_actual_size();

        assert_eq!(pin.window_for_viewing(Standing { window, work: WORK }).size(), PLACE.size());
    }

    #[test]
    fn pulling_the_bottom_up_zooms_out_and_a_corner_follows_the_side_pulled_further() {
        let (pin, shorter) = pulled(pin_over(PLACE), BOTTOM, Rect { bottom: 600, ..PLACE });

        assert_eq!((shorter, pin.viewport().percent()), (Rect { right: 1100, ..Rect { bottom: 600, ..PLACE } }, 75));

        let corner = Rect { left: 420, top: 280, ..PLACE };
        let (pin, larger) = pulled(pin_over(PLACE), TOP_LEFT, corner);

        assert_eq!((larger, pin.viewport().percent()), (Rect { left: 420, top: 260, ..PLACE }, 110));
    }

    #[test]
    fn a_long_page_pulled_at_its_bottom_shows_more_of_it_and_zooms_from_its_sides() {
        let start = page_pin().window();
        let (pin, longer) = pulled(page_pin(), BOTTOM, Rect { bottom: start.bottom + 100, ..start });

        assert_eq!((longer, pin.viewport().percent()), (Rect { bottom: start.bottom + 100, ..start }, 100));

        let (pin, narrower) = pulled(pin, RIGHT, Rect { right: longer.right - 80, ..longer });

        assert_eq!((narrower, pin.viewport().percent()), (Rect { right: longer.right - 80, ..longer }, 90));
    }

    #[test]
    fn a_small_picture_follows_its_edge_too_and_its_window_can_be_as_small() {
        let small = Rect { left: 500, top: 300, right: 600, bottom: 330 };
        let (pin, window) = pulled(pin_over(small), RIGHT, Rect { right: 640, ..small });

        assert_eq!((pin.viewport().percent(), window), (140, Rect { right: 640, bottom: 342, ..small }));
        assert_eq!(pin_over(small).smallest_window(), Size { width: 1, height: 30 });
    }

    #[test]
    fn the_column_and_the_margin_go_around_a_pulled_pin_and_it_comes_back_where_it_was() {
        let (mut pin, larger) = pulled(pin_over(PLACE), RIGHT, Rect { right: 1800, ..PLACE });
        let (window, _) = drawn_on(&mut pin, Standing { window: larger, work: WORK });

        assert_eq!(window.size(), Size { width: 76 + 1300 + 20, height: 36 + 650 + 2 * 28 });
        assert_eq!(pin.window_for_viewing(Standing { window, work: WORK }), larger);
    }

    #[test]
    fn a_pin_drawn_around_grows_to_show_it_and_its_picture_comes_back_where_it_was() {
        let mut pin = pin_over(PLACE);
        let (window, _) = drawn_on(&mut pin, standing(&pin_over(PLACE)));
        let pulled = Rect { left: 300, right: 1500, bottom: 900, ..window };
        let room = pin.room_for_drawing();
        let paper = Rect { left: -80, top: -50, right: 800, bottom: 400 };
        let viewport = room.settled(pin.viewport(), pulled.size(), WindowState::Restored).around(paper);
        let picture = PLACE.origin();
        pin.go_back_to_its_place(viewport, pulled);
        pin.come_back_from(viewport);
        pin.window_for_viewing(Standing { window: pulled, work: WORK });
        let pin = shown(pin);

        assert_eq!(pin.window().size(), Size { width: 880, height: 450 });
        assert_eq!(corner_on_screen(pin.window(), pin.viewport()), picture);
        assert_eq!(pin.bar.title_bar().info.map(|info| info.text).as_deref(), Some("880 × 450 px"));
        assert!(pin.scroll_bars().is_empty());
    }

    #[test]
    fn a_long_capture_drawn_around_is_pinned_with_what_was_drawn() {
        let paper = Rect { left: -80, top: -50, right: 800, bottom: 400 };
        let pin = shown(new_pin(PLACE.size(), PinKind::Scrolling).around(paper).over(PLACE, WORK));

        assert_eq!(pin.window().size(), Size { width: 880, height: 450 });
        assert_eq!(corner_on_screen(pin.window(), pin.viewport()), PLACE.origin());
    }

    #[test]
    fn a_maximized_pin_is_not_dragged_by_its_picture() {
        let mut pin = pin_over(PLACE);
        pin.settle(WORK.size(), WindowState::Maximized);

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

        assert_eq!(pin.window_for_drawing(standing), standing.window);
    }

    #[test]
    fn a_pin_maximized_to_draw_on_comes_back_plain_to_the_place_it_had() {
        let mut pin = pin_over(PLACE);
        let standing = Standing { window: pin.window(), work: WORK };
        pin.settle(WORK.size(), WindowState::Maximized);
        pin.window_for_drawing(standing);
        let viewport = pin.room_for_drawing().settled(pin.viewport(), WORK.size(), WindowState::Maximized);
        pin.go_back_to_its_place(viewport, standing.window);
        pin.come_back_from(viewport);
        let window = pin.window_for_viewing(standing);
        pin.settle(window.size(), WindowState::Restored);

        assert_eq!(window, PLACE);
        assert_eq!(corner_on_screen(pin.window(), pin.viewport()), PLACE.origin());
        assert!(pin.title_bar().is_none());
    }

    #[test]
    fn the_pencil_does_not_move_the_picture_of_a_maximized_pin() {
        let mut pin = pin_over(PLACE);
        pin.settle(WORK.size(), WindowState::Maximized);
        let drawing = pin.room_for_drawing().settled(pin.viewport(), WORK.size(), WindowState::Maximized);

        assert_eq!(drawing.point_on_window(Point::default()), pin.viewport().point_on_window(Point::default()));
    }

    #[test]
    fn a_pin_at_rest_is_moved_by_its_picture_and_maximized_by_a_double_click_on_it() {
        let pin = revealed(pin_over(PLACE));

        assert!(!pin.moves_natively_at(point(500, 10)) && !pin.moves_natively_at(point(500, 200)));
        assert!(pin.is_held_by_the_picture_at(point(500, 200)) && pin.maximizes_on_double_click(point(500, 200)));
    }

    #[test]
    fn the_cursor_shows_what_a_drag_would_do() {
        let pin = revealed(pin_over(PLACE));
        let close = pin.pill().unwrap().buttons[4].area;

        assert_eq!(pin.cursor_at(point(400, 200)), Cursor::Move);
        assert_eq!(pin.cursor_at(close.center()), Cursor::Arrow);
        assert_eq!(page_pin().cursor_at(point(795, 300)), Cursor::Arrow);
    }

    #[test]
    fn closing_asks_once_when_there_are_drawings() {
        let mut pin = pin_over(PLACE);

        assert!(pin.warn_of(&drawings(2), STANDING));
        assert_eq!(pin.notice().map(|notice| notice.words.text.as_str()), Some("Fechar de novo descarta 2 desenhos"));
        assert!(!pin.warn_of(&drawings(2), STANDING));
        assert!(pin.withdraw_the_warning() && pin.warn_of(&drawings(1), STANDING));
    }

    #[test]
    fn closing_after_only_a_cut_does_not_speak_of_a_background() {
        let mut pin = pin_over(PLACE);
        pin.warn_of(&drawings(0), STANDING);
        let of_a_cut = pin.notice().map(|notice| notice.words.text.clone());
        pin.withdraw_the_warning();
        pin.warn_of(&Drawings { backdrop: Some(Backdrop::default()), ..drawings(0) }, STANDING);

        assert_eq!(of_a_cut.as_deref(), Some("Fechar de novo descarta o que mudou"));
        assert_eq!(pin.notice().map(|notice| notice.words.text.as_str()), Some("Fechar de novo descarta o fundo"));
    }

    fn drawings(count: usize) -> Drawings {
        let line = || Stroke::Pen.start(Point::default(), Ink { color: PALETTE[0], width: 3, opacity: 255 }).into();

        Drawings {
            shapes: (0..count).map(|_| line()).collect(),
            ..Drawings::default()
        }
    }

    #[test]
    fn a_warning_shows_in_the_pin_or_below_one_too_small_for_it() {
        let small = Rect { right: 600, bottom: 310, ..PLACE };
        let (mut large, mut pin) = (pin_over(PLACE), pin_over(small));
        large.warn_of(&drawings(1), STANDING);
        pin.warn_of(&drawings(1), Standing { window: small, work: WORK });

        assert_eq!(large.notice_inside(), large.notice());
        assert_eq!((pin.notice_inside(), pin.notice().map(|notice| notice.area.top)), (None, Some(18)));
    }

    #[test]
    fn the_scroll_bar_is_dragged_by_its_thumb_and_turns_a_page_on_its_track() {
        let mut pin = page_pin();
        let thumb = pin.scroll_bars()[0];
        let farthest = pin.viewport().farthest().y;

        assert!(pin.press_scroll_bar(point(792, thumb.top + 4)));
        assert!(pin.drag_scroll_bar(point(792, 10_000)));
        assert_eq!(pin.viewport().scroll().y, farthest);

        pin.let_go_of_the_scroll_bar();

        assert!(!pin.drag_scroll_bar(point(792, 60)));
        assert!(pin.press_scroll_bar(point(792, 60)));
        assert_eq!(pin.viewport().scroll().y, farthest - 516);
        assert!(!pin.press_scroll_bar(point(400, 60)));
        assert!(pin.hover(Some(point(794, 300))));
        assert_eq!(pin.scroll_bars()[0].width(), 9);
    }

    #[test]
    fn each_kind_of_pin_has_its_own_name() {
        let name = |pin: &Pin| pin.bar.title_bar().title.map(|title| title.text);

        assert_eq!(name(&pin_over(PLACE)).as_deref(), Some("Captura fixada"));
        assert_eq!(name(&page_pin()).as_deref(), Some("Captura com rolagem"));
    }

    #[test]
    fn a_preview_opens_whole_in_the_middle_or_scrolls_when_it_would_be_too_small() {
        let whole = new_pin(Size { width: 2400, height: 1200 }, PinKind::Capture).previewed_in(WORK);
        let long = shown(new_pin(PAGE, PinKind::Capture).previewed_in(WORK));

        assert_eq!(whole.viewport().percent(), 75);
        assert_eq!(whole.window(), Rect { left: 60, top: 66, right: 1860, bottom: 966 });
        assert_eq!((long.viewport().percent(), long.window().height()), (100, WORK.height()));
        assert!(long.viewport().can_scroll());
    }
}
