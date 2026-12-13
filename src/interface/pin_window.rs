use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DwmSetWindowAttribute,
            },
            Gdi::{BeginPaint, BitBlt, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY},
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
            WindowsAndMessaging::{
                CS_DBLCLKS, CS_DROPSHADOW, CreateWindowExW, GetWindowRect, IDC_SIZEALL, LoadCursorW, RegisterClassExW,
                SET_WINDOW_POS_FLAGS, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetCursor,
                SetForegroundWindow, SetWindowPos, ShowWindow, WM_CAPTURECHANGED, WM_KEYDOWN, WM_LBUTTONDBLCLK,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR,
                WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    app_window,
    chrome_painter::{ChromePainter, pin_border},
    messages::{
        client_origin, cursor_position, cursor_resource, held_modifiers, key_from, point_from, wheel_delta,
        whole_notches,
    },
    window_state::{self, Message},
};
use crate::{
    application::{
        pin::{BarPress, HeldCorner, PIN_MENU, Pin, PinAction, PinKind, PinLook},
        ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    },
    domain::{
        geometry::{Point, Rect, Scale},
        image::Image,
        input::{Key, Modifiers},
        texts::texts,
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

const CLASS_NAME: PCWSTR = w!("capta.pin");
const WM_MOUSELEAVE: u32 = 0x02A3;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));
const MOVE_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOZORDER.0 | SWP_NOACTIVATE.0);
const RESIZE_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOZORDER.0 | SWP_NOACTIVATE.0);
const MOVE_AND_RESIZE: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOACTIVATE.0);
const PIN_MENU_ICONS: [Icon; 4] = [icons::COPY, icons::COPY_TEXT, icons::SAVE, icons::CLOSE];

pub struct PinKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub clipboard: Rc<dyn Destination>,
    pub text: Rc<dyn Destination>,
    pub file: Rc<dyn Destination>,
    pub fonts: Rc<Fonts>,
}

pub struct ScreenPins {
    kit: Rc<PinKit>,
    kind: PinKind,
}

impl ScreenPins {
    pub fn new(kit: Rc<PinKit>, kind: PinKind) -> ScreenPins {
        ScreenPins { kit, kind }
    }
}

impl Destination for ScreenPins {
    fn deliver(&self, image: &Image, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        let opened = open(Rc::clone(&self.kit), image, Placement { place, kind: self.kind });

        opened.map(|_| Receipt::Pinned).map_err(|_| DeliveryFailure::NotPinned)
    }
}

struct Placement {
    place: Rect,
    kind: PinKind,
}

pub fn register_class() -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS | CS_DROPSHADOW,
        lpfnWndProc: Some(pin_proc),
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_SIZEALL)? },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

fn open(kit: Rc<PinKit>, image: &Image, placement: Placement) -> Result<()> {
    let Placement { place, kind } = placement;
    let picture = Frame::from_image(image)?;
    let window = create_window(place)?;
    let scale = Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32);
    let words = texts(kit.settings.load().language);
    let look = PinLook {
        kind,
        title: words.pin_titles[kind.index()],
        digit_group: words.digit_group,
    };
    let fitted = Pin::new(picture.size(), look, scale, kit.fonts.clone()).fitted(place.size());
    let work = work_area_around(place);

    let pin = match work {
        Some(work) => fitted.within(work.size()),
        None => fitted,
    };

    let around = pin.window_around(place);
    let area = work.map_or(around, |work| around.moved_inside(work));
    let painter = ChromePainter::new(Rc::clone(&kit.fonts), scale, Theme::Dark);

    let pinned = PinnedCapture {
        kit,
        picture,
        painter,
        pin: RefCell::new(pin),
        grip: Cell::new(None),
        wheel_rest: Cell::new(0),
    };

    window_state::attach(window, pinned);
    round_corners(window);
    color_frame(window, false);

    unsafe {
        let _ = SetWindowPos(window, None, area.left, area.top, area.width(), area.height(), MOVE_AND_RESIZE);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }

    Ok(())
}

fn create_window(area: Rect) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS_NAME,
            w!(""),
            WS_POPUP,
            area.left,
            area.top,
            area.width(),
            area.height(),
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

#[derive(Clone, Copy)]
enum Grip {
    Move { grab: Point },
    Resize { held: HeldCorner, grab: Point },
    Scroll { grab: i32 },
}

struct PinnedCapture {
    kit: Rc<PinKit>,
    picture: Frame,
    painter: ChromePainter,
    pin: RefCell<Pin>,
    grip: Cell<Option<Grip>>,
    wheel_rest: Cell<i32>,
}

unsafe extern "system" fn pin_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    window_state::dispatch::<PinnedCapture>(message, |pinned| pinned.handle(message))
}

impl PinnedCapture {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let window = message.window;

        match message.id {
            WM_PAINT => self.paint(window),
            WM_LBUTTONDOWN => self.press(window, point_from(message.lparam)),
            WM_MOUSEMOVE => self.move_pointer(window, point_from(message.lparam)),
            WM_LBUTTONUP => self.release(),
            WM_CAPTURECHANGED => self.let_go(),
            WM_MOUSELEAVE => self.hover(window, None),
            WM_LBUTTONDBLCLK => self.double_click(window, point_from(message.lparam)),
            WM_MOUSEWHEEL => self.turn_wheel(window, wheel_delta(message.wparam)),
            WM_RBUTTONUP => self.show_menu(window),
            WM_SETCURSOR => self.set_cursor(window),
            WM_KEYDOWN => self.key(window, key_from(message.wparam), held_modifiers()),
            _ => None,
        }
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        let cursor = self.pin.borrow().cursor_at(cursor_position(window));

        if let Ok(loaded) = unsafe { LoadCursorW(None, cursor_resource(cursor)) } {
            unsafe { SetCursor(Some(loaded)) };
        }

        CURSOR_WAS_SET
    }

    fn press(&self, window: HWND, at: Point) -> Option<LRESULT> {
        if self.pin.borrow().is_on_close_button(at) {
            return close(window);
        }

        unsafe { SetCapture(window) };
        self.grip.set(self.grip_at(window, at));

        HANDLED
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
            let held = self.pin.borrow().hold_corner(corner, window_area(window));

            return Some(Grip::Resize { held, grab: on_screen(window, at) });
        }

        let pressed = self.pin.borrow_mut().press_bar(at);
        repaint(window);

        match pressed {
            Some(BarPress::Thumb { grab }) => Some(Grip::Scroll { grab }),
            Some(BarPress::Paged) => None,
            None => Some(Grip::Move { grab: at }),
        }
    }

    fn move_pointer(&self, window: HWND, at: Point) -> Option<LRESULT> {
        match self.grip.get() {
            None => self.hover(window, Some(at)),
            Some(Grip::Move { grab }) => drag(window, at, grab),
            Some(Grip::Resize { held, grab }) => self.resize(window, held, on_screen(window, at), grab),
            Some(Grip::Scroll { grab }) => self.scroll(window, at, grab),
        }
    }

    fn scroll(&self, window: HWND, at: Point, grab: i32) -> Option<LRESULT> {
        if self.pin.borrow_mut().drag_bar(at.y, grab) {
            repaint(window);
        }

        HANDLED
    }

    fn resize(&self, window: HWND, held: HeldCorner, pointer: Point, grab: Point) -> Option<LRESULT> {
        let pull = Point { x: pointer.x - grab.x, y: pointer.y - grab.y };
        let area = self.pin.borrow_mut().resize(held, pull);

        unsafe {
            let _ = SetWindowPos(window, None, area.left, area.top, area.width(), area.height(), MOVE_AND_RESIZE);
            let _ = InvalidateRect(Some(window), None, false);
        }

        HANDLED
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
        if !self.pin.borrow_mut().hover(pointer) {
            return HANDLED;
        }

        let mut leaving = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            ..Default::default()
        };

        unsafe {
            let _ = TrackMouseEvent(&mut leaving);
            let _ = InvalidateRect(Some(window), None, false);
        }

        color_frame(window, pointer.is_some());

        HANDLED
    }

    fn turn_wheel(&self, window: HWND, delta: i32) -> Option<LRESULT> {
        let (steps, rest) = whole_notches(self.wheel_rest.get() + delta);
        self.wheel_rest.set(rest);

        if !self.pin.borrow_mut().turn_wheel(steps, held_modifiers()) {
            return HANDLED;
        }

        let size = self.pin.borrow().window_size();

        unsafe {
            let _ = SetWindowPos(window, None, 0, 0, size.width, size.height, RESIZE_ONLY);
            let _ = InvalidateRect(Some(window), None, false);
        }

        HANDLED
    }

    fn key(&self, window: HWND, key: Key, modifiers: Modifiers) -> Option<LRESULT> {
        match (key, modifiers.is_control, modifiers.is_shift) {
            (Key::Escape, _, _) => close(window),
            (Key::C, true, false) => self.act(window, PinAction::Copy),
            (Key::C, true, true) => self.act(window, PinAction::CopyText),
            (Key::S, true, false) => self.act(window, PinAction::Save),
            _ => None,
        }
    }

    fn show_menu(&self, window: HWND) -> Option<LRESULT> {
        let entries = pin_menu(texts(self.kit.settings.load().language).pin_menu);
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
        let delivery = destination.deliver(&self.picture.image(), window_area(window));
        app_window::announce(self.kit.app_window, &delivery, texts(self.kit.settings.load().language));

        HANDLED
    }

    fn paint(&self, window: HWND) -> Option<LRESULT> {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let pin = self.pin.borrow();
        let size = pin.window_size();

        if let Ok(mut scene) = Frame::blank(size) {
            scene.stretch(&self.picture, pin.shown_part(), pin.view());
            self.painter.paint_pin(&mut scene, &pin.chrome());
            let _ = unsafe { BitBlt(dc, 0, 0, size.width, size.height, Some(scene.dc()), 0, 0, SRCCOPY) };
        }

        let _ = unsafe { EndPaint(window, &paint) };

        HANDLED
    }
}

fn pin_menu(labels: [&str; 4]) -> Vec<Entry> {
    let items = labels.into_iter().zip(PIN_MENU_ICONS).enumerate();

    items.map(|(index, (label, icon))| Entry::command(popup_menu::command_at(index), label, icon)).collect()
}

fn drag(window: HWND, at: Point, grab: Point) -> Option<LRESULT> {
    let area = window_area(window);
    let _ = unsafe { SetWindowPos(window, None, area.left + at.x - grab.x, area.top + at.y - grab.y, 0, 0, MOVE_ONLY) };

    HANDLED
}

fn on_screen(window: HWND, at: Point) -> Point {
    let origin = client_origin(window);

    Point { x: origin.x + at.x, y: origin.y + at.y }
}

pub fn round_corners(window: HWND) {
    let corners = DWMWCP_ROUND;
    let size = size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast(), size) };
}

fn color_frame(window: HWND, is_hovered: bool) {
    let color = pin_border(is_hovered);
    let size = size_of_val(&color) as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR, (&raw const color).cast(), size) };
}

fn repaint(window: HWND) {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

fn close(window: HWND) -> Option<LRESULT> {
    window_state::close(window);

    HANDLED
}

fn window_area(window: HWND) -> Rect {
    let mut area = RECT::default();
    let _ = unsafe { GetWindowRect(window, &mut area) };

    from_win_rect(area)
}
