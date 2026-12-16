use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{BeginPaint, BitBlt, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, SRCCOPY, UpdateWindow},
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                CS_DBLCLKS, CreateWindowExW, DestroyWindow, FindWindowW, GW_OWNER, GetWindow, HTCAPTION, IDC_CROSS,
                KillTimer, LoadCursorW, PostMessageW, RegisterClassExW, SET_WINDOW_POS_FLAGS, SHOW_WINDOW_CMD,
                SIZE_MAXIMIZED, SIZE_MINIMIZED, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE,
                SWP_NOSIZE, SWP_NOZORDER, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
                WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_KEYUP,
                WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT,
                WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    CaptureKit, app_window,
    chrome_painter::{ChromePainter, PANEL_PIXEL, pin_border},
    editor_window,
    map_rail::MapRail,
    messages::{
        WM_MOUSELEAVE, ask_for_leave_notice, client_origin, cursor_position, cursor_resource, held_modifiers,
        is_held_down, is_modifier_key, key_from, low_word, point_from, pointer_modifiers, wheel_delta, whole_notches,
    },
    pin_window::{self, PinKit},
    window_state::{self, Message},
};
use crate::{
    application::{
        bar::{Bar, docked_toolbar},
        caption::{CaptionAction, MAXIMIZED_ACTIONS, RESTORED_ACTIONS},
        chrome::{Chrome, ChromeText, Loupe},
        page_window::PageWindow,
        pin::{Closing, Drawings, EditingBar, PinLook},
        ports::{DeliveryFailure, Destination, Receipt},
        session::{CaptureSession, Ending, Reaction},
        viewport::{ACTUAL_SIZE, Viewport},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        input::{Cursor, Modifiers},
        layers::Layer,
        shapes::Shape,
        texts::Texts,
        toolbar::AtTheFloor,
    },
    infrastructure::{
        cursor,
        frame::{Frame, dim},
        gdi::{from_win_rect, update_areas, win_rect},
        process,
        renderer::FrameCanvas,
        resampling::{Zooming, resample},
        screen_areas, theme,
        window_frame::{color_border, round_corners},
    },
};

type ScrollAxis = (fn(Viewport) -> bool, fn(Viewport, i32) -> Viewport);

const CLASS_NAME: PCWSTR = w!("capta.overlay");
const CURSOR_WAS_SET: LRESULT = LRESULT(1);
const OTHER_WINDOW_ACTIVATED: u32 = WM_APP + 1;
const MOVE_AND_RESIZE: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOACTIVATE.0);
const MOVE_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOZORDER.0 | SWP_NOACTIVATE.0);
const BLACK: u32 = 0xFF00_0000;
const PAGE_BACKDROP: u32 = 0xFF18_1818;
const ZOOMED_BAND: i32 = 64;
const OUTSIDE: Point = Point { x: -1, y: -1 };
const TIP_TIMER: usize = 1;
const TIP_DELAY_MS: u32 = 500;
const ELEMENT_TIMER: usize = 2;
const ELEMENT_POLL_MS: u32 = 10;
const TITLE_ACTIONS: [&[CaptionAction]; 2] = [&RESTORED_ACTIONS, &MAXIMIZED_ACTIONS];
const SCROLL_AXES: [ScrollAxis; 2] =
    [(Viewport::can_scroll, Viewport::scrolled), (Viewport::can_scroll_across, Viewport::scrolled_across)];

fn start_polling_element(window: HWND) {
    unsafe { SetTimer(Some(window), ELEMENT_TIMER, ELEMENT_POLL_MS, None) };
}

fn stop_polling_element(window: HWND) {
    let _ = unsafe { KillTimer(Some(window), ELEMENT_TIMER) };
}

pub fn register_class() -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(overlay_proc),
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_CROSS)? },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>, preset: Option<Rect>) -> Result<()> {
    if is_open() {
        return Ok(());
    }

    let (mut screen, origin) = Frame::capture_screen()?;

    if kit.settings.load().captures_cursor {
        cursor::draw_pointer(&mut screen, origin);
    }

    let window = create_window(origin, screen.size())?;
    let viewport = Viewport::new(screen.size(), screen.bounds(), scale_of(window));
    let stage = Stage {
        viewport,
        exit: Box::new(ScreenExit),
        header: Box::new(NoHeader),
        page: None,
        rail: None,
        backdrop: BLACK,
    };
    let overlay = Overlay::new(app_window, kit, screen, stage);
    overlay.start_on(preset, Point { x: -origin.x, y: -origin.y });
    present(window, overlay);

    Ok(())
}

pub fn edit(app_window: HWND, kit: Rc<CaptureKit>, picture: &Image, mut pin: EditedPin) -> Result<()> {
    if is_open() {
        return Err(Error::empty());
    }

    let spot = pin.frame.spot().ok_or_else(Error::empty)?;
    let screen = Frame::from_image(picture)?;
    let window = pin.frame.create(spot, pin.look.title)?;
    let scale = scale_of(window);
    let bar = EditingBar::new(screen.size(), pin.look, scale, kit.chrome_fonts.clone());
    let text = ChromeText { measure: kit.chrome_fonts.clone(), texts: kit.texts() };

    let room = EditorRoom {
        spot,
        picture: screen.size(),
        scale,
        title_bar: bar.area().height(),
        toolbar: Bar::new(scale, &text),
    };
    let layout = pin.frame.layout(room);
    pin.frame.dress(window);
    let area = layout.area;
    let _ = unsafe { SetWindowPos(window, None, area.left, area.top, area.width(), area.height(), MOVE_AND_RESIZE) };
    let mut bar = bar.across(area.width());
    bar.zoom_to(layout.viewport.percent());
    let header = Box::new(pin.frame.header(bar));
    let layers = std::mem::take(&mut pin.layers);

    let stage = Stage {
        viewport: layout.viewport,
        exit: Box::new(pin),
        header,
        page: layout.page,
        rail: layout.page.and_then(|page| MapRail::new(page.map(area.size()), &screen).ok()),
        backdrop: layout.backdrop,
    };

    let overlay = Overlay::new(app_window, kit, screen, stage);
    overlay.start_on_picture(layers, layout.strip, layout.selecting);
    present(window, overlay);

    Ok(())
}

pub struct EditorRoom {
    spot: Rect,
    picture: Size,
    scale: Scale,
    title_bar: i32,
    toolbar: Bar,
}

pub trait EditorFrame {
    fn spot(&self) -> Option<Rect>;
    fn create(&self, spot: Rect, title: &str) -> Result<HWND>;
    fn layout(&self, room: EditorRoom) -> EditorLayout;
    fn dress(&self, window: HWND);
    fn header(&self, bar: EditingBar) -> PinHeader;
    fn returning(&self, place: Rect, stage: Rect) -> Rect;
}

pub struct EditorLayout {
    area: Rect,
    viewport: Viewport,
    strip: Option<Rect>,
    page: Option<PageWindow>,
    backdrop: u32,
    selecting: Selection,
}

type Selection = fn(&mut CaptureSession);

pub struct OwnWindow;

pub struct OverPin {
    pub window: Rect,
    pub view: Rect,
    pub zoom: i32,
    pub top: i32,
}

impl EditorFrame for OwnWindow {
    fn spot(&self) -> Option<Rect> {
        screen_areas::work_area_under_cursor()
    }

    fn create(&self, spot: Rect, title: &str) -> Result<HWND> {
        editor_window::create(spot, title)
    }

    fn layout(&self, room: EditorRoom) -> EditorLayout {
        let EditorRoom { spot, picture, scale, title_bar, toolbar } = room;

        let page = PageWindow {
            picture,
            scale,
            title_bar,
            narrowest_toolbar: toolbar.at(Box::new(AtTheFloor)).narrowest(),
        };

        let area = page.opened_in(spot);

        EditorLayout {
            area,
            viewport: Viewport::of_a_page(picture, page.stage(area.size()), scale),
            strip: None,
            page: Some(page),
            backdrop: PAGE_BACKDROP,
            selecting: show_a_page,
        }
    }

    fn dress(&self, window: HWND) {
        frame_like_a_pin(window);
        editor_window::lead_the_other_windows(window);
    }

    fn header(&self, bar: EditingBar) -> PinHeader {
        PinHeader::new(bar.of_a_page())
    }

    fn returning(&self, place: Rect, _stage: Rect) -> Rect {
        place
    }
}

impl EditorFrame for OverPin {
    fn spot(&self) -> Option<Rect> {
        Some(self.window)
    }

    fn create(&self, spot: Rect, _title: &str) -> Result<HWND> {
        create_window(spot.origin(), spot.size())
    }

    fn layout(&self, room: EditorRoom) -> EditorLayout {
        let EditorRoom { spot, picture, scale, toolbar, .. } = room;
        let width = spot.width().max(toolbar.docked(Rect::default()).narrowest());
        let under_the_pin = Rect {
            left: 0,
            top: spot.height(),
            right: width,
            bottom: spot.height(),
        };
        let strip = docked_toolbar(under_the_pin, scale);

        EditorLayout {
            area: Rect::sized(spot.origin(), Size { width, height: strip.bottom }),
            viewport: Viewport::of_a_pin(picture, self.view, scale).at(self.zoom, self.top),
            strip: Some(strip),
            page: None,
            backdrop: PANEL_PIXEL,
            selecting: draw_in_place,
        }
    }

    fn dress(&self, window: HWND) {
        frame_like_a_pin(window);
    }

    fn header(&self, bar: EditingBar) -> PinHeader {
        PinHeader::new(bar)
    }

    fn returning(&self, _place: Rect, stage: Rect) -> Rect {
        let origin = Point { x: stage.left - self.view.left, y: stage.top - self.view.top };

        Rect::sized(origin, self.window.size())
    }
}

fn frame_like_a_pin(window: HWND) {
    round_corners(window);
    color_border(window, pin_border(false));
}

fn show_a_page(session: &mut CaptureSession) {
    session.leave_the_whole_size_to_the_title();
}

fn draw_in_place(session: &mut CaptureSession) {
    session.fix_area();
    session.return_drawings_on_closing();
}

fn follow_the_pointer(window: HWND, at: Point, grab: Point) {
    let origin = client_origin(window);
    let _ = unsafe { SetWindowPos(window, None, origin.x + at.x - grab.x, origin.y + at.y - grab.y, 0, 0, MOVE_ONLY) };
}

fn is_open() -> bool {
    unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) }.is_ok()
}

fn scale_of(window: HWND) -> Scale {
    Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32)
}

fn present(window: HWND, overlay: Overlay) {
    let at = cursor_position(window);
    overlay.change(window, |session| session.move_to(at, held_modifiers()));
    window_state::attach(window, overlay);

    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = UpdateWindow(window);
        let _ = SetForegroundWindow(window);
    }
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
    screen: Frame,
    painter: ChromePainter,
    session: RefCell<CaptureSession>,
    viewport: Cell<Viewport>,
    exit: Box<dyn Exit>,
    header: Box<dyn Header>,
    page: Option<PageWindow>,
    rail: RefCell<Option<MapRail>>,
    backdrop: u32,
    wheel_rest: Cell<i32>,
    is_polling_element: Cell<bool>,
}

struct Stage {
    viewport: Viewport,
    exit: Box<dyn Exit>,
    header: Box<dyn Header>,
    page: Option<PageWindow>,
    rail: Option<MapRail>,
    backdrop: u32,
}

type Route = (Rc<dyn Destination>, Rect);

#[derive(Clone, Copy)]
struct OnScreen {
    area: Rect,
    stage: Rect,
}

pub type PinReturn = Box<dyn Fn(Drawings, Appearing) -> Rc<dyn Destination>>;

pub type Appearing = fn(HWND);

trait Exit {
    fn settled(&self, ending: Ending) -> Option<Ending>;
    fn stays_open_after(&self, ending: Ending) -> bool;
    fn route(&self, kit: &CaptureKit, ending: Ending, at: OnScreen, drawings: &dyn Fn() -> Drawings) -> Option<Route>;
    fn remember(&self, kit: &CaptureKit, area: Rect);
}

struct ScreenExit;

pub struct EditedPin {
    pub kit: Rc<PinKit>,
    pub back: PinReturn,
    pub place: Rect,
    pub look: PinLook,
    pub layers: Vec<Layer>,
    pub closing: Closing,
    pub frame: Box<dyn EditorFrame>,
}

#[derive(Clone, Copy)]
enum HeaderPress {
    Act(CaptionAction),
    Hold,
}

trait Header {
    fn hover(&self, at: Point) -> Option<Rect>;
    fn press(&self, at: Point) -> Option<HeaderPress>;
    fn drag(&self, window: HWND, at: Point) -> bool;
    fn let_go(&self);
    fn cursor_at(&self, at: Point) -> Option<Cursor>;
    fn moves_the_window_at(&self, at: Point) -> bool;
    fn show_zoom(&self, percent: i32);
    fn stretch(&self, width: i32, actions: &'static [CaptionAction]);
    fn light(&self, is_active: bool) -> Option<Rect>;
    fn paint(&self, painter: &ChromePainter, scene: &mut Frame, area: Rect);
}

struct NoHeader;

pub struct PinHeader {
    bar: RefCell<EditingBar>,
    grab: Cell<Option<Point>>,
}

impl PinHeader {
    fn new(bar: EditingBar) -> PinHeader {
        PinHeader { bar: RefCell::new(bar), grab: Cell::new(None) }
    }
}

struct Handover {
    app_window: HWND,
    texts: &'static Texts,
    destination: Rc<dyn Destination>,
    image: Result<Image>,
    place: Rect,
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

fn finish(window: HWND, ending: Ending) -> LRESULT {
    end_capture(window, ending);
    process::release_free_heap_memory();

    LRESULT(0)
}

fn end_capture(window: HWND, ending: Ending) {
    let overlay = window_state::state_of::<Overlay>(window);
    overlay.iter().for_each(|overlay| overlay.kit.last_choices.remember_choices(overlay.session.borrow().choices()));

    let Some(handover) = overlay.and_then(|overlay| overlay.hand_over(window, ending)) else {
        close(window);
        return;
    };

    if overlay.is_some_and(|overlay| overlay.exit.stays_open_after(ending)) {
        handover.announce(handover.deliver());
        return;
    }

    if handover.destination.asks_first() {
        deliver_before_closing(window, &handover);
        return;
    }

    close(window);
    handover.announce(handover.deliver());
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

impl Drop for Overlay {
    fn drop(&mut self) {
        self.kit.text_fonts.forget();
    }
}

impl Exit for ScreenExit {
    fn settled(&self, ending: Ending) -> Option<Ending> {
        Some(ending)
    }

    fn stays_open_after(&self, _ending: Ending) -> bool {
        false
    }

    fn route(&self, kit: &CaptureKit, ending: Ending, at: OnScreen, _drawings: &dyn Fn() -> Drawings) -> Option<Route> {
        kit.destinations.for_ending(ending).map(|destination| (destination, at.area))
    }

    fn remember(&self, kit: &CaptureKit, area: Rect) {
        kit.recent_areas.remember(area);
    }
}

impl Exit for EditedPin {
    fn settled(&self, ending: Ending) -> Option<Ending> {
        self.closing.settled(ending)
    }

    fn stays_open_after(&self, ending: Ending) -> bool {
        self.closing.stays_open_after(ending)
    }

    fn route(&self, kit: &CaptureKit, ending: Ending, at: OnScreen, drawings: &dyn Fn() -> Drawings) -> Option<Route> {
        match ending {
            Ending::Cancel | Ending::Pin => self.come_back(drawings(), at.stage, pin_window::taking_focus),
            Ending::Leave => self.come_back(drawings(), at.stage, pin_window::without_focus),
            Ending::Copy => Some((Rc::clone(&self.kit.clipboard), at.area)),
            Ending::CopyText => Some((Rc::clone(&self.kit.text), at.area)),
            Ending::Save => Some((Rc::clone(&self.kit.file), at.area)),
            Ending::Scroll | Ending::CopyColor => ScreenExit.route(kit, ending, at, drawings),
        }
    }

    fn remember(&self, _kit: &CaptureKit, _area: Rect) {}
}

impl EditedPin {
    fn come_back(&self, drawings: Drawings, stage: Rect, appearing: Appearing) -> Option<Route> {
        Some(((self.back)(drawings, appearing), self.frame.returning(self.place, stage)))
    }
}

impl Header for NoHeader {
    fn hover(&self, _at: Point) -> Option<Rect> {
        None
    }

    fn press(&self, _at: Point) -> Option<HeaderPress> {
        None
    }

    fn drag(&self, _window: HWND, _at: Point) -> bool {
        false
    }

    fn let_go(&self) {}

    fn cursor_at(&self, _at: Point) -> Option<Cursor> {
        None
    }

    fn moves_the_window_at(&self, _at: Point) -> bool {
        false
    }

    fn show_zoom(&self, _percent: i32) {}

    fn stretch(&self, _width: i32, _actions: &'static [CaptionAction]) {}

    fn light(&self, _is_active: bool) -> Option<Rect> {
        None
    }

    fn paint(&self, _painter: &ChromePainter, _scene: &mut Frame, _area: Rect) {}
}

impl Header for PinHeader {
    fn hover(&self, at: Point) -> Option<Rect> {
        let mut bar = self.bar.borrow_mut();

        bar.hover(at).then(|| bar.area())
    }

    fn press(&self, at: Point) -> Option<HeaderPress> {
        let bar = self.bar.borrow();

        if let Some(action) = bar.action_at(at) {
            return Some(HeaderPress::Act(action));
        }

        let is_on_bar = bar.area().contains(at);
        self.grab.set(is_on_bar.then_some(at));

        is_on_bar.then_some(HeaderPress::Hold)
    }

    fn drag(&self, window: HWND, at: Point) -> bool {
        let Some(grab) = self.grab.get() else {
            return false;
        };

        follow_the_pointer(window, at, grab);

        true
    }

    fn let_go(&self) {
        self.grab.set(None);
    }

    fn cursor_at(&self, at: Point) -> Option<Cursor> {
        self.bar.borrow().area().contains(at).then_some(Cursor::Arrow)
    }

    fn moves_the_window_at(&self, at: Point) -> bool {
        let bar = self.bar.borrow();

        bar.area().contains(at) && bar.action_at(at).is_none()
    }

    fn show_zoom(&self, percent: i32) {
        self.bar.borrow_mut().zoom_to(percent);
    }

    fn stretch(&self, width: i32, actions: &'static [CaptionAction]) {
        self.bar.borrow_mut().stretch(width, actions);
    }

    fn light(&self, is_active: bool) -> Option<Rect> {
        let mut bar = self.bar.borrow_mut();
        bar.light(is_active);

        Some(bar.area())
    }

    fn paint(&self, painter: &ChromePainter, scene: &mut Frame, area: Rect) {
        let bar = self.bar.borrow();

        if bar.area().intersection(area).is_some() {
            painter.paint_editing_bar(scene, area.origin(), &bar.title_bar());
        }
    }
}

impl Handover {
    fn deliver(&self) -> Option<std::result::Result<Receipt, DeliveryFailure>> {
        self.image.as_ref().ok().map(|image| self.destination.deliver(image, self.place))
    }

    fn announce(&self, delivery: Option<std::result::Result<Receipt, DeliveryFailure>>) {
        let Some(delivery) = delivery else {
            app_window::announce_failure(self.app_window, self.texts.capture_failed, self.texts);
            return;
        };

        app_window::announce(self.app_window, &delivery, self.texts);
    }
}

impl Overlay {
    fn new(app_window: HWND, kit: Rc<CaptureKit>, screen: Frame, stage: Stage) -> Overlay {
        let (color_format, scale) = (kit.settings.load().color_format, stage.viewport.scale());
        let painter = ChromePainter::new(Rc::clone(&kit.chrome_fonts), scale, theme::system_theme());
        let painter = painter.writing_colors_as(color_format);
        let chrome = ChromeText { measure: kit.chrome_fonts.clone(), texts: kit.texts() };
        let mut session = CaptureSession::new(screen.bounds(), scale, kit.text_fonts.clone(), chrome);
        session.look_through(stage.viewport);

        Overlay {
            app_window,
            kit,
            screen,
            painter,
            session: RefCell::new(session),
            viewport: Cell::new(stage.viewport),
            exit: stage.exit,
            header: stage.header,
            page: stage.page,
            rail: RefCell::new(stage.rail),
            backdrop: stage.backdrop,
            wheel_rest: Cell::new(0),
            is_polling_element: Cell::new(false),
        }
    }

    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        match message {
            WM_PAINT => self.paint(window),
            WM_LBUTTONDOWN => self.press(window, lparam, pointer_modifiers(wparam)),
            WM_LBUTTONDBLCLK if self.is_warning() => Outcome::Handled,
            WM_LBUTTONDBLCLK => self.double_press(window, lparam, pointer_modifiers(wparam)),
            WM_MOUSEMOVE => self.move_pointer(window, lparam, pointer_modifiers(wparam)),
            WM_TIMER if wparam.0 == ELEMENT_TIMER => self.change(window, CaptureSession::receive_element),
            WM_TIMER => self.show_tip(window),
            WM_LBUTTONUP => self.release(window),
            WM_CAPTURECHANGED => self.lose_capture(),
            WM_KEYDOWN | WM_KEYUP if is_modifier_key(wparam) => self.follow_modifiers(window),
            WM_KEYDOWN if self.is_warning() && is_held_down(lparam) => Outcome::Handled,
            WM_KEYDOWN => self.react(window, |session| session.key(key_from(wparam), held_modifiers())),
            WM_CHAR => self.change(window, |session| session.type_unit(wparam.0 as u16)),
            WM_MOUSEWHEEL => self.turn_wheel(window, wparam, lparam),
            WM_SETCURSOR => self.set_cursor(window),
            WM_ACTIVATE => self.activate(window, wparam, lparam),
            WM_SIZE => self.resize(window, wparam, lparam),
            WM_NCHITTEST => self.hit_test(window, lparam),
            WM_MOUSELEAVE => self.lose_pointer(window),
            OTHER_WINDOW_ACTIVATED => Outcome::Finish(Ending::Leave),
            WM_RBUTTONUP => self.react(window, CaptureSession::step_back),
            WM_CLOSE => self.ask_to_close(window),
            _ => Outcome::Default,
        }
    }

    fn is_warning(&self) -> bool {
        self.session.borrow().notice().is_some()
    }

    fn activate(&self, window: HWND, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        if self.page.is_none() {
            return leave_when_inactive(window, wparam, lparam);
        }

        let title = self.header.light(low_word(wparam.0) != WA_INACTIVE);
        title.into_iter().for_each(|area| repaint(window, area));

        Outcome::Default
    }

    fn hit_test(&self, window: HWND, lparam: LPARAM) -> Outcome {
        let at = point_from(lparam).translated(client_origin(window).opposite());

        if self.page.is_some() && self.header.moves_the_window_at(at) {
            return Outcome::Value(LRESULT(HTCAPTION as isize));
        }

        Outcome::Default
    }

    fn resize(&self, window: HWND, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        let Some(page) = self.page else {
            return Outcome::Default;
        };

        if wparam.0 as u32 == SIZE_MINIMIZED {
            return self.lose_pointer(window);
        }

        let corner = point_from(lparam);
        let size = Size { width: corner.x, height: corner.y };
        let viewport = self.viewport.get().on_stage(page.stage(size));

        if self.viewport.replace(viewport) == viewport {
            return Outcome::Handled;
        }

        self.header.stretch(size.width, TITLE_ACTIONS[usize::from(wparam.0 as u32 == SIZE_MAXIMIZED)]);
        self.rail.replace(MapRail::new(page.map(size), &self.screen).ok());
        let _ = unsafe { InvalidateRect(Some(window), None, false) };

        self.change(window, |session| session.move_to_stage(viewport))
    }

    fn lose_pointer(&self, window: HWND) -> Outcome {
        self.hover_title(window, OUTSIDE);

        self.change(window, CaptureSession::lose_pointer)
    }

    fn hover_title(&self, window: HWND, at: Point) {
        if let Some(area) = self.header.hover(at) {
            repaint(window, area);
        }
    }

    fn ask_to_close(&self, window: HWND) -> Outcome {
        let outcome = self.react(window, CaptureSession::close);

        if self.page.is_some() && self.is_warning() {
            editor_window::bring_forward(window);
        }

        outcome
    }

    fn press(&self, window: HWND, lparam: LPARAM, modifiers: Modifiers) -> Outcome {
        self.past_the_header(window, lparam, |at| self.react(window, |session| session.press(at, modifiers)))
    }

    fn double_press(&self, window: HWND, lparam: LPARAM, modifiers: Modifiers) -> Outcome {
        self.past_the_header(window, lparam, |at| self.react(window, |session| session.double_press(at, modifiers)))
    }

    fn past_the_header(&self, window: HWND, lparam: LPARAM, press: impl FnOnce(Point) -> Outcome) -> Outcome {
        unsafe { SetCapture(window) };
        let at = point_from(lparam);

        match self.header.press(at) {
            Some(HeaderPress::Act(action)) => self.act(window, action),
            Some(HeaderPress::Hold) => Outcome::Handled,
            None => match self.on_map(|rail| rail.press(at)) {
                Some(wanted) => self.scroll_to(window, self.viewport.get().centered_on(wanted)),
                None => press(at),
            },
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
            CaptionAction::ActualSize => self.scroll_to(window, viewport.at_actual_size()),
            CaptionAction::ZoomIn => self.scroll_to(window, viewport.zoomed(1, middle)),
            CaptionAction::Fit => self.scroll_to(window, viewport.fitted()),
            CaptionAction::Copy => self.react(window, |session| session.finish(Ending::Copy)),
            CaptionAction::Save => self.react(window, |session| session.finish(Ending::Save)),
            CaptionAction::Minimize => show_as(window, SW_MINIMIZE),
            CaptionAction::Maximize => show_as(window, SW_MAXIMIZE),
            CaptionAction::Restore => show_as(window, SW_RESTORE),
            CaptionAction::Draw | CaptionAction::Close => self.react(window, CaptureSession::close),
        }
    }

    fn follow_modifiers(&self, window: HWND) -> Outcome {
        let at = cursor_position(window);
        let outcome = self.change(window, |session| session.move_to(at, held_modifiers()));
        self.set_cursor(window);

        outcome
    }

    fn move_pointer(&self, window: HWND, lparam: LPARAM, modifiers: Modifiers) -> Outcome {
        unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };

        if self.page.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        let at = point_from(lparam);

        if self.header.drag(window, at) {
            return Outcome::Handled;
        }

        if let Some(wanted) = self.on_map(|rail| rail.drag(at)) {
            return self.scroll_to(window, self.viewport.get().centered_on(wanted));
        }

        self.hover_title(window, at);

        self.change(window, |session| session.move_to(at, modifiers))
    }

    fn show_tip(&self, window: HWND) -> Outcome {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };

        self.change(window, CaptureSession::show_tip)
    }

    fn lose_capture(&self) -> Outcome {
        self.let_go();

        Outcome::Default
    }

    fn let_go(&self) {
        self.header.let_go();
        self.rail.borrow().iter().for_each(MapRail::let_go);
    }

    fn release(&self, window: HWND) -> Outcome {
        self.let_go();
        let outcome = self.change(window, CaptureSession::release);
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

    fn scroll_to(&self, window: HWND, viewport: Viewport) -> Outcome {
        if self.viewport.replace(viewport) == viewport {
            return Outcome::Handled;
        }

        self.session.borrow_mut().look_through(viewport);
        self.header.show_zoom(viewport.percent());
        let _ = unsafe { InvalidateRect(Some(window), None, false) };

        self.follow_modifiers(window)
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut CaptureSession)) -> Outcome {
        self.react(window, |session| {
            change(session);

            Reaction::Continue
        })
    }

    fn react(&self, window: HWND, act: impl FnOnce(&mut CaptureSession) -> Reaction) -> Outcome {
        let (reaction, dirty, is_looking) = {
            let mut session = self.session.borrow_mut();
            let reaction = act(&mut session);

            (reaction, session.take_dirty(), session.is_looking_for_element())
        };
        let marked = self.on_map(|rail| rail.mark(self.session.borrow().marks()));

        for area in dirty.into_iter().chain(marked) {
            repaint(window, area);
        }

        self.poll_element(window, is_looking);

        match reaction {
            Reaction::Continue => Outcome::Handled,
            Reaction::Finish(ending) => Outcome::Finish(ending),
        }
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
        let rail_cursor = self.on_map(|rail| rail.contains(on_window).then_some(Cursor::Arrow));
        let cursor = self.header.cursor_at(on_window).or(rail_cursor).unwrap_or_else(session_cursor);

        if let Ok(loaded) = unsafe { LoadCursorW(None, cursor_resource(cursor)) } {
            unsafe { SetCursor(Some(loaded)) };
        }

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
        let session = self.session.borrow();
        let (chrome, loupe) = (session.chrome(), session.loupe());
        let rail = self.rail.borrow();

        for area in areas {
            if let Ok(mut scene) = self.compose(*area, &session, chrome.as_ref(), loupe.as_ref()) {
                self.header.paint(&self.painter, &mut scene, *area);
                rail.iter().for_each(|rail| rail.paint(&self.painter, &mut scene, *area, self.viewport.get()));
                self.paint_notice(&mut scene, *area, &session);
                show(dc, &scene, *area);
            }
        }
    }

    fn paint_notice(&self, scene: &mut Frame, dirty: Rect, session: &CaptureSession) {
        if let Some(notice) = session.notice().filter(|notice| notice.area.intersection(dirty).is_some()) {
            self.painter.paint_notice(scene, dirty.origin(), notice);
        }
    }

    fn compose(
        &self,
        dirty: Rect,
        session: &CaptureSession,
        chrome: Option<&Chrome>,
        loupe: Option<&Loupe>,
    ) -> Result<Frame> {
        let mut scene = self.picture_under(dirty, session)?;
        self.frame_the_picture(&mut scene, dirty);
        self.paint_scroll_bars(&mut scene, dirty);

        if let Some(chrome) = chrome {
            self.painter.paint(&mut scene, dirty.origin(), chrome);
        }

        let loupe = loupe.filter(|loupe| loupe.panel.intersection(dirty).is_some());

        if let Some(loupe) = loupe {
            self.painter.paint_loupe(&mut scene, dirty.origin(), loupe, &self.screen);
        }

        Ok(scene)
    }

    fn picture_under(&self, dirty: Rect, session: &CaptureSession) -> Result<Frame> {
        let viewport = self.viewport.get();

        if viewport.zoom() == ACTUAL_SIZE {
            return self.picture_part(viewport.area_on_picture(dirty), session);
        }

        let mut scene = Frame::blank(dirty.size())?;
        let shown = viewport.area_on_window(self.screen.bounds()).intersection(dirty);

        for band in shown.into_iter().flat_map(bands_of) {
            self.zoom_band(&mut scene, band, dirty.origin(), session)?;
        }

        Ok(scene)
    }

    fn zoom_band(&self, scene: &mut Frame, band: Rect, origin: Point, session: &CaptureSession) -> Result<()> {
        let viewport = self.viewport.get();

        let Some(from) = viewport.area_on_picture(band).intersection(self.screen.bounds()) else {
            return Ok(());
        };

        let zooming = Zooming {
            zoom: viewport.zoom(),
            corner: viewport.point_on_window(Point::default()),
            from: from.origin(),
            to: band,
            origin,
        };
        resample(scene, &self.picture_part(from, session)?, zooming);

        Ok(())
    }

    fn frame_the_picture(&self, scene: &mut Frame, dirty: Rect) {
        let viewport = self.viewport.get();
        let shown = viewport.area_on_window(self.screen.bounds()).intersection(viewport.stage());
        let nothing = Rect::sized(dirty.origin(), Size::default());
        let hole = shown.and_then(|shown| shown.intersection(dirty)).unwrap_or(nothing);

        for band in dirty.around_hole(hole) {
            scene.fill(band, dirty.origin(), self.backdrop);
        }
    }

    fn picture_part(&self, area: Rect, session: &CaptureSession) -> Result<Frame> {
        let mut part = Frame::blank(area.size())?;
        let nothing = Rect::sized(area.origin(), Size::default());
        let hole = session.lit_area().and_then(|lit| lit.intersection(area)).unwrap_or(nothing);
        part.copy_area(&self.screen, hole, area.origin(), std::convert::identity);
        self.veil(&mut part, area.origin(), hole, session);
        self.draw_shapes(&mut part, area.origin(), hole, session.shapes());
        let bands = area.around_hole(hole).into_iter().filter_map(|band| band.intersection(self.screen.bounds()));

        for band in bands {
            part.copy_area(&self.screen, band, area.origin(), dim);
        }

        Ok(part)
    }

    fn paint_scroll_bars(&self, scene: &mut Frame, dirty: Rect) {
        let viewport = self.viewport.get();
        let only_across = self.on_map(|_| Some(viewport.bar_across().into_iter().collect()));
        let bars = only_across.unwrap_or_else(|| viewport.scroll_bars());

        for bar in bars.into_iter().filter(|bar| bar.intersection(dirty).is_some()) {
            self.painter.paint_scroll_bar(scene, dirty.origin(), bar);
        }
    }

    fn veil(&self, frame: &mut Frame, origin: Point, area: Rect, session: &CaptureSession) {
        for band in session.veiled(area) {
            frame.copy_area(&self.screen, band, origin, dim);
        }
    }

    fn draw_shapes<'a>(
        &self,
        frame: &mut Frame,
        origin: Point,
        area: Rect,
        shapes: impl Iterator<Item = &'a (dyn Shape + 'static)>,
    ) {
        let mut canvas = FrameCanvas::new(frame, origin, &self.screen, &self.kit.text_fonts);
        let touching = shapes.filter(|shape| shape.bounds().intersection(area).is_some());

        for shape in touching {
            shape.draw(&mut canvas);
        }
    }

    fn start_on(&self, preset: Option<Rect>, to_window: Point) {
        let mut session = self.session.borrow_mut();
        let areas = screen_areas::visible_windows().into_iter().chain(screen_areas::monitors());
        session.keep_windows(areas.map(|area| area.translated(to_window)));

        let recent_areas = self.kit.recent_areas.recall().into_iter().map(|area| area.translated(to_window));
        session.keep_recent_areas(recent_areas.collect());
        session.keep_choices(self.kit.last_choices.recall_choices());
        let settings = self.kit.settings.load();

        if settings.detects_elements {
            let finder = self.kit.elements.clone();
            finder.start(self.screen.pixels(), self.screen.bounds().translated(to_window.opposite()));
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

    fn start_on_picture(&self, layers: Vec<Layer>, strip: Option<Rect>, selecting: Selection) {
        let mut session = self.session.borrow_mut();
        session.place_toolbar(|bar| match strip {
            Some(strip) => bar.docked(strip),
            None => bar.at(Box::new(AtTheFloor)),
        });
        session.keep_choices(self.kit.last_choices.recall_choices());
        session.keep_drawings(layers);

        if !self.kit.settings.load().shows_loupe {
            session.turn_off_loupe();
        }

        session.preselect(self.screen.bounds());
        selecting(&mut session);
    }

    fn hand_over(&self, window: HWND, chosen: Ending) -> Option<Handover> {
        let ending = self.exit.settled(chosen)?;
        let exported = self.session.borrow().exported_area(ending)?;
        let stage = self.viewport.get().stage().translated(client_origin(window));
        let at = OnScreen { area: self.on_screen(window, exported), stage };
        let (destination, place) = self.exit.route(&self.kit, ending, at, &|| self.drawings())?;
        self.remember_area(window);

        Some(Handover {
            app_window: self.app_window,
            texts: self.kit.texts(),
            destination,
            image: self.export(ending),
            place,
        })
    }

    fn drawings(&self) -> Drawings {
        let layers = self.session.borrow_mut().finished_drawings();

        Drawings { original: self.screen.image(), layers }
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
        let mut region = self.screen.region(area)?;

        if !ending.shows_drawings() {
            return Ok(region.image());
        }

        self.veil(&mut region, area.origin(), area, &session);
        self.draw_shapes(&mut region, area.origin(), area, session.shapes());

        Ok(region.image())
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

fn bands_of(area: Rect) -> impl Iterator<Item = Rect> {
    (area.top..area.bottom).step_by(ZOOMED_BAND as usize).map(move |top| Rect {
        top,
        bottom: (top + ZOOMED_BAND).min(area.bottom),
        ..area
    })
}

fn repaint(window: HWND, area: Rect) {
    let _ = unsafe { InvalidateRect(Some(window), Some(&win_rect(area)), false) };
}

fn show_as(window: HWND, state: SHOW_WINDOW_CMD) -> Outcome {
    let _ = unsafe { ShowWindow(window, state) };

    Outcome::Handled
}

fn wait_for_the_next_frame() {
    let _ = unsafe { DwmFlush() };
}

fn show(dc: HDC, scene: &Frame, area: Rect) {
    let _ = unsafe { BitBlt(dc, area.left, area.top, area.width(), area.height(), Some(scene.dc()), 0, 0, SRCCOPY) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::texts::PORTUGUESE,
        infrastructure::fonts::{CHROME_FACE, Fonts},
    };

    const PIN_WINDOW: Rect = Rect { left: 500, top: 300, right: 1035, bottom: 658 };
    const PIN_VIEW: Rect = Rect { left: 13, top: 45, right: 522, bottom: 345 };
    const PICTURE: Size = Size { width: 509, height: 300 };

    fn chrome_text() -> ChromeText {
        ChromeText {
            measure: Rc::new(Fonts::new(CHROME_FACE).unwrap()),
            texts: &PORTUGUESE,
        }
    }

    fn over_the_pin() -> (OverPin, EditorLayout) {
        let frame = OverPin {
            window: PIN_WINDOW,
            view: PIN_VIEW,
            zoom: ACTUAL_SIZE,
            top: 0,
        };
        let room = EditorRoom {
            spot: PIN_WINDOW,
            picture: PICTURE,
            scale: Scale::from_dpi(96),
            title_bar: 32,
            toolbar: Bar::new(Scale::from_dpi(96), &chrome_text()),
        };
        let layout = frame.layout(room);

        (frame, layout)
    }

    #[test]
    fn drawing_on_a_pin_opens_right_over_it_and_adds_only_the_toolbar_below_it() {
        let (_, layout) = over_the_pin();
        let picture = layout.viewport.area_on_window(Rect::sized(Point::default(), PICTURE));

        assert_eq!(picture.translated(layout.area.origin()).origin(), Point { x: 513, y: 345 });
        assert_eq!((layout.area.origin(), layout.area.width()), (PIN_WINDOW.origin(), PIN_WINDOW.width()));
        assert_eq!(layout.strip.map(|strip| strip.top), Some(PIN_WINDOW.height()));
        assert_eq!(layout.backdrop, PANEL_PIXEL);
    }

    #[test]
    fn a_narrow_long_capture_opens_in_a_window_that_shows_its_whole_toolbar() {
        for dpi in [96, 120, 144, 192] {
            let scale = Scale::from_dpi(dpi);
            let picture = Size { width: 388, height: 490 };

            let layout = OwnWindow.layout(EditorRoom {
                spot: Rect { left: 0, top: 0, right: 1920, bottom: 1032 },
                picture,
                scale,
                title_bar: scale.px(32),
                toolbar: Bar::new(scale, &chrome_text()),
            });

            let page = Rect::sized(Point::default(), picture);
            let mut session = CaptureSession::new(page, scale, chrome_text().measure, chrome_text());
            session.place_toolbar(|bar| bar.at(Box::new(AtTheFloor)));
            session.look_through(layout.viewport);
            session.preselect(page);
            let panel = session.chrome().and_then(|chrome| chrome.toolbar).unwrap().panel;

            assert_eq!(panel.intersection(layout.viewport.stage()), Some(panel), "{dpi}");
        }
    }

    #[test]
    fn a_pin_drawn_on_comes_back_where_its_editor_was_dragged() {
        let (frame, layout) = over_the_pin();
        let dragged = Point { x: layout.area.left + 40, y: layout.area.top - 25 };
        let stage = layout.viewport.stage().translated(dragged);

        assert_eq!(frame.returning(PIN_WINDOW, stage), PIN_WINDOW.translated(Point { x: 40, y: -25 }));
    }
}
