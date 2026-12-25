mod joins;
mod reading;
mod searching;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, UpdateWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                CS_DBLCLKS, CreateWindowExW, DestroyWindow, FindWindowW, GW_OWNER, GetCaretBlinkTime, GetWindow,
                HTCAPTION, IDC_CROSS, KillTimer, LoadCursorW, PostMessageW, SHOW_WINDOW_CMD, SIZE_MINIMIZED,
                SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SetTimer, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP,
                WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_ENDSESSION, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KEYUP,
                WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
                WM_NCHITTEST, WM_PAINT, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE, WM_SYSKEYDOWN,
                WM_SYSKEYUP, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use joins::{ShownPanel, ShownPieces};

use super::{
    CaptureKit, app_window,
    area_search::{AreaSearch, SEARCH_TIMER},
    area_text::{AreaText, TEXT_TIMER},
    chrome_painter::{ChromePainter, desk},
    composition::Composition,
    copied_card, editor_window,
    flattening::{Drawn, Sheet},
    join_shelf::JoinShelf,
    map_rail::MapRail,
    messages::{
        LastDoublePress, LastPress, WM_MOUSELEAVE, ask_for_leave_notice, client_origin, cursor_position,
        held_modifiers, is_alt_held, is_alt_key, is_held_down, is_modifier_key, key_from, low_word, point_from,
        pointer_modifiers, show_cursor, wheel_delta, whole_notches,
    },
    picture_scene::{PictureScene, show},
    pin_window::{DrawnPicture, PinKit, PinnedPicture, WholeCapture},
    shimmering_reading::{SHIMMER_TIMER, ShimmeringReading, Step, shown_picture},
    side_panel::SidePanel,
    window_state::{self, Message, Procedure},
};
use crate::{
    application::{
        backdrop_panel::BackdropChrome,
        caption::{CaptionAction, WindowState},
        chrome::{Chrome, ChromeText, Loupe},
        delivery::done_text,
        join_panel::TILE_COUNT,
        page_window::Room,
        ports::{CodeOutlet, DeliveryFailure, Destination, Receipt},
        scroll_bars::{BOTH_AXES, ONLY_ACROSS, ScrollBars},
        session::{CaptureSession, Ending, Reaction},
        text_card::{Presence, TextCard},
        text_preview::TextFaces,
        viewport::{SCROLL_AXES, Viewport},
        window_bar::WindowBar,
    },
    domain::{
        backdrop::{Scenery, main_hue},
        bands::Bands,
        geometry::{Monitor, Point, Rect, Size},
        image::Image,
        input::{Cursor, Key, Modifiers},
        paper::paper_color,
        picture::{Drawings, Editable, Picture},
        qr::QrCode,
        shapes::Color,
        texts::Texts,
        writing::BACKSPACE,
    },
    infrastructure::{
        clipboard, cursor,
        fonts::Fonts,
        frame::{Frame, dim},
        frozen_screen,
        gdi::{from_win_rect, update_areas, win_rect},
        process, screen_areas,
        text_reader::TextCopy,
        theme,
        window_frame::wait_for_the_next_frame,
    },
};

pub const CLASS_NAME: PCWSTR = w!("capta.overlay");
pub const TIP_TIMER: usize = 1;
pub const TIP_DELAY_MS: u32 = 500;
pub const REPORT_TIMER: usize = 5;
pub const REPORT_SHOWN_MS: u32 = 2500;

const CURSOR_WAS_SET: LRESULT = LRESULT(1);
const OTHER_WINDOW_ACTIVATED: u32 = WM_APP + 1;
const PIN_RESTORED: u32 = WM_APP + 3;
const RECORD_WHEN_PICKED: u32 = WM_APP + 4;
const RECORD_NOW_OR_WHEN_PICKED: u32 = WM_APP + 5;
const BLACK: u32 = 0xFF00_0000;
const OUTSIDE: Point = Point { x: -1, y: -1 };
const ELEMENT_TIMER: usize = 2;
const ELEMENT_POLL_MS: u32 = 10;
const CODES_TIMER: usize = 8;
const CODES_POLL_MS: u32 = 30;
const CARET_TIMER: usize = 9;
const SHELF_TIMER: usize = 10;
const NEVER_BLINKS: u32 = u32::MAX;
const CONFIRM_TIMER: usize = 6;
const CONFIRM_SHOWN_MS: u32 = 1100;

type Press = fn(&mut CaptureSession, Point, Modifiers) -> Reaction;

fn start_polling_element(window: HWND) {
    unsafe { SetTimer(Some(window), ELEMENT_TIMER, ELEMENT_POLL_MS, None) };
}

fn stop_polling_element(window: HWND) {
    let _ = unsafe { KillTimer(Some(window), ELEMENT_TIMER) };
}

pub fn register_class() -> Result<()> {
    window_state::register_class(WNDCLASSEXW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(overlay_proc),
        hCursor: unsafe { LoadCursorW(None, IDC_CROSS)? },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    })
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>, preset: Option<Rect>) -> Result<()> {
    if is_open() {
        return Ok(());
    }

    let (mut screen, origin) = frozen_screen::freeze()?;

    if kit.settings.load().captures_cursor {
        cursor::draw_pointer(&mut screen, origin);
    }

    let window = create_window(origin, screen.size())?;
    let viewport = Viewport::new(screen.size(), screen.bounds(), editor_window::scale_of(window));

    let stage = Stage {
        viewport,
        started_as: WindowState::Restored,
        exit: Box::new(ScreenExit),
        header: Box::new(NoHeader),
        room: None,
        rail: None,
        pinning: None,
        desk: BLACK,
        paper_color: BLACK,
    };

    let overlay = Overlay::new(app_window, kit, screen, stage);
    overlay.start_on(preset, Point { x: -origin.x, y: -origin.y });
    take_over(window, overlay, overlay_proc);
    editor_window::show(window);

    Ok(())
}

pub fn draw_in(window: HWND, kit: Rc<CaptureKit>, picture: Frame, mut editing: Editing) {
    let (app_window, area, selecting) = (editing.kit.app_window, editing.area, editing.selecting);
    let (drawings, is_saved) = (std::mem::take(&mut editing.drawings), editing.is_saved);
    let stage = editing.stage_in(window, &picture);
    let overlay = Overlay::new(app_window, kit, picture, stage);
    overlay.start_on_picture(drawings, selecting);

    if is_saved {
        overlay.session.borrow_mut().keep_as_saved();
    }

    take_over(window, overlay, editor_proc);
    editor_window::show_at(window, area);
}

pub type Pinning = Box<dyn FnOnce(HWND, PinnedPicture, Viewport)>;

pub struct Editing {
    pub kit: Rc<PinKit>,
    pub area: Rect,
    pub bar: WindowBar,
    pub room: Box<dyn Room>,
    pub viewport: Viewport,
    pub drawings: Drawings,
    pub is_saved: bool,
    pub selecting: fn(&mut CaptureSession),
    pub pinning: Pinning,
}

impl Editing {
    fn stage_in(self, window: HWND, picture: &Frame) -> Stage {
        let Editing { kit, area, mut bar, room, viewport, pinning, .. } = self;

        let (size, state) = (editor_window::size_when_placed(window, area), editor_window::state_of(window));
        let viewport = room.settled(viewport, size, state);
        bar.stretch(size.width, state);
        bar.zoom_to(viewport.percent());

        Stage {
            viewport,
            started_as: state,
            exit: Box::new(EditorExit { kit }),
            header: Box::new(TitledHeader { bar: RefCell::new(bar) }),
            rail: room.map(picture.size(), size).and_then(|map| MapRail::new(map, picture).ok()),
            room: Some(room),
            pinning: Some(pinning),
            desk: desk(theme::system_theme()),
            paper_color: paper_color(picture.pixels(), picture.size()).unwrap_or(desk(theme::system_theme())),
        }
    }
}

fn is_open() -> bool {
    unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) }.is_ok()
}

pub fn record_when_picked() -> bool {
    tell_the_open_one(RECORD_WHEN_PICKED)
}

pub fn record_now_or_when_picked() -> bool {
    tell_the_open_one(RECORD_NOW_OR_WHEN_PICKED)
}

fn tell_the_open_one(message: u32) -> bool {
    let open = unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) };

    open.is_ok_and(|window| unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) }.is_ok())
}

fn take_over(window: HWND, overlay: Overlay, procedure: Procedure) {
    let at = cursor_position(window);
    overlay.change(window, |session| session.move_to(at, held_modifiers()));
    window_state::become_window_of(window, overlay, procedure);
}

fn create_window(origin: Point, size: Size) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS_NAME,
            w!(""),
            WS_POPUP,
            origin.x,
            origin.y,
            size.width,
            size.height,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

enum Outcome {
    Handled,
    Value(LRESULT),
    Default,
    Finish(Ending),
}

struct Overlay {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    text_fonts: FontsInUse,
    composition: RefCell<Composition>,
    painter: RefCell<ChromePainter>,
    reading: ShimmeringReading,
    text: AreaText,
    search: AreaSearch,
    session: RefCell<CaptureSession>,
    viewport: Cell<Viewport>,
    started_as: WindowState,
    exit: Box<dyn Exit>,
    header: Box<dyn Header>,
    room: Option<Box<dyn Room>>,
    rail: RefCell<Option<MapRail>>,
    scroll_bars: RefCell<ScrollBars>,
    pinning: Option<Pinning>,
    side_panel: SidePanel,
    shelf: JoinShelf,
    was_joining: Cell<bool>,
    is_map_late: Cell<bool>,
    desk: u32,
    wheel_rest: Cell<i32>,
    is_polling_element: Cell<bool>,
    last_press: LastPress,
    last_double_press: LastDoublePress,
    coming_codes: RefCell<Option<Receiver<Vec<QrCode>>>>,
    caret_beat: Cell<Option<u32>>,
}

struct Stage {
    viewport: Viewport,
    started_as: WindowState,
    exit: Box<dyn Exit>,
    header: Box<dyn Header>,
    room: Option<Box<dyn Room>>,
    rail: Option<MapRail>,
    pinning: Option<Pinning>,
    desk: u32,
    paper_color: u32,
}

struct Shown<'a> {
    session: &'a CaptureSession,
    sheet: Sheet<'a>,
    drawings: Vec<Drawn<'a>>,
    chrome: Option<Chrome>,
    loupe: Option<Loupe>,
    backdrops: Option<(BackdropChrome, Option<Rc<Image>>)>,
    join_panel: Option<ShownPanel>,
    pieces: Option<ShownPieces>,
    text: Option<(TextCard, Presence)>,
}

struct FontsInUse(Rc<Fonts>);

impl Drop for FontsInUse {
    fn drop(&mut self) {
        self.0.forget();
    }
}

trait Exit {
    fn stays_open_after(&self, ending: Ending) -> bool;
    fn destination(&self, kit: &CaptureKit, ending: Ending) -> Option<Rc<dyn Destination>>;
    fn remember(&self, kit: &CaptureKit, area: Rect);
    fn text_copy(&self) -> Option<Rc<TextCopy>>;
}

struct ScreenExit;

struct EditorExit {
    kit: Rc<PinKit>,
}

trait Header {
    fn hover(&self, at: Point) -> Option<Rect>;
    fn action_at(&self, at: Point) -> Option<CaptionAction>;
    fn cursor_at(&self, at: Point) -> Option<Cursor>;
    fn moves_the_window_at(&self, at: Point) -> bool;
    fn show_zoom(&self, percent: i32);
    fn show_size(&self, picture: Size) -> Option<Rect>;
    fn stretch(&self, width: i32, state: WindowState);
    fn light(&self, is_active: bool) -> Option<Rect>;
    fn show_tip(&self) -> Option<Rect>;
    fn confirm(&self, done: Option<CaptionAction>) -> Option<Rect>;
    fn paint(&self, painter: &ChromePainter, scene: &mut Frame, area: Rect);
}

struct NoHeader;

struct TitledHeader {
    bar: RefCell<WindowBar>,
}

struct Handover {
    app_window: HWND,
    texts: &'static Texts,
    destination: Rc<dyn Destination>,
    picture: Result<Picture>,
    place: Rect,
}

struct CodeHandover {
    app_window: HWND,
    texts: &'static Texts,
    outlet: Rc<dyn CodeOutlet>,
    text: String,
}

pub unsafe extern "system" fn overlay_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };
    window_state::release_on_destroy::<Overlay>(message);

    let Some(overlay) = window_state::state_of::<Overlay>(window) else {
        return window_state::default_handling(message);
    };

    match overlay.handle(window, id, wparam, lparam) {
        Outcome::Handled => LRESULT(0),
        Outcome::Value(value) => value,
        Outcome::Default => window_state::default_handling(message),
        Outcome::Finish(ending) => finish(window, ending),
    }
}

unsafe extern "system" fn editor_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    editor_window::handle_frame(message).unwrap_or_else(|| unsafe { overlay_proc(window, id, wparam, lparam) })
}

fn finish(window: HWND, ending: Ending) -> LRESULT {
    end_capture(window, ending);
    process::release_free_heap_memory();

    LRESULT(0)
}

fn end_capture(window: HWND, ending: Ending) {
    let overlay = window_state::state_of::<Overlay>(window);
    overlay.iter().for_each(|overlay| overlay.kit.last_choices.remember_choices(overlay.session.borrow().choices()));

    if ending == Ending::Pin && overlay.is_some_and(|overlay| overlay.pinning.is_some()) {
        pin_in_place(window);
        return;
    }

    if let Some(handover) = overlay.and_then(|overlay| overlay.hand_over_code(window, ending)) {
        close(window);
        handover.deliver();
        return;
    }

    if let Some((app_window, reading)) = overlay.and_then(|overlay| overlay.hand_over_the_text(window, ending)) {
        close(window);
        app_window::copy_when_read(app_window, reading);
        return;
    }

    let Some(handover) = overlay.and_then(|overlay| overlay.hand_over(window, ending)) else {
        close(window);
        return;
    };

    if let Some(overlay) = overlay.filter(|overlay| overlay.exit.stays_open_after(ending)) {
        overlay.deliver_staying_open(window, ending, handover);
        return;
    }

    if handover.destination.asks_first() {
        deliver_before_closing(window, &handover);
        return;
    }

    close(window);

    if ending == Ending::CopyText {
        app_window::read_text(handover.app_window, handover.picture);
        return;
    }

    let delivery = handover.deliver();
    let is_a_copy = ending == Ending::Copy && delivery == Some(Ok(Receipt::Copied));
    handover.announce(delivery);

    if is_a_copy && let Ok(picture) = handover.picture {
        copied_card::show(handover.app_window, picture, handover.place);
    }
}

fn pin_in_place(window: HWND) {
    let Some(overlay) = window_state::state_of::<Overlay>(window) else {
        return;
    };

    let Ok(drawn) = overlay.drawn_picture() else {
        app_window::announce_failure(overlay.app_window, overlay.kit.texts().capture_failed, overlay.kit.texts());
        return;
    };

    let _ = unsafe { ReleaseCapture() };

    for timer in [TIP_TIMER, SEARCH_TIMER, REPORT_TIMER, CONFIRM_TIMER, CARET_TIMER, SHELF_TIMER] {
        let _ = unsafe { KillTimer(Some(window), timer) };
    }

    if let Some(overlay) = window_state::detach::<Overlay>(window) {
        overlay.pin_in(window, drawn);
    }
}

fn deliver_before_closing(window: HWND, handover: &Handover) {
    let delivery = handover.deliver();
    let keeps_the_capture =
        matches!(delivery, Some(Err(DeliveryFailure::Cancelled | DeliveryFailure::NotSavedWhereAsked)));

    if !keeps_the_capture {
        close(window);
    }

    handover.announce(delivery);
}

fn close(window: HWND) {
    let _ = unsafe { DestroyWindow(window) };
}

impl Exit for ScreenExit {
    fn stays_open_after(&self, _ending: Ending) -> bool {
        false
    }

    fn destination(&self, kit: &CaptureKit, ending: Ending) -> Option<Rc<dyn Destination>> {
        kit.destinations.for_ending(ending)
    }

    fn remember(&self, kit: &CaptureKit, area: Rect) {
        kit.recent_areas.remember(area);
    }

    fn text_copy(&self) -> Option<Rc<TextCopy>> {
        None
    }
}

impl Exit for EditorExit {
    fn stays_open_after(&self, ending: Ending) -> bool {
        matches!(ending, Ending::Copy | Ending::CopyText | Ending::Save)
    }

    fn destination(&self, kit: &CaptureKit, ending: Ending) -> Option<Rc<dyn Destination>> {
        match ending {
            Ending::Copy => Some(Rc::clone(&self.kit.clipboard)),
            Ending::CopyText => Some(self.kit.text.clone()),
            Ending::Save => Some(Rc::clone(&self.kit.file)),
            Ending::Cancel
            | Ending::Pin
            | Ending::Scroll
            | Ending::Record
            | Ending::CopyColor
            | Ending::CopyCode
            | Ending::OpenLink => kit.destinations.for_ending(ending),
        }
    }

    fn remember(&self, _kit: &CaptureKit, _area: Rect) {}

    fn text_copy(&self) -> Option<Rc<TextCopy>> {
        Some(Rc::clone(&self.kit.text))
    }
}

impl Header for NoHeader {
    fn hover(&self, _at: Point) -> Option<Rect> {
        None
    }

    fn action_at(&self, _at: Point) -> Option<CaptionAction> {
        None
    }

    fn cursor_at(&self, _at: Point) -> Option<Cursor> {
        None
    }

    fn moves_the_window_at(&self, _at: Point) -> bool {
        false
    }

    fn show_zoom(&self, _percent: i32) {}

    fn show_size(&self, _picture: Size) -> Option<Rect> {
        None
    }

    fn stretch(&self, _width: i32, _state: WindowState) {}

    fn light(&self, _is_active: bool) -> Option<Rect> {
        None
    }

    fn show_tip(&self) -> Option<Rect> {
        None
    }

    fn confirm(&self, _done: Option<CaptionAction>) -> Option<Rect> {
        None
    }

    fn paint(&self, _painter: &ChromePainter, _scene: &mut Frame, _area: Rect) {}
}

impl Header for TitledHeader {
    fn hover(&self, at: Point) -> Option<Rect> {
        let mut bar = self.bar.borrow_mut();
        let painted = bar.painted_area();

        bar.hover(Some(at)).then_some(painted)
    }

    fn action_at(&self, at: Point) -> Option<CaptionAction> {
        self.bar.borrow().action_at(at)
    }

    fn cursor_at(&self, at: Point) -> Option<Cursor> {
        self.bar.borrow().area().contains(at).then_some(Cursor::Arrow)
    }

    fn moves_the_window_at(&self, at: Point) -> bool {
        self.bar.borrow().is_bare_at(at)
    }

    fn show_zoom(&self, percent: i32) {
        self.bar.borrow_mut().zoom_to(percent);
    }

    fn show_size(&self, picture: Size) -> Option<Rect> {
        let mut bar = self.bar.borrow_mut();
        bar.resize_picture_to(picture);

        Some(bar.area())
    }

    fn stretch(&self, width: i32, state: WindowState) {
        self.bar.borrow_mut().stretch(width, state);
    }

    fn light(&self, is_active: bool) -> Option<Rect> {
        let mut bar = self.bar.borrow_mut();
        bar.light(is_active);

        Some(bar.area())
    }

    fn show_tip(&self) -> Option<Rect> {
        self.bar.borrow_mut().show_tip()
    }

    fn confirm(&self, done: Option<CaptionAction>) -> Option<Rect> {
        let mut bar = self.bar.borrow_mut();
        bar.confirm(done);

        Some(bar.painted_area())
    }

    fn paint(&self, painter: &ChromePainter, scene: &mut Frame, area: Rect) {
        let bar = self.bar.borrow();

        if bar.painted_area().intersection(area).is_some() {
            painter.paint_window_bar(scene, area.origin(), &bar.title_bar());
        }
    }
}

impl Handover {
    fn deliver(&self) -> Option<std::result::Result<Receipt, DeliveryFailure>> {
        self.picture.as_ref().ok().map(|picture| self.destination.deliver(picture, self.place))
    }

    fn announce(&self, delivery: Option<std::result::Result<Receipt, DeliveryFailure>>) {
        let Some(delivery) = delivery else {
            app_window::announce_failure(self.app_window, self.texts.capture_failed, self.texts);
            return;
        };

        app_window::announce(self.app_window, &delivery, self.texts);
    }
}

impl CodeHandover {
    fn deliver(&self) {
        app_window::announce(self.app_window, &self.outlet.take(&self.text), self.texts);
    }
}

impl Overlay {
    fn new(app_window: HWND, kit: Rc<CaptureKit>, screen: Frame, stage: Stage) -> Overlay {
        let (color_format, scale) = (kit.settings.load().color_format, stage.viewport.scale());
        let painter = ChromePainter::new(Rc::clone(&kit.chrome_fonts), scale, theme::system_theme());
        let painter = painter.writing_colors_as(color_format).writing_names_with(Rc::clone(&kit.video.strong));
        let chrome = ChromeText { measure: kit.chrome_fonts.clone(), texts: kit.texts() };
        let mut session = CaptureSession::new(screen.bounds(), scale, kit.text_fonts.clone(), chrome);
        session.look_through(stage.viewport);
        let axes = [BOTH_AXES, ONLY_ACROSS][usize::from(stage.rail.is_some())];

        Overlay {
            app_window,
            text_fonts: FontsInUse(Rc::clone(&kit.text_fonts)),
            kit,
            composition: RefCell::new(Composition::of(screen, stage.paper_color, scale)),
            painter: RefCell::new(painter),
            reading: ShimmeringReading::default(),
            text: AreaText::default(),
            search: AreaSearch::default(),
            session: RefCell::new(session),
            viewport: Cell::new(stage.viewport),
            started_as: stage.started_as,
            exit: stage.exit,
            header: stage.header,
            room: stage.room,
            scroll_bars: RefCell::new(ScrollBars::new(axes, scale)),
            rail: RefCell::new(stage.rail),
            pinning: stage.pinning,
            side_panel: SidePanel::default(),
            shelf: JoinShelf::default(),
            was_joining: Cell::new(false),
            is_map_late: Cell::new(false),
            desk: stage.desk,
            wheel_rest: Cell::new(0),
            is_polling_element: Cell::new(false),
            last_press: LastPress::default(),
            last_double_press: LastDoublePress::default(),
            coming_codes: RefCell::new(None),
            caret_beat: Cell::new(None),
        }
    }

    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        match message {
            WM_PAINT => self.paint(window),
            WM_LBUTTONDOWN => self.press(window, lparam, pointer_modifiers(wparam)),
            WM_LBUTTONDBLCLK if self.is_warning() && self.last_press.is_close_behind() => Outcome::Handled,
            WM_LBUTTONDBLCLK if self.is_warning() => self.press(window, lparam, pointer_modifiers(wparam)),
            WM_LBUTTONDBLCLK => self.double_press(window, lparam, pointer_modifiers(wparam)),
            WM_MOUSEMOVE => self.move_pointer(window, lparam, pointer_modifiers(wparam)),
            WM_TIMER if wparam.0 == ELEMENT_TIMER => self.change(window, CaptureSession::receive_element),
            WM_TIMER if wparam.0 == SEARCH_TIMER => self.follow_the_search(window),
            WM_TIMER if wparam.0 == CODES_TIMER => self.receive_codes(window),
            WM_TIMER if wparam.0 == SHELF_TIMER => self.receive_thumbnails(window),
            WM_TIMER if wparam.0 == REPORT_TIMER => self.end_report(window),
            WM_TIMER if wparam.0 == CONFIRM_TIMER => self.end_confirmation(window),
            WM_TIMER if wparam.0 == SHIMMER_TIMER => self.take_reading_step(window),
            WM_TIMER if wparam.0 == TEXT_TIMER => self.follow_the_text(window),
            WM_TIMER if wparam.0 == CARET_TIMER => self.change(window, CaptureSession::blink_caret),
            WM_TIMER => self.show_tip(window),
            WM_LBUTTONUP => self.release(window),
            WM_CAPTURECHANGED => self.lose_capture(),
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP if is_alt_key(wparam) => self.follow_alt(window),
            WM_KEYDOWN | WM_KEYUP if is_modifier_key(wparam) => self.follow_modifiers(window),
            WM_KEYDOWN if self.is_warning() && is_held_down(lparam) => Outcome::Handled,
            WM_KEYDOWN if is_held_down(lparam) && matches!(key_from(wparam), Key::C | Key::Escape) => Outcome::Handled,
            WM_KEYDOWN if self.pastes(wparam) => self.paste(window),
            WM_KEYDOWN if self.pastes_a_capture(wparam) => self.change(window, CaptureSession::paste_a_capture),
            WM_KEYDOWN if self.copies_words(wparam) => self.copy_words(window, key_from(wparam)),
            WM_KEYDOWN => self.react(window, |session| session.key(key_from(wparam), held_modifiers())),
            WM_CHAR => self.change(window, |session| session.type_unit(wparam.0 as u16)),
            WM_MOUSEWHEEL => self.turn_wheel(window, wparam, lparam),
            WM_MOUSEHWHEEL => self.tilt_wheel(window, wheel_delta(wparam)),
            WM_SETCURSOR => self.set_cursor(window),
            WM_ACTIVATE => self.activate(window, wparam, lparam),
            WM_SIZE => self.resize(window, wparam),
            WM_NCHITTEST => self.hit_test(window, lparam),
            WM_GETMINMAXINFO => self.limit_size(window, lparam),
            WM_MOUSELEAVE => self.lose_pointer(window),
            OTHER_WINDOW_ACTIVATED => Outcome::Finish(Ending::Cancel),
            RECORD_WHEN_PICKED => self.change(window, CaptureSession::record_when_picked),
            RECORD_NOW_OR_WHEN_PICKED => self.react(window, CaptureSession::record_now_or_when_picked),
            PIN_RESTORED => self.act(window, CaptionAction::Draw),
            WM_RBUTTONUP => self.react(window, CaptureSession::step_back),
            WM_CLOSE => self.ask_to_close(window),
            editor_window::WARN_BEFORE_QUITTING => Outcome::Value(self.warn_before_quitting(window)),
            WM_QUERYENDSESSION => Outcome::Value(self.hold_ending(window)),
            WM_ENDSESSION => Outcome::Value(editor_window::ending_settled(window, wparam)),
            _ => Outcome::Default,
        }
    }

    fn is_warning(&self) -> bool {
        self.session.borrow().notice().is_some()
    }

    fn activate(&self, window: HWND, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        if self.room.is_none() {
            return leave_when_inactive(window, wparam, lparam);
        }

        let title = self.header.light(low_word(wparam.0) != WA_INACTIVE);
        title.into_iter().for_each(|area| repaint(window, area));

        Outcome::Default
    }

    fn hit_test(&self, window: HWND, lparam: LPARAM) -> Outcome {
        let at = point_from(lparam).translated(client_origin(window).opposite());

        if self.header.moves_the_window_at(at) {
            return Outcome::Value(LRESULT(HTCAPTION as isize));
        }

        Outcome::Default
    }

    fn limit_size(&self, window: HWND, lparam: LPARAM) -> Outcome {
        let Some(room) = &self.room else {
            return Outcome::Default;
        };

        let (title, tallest) = (self.viewport.get().stage().top, editor_window::standing_of(window).work.height());
        let smallest = self.side_panel.smallest_window(room.smallest_window(), title, tallest);

        Outcome::Value(editor_window::limit_size(lparam, smallest))
    }

    fn resize(&self, window: HWND, wparam: WPARAM) -> Outcome {
        if self.room.is_some() && wparam.0 as u32 == SIZE_MINIMIZED {
            return self.lose_pointer(window);
        }

        self.settle(window)
    }

    fn settle(&self, window: HWND) -> Outcome {
        let Some(room) = &self.room else {
            return Outcome::Default;
        };

        let (size, state) = (editor_window::size_of_client(window), editor_window::state_of(window));

        if (self.started_as, state) == (WindowState::Maximized, WindowState::Restored) {
            return ask_to_stop_drawing(window);
        }

        let before = self.viewport.get();
        let viewport = self.side_panel.beside(room.settled(before, size, state), before);

        if self.viewport.replace(viewport) == viewport {
            return Outcome::Handled;
        }

        self.header.stretch(size.width, state);
        let rail =
            self.rail.take().zip(room.map(viewport.picture(), size)).and_then(|(rail, map)| rail.fitted_to(map).ok());
        self.rail.replace(rail);
        let _ = unsafe { InvalidateRect(Some(window), None, false) };

        self.change(window, |session| session.move_to_stage(viewport))
    }

    fn lose_pointer(&self, window: HWND) -> Outcome {
        self.hover_title(window, OUTSIDE);
        self.hover_scroll_bars(window, None);

        self.change(window, CaptureSession::lose_pointer)
    }

    fn hover_title(&self, window: HWND, at: Point) {
        if let Some(area) = self.header.hover(at) {
            repaint(window, area);
        }
    }

    fn hover_scroll_bars(&self, window: HWND, pointer: Option<Point>) {
        let mut bars = self.scroll_bars.borrow_mut();

        if bars.hover(self.viewport.get(), pointer) {
            bars.tracks(self.viewport.get()).into_iter().for_each(|track| repaint(window, track));
        }
    }

    fn ask_to_close(&self, window: HWND) -> Outcome {
        let outcome = self.react(window, CaptureSession::close);

        if self.room.is_some() && self.is_warning() {
            editor_window::bring_forward(window);
        }

        outcome
    }

    fn warn_before_quitting(&self, window: HWND) -> LRESULT {
        let mut has_something_to_lose = false;
        self.change(window, |session| has_something_to_lose = session.warn_before_closing());

        if !has_something_to_lose {
            return editor_window::HAS_NOTHING_TO_LOSE;
        }

        editor_window::bring_forward(window);

        editor_window::HAS_UNSAVED_DRAWINGS
    }

    fn hold_ending(&self, window: HWND) -> LRESULT {
        let warned = self.warn_before_quitting(window);

        editor_window::hold_ending_for(window, warned, self.kit.texts().unsaved_drawings)
    }

    fn press(&self, window: HWND, lparam: LPARAM, modifiers: Modifiers) -> Outcome {
        self.last_press.note();
        let press = self.triple_or(CaptureSession::press, lparam);

        self.past_the_header(window, lparam, |at| self.react(window, |session| press(session, at, modifiers)))
    }

    fn double_press(&self, window: HWND, lparam: LPARAM, modifiers: Modifiers) -> Outcome {
        let press = self.triple_or(CaptureSession::double_press, lparam);
        self.last_double_press.note(point_from(lparam));

        self.past_the_header(window, lparam, |at| self.react(window, |session| press(session, at, modifiers)))
    }

    fn triple_or(&self, press: Press, lparam: LPARAM) -> Press {
        let at = point_from(lparam);

        if !self.last_double_press.is_followed_at(at) {
            return press;
        }

        self.last_double_press.note(at);

        CaptureSession::triple_press
    }

    fn past_the_header(&self, window: HWND, lparam: LPARAM, press: impl FnOnce(Point) -> Outcome) -> Outcome {
        unsafe { SetCapture(window) };
        let at = point_from(lparam);

        if let Some(action) = self.header.action_at(at) {
            return self.act(window, action);
        }

        let on_map = self.on_map(|rail| rail.press(at)).map(|wanted| self.viewport.get().centered_on(wanted));

        match on_map.or_else(|| self.scroll_bars.borrow_mut().press(self.viewport.get(), at)) {
            Some(scrolled) => self.scroll_to(window, scrolled),
            None => press(at),
        }
    }

    fn on_map<T>(&self, use_it: impl FnOnce(&MapRail) -> Option<T>) -> Option<T> {
        self.rail.borrow().as_ref().and_then(use_it)
    }

    fn act(&self, window: HWND, action: CaptionAction) -> Outcome {
        let viewport = self.viewport.get();
        let middle = viewport.stage().center();

        match action {
            CaptionAction::ZoomOut => self.scroll_to(window, viewport.zoomed(-1, middle)),
            CaptionAction::ActualSize => self.scroll_to(window, viewport.at_actual_size_or_fitted()),
            CaptionAction::ZoomIn => self.scroll_to(window, viewport.zoomed(1, middle)),
            CaptionAction::Draw | CaptionAction::Pin | CaptionAction::Finish => {
                self.react(window, |session| session.finish(Ending::Pin))
            }
            CaptionAction::CopyText => self.react(window, |session| session.finish(Ending::CopyText)),
            CaptionAction::Save => self.react(window, |session| session.finish(Ending::Save)),
            CaptionAction::Copy => self.react(window, |session| session.finish(Ending::Copy)),
            CaptionAction::Minimize => show_as(window, SW_MINIMIZE),
            CaptionAction::Maximize => show_as(window, SW_MAXIMIZE),
            CaptionAction::Restore => show_as(window, SW_RESTORE),
            CaptionAction::Close => self.react(window, CaptureSession::close),
            CaptionAction::More => Outcome::Handled,
        }
    }

    fn follow_modifiers(&self, window: HWND) -> Outcome {
        let at = cursor_position(window);
        let outcome = self.change(window, |session| session.move_to(at, held_modifiers()));
        self.set_cursor(window);

        outcome
    }

    fn follow_alt(&self, window: HWND) -> Outcome {
        let turn = [CaptureSession::stop_measuring, CaptureSession::start_measuring];

        self.change(window, turn[usize::from(is_alt_held())])
    }

    fn move_pointer(&self, window: HWND, lparam: LPARAM, modifiers: Modifiers) -> Outcome {
        unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };

        if self.room.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        let at = point_from(lparam);

        let viewport = self.viewport.get();
        let on_map = self.on_map(|rail| rail.drag(at)).map(|wanted| viewport.centered_on(wanted));

        if let Some(scrolled) = on_map.or_else(|| self.scroll_bars.borrow().drag(viewport, at)) {
            return self.scroll_to(window, scrolled);
        }

        self.hover_title(window, at);
        self.hover_scroll_bars(window, Some(at));

        let outcome = self.change(window, |session| session.move_to(at, modifiers));
        let _ = unsafe { UpdateWindow(window) };

        outcome
    }

    fn show_tip(&self, window: HWND) -> Outcome {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };

        if let Some(tip) = self.header.show_tip() {
            repaint(window, tip);
        }

        self.change(window, CaptureSession::show_tip)
    }

    fn lose_capture(&self) -> Outcome {
        self.let_go();

        Outcome::Default
    }

    fn let_go(&self) {
        self.rail.borrow().iter().for_each(MapRail::let_go);
        self.scroll_bars.borrow_mut().let_go();
    }

    fn release(&self, window: HWND) -> Outcome {
        self.let_go();
        let outcome = self.react(window, CaptureSession::release);
        let _ = unsafe { ReleaseCapture() };

        outcome
    }

    fn turn_wheel(&self, window: HWND, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        let (steps, rest) = whole_notches(self.wheel_rest.get() + wheel_delta(wparam));
        self.wheel_rest.set(rest);

        if steps == 0 {
            return Outcome::Handled;
        }

        let (viewport, modifiers) = (self.viewport.get(), pointer_modifiers(wparam));

        if modifiers.is_control && viewport.can_zoom() {
            let at = point_from(lparam).translated(client_origin(window).opposite());

            return self.scroll_to(window, viewport.zoomed(steps, at));
        }

        let (can_scroll, scrolled) = SCROLL_AXES[usize::from(modifiers.is_shift)];

        if !can_scroll(viewport) || self.session.borrow().takes_the_wheel() {
            return self.change(window, |session| session.wheel(steps));
        }

        self.scroll_to(window, scrolled(viewport, steps))
    }

    fn tilt_wheel(&self, window: HWND, delta: i32) -> Outcome {
        let (steps, rest) = whole_notches(self.wheel_rest.get() - delta);
        self.wheel_rest.set(rest);

        self.scroll_to(window, self.viewport.get().scrolled_across(steps))
    }

    fn scroll_to(&self, window: HWND, viewport: Viewport) -> Outcome {
        if !self.look_through(window, viewport) {
            return Outcome::Handled;
        }

        self.follow_modifiers(window)
    }

    fn look_through(&self, window: HWND, viewport: Viewport) -> bool {
        if self.viewport.replace(viewport) == viewport {
            return false;
        }

        self.session.borrow_mut().look_through(viewport);
        self.header.show_zoom(viewport.percent());
        let _ = unsafe { InvalidateRect(Some(window), None, false) };

        true
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut CaptureSession)) -> Outcome {
        self.react(window, |session| {
            change(session);

            Reaction::Continue
        })
    }

    fn react(&self, window: HWND, act: impl FnOnce(&mut CaptureSession) -> Reaction) -> Outcome {
        let (reaction, dirty, is_looking, is_confirming) = {
            let mut session = self.session.borrow_mut();
            let reaction = act(&mut session);
            self.hand_over_the_pixel(&mut session);

            (reaction, session.take_dirty(), session.is_looking_for_element(), session.takes_confirmation())
        };

        if is_confirming {
            unsafe { SetTimer(Some(window), CONFIRM_TIMER, CONFIRM_SHOWN_MS, None) };
        }

        let is_rearranged = self.follow_the_assembly(window);
        let marked = self.on_map(|rail| rail.mark(self.session.borrow().marks()));
        let stripped = self.on_map(|rail| rail.mark_strip(self.session.borrow().marked_strip()));
        let retitled = self.follow_the_paper();

        for area in dirty.into_iter().chain(marked).chain(stripped).chain(retitled) {
            repaint(window, area);
        }

        self.poll_element(window, is_looking);
        self.look_for_private_data(window);
        self.time_the_finding(window);
        self.follow_the_caret(window);

        if let Reaction::Finish(ending) = reaction {
            return Outcome::Finish(ending);
        }

        self.look_for_codes(window);
        self.look_for_text(window);
        self.make_room_for_the_side_panel(window);

        if is_rearranged {
            self.show_what_was_joined(window);
        }

        self.look_for_bands(window);
        self.tend_the_shelf(window);

        Outcome::Handled
    }

    fn follow_the_assembly(&self, window: HWND) -> bool {
        let followed = self.composition.borrow_mut().follow(self.session.borrow().assembly());

        if followed.is_err() {
            app_window::announce_failure(self.app_window, self.kit.texts().capture_failed, self.kit.texts());
        }

        let is_rearranged = followed.unwrap_or(true);
        self.is_map_late.set(self.is_map_late.get() || is_rearranged);

        if self.is_map_late.get() && !self.session.borrow().is_pulling_the_gap() {
            self.is_map_late.set(false);
            self.draw_the_map_again(window);
        }

        if is_rearranged {
            self.side_panel.forget_the_miniature();
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }

        is_rearranged
    }

    fn draw_the_map_again(&self, window: HWND) {
        let (size, composition) = (editor_window::size_of_client(window), self.composition.borrow());
        let map = self.room.as_ref().and_then(|room| room.map(composition.picture().size(), size));
        self.rail.replace(map.and_then(|map| MapRail::new(map, composition.picture()).ok()));
        self.on_map(|rail| Some(rail.area())).into_iter().for_each(|area| repaint(window, area));
    }

    fn look_for_bands(&self, window: HWND) {
        if !self.session.borrow().wants_bands() {
            return;
        }

        let bands = {
            let composition = self.composition.borrow();
            let picture = composition.picture();

            Bands::of(picture.pixels(), picture.size(), self.viewport.get().scale())
        };

        self.change(window, |session| session.receive_bands(bands));
    }

    fn make_room_for_the_side_panel(&self, window: HWND) {
        let room = self.session.borrow().side_room();

        if !self.side_panel.make_room(window, room, self.viewport.get()) {
            return;
        }

        self.settle(window);

        if room != Size::default() {
            self.scroll_to(window, self.viewport.get().showing_the_paper());
        }
    }

    fn hand_over_the_pixel(&self, session: &mut CaptureSession) {
        let pixel = session.take_wanted_pixel().and_then(|at| self.composition.borrow().picture().pixel(at));

        if let Some(pixel) = pixel {
            session.receive_pixel(Color::from_bgra(pixel));
        }
    }

    fn pastes(&self, key: WPARAM) -> bool {
        key_from(key) == Key::V && held_modifiers().is_control && self.session.borrow().takes_a_paste()
    }

    fn paste(&self, window: HWND) -> Outcome {
        let text = clipboard::pasted_text(window).unwrap_or_default();

        self.change(window, |session| session.paste(&text))
    }

    fn copies_words(&self, key: WPARAM) -> bool {
        let copies = matches!(key_from(key), Key::C | Key::X);
        let modifiers = held_modifiers();

        copies && modifiers.is_control && !modifiers.is_shift && self.session.borrow().marked_words().is_some()
    }

    fn copy_words(&self, window: HWND, key: Key) -> Outcome {
        let words = self.session.borrow().marked_words().map(str::to_owned).unwrap_or_default();

        match clipboard::copy_text(window, &words) {
            Ok(()) if key == Key::X => self.change(window, |session| session.type_unit(BACKSPACE)),
            Ok(()) => Outcome::Handled,
            Err(_) => {
                app_window::announce(self.app_window, &Err(DeliveryFailure::ClipboardBusy), self.kit.texts());

                Outcome::Handled
            }
        }
    }

    fn follow_the_caret(&self, window: HWND) {
        let beat = self.session.borrow().caret_beat();

        if self.caret_beat.replace(beat) == beat {
            return;
        }

        let pace = unsafe { GetCaretBlinkTime() };

        if beat.is_none() || pace == 0 || pace == NEVER_BLINKS {
            let _ = unsafe { KillTimer(Some(window), CARET_TIMER) };
            return;
        }

        unsafe { SetTimer(Some(window), CARET_TIMER, pace, None) };
    }

    fn follow_the_paper(&self) -> Vec<Rect> {
        let (viewport, dressed) = {
            let session = self.session.borrow();

            (session.viewport(), session.backdrop().and(session.exported_area(Ending::Copy)))
        };

        if self.viewport.replace(viewport).paper() == viewport.paper() {
            return Vec::new();
        }

        let tracks = self.scroll_bars.borrow().tracks(viewport);
        self.header.show_zoom(viewport.percent());

        self.header.show_size(dressed.unwrap_or(viewport.paper()).size()).into_iter().chain(tracks).collect()
    }

    fn look_for_codes(&self, window: HWND) {
        let Some(area) = self.session.borrow_mut().area_with_codes() else {
            return;
        };

        if let Ok(part) = self.composition.borrow().picture().region(area) {
            self.coming_codes.replace(Some(self.kit.codes.read(part.image())));
            unsafe { SetTimer(Some(window), CODES_TIMER, CODES_POLL_MS, None) };
        }
    }

    fn receive_codes(&self, window: HWND) -> Outcome {
        let received = self.coming_codes.borrow().as_ref().map(Receiver::try_recv);

        if received == Some(Err(TryRecvError::Empty)) {
            return Outcome::Handled;
        }

        let codes = received.and_then(std::result::Result::ok).unwrap_or_default();
        let _ = unsafe { KillTimer(Some(window), CODES_TIMER) };

        self.change(window, |session| session.receive_codes(codes))
    }

    fn poll_element(&self, window: HWND, is_looking: bool) {
        if self.is_polling_element.replace(is_looking) == is_looking {
            return;
        }

        let changes: [fn(HWND); 2] = [stop_polling_element, start_polling_element];
        changes[usize::from(is_looking)](window);
    }

    fn set_cursor(&self, window: HWND) -> Outcome {
        let on_window = cursor_position(window);
        let session_cursor = || self.session.borrow().cursor_at(on_window, held_modifiers());
        let is_on_map = self.on_map(|rail| Some(rail.contains(on_window))).unwrap_or_default();
        let scrolls = is_on_map || self.scroll_bars.borrow().contains(self.viewport.get(), on_window);
        let scroll_cursor = scrolls.then_some(Cursor::Arrow);
        let cursor = self.header.cursor_at(on_window).or(scroll_cursor).unwrap_or_else(session_cursor);
        show_cursor(cursor);

        Outcome::Value(CURSOR_WAS_SET)
    }

    fn paint(&self, window: HWND) -> Outcome {
        let pieces = Rect::joined_when_compact(&update_areas(window));
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let whole = from_win_rect(paint.rcPaint);
        let areas = Some(pieces).filter(|pieces| !pieces.is_empty()).unwrap_or_else(|| vec![whole]);
        self.paint_areas(dc, &areas);
        let _ = unsafe { EndPaint(window, &paint) };
        wait_for_the_next_frame();

        Outcome::Handled
    }

    fn paint_areas(&self, dc: HDC, areas: &[Rect]) {
        let (session, composition) = (self.session.borrow(), self.composition.borrow());
        self.painter.borrow_mut().draw_at(session.scale());
        let shown = self.shown(&session, &composition);
        let rail = self.rail.borrow();

        for area in areas {
            if let Ok(mut scene) = self.compose(*area, &shown) {
                rail.iter().for_each(|rail| rail.paint(&self.painter.borrow(), &mut scene, *area, self.viewport.get()));
                self.header.paint(&self.painter.borrow(), &mut scene, *area);
                self.paint_notice(&mut scene, *area, &session);
                show(dc, &scene, *area);
            }
        }
    }

    fn paint_notice(&self, scene: &mut Frame, dirty: Rect, session: &CaptureSession) {
        let shown = [session.notice(), session.finding(), session.report(), session.hint()];

        for notice in shown.into_iter().flatten().filter(|notice| notice.painted_area().intersection(dirty).is_some()) {
            self.painter.borrow().paint_notice(scene, dirty.origin(), notice);
        }
    }

    fn shown<'a>(&self, session: &'a CaptureSession, composition: &'a Composition) -> Shown<'a> {
        Shown {
            session,
            sheet: sheet_of(composition, session),
            drawings: session.shapes().collect(),
            chrome: session.chrome(),
            loupe: session.loupe(),
            backdrops: session.backdrop_chrome().map(|chrome| {
                let miniature = self.miniature_for(&chrome, session, composition.picture());

                (chrome, miniature)
            }),
            join_panel: self.shown_panel(session),
            pieces: self.shown_pieces(session, composition),
            text: self.shown_text(session),
        }
    }

    fn miniature_for(&self, chrome: &BackdropChrome, session: &CaptureSession, picture: &Frame) -> Option<Rc<Image>> {
        let place = chrome.tiles.iter().find_map(|tile| tile.miniature)?;

        self.side_panel.miniature_of(picture, session.card()?, place.size())
    }

    fn compose(&self, dirty: Rect, shown: &Shown) -> Result<Frame> {
        let under = PictureScene {
            viewport: self.viewport.get(),
            desk: self.desk,
            scenery: shown.sheet.plain_scenery(&shown.drawings),
        };

        let mut scene = under.compose(dirty, |area| self.picture_part(area, shown))?;
        self.reading.paint(&mut scene, dirty.origin(), self.viewport.get());
        self.paint_the_shimmer(&mut scene, dirty.origin());
        self.paint_scroll_bars(&mut scene, dirty);

        if let Some(pieces) = &shown.pieces {
            self.painter.borrow().paint_joined(&mut scene, dirty.origin(), &pieces.chrome, pieces.carried.as_deref());
        }

        if let Some(panel) = &shown.join_panel {
            self.painter.borrow().paint_join_panel(&mut scene, dirty.origin(), &panel.chrome, &panel.thumbnails);
        }

        if let Some((backdrops, miniature)) = &shown.backdrops {
            self.painter.borrow().paint_backdrops(&mut scene, dirty.origin(), backdrops, miniature.as_deref());
        }

        if let Some(chrome) = &shown.chrome {
            self.painter.borrow().paint(&mut scene, dirty.origin(), chrome);
        }

        self.paint_the_text(&mut scene, dirty, shown.text.as_ref());

        let loupe = shown.loupe.as_ref().filter(|loupe| loupe.panel.intersection(dirty).is_some());

        if let Some(loupe) = loupe {
            self.painter.borrow().paint_loupe(&mut scene, dirty.origin(), loupe, shown.sheet.picture);
        }

        Ok(scene)
    }

    fn picture_part(&self, area: Rect, shown: &Shown) -> Result<Frame> {
        let Shown { session, sheet, drawings, .. } = shown;
        let (origin, fonts) = (area.origin(), &self.text_fonts.0);
        let mut part = Frame::blank(area.size())?;
        let nothing = Rect::sized(origin, Size::default());
        let hole = session.lit_area().and_then(|lit| lit.intersection(area)).unwrap_or(nothing);

        for band in sheet.scenery.iter().flat_map(|scenery| area.without(&[scenery.canvas()])) {
            part.fill(band, origin, self.desk);
        }

        sheet.lay(&mut part, origin, hole, std::convert::identity);

        for band in session.veiled(hole) {
            sheet.lay(&mut part, origin, band, dim);
        }

        self.leave_a_hole((&mut part, area), shown);

        sheet.draw((&mut part, origin), hole, drawings.iter().copied(), fonts);
        let bands = area.around_hole(hole).into_iter().filter_map(|band| band.intersection(sheet.picture.bounds()));

        for band in bands {
            part.copy_area(sheet.picture, band, origin, dim);
        }

        sheet.dress((&mut part, origin), area, drawings, fonts)?;
        sheet.draw((&mut part, origin), area, session.measures(), fonts);

        Ok(part)
    }

    fn paint_scroll_bars(&self, scene: &mut Frame, dirty: Rect) {
        let bars = self.scroll_bars.borrow().thumbs(self.viewport.get());

        for bar in bars.into_iter().filter(|bar| bar.intersection(dirty).is_some()) {
            self.painter.borrow().paint_scroll_bar(scene, dirty.origin(), bar);
        }
    }

    fn start_on(&self, preset: Option<Rect>, to_window: Point) {
        let mut session = self.session.borrow_mut();
        let in_the_window = |monitor: Monitor| Monitor { area: monitor.area.translated(to_window), ..monitor };
        let monitors: Vec<Monitor> = screen_areas::monitors().into_iter().map(in_the_window).collect();
        let windows = screen_areas::visible_windows().into_iter().map(|area| area.translated(to_window));
        session.keep_windows(windows.chain(monitors.iter().map(|monitor| monitor.area)));
        session.keep_monitors(monitors);

        let recent_areas = self.kit.recent_areas.recall().into_iter().map(|area| area.translated(to_window));
        session.keep_recent_areas(recent_areas.collect());
        session.keep_choices(self.kit.last_choices.recall_choices());
        session.show_codes_with(self.kit.video.strong.clone());
        session.show_text_with(TextFaces {
            strong: self.kit.card_fonts.strong.clone(),
            code: self.kit.card_fonts.code.clone(),
        });
        let settings = self.kit.settings.load();

        if settings.detects_elements {
            let finder = self.kit.elements.clone();
            let composition = self.composition.borrow();
            let screen = composition.picture();
            finder.start(screen.pixels(), screen.bounds().translated(to_window.opposite()));
            session.find_elements_with(finder, to_window.opposite());
        }

        if settings.remembers_area {
            session.select_newest_area();
        }

        if !settings.shows_loupe {
            session.turn_off_loupe();
        }

        if let Some(area) = preset {
            session.preselect(area.translated(to_window));
        }
    }

    fn start_on_picture(&self, drawings: Drawings, selecting: fn(&mut CaptureSession)) {
        let (mut session, mut composition) = (self.session.borrow_mut(), self.composition.borrow_mut());
        session.keep_choices(self.kit.last_choices.recall_choices());
        session.paint_backdrops_for(main_hue(composition.picture().pixels()));
        session.draw_on_the_picture(drawings);
        composition.start_as(session.assembly());

        if !self.kit.settings.load().shows_loupe {
            session.turn_off_loupe();
        }

        session.preselect(composition.picture().bounds());
        selecting(&mut session);
    }

    fn hand_over(&self, window: HWND, ending: Ending) -> Option<Handover> {
        let exported = self.session.borrow().exported_area(ending)?;
        let destination = self.exit.destination(&self.kit, ending)?;
        self.remember_area(window);

        Some(Handover {
            app_window: self.app_window,
            texts: self.kit.texts(),
            destination,
            picture: self.picture(ending),
            place: self.on_screen(window, exported),
        })
    }

    fn hand_over_code(&self, window: HWND, ending: Ending) -> Option<CodeHandover> {
        let outlet = self.kit.destinations.for_code(ending)?;
        let text = self.session.borrow().taken_code(ending)?;
        self.remember_area(window);

        Some(CodeHandover {
            app_window: self.app_window,
            texts: self.kit.texts(),
            outlet,
            text,
        })
    }

    fn remember_area(&self, window: HWND) {
        let Some(area) = self.session.borrow().selection() else {
            return;
        };

        self.exit.remember(&self.kit, self.on_screen(window, area));
    }

    fn on_screen(&self, window: HWND, area: Rect) -> Rect {
        self.viewport.get().area_on_window(area).translated(client_origin(window))
    }

    fn export(&self, ending: Ending) -> Result<Image> {
        let session = self.session.borrow();
        let area = session.exported_area(ending).ok_or_else(Error::empty)?;

        if !ending.shows_drawings() {
            return self.composition.borrow().picture().region(area).map(|region| region.image());
        }

        self.flattened(area, &session).map(|drawn| drawn.image())
    }

    fn flattened(&self, area: Rect, session: &CaptureSession) -> Result<Frame> {
        let shapes: Vec<Drawn<'_>> = session.shapes().collect();

        sheet_of(&self.composition.borrow(), session).flattened(area, &shapes, &self.text_fonts.0)
    }

    fn editable(&self, card: Rect, session: &CaptureSession) -> Option<Editable> {
        let drawings = session.drawings_over(card);
        let composition = self.composition.borrow();
        let kept = card.intersection(composition.picture().bounds()).filter(|_| !drawings.is_empty())?;
        let original = composition.picture().region(kept).ok()?;

        Some(Editable { original: Arc::new(original.image()), drawings })
    }

    fn picture(&self, ending: Ending) -> Result<Picture> {
        let session = self.session.borrow();
        let card = session.card().filter(|_| ending.keeps_drawings());
        let editable = card.and_then(|card| self.editable(card, &session)).map(Rc::new);

        Ok(Picture { image: self.export(ending)?, editable })
    }

    fn drawn_picture(&self) -> Result<Option<DrawnPicture>> {
        let session = self.session.borrow();
        let area = session.exported_area(Ending::Pin).ok_or_else(Error::empty)?;
        let is_bare = session.shapes().next().is_none() && session.backdrop().is_none();
        let is_as_it_came = area == self.composition.borrow().picture().bounds() && is_bare;

        let drawn = (!is_as_it_came).then(|| self.flattened(area, &session)).transpose()?;

        Ok(drawn.map(|frame| DrawnPicture { frame, corner: area.origin() }))
    }

    fn deliver_staying_open(&self, window: HWND, ending: Ending, handover: Handover) {
        if let Some(copy) = self.exit.text_copy().filter(|_| ending == Ending::CopyText) {
            self.read_text(window, &copy, handover);
            return;
        }

        let takes_leave = self.session.borrow_mut().takes_leave();
        let delivery = handover.deliver();
        self.note_keeping(&delivery);

        if takes_leave && matches!(delivery, Some(Ok(_))) {
            close(window);
            handover.announce(delivery);
            return;
        }

        match delivery {
            Some(Ok(receipt)) => self.report_done(window, ending, &receipt),
            failed => handover.announce(failed),
        }
    }

    fn read_text(&self, window: HWND, copy: &TextCopy, handover: Handover) {
        let Ok(Picture { image, .. }) = handover.picture else {
            app_window::announce_failure(self.app_window, self.kit.texts().capture_failed, self.kit.texts());
            return;
        };

        self.reading.start(window, copy, image);
    }

    fn take_reading_step(&self, window: HWND) -> Outcome {
        let Some(copy) = self.exit.text_copy() else {
            return Outcome::Handled;
        };

        match self.reading.step(window, &copy) {
            Step::Wait => {}
            Step::Paint => self.repaint_the_picture(window),
            Step::Done(delivery) => {
                self.repaint_the_picture(window);
                self.report_reading(window, delivery);
            }
        }

        Outcome::Handled
    }

    fn report_reading(&self, window: HWND, delivery: std::result::Result<Receipt, DeliveryFailure>) {
        match delivery {
            Ok(receipt) => self.report_done(window, Ending::CopyText, &receipt),
            failed => app_window::announce(self.app_window, &failed, self.kit.texts()),
        }
    }

    fn repaint_the_picture(&self, window: HWND) {
        if let Some(picture) = shown_picture(self.viewport.get()) {
            repaint(window, picture);
        }
    }

    fn note_keeping(&self, delivery: &Option<std::result::Result<Receipt, DeliveryFailure>>) {
        match delivery {
            Some(Ok(Receipt::Saved(_))) => self.session.borrow_mut().keep_as_saved(),
            Some(Ok(Receipt::Copied)) => self.session.borrow_mut().keep_as_copied(),
            _ => {}
        }
    }

    fn report_done(&self, window: HWND, ending: Ending, receipt: &Receipt) {
        app_window::remember(self.app_window, receipt);
        let text = done_text(ending, receipt, self.kit.texts());
        self.change(window, |session| session.report_done(text));
        self.header.confirm(confirmed_by(ending)).into_iter().for_each(|area| repaint(window, area));
        unsafe { SetTimer(Some(window), REPORT_TIMER, REPORT_SHOWN_MS, None) };
    }

    fn end_confirmation(&self, window: HWND) -> Outcome {
        let _ = unsafe { KillTimer(Some(window), CONFIRM_TIMER) };

        self.change(window, CaptureSession::end_confirmation)
    }

    fn end_report(&self, window: HWND) -> Outcome {
        let _ = unsafe { KillTimer(Some(window), REPORT_TIMER) };
        self.header.confirm(None).into_iter().for_each(|area| repaint(window, area));

        self.change(window, CaptureSession::hide_report)
    }

    fn cut_out(&self, part: DrawnPicture, card: Rect) -> PinnedPicture {
        let session = self.session.borrow();
        let drawings = session.drawings_over(card);
        let around_the_card = part.corner.translated(card.origin().opposite());

        match self.composition.borrow().picture().region(card) {
            Ok(original) if !drawings.is_empty() => PinnedPicture {
                original,
                drawings,
                is_saved: Cell::new(session.is_saved()),
                is_rearranged: false,
                corner: card.origin(),
                whole: None,
                drawn: Some(DrawnPicture { corner: around_the_card, ..part }),
            },
            _ => PinnedPicture::cut(part),
        }
    }

    fn pin_in(self, window: HWND, drawn: Option<DrawnPicture>) {
        let card = self.session.borrow().card();
        let is_rearranged = self.session.borrow().is_rearranged();
        let cut = card.filter(|card| card.union(self.composition.borrow().picture().bounds()) != *card);
        let whole = self.whole_behind(cut.filter(|_| drawn.is_some()));

        let picture = match (drawn, cut) {
            (Some(part), Some(card)) => self.cut_out(part, card),
            (drawn, _) => {
                let mut session = self.session.into_inner();
                let drawings = session.finished_drawings();

                PinnedPicture {
                    original: self.composition.into_inner().into_picture(),
                    drawings,
                    is_saved: Cell::new(session.is_saved()),
                    is_rearranged: false,
                    drawn,
                    corner: Point::default(),
                    whole: None,
                }
            }
        };

        if let Some(pinning) = self.pinning {
            pinning(window, PinnedPicture { is_rearranged, whole, ..picture }, self.viewport.get());
        }
    }

    fn whole_behind(&self, cut: Option<Rect>) -> Option<WholeCapture> {
        let cut = self.session.borrow().cut_away(cut)?;
        let picture = self.composition.borrow().uncut_picture().ok()?;

        Some(WholeCapture { picture, cuts: vec![cut] })
    }
}

fn sheet_of<'a>(composition: &'a Composition, session: &CaptureSession) -> Sheet<'a> {
    let dressed = session.backdrop().zip(session.card());

    Sheet {
        picture: composition.picture(),
        paper_color: composition.paper_color(),
        scenery: dressed.map(|(backdrop, card)| Scenery::new(backdrop, card, &session.cards())),
    }
}

fn leave_when_inactive(window: HWND, wparam: WPARAM, lparam: LPARAM) -> Outcome {
    let activated = HWND(lparam.0 as _);
    let is_own_dialog = unsafe { GetWindow(activated, GW_OWNER) }.is_ok_and(|owner| owner == window);

    if low_word(wparam.0) == WA_INACTIVE && !is_own_dialog {
        let _ = unsafe { PostMessageW(Some(window), OTHER_WINDOW_ACTIVATED, WPARAM(0), LPARAM(0)) };
    }

    Outcome::Default
}

fn ask_to_stop_drawing(window: HWND) -> Outcome {
    let _ = unsafe { PostMessageW(Some(window), PIN_RESTORED, WPARAM(0), LPARAM(0)) };

    Outcome::Handled
}

fn confirmed_by(ending: Ending) -> Option<CaptionAction> {
    match ending {
        Ending::Copy => Some(CaptionAction::Copy),
        Ending::CopyText => Some(CaptionAction::CopyText),
        Ending::Save => Some(CaptionAction::Save),
        Ending::Cancel
        | Ending::Pin
        | Ending::Scroll
        | Ending::Record
        | Ending::CopyColor
        | Ending::CopyCode
        | Ending::OpenLink => None,
    }
}

fn repaint(window: HWND, area: Rect) {
    let _ = unsafe { InvalidateRect(Some(window), Some(&win_rect(area)), false) };
}

fn show_as(window: HWND, state: SHOW_WINDOW_CMD) -> Outcome {
    let _ = unsafe { ShowWindow(window, state) };

    Outcome::Handled
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_C, VK_ESCAPE};

    use super::*;
    use crate::{
        application::{
            page_window::PageWindow,
            pin::{Pin, PinKind, PinLook, Standing},
        },
        domain::{
            geometry::Scale,
            layers::Layer,
            shapes::{Badge, PALETTE},
            spine::Spine,
            texts::PORTUGUESE,
            toolbar::Placement,
        },
        infrastructure::{fonts::CHROME_FACE, frame::tests::frame_of},
        interface::settings_window::tests::kit,
    };

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };

    fn chrome_text() -> ChromeText {
        ChromeText {
            measure: Rc::new(Fonts::new(CHROME_FACE).unwrap()),
            texts: &PORTUGUESE,
        }
    }

    fn toolbar_on(viewport: Viewport, picture: Size, placement: Box<dyn Placement>) -> Rect {
        let whole = Rect::sized(Point::default(), picture);
        let mut session = CaptureSession::new(whole, viewport.scale(), chrome_text().measure, chrome_text());
        session.place_toolbar(|bar| bar.at(placement));
        session.look_through(viewport);
        session.preselect(whole);

        session.chrome().and_then(|chrome| chrome.toolbar).unwrap().panel
    }

    pub(super) fn drawn_on(picture: Frame, badges: [Point; 2]) -> Overlay {
        let scale = Scale::from_dpi(96);
        let look = PinLook { kind: PinKind::Capture, words: &PORTUGUESE };
        let bar = WindowBar::of_a_pin(picture.size(), look, scale, chrome_text().measure);

        let stage = Stage {
            viewport: Viewport::of_a_pin(picture.size(), Rect::default(), scale),
            started_as: WindowState::Restored,
            exit: Box::new(ScreenExit),
            header: Box::new(TitledHeader { bar: RefCell::new(bar) }),
            room: None,
            rail: None,
            pinning: None,
            desk: 0,
            paper_color: 0,
        };

        let badge = |(index, at): (usize, Point)| Rc::new(Badge::new(at, index + 1, PALETTE[0], 20)) as Layer;
        let shapes = badges.into_iter().enumerate().map(badge).collect();
        let overlay = Overlay::new(HWND::default(), Rc::new(kit()), picture, stage);
        overlay.start_on_picture(Drawings { shapes, ..Drawings::default() }, CaptureSession::draw_on_a_pin);

        overlay
    }

    #[test]
    fn a_key_kept_down_copies_the_text_or_closes_only_once() {
        const FIRST: LPARAM = LPARAM(0x0001_0001);
        const REPEATED: LPARAM = LPARAM(0x4001_0001);
        let overlay = drawn_on(Frame::blank(Size { width: 400, height: 300 }).unwrap(), [Point::default(); 2]);
        let press = |key: VIRTUAL_KEY, lparam| {
            matches!(overlay.handle(HWND::default(), WM_KEYDOWN, WPARAM(key.0.into()), lparam), Outcome::Handled)
        };

        assert_eq!([VK_C, VK_ESCAPE].map(|key| press(key, REPEATED)), [true; 2]);
        assert!(!press(VK_ESCAPE, FIRST) || overlay.is_warning());
    }

    #[test]
    fn pulling_a_dial_of_the_background_repaints_all_that_changed_but_not_the_middle_of_the_capture() {
        let noise = |index: u32| 0xFF00_0000 | index.wrapping_mul(2_654_435_761) >> 8;
        let pixels: Vec<u32> = (0..500 * 400).map(noise).collect();

        for (stage, by, has_room) in [((900, 700), 9, true), ((900, 700), -9, true), ((330, 600), 30, false)] {
            let overlay = drawn_on(frame_of(500, &pixels), [Point { x: 0, y: 200 }, Point { x: 250, y: 200 }]);
            let stage = Rect::sized(Point { x: 211, y: 0 }, Size { width: stage.0, height: stage.1 });
            let window = Rect { left: 0, ..stage };
            let change = |change: &dyn Fn(&mut CaptureSession)| {
                let mut session = overlay.session.borrow_mut();
                change(&mut session);
                let dirty = session.take_dirty();
                drop(session);

                [dirty, overlay.follow_the_paper()].concat()
            };
            let picture = || {
                let (session, composition) = (overlay.session.borrow(), overlay.composition.borrow());
                let shown = overlay.shown(&session, &composition);

                overlay.compose(window, &shown).unwrap()
            };

            change(&|session| session.look_through(session.viewport().framed_on(stage)));
            change(&|session| assert_eq!(session.key(Key::D, Modifiers::default()), Reaction::Continue));

            for dial in 0..3 {
                let thumb = overlay.session.borrow().backdrop_chrome().unwrap().dials[dial].thumb.center();
                change(&|session| assert_eq!(session.press(thumb, Modifiers::default()), Reaction::Continue));
                let before = picture();
                let to = Point { x: thumb.x + by, ..thumb };
                let dirty = change(&|session| session.move_to(to, Modifiers::default()));
                let after = picture();
                let changed = before.pixels().iter().zip(after.pixels()).zip(0..).filter(|((old, new), _)| old != new);
                let places: Vec<Point> =
                    changed.map(|(_, index)| Point { x: index % window.width(), y: index / window.width() }).collect();

                assert!(!places.is_empty());
                assert!(places.iter().all(|at| dirty.iter().any(|area| area.contains(*at))), "{stage:?} {dial}");
                assert!(!has_room || !dirty.iter().any(|area| area.contains(stage.center())), "{stage:?} {dial}");
                change(&|session| assert_eq!(session.release(), Reaction::Continue));
            }
        }
    }

    #[test]
    fn a_pin_cut_with_the_pencil_keeps_its_drawings_apart_from_the_picture() {
        let pixels: Vec<u32> = (0..200 * 100).map(|index| 0xFF00_0000 | index).collect();
        let part = Rect { left: 80, top: 20, right: 180, bottom: 90 };
        let overlay = drawn_on(frame_of(200, &pixels), [Point { x: 120, y: 50 }, Point { x: 150, y: 60 }]);
        overlay.session.borrow_mut().preselect(part);
        let cut = overlay.cut_out(overlay.drawn_picture().unwrap().unwrap(), part);
        let centers: Vec<Rect> = cut.drawings.shapes.iter().map(|shape| shape.bounds()).collect();
        let shown = cut.drawn.as_ref().unwrap();

        assert_eq!(cut.corner, part.origin());
        assert_eq!(
            (cut.original.size(), shown.frame.size(), shown.corner),
            (part.size(), part.size(), Point::default())
        );
        assert_eq!(cut.original.pixel(Point::default()), Some(pixels[20 * 200 + 80]));
        assert_eq!(centers.iter().map(|bounds| bounds.left).collect::<Vec<_>>(), [28, 58]);
        assert!(shown.frame.pixels() != cut.original.pixels());
    }

    #[test]
    fn a_dressed_pin_cut_with_the_pencil_takes_its_background_to_the_new_one() {
        let pixels: Vec<u32> = (0..200 * 100).map(|index| 0xFF00_0000 | index).collect();
        let part = Rect { left: 80, top: 20, right: 180, bottom: 90 };
        let overlay = drawn_on(frame_of(200, &pixels), [Point { x: 120, y: 50 }, Point { x: 150, y: 60 }]);
        overlay.session.borrow_mut().key(Key::D, Modifiers::default());
        overlay.session.borrow_mut().preselect(part);
        let backdrop = overlay.session.borrow().backdrop().unwrap();
        let cut = overlay.cut_out(overlay.drawn_picture().unwrap().unwrap(), part);

        assert_eq!((cut.corner, cut.original.size()), (part.origin(), part.size()));
        assert_eq!(cut.paper(), backdrop.canvas(Rect::sized(Point::default(), part.size())));
        assert_eq!(cut.drawings.backdrop, Some(backdrop));
    }

    #[test]
    fn a_saved_area_takes_the_picture_under_its_drawings_and_a_color_takes_none() {
        let pixels: Vec<u32> = (0..200 * 100).map(|index| 0xFF00_0000 | index).collect();
        let overlay = drawn_on(frame_of(200, &pixels), [Point { x: 60, y: 50 }, Point { x: 150, y: 60 }]);
        let saved = overlay.picture(Ending::Save).unwrap();
        let editable = saved.editable.unwrap();

        assert!(editable.original.bgra_pixels == pixels);
        assert!(saved.image.bgra_pixels != pixels);
        assert_eq!((editable.drawings.shapes.len(), editable.drawings.grows), (2, true));
        assert!(overlay.picture(Ending::CopyText).unwrap().editable.is_none());
    }

    #[test]
    fn a_narrow_long_capture_opens_in_a_window_that_shows_its_whole_column_and_title_bar() {
        for dpi in [96, 120, 144, 192] {
            let scale = Scale::from_dpi(dpi);
            let picture = Size { width: 388, height: 490 };
            let look = PinLook { kind: PinKind::Scrolling, words: &PORTUGUESE };
            let mut bar = WindowBar::of_a_page(picture, look, scale, chrome_text().measure);

            let page = PageWindow {
                picture,
                scale,
                title_bar: bar.area().height(),
                narrowest_title: bar.narrowest(),
            };

            let window = page.smallest_window();
            let viewport = Viewport::of_a_page(page.picture, Rect::default(), scale);
            let viewport = page.settled(viewport, window, WindowState::Restored);
            let panel = toolbar_on(viewport, page.picture, Box::new(Spine::new(scale)));
            bar.stretch(window.width, WindowState::Restored);
            let title_bar = bar.title_bar();
            let stage = viewport.stage();

            assert_eq!(panel, Rect { left: 0, right: stage.left, ..stage }, "{dpi}");
            assert_eq!(stage.bottom, window.height, "{dpi}");
            assert!(title_bar.buttons.iter().all(|button| button.area.left >= title_bar.icon.right), "{dpi}");
        }
    }

    #[test]
    fn a_small_pin_shows_its_whole_column_and_title_bar_while_it_is_drawn_on() {
        for dpi in [96, 120, 144, 192] {
            let (scale, text) = (Scale::from_dpi(dpi), chrome_text());
            let place = Rect { left: 600, top: 300, right: 720, bottom: 380 };
            let look = PinLook { kind: PinKind::Capture, words: &PORTUGUESE };
            let mut pin = Pin::new(place.size(), look, scale, text.measure.clone()).over(place, WORK);
            let standing = Standing { window: pin.window(), work: WORK };
            let window = pin.window_for_drawing(standing);
            let viewport = pin.room_for_drawing().settled(pin.viewport(), window.size(), WindowState::Restored);
            let panel = toolbar_on(viewport, place.size(), Box::new(Spine::new(scale)));
            let mut bar = pin.bar_for_drawing();
            bar.stretch(window.width(), WindowState::Restored);
            let title_bar = bar.title_bar();
            let stage = viewport.stage();

            assert_eq!(panel, Rect { left: 0, right: stage.left, ..stage }, "{dpi}");
            assert_eq!((stage.right, stage.bottom), (window.width(), window.height()), "{dpi}");
            assert_eq!(title_bar.buttons.len(), 3 + 4, "{dpi}");
            assert!(title_bar.buttons.iter().all(|button| button.area.left >= title_bar.icon.right), "{dpi}");
        }
    }
}
