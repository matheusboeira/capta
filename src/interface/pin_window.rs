use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT},
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                HTCAPTION, LoadCursorW, PostMessageW, SHOW_WINDOW_CMD, SIZE_MINIMIZED, SW_MAXIMIZE, SW_MINIMIZE,
                SW_RESTORE, SetCursor, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CLOSE,
                WM_DRAWITEM, WM_ENTERIDLE, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MEASUREITEM,
                WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE,
            },
        },
    },
    core::Result,
};

use super::{
    app_window,
    chrome_painter::ChromePainter,
    editor_window,
    messages::{
        WM_MOUSELEAVE, ask_for_leave_notice, client_origin, cursor_position, cursor_resource, held_modifiers,
        is_held_down, is_modifier_key, key_from, low_word, point_from, wheel_delta, whole_notches,
    },
    overlay::{self, Editing},
    picture_scene::{PictureScene, WINDOW_BACKDROP, part_of, show},
    window_state::{self, Message},
};
use crate::{
    application::{
        caption::CaptionAction,
        pin::{BarPress, HeldCorner, PIN_MENU, Pin, PinAction, PinKind, PinLook},
        ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
        session::{CaptureSession, Ending},
    },
    domain::{
        geometry::{Point, Rect},
        image::Image,
        input::{Key, Modifiers},
        layers::Layer,
        texts::{Texts, texts},
    },
    infrastructure::{
        fonts::Fonts,
        frame::Frame,
        gdi::from_win_rect,
        icons::{self, Icon},
        popup_menu::{self, Entry},
        screen_areas::work_area_around,
        theme::Theme,
    },
};

const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));
const PENCIL_PRESSED: u32 = WM_APP + 2;
const PIN_MENU_ICONS: [Icon; 4] = [icons::COPY, icons::COPY_TEXT, icons::SAVE, icons::CLOSE];

pub struct PinKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub clipboard: Rc<dyn Destination>,
    pub text: Rc<dyn Destination>,
    pub file: Rc<dyn Destination>,
    pub fonts: Rc<Fonts>,
}

impl PinKit {
    pub fn look_of(&self, kind: PinKind) -> PinLook {
        PinLook { kind, words: self.words() }
    }

    fn words(&self) -> &'static Texts {
        texts(self.settings.load().language)
    }
}

pub struct PinnedPicture {
    pub original: Frame,
    pub layers: Vec<Layer>,
    pub drawn: Option<Frame>,
}

impl PinnedPicture {
    pub fn without_drawings(original: Frame) -> PinnedPicture {
        PinnedPicture { original, layers: Vec::new(), drawn: None }
    }

    fn shown(&self) -> &Frame {
        self.drawn.as_ref().unwrap_or(&self.original)
    }
}

type Arrange = fn(Pin, Rect) -> Pin;

pub struct ScreenPins {
    kit: Rc<PinKit>,
    arrange: Arrange,
    once_open: fn(HWND),
}

impl ScreenPins {
    pub fn new(kit: Rc<PinKit>) -> ScreenPins {
        ScreenPins { kit, arrange: over_place, once_open: |_| {} }
    }

    pub fn open_to_draw(kit: Rc<PinKit>) -> ScreenPins {
        ScreenPins { once_open: press_the_pencil, ..ScreenPins::new(kit) }
    }

    pub fn previews(kit: Rc<PinKit>) -> ScreenPins {
        ScreenPins { arrange: Pin::previewed_in, ..ScreenPins::new(kit) }
    }

    fn open(&self, image: &Image, place: Rect) -> Result<()> {
        let picture = Frame::from_image(image)?;
        let look = self.kit.look_of(PinKind::Capture);
        let window = editor_window::create(place, look.title())?;
        let pin = Pin::new(picture.size(), look, editor_window::scale_of(window), self.kit.fonts.clone());
        let pin = (self.arrange)(pin, place);
        show_in(window, Rc::clone(&self.kit), pin, PinnedPicture::without_drawings(picture));
        (self.once_open)(window);

        Ok(())
    }
}

impl Destination for ScreenPins {
    fn deliver(&self, image: &Image, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        self.open(image, place).map(|_| Receipt::Pinned).map_err(|_| DeliveryFailure::NotPinned)
    }
}

pub fn over_place(pin: Pin, place: Rect) -> Pin {
    pin.over(place, work_area_around(place).unwrap_or(place))
}

pub fn show_in(window: HWND, kit: Rc<PinKit>, mut pin: Pin, picture: PinnedPicture) {
    let area = pin.window();
    pin.settle(editor_window::size_when_placed(window, area), editor_window::state_of(window));
    pin.light(true);

    let pinned = PinnedCapture {
        painter: ChromePainter::new(Rc::clone(&kit.fonts), pin.scale(), Theme::Dark),
        kit,
        picture,
        pin: RefCell::new(pin),
        grip: Cell::new(None),
        wheel_rest: Cell::new(0),
    };

    window_state::become_window_of(window, pinned, pin_proc);
    editor_window::stay_on_top(window);
    editor_window::show_at(window, area);
}

#[derive(Clone, Copy)]
enum Grip {
    Move { grab: Point },
    Resize { held: HeldCorner, grab: Point },
    Scroll { grab: i32 },
}

struct PinnedCapture {
    kit: Rc<PinKit>,
    picture: PinnedPicture,
    painter: ChromePainter,
    pin: RefCell<Pin>,
    grip: Cell<Option<Grip>>,
    wheel_rest: Cell<i32>,
}

unsafe extern "system" fn pin_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    if id == PENCIL_PRESSED {
        start_drawing(window);
        return LRESULT(0);
    }

    editor_window::handle_frame(message)
        .unwrap_or_else(|| window_state::dispatch::<PinnedCapture>(message, |pinned| pinned.handle(message)))
}

fn start_drawing(window: HWND) {
    let app_window = window_state::state_of::<PinnedCapture>(window).map(|pinned| pinned.kit.app_window);

    let Some(capture_kit) = app_window.and_then(app_window::capture_kit) else {
        return;
    };

    let Some(PinnedCapture { kit, picture, pin, .. }) = window_state::detach(window) else {
        return;
    };

    let mut pin = pin.into_inner();
    let toolbar = overlay::toolbar_width(&capture_kit, pin.scale());
    let area = pin.window_for_drawing(editor_window::standing_of(window), toolbar);
    overlay::draw_in(window, capture_kit, picture.original, drawing_on(pin, area, kit, picture.layers));
}

fn drawing_on(mut pin: Pin, area: Rect, kit: Rc<PinKit>, layers: Vec<Layer>) -> Editing {
    Editing {
        kit: Rc::clone(&kit),
        area,
        bar: pin.bar_for_drawing(),
        room: Box::new(pin.room_for_drawing()),
        viewport: pin.viewport(),
        layers,
        selecting: CaptureSession::draw_on_a_pin,
        stays_open_after: |ending| matches!(ending, Ending::Copy | Ending::CopyText | Ending::Save),
        pinning: Box::new(move |window, picture, viewport| {
            pin.come_back_from(viewport);
            pin.window_for_viewing(editor_window::standing_of(window));
            show_in(window, kit, pin, picture);
        }),
    }
}

impl PinnedCapture {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let Message { window, id, wparam, lparam } = message;

        match id {
            WM_PAINT => self.paint(window),
            WM_LBUTTONDOWN => self.press(window, point_from(lparam)),
            WM_LBUTTONDBLCLK if self.is_warning() => HANDLED,
            WM_LBUTTONDBLCLK => self.double_click(window, point_from(lparam)),
            WM_MOUSEMOVE => self.move_pointer(window, point_from(lparam)),
            WM_LBUTTONUP => self.release(),
            WM_CAPTURECHANGED => self.let_go(),
            WM_MOUSELEAVE => self.hover(window, None),
            WM_MOUSEWHEEL => self.turn_wheel(window, wheel_delta(wparam)),
            WM_RBUTTONUP => self.show_menu(window),
            WM_MEASUREITEM => popup_menu::measure(lparam),
            WM_DRAWITEM => popup_menu::draw(lparam),
            WM_ENTERIDLE => popup_menu::frame_open_menus(),
            WM_SETCURSOR => self.set_cursor(window),
            WM_KEYDOWN if is_modifier_key(wparam) => None,
            WM_KEYDOWN if self.is_warning() && is_held_down(lparam) => HANDLED,
            WM_KEYDOWN => self.key(window, key_from(wparam), held_modifiers()),
            WM_ACTIVATE => self.light(window, low_word(wparam.0) != WA_INACTIVE),
            WM_SIZE => self.resize(window, wparam),
            WM_NCHITTEST => self.hit_test(window, lparam),
            WM_CLOSE => self.warn_before_closing(window),
            _ => None,
        }
    }

    fn is_warning(&self) -> bool {
        self.pin.borrow().notice().is_some()
    }

    fn warn_before_closing(&self, window: HWND) -> Option<LRESULT> {
        if !self.pin.borrow_mut().warn_of(self.picture.layers.len()) {
            return None;
        }

        editor_window::bring_forward(window);

        repaint(window)
    }

    fn withdraw_the_warning(&self, window: HWND) {
        if self.pin.borrow_mut().withdraw_the_warning() {
            repaint(window);
        }
    }

    fn light(&self, window: HWND, is_active: bool) -> Option<LRESULT> {
        self.pin.borrow_mut().light(is_active);
        repaint(window);

        None
    }

    fn resize(&self, window: HWND, wparam: WPARAM) -> Option<LRESULT> {
        if wparam.0 as u32 == SIZE_MINIMIZED {
            return self.hover(window, None);
        }

        let state = editor_window::state_of(window);

        if self.pin.borrow().starts_drawing_as(state) {
            ask_to_draw(window);
        }

        self.pin.borrow_mut().settle(editor_window::size_of_client(window), state);

        repaint(window)
    }

    fn hit_test(&self, window: HWND, lparam: LPARAM) -> Option<LRESULT> {
        let at = point_from(lparam).translated(client_origin(window).opposite());

        self.pin.borrow().moves_natively_at(at).then_some(LRESULT(HTCAPTION as isize))
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        let cursor = self.pin.borrow().cursor_at(cursor_position(window));

        if let Ok(loaded) = unsafe { LoadCursorW(None, cursor_resource(cursor)) } {
            unsafe { SetCursor(Some(loaded)) };
        }

        CURSOR_WAS_SET
    }

    fn press(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let action = self.pin.borrow().action_at(at);

        if action != Some(CaptionAction::Close) {
            self.withdraw_the_warning(window);
        }

        if let Some(action) = action {
            return self.press_caption(window, action);
        }

        unsafe { SetCapture(window) };
        self.grip.set(self.grip_at(window, at));

        HANDLED
    }

    fn press_caption(&self, window: HWND, action: CaptionAction) -> Option<LRESULT> {
        match action {
            CaptionAction::ZoomOut => self.zoom(window, |pin| pin.zoom_by(-1)),
            CaptionAction::ActualSize | CaptionAction::Fit => self.zoom(window, Pin::zoom_to_actual_size),
            CaptionAction::ZoomIn => self.zoom(window, |pin| pin.zoom_by(1)),
            CaptionAction::Draw => ask_to_draw(window),
            CaptionAction::Minimize => show_as(window, SW_MINIMIZE),
            CaptionAction::Maximize => show_as(window, SW_MAXIMIZE),
            CaptionAction::Restore => show_as(window, SW_RESTORE),
            CaptionAction::Close => close(window),
        }
    }

    fn double_click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        if self.pin.borrow().closes_on_double_click(at) {
            return close(window);
        }

        self.press(window, at)
    }

    fn grip_at(&self, window: HWND, at: Point) -> Option<Grip> {
        let corner = self.pin.borrow().corner_at(at);

        if let Some(corner) = corner {
            let held = self.pin.borrow().hold_corner(corner, editor_window::standing_of(window));

            return Some(Grip::Resize { held, grab: on_screen(window, at) });
        }

        let pressed = self.pin.borrow_mut().press_scroll_bar(at);
        repaint(window);

        match pressed {
            Some(BarPress::Thumb { grab }) => Some(Grip::Scroll { grab }),
            Some(BarPress::Paged) => None,
            None => self.pin.borrow().is_held_by_the_picture_at(at).then_some(Grip::Move { grab: at }),
        }
    }

    fn move_pointer(&self, window: HWND, at: Point) -> Option<LRESULT> {
        match self.grip.get() {
            None => self.hover(window, Some(at)),
            Some(Grip::Move { grab }) => drag(window, at, grab),
            Some(Grip::Resize { held, grab }) => self.pull_corner(window, held, on_screen(window, at), grab),
            Some(Grip::Scroll { grab }) => self.scroll(window, at, grab),
        }
    }

    fn scroll(&self, window: HWND, at: Point, grab: i32) -> Option<LRESULT> {
        self.pin.borrow_mut().drag_scroll_bar(at.y, grab);

        repaint(window)
    }

    fn pull_corner(&self, window: HWND, held: HeldCorner, pointer: Point, grab: Point) -> Option<LRESULT> {
        let work = editor_window::standing_of(window).work;
        let area = self.pin.borrow_mut().resize(held, pointer.translated(grab.opposite()), work);
        editor_window::place(window, area);

        repaint(window)
    }

    fn release(&self) -> Option<LRESULT> {
        let _ = unsafe { ReleaseCapture() };

        self.let_go()
    }

    fn let_go(&self) -> Option<LRESULT> {
        self.grip.set(None);

        HANDLED
    }

    fn hover(&self, window: HWND, pointer: Option<Point>) -> Option<LRESULT> {
        if pointer.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        if self.pin.borrow_mut().hover(pointer) {
            repaint(window);
        }

        HANDLED
    }

    fn turn_wheel(&self, window: HWND, delta: i32) -> Option<LRESULT> {
        let (steps, rest) = whole_notches(self.wheel_rest.get() + delta);
        self.wheel_rest.set(rest);

        self.zoom(window, |pin| pin.turn_wheel(steps, held_modifiers()))
    }

    fn zoom(&self, window: HWND, change: impl FnOnce(&mut Pin)) -> Option<LRESULT> {
        change(&mut self.pin.borrow_mut());
        let area = self.pin.borrow_mut().window_for_viewing(editor_window::standing_of(window));
        editor_window::place(window, area);

        repaint(window)
    }

    fn key(&self, window: HWND, key: Key, modifiers: Modifiers) -> Option<LRESULT> {
        if key == Key::Escape {
            return close(window);
        }

        self.withdraw_the_warning(window);

        match (key, modifiers.is_control, modifiers.is_shift) {
            (Key::C, true, false) => self.act(window, PinAction::Copy),
            (Key::C, true, true) => self.act(window, PinAction::CopyText),
            (Key::S, true, false) => self.act(window, PinAction::Save),
            _ => None,
        }
    }

    fn show_menu(&self, window: HWND) -> Option<LRESULT> {
        self.withdraw_the_warning(window);
        let entries = pin_menu(self.kit.words().pin_menu);
        let closing = PIN_MENU.iter().position(|action| *action == PinAction::Close).unwrap_or(entries.len());
        let (acting, leaving) = entries.split_at(closing);
        let picked = popup_menu::show(window, &[acting, leaving]).ok().and_then(popup_menu::index_of);
        let action = picked.and_then(|index| PIN_MENU.get(index).copied());

        action.and_then(|action| self.act(window, action)).or(HANDLED)
    }

    fn act(&self, window: HWND, action: PinAction) -> Option<LRESULT> {
        match action {
            PinAction::Copy => self.deliver_to(window, self.kit.clipboard.as_ref()),
            PinAction::CopyText => self.deliver_to(window, self.kit.text.as_ref()),
            PinAction::Save => self.deliver_to(window, self.kit.file.as_ref()),
            PinAction::Close => close(window),
        }
    }

    fn deliver_to(&self, window: HWND, destination: &dyn Destination) -> Option<LRESULT> {
        let delivery = destination.deliver(&self.picture.shown().image(), editor_window::area_of(window));
        app_window::announce(self.kit.app_window, &delivery, self.kit.words());

        HANDLED
    }

    fn paint(&self, window: HWND) -> Option<LRESULT> {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let dirty = from_win_rect(paint.rcPaint);

        if let Ok(scene) = self.compose(dirty) {
            show(dc, &scene, dirty);
        }

        let _ = unsafe { EndPaint(window, &paint) };

        HANDLED
    }

    fn compose(&self, dirty: Rect) -> Result<Frame> {
        let (pin, picture) = (self.pin.borrow(), self.picture.shown());

        let under = PictureScene {
            viewport: pin.viewport(),
            picture: picture.bounds(),
            backdrop: WINDOW_BACKDROP,
        };

        let mut scene = under.compose(dirty, |area| part_of(picture, area))?;

        for bar in pin.scroll_bars() {
            self.painter.paint_scroll_bar(&mut scene, dirty.origin(), bar);
        }

        self.painter.paint_window_bar(&mut scene, dirty.origin(), &pin.title_bar());

        if let Some(notice) = pin.notice() {
            self.painter.paint_notice(&mut scene, dirty.origin(), notice);
        }

        Ok(scene)
    }
}

fn pin_menu(labels: [&str; 4]) -> Vec<Entry> {
    let items = labels.into_iter().zip(PIN_MENU_ICONS).enumerate();

    items.map(|(index, (label, icon))| Entry::command(popup_menu::command_at(index), label, icon)).collect()
}

fn ask_to_draw(window: HWND) -> Option<LRESULT> {
    press_the_pencil(window);

    HANDLED
}

fn press_the_pencil(window: HWND) {
    let _ = unsafe { PostMessageW(Some(window), PENCIL_PRESSED, WPARAM(0), LPARAM(0)) };
}

fn show_as(window: HWND, state: SHOW_WINDOW_CMD) -> Option<LRESULT> {
    let _ = unsafe { ShowWindow(window, state) };

    HANDLED
}

fn drag(window: HWND, at: Point, grab: Point) -> Option<LRESULT> {
    let moved = at.translated(grab.opposite());
    editor_window::place(window, editor_window::area_of(window).translated(moved));

    HANDLED
}

fn on_screen(window: HWND, at: Point) -> Point {
    client_origin(window).translated(at)
}

fn repaint(window: HWND) -> Option<LRESULT> {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };

    HANDLED
}

fn close(window: HWND) -> Option<LRESULT> {
    window_state::close(window);

    HANDLED
}
