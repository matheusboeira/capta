use std::cell::{Cell, RefCell};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::IsWindowEnabled,
            WindowsAndMessaging::{
                CS_DBLCLKS, DestroyWindow, GW_OWNER, GetWindow, KillTimer, MSG, PEEK_MESSAGE_REMOVE_TYPE, PM_NOREMOVE,
                PM_REMOVE, PeekMessageW, SW_HIDE, SW_PARENTOPENING, SW_SHOWNOACTIVATE, SendMessageW,
                SetForegroundWindow, SetTimer, ShowWindow, WM_APP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MOUSEHWHEEL,
                WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETCURSOR, WM_SHOWWINDOW,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    chrome_painter::ChromePainter,
    floating_window::{
        Surface, create_layered_window_of, create_unreachable_window_of, let_the_mouse_through, present, present_faded,
        register, take_the_mouse,
    },
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, client_origin, packed, point_from, show_cursor},
    window_state::{self, Message},
};
use crate::{
    application::pill::PillButtons,
    domain::{
        geometry::{Point, Rect},
        input::Cursor,
    },
    infrastructure::{frame::Frame, theme::animations_are_on, window_frame::show_layered_at},
};

pub const PILL_HOVERED: u32 = WM_APP + 11;
pub const REVEAL_TIMER: usize = 12;
pub const AWAY_TIMER: usize = 13;
pub const FADE_TIMER: usize = 14;

const PILL_CLASS: PCWSTR = w!("capta.pin.buttons");
const REVEAL_MS: u32 = 120;
const AWAY_MS: u32 = 280;
const FADE_MS: u32 = 15;
const FADE_STEP: u8 = 32;
const WHOLE: u8 = u8::MAX;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Through,
    Pressed,
}

pub struct PinPill {
    pin: HWND,
    shade: Option<HWND>,
    buttons: Option<HWND>,
    words: Option<HWND>,
    look: RefCell<Option<PillButtons>>,
    opacity: Cell<u8>,
    is_coming: Cell<bool>,
    is_leaving: Cell<bool>,
}

pub fn register_class() -> Result<()> {
    register(PILL_CLASS, Some(pill_proc), CS_DBLCLKS)
}

unsafe extern "system" fn pill_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    hand_to_the_pin(message).unwrap_or_else(|| window_state::default_handling(message))
}

fn hand_to_the_pin(message: Message) -> Option<LRESULT> {
    let Message { window, id, lparam, .. } = message;
    let pin = unsafe { GetWindow(window, GW_OWNER) }.ok()?;
    let on_the_pin = || packed(on_the_pin(pin, window, point_from(lparam)));

    if id == WM_SHOWWINDOW && lparam.0 as u32 == SW_PARENTOPENING.0 {
        return HANDLED;
    }

    if is_held_by_a_dialog(pin) && !matches!(id, WM_MOUSELEAVE | WM_SETCURSOR) {
        return None;
    }

    match id {
        WM_MOUSEMOVE => {
            let _ = ask_for_leave_notice(window);
            tell(pin, Message { id: PILL_HOVERED, lparam: on_the_pin(), ..message })
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let _ = unsafe { SetForegroundWindow(pin) };
            tell(pin, Message { lparam: on_the_pin(), ..message })
        }
        WM_MOUSELEAVE | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => tell(pin, message),
        WM_SETCURSOR => {
            show_cursor(Cursor::Arrow);
            CURSOR_WAS_SET
        }
        _ => None,
    }
}

fn is_held_by_a_dialog(pin: HWND) -> bool {
    !unsafe { IsWindowEnabled(pin) }.as_bool()
}

fn on_the_pin(pin: HWND, pill: HWND, at: Point) -> Point {
    at.translated(client_origin(pill)).translated(client_origin(pin).opposite())
}

fn tell(pin: HWND, message: Message) -> Option<LRESULT> {
    unsafe { SendMessageW(pin, message.id, Some(message.wparam), Some(message.lparam)) };

    HANDLED
}

impl PinPill {
    pub fn of(pin: HWND) -> PinPill {
        PinPill {
            pin,
            shade: create_unreachable_window_of(pin, PILL_CLASS).ok(),
            buttons: create_layered_window_of(pin, PILL_CLASS).ok(),
            words: create_unreachable_window_of(pin, PILL_CLASS).ok(),
            look: RefCell::new(None),
            opacity: Cell::new(0),
            is_coming: Cell::new(false),
            is_leaving: Cell::new(false),
        }
    }

    pub fn come_soon(&self) {
        if !self.is_coming.replace(true) {
            self.ring(REVEAL_TIMER, REVEAL_MS);
        }
    }

    pub fn stay(&self) {
        self.silence(AWAY_TIMER);
    }

    pub fn leave_soon(&self) {
        self.is_coming.set(false);
        self.silence(REVEAL_TIMER);
        self.ring(AWAY_TIMER, AWAY_MS);
    }

    pub fn show(&self, look: PillButtons, painter: &ChromePainter) {
        self.look.replace(Some(look));
        self.is_coming.set(false);
        self.is_leaving.set(false);
        self.silence(REVEAL_TIMER);
        self.fade(painter);
    }

    pub fn leave(&self) {
        self.silence(AWAY_TIMER);
        self.is_leaving.set(true);
        self.ring(FADE_TIMER, FADE_MS);
    }

    pub fn vanish(&self) {
        [REVEAL_TIMER, AWAY_TIMER].into_iter().for_each(|timer| self.silence(timer));
        self.is_coming.set(false);
        self.put_away();
    }

    pub fn fade(&self, painter: &ChromePainter) {
        let step = [WHOLE, FADE_STEP][usize::from(animations_are_on())];
        let opacity = self.opacity.get();
        let faded = [opacity.saturating_add(step), opacity.saturating_sub(step)][usize::from(self.is_leaving.get())];
        self.opacity.set(faded);

        if faded == 0 {
            self.put_away();
            return;
        }

        self.present_the_buttons(painter);

        match faded {
            WHOLE => self.silence(FADE_TIMER),
            _ => self.ring(FADE_TIMER, FADE_MS),
        }
    }

    pub fn say(&self, (words, reach): (Surface, Reach), paint: impl FnOnce(&mut Frame)) {
        if let Some(window) = self.words {
            match reach {
                Reach::Through => let_the_mouse_through(window),
                Reach::Pressed => take_the_mouse(window),
            }

            let _ = present(window, self.on_the_screen(words), paint);
            let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        }
    }

    pub fn hush(&self) {
        hide(self.words);
    }

    pub fn forget_a_press_on(&self, button: Rect) {
        for id in [WM_LBUTTONDOWN, WM_LBUTTONDBLCLK] {
            if self.waiting_press(id, PM_NOREMOVE).is_some_and(|at| button.contains(at)) {
                self.waiting_press(id, PM_REMOVE);
            }
        }
    }

    fn waiting_press(&self, id: u32, taking: PEEK_MESSAGE_REMOVE_TYPE) -> Option<Point> {
        let window = self.buttons?;
        let mut press = MSG::default();
        let is_waiting = unsafe { PeekMessageW(&mut press, Some(window), id, id, taking) }.as_bool();

        is_waiting.then(|| on_the_pin(self.pin, window, point_from(press.lParam)))
    }

    fn put_away(&self) {
        self.silence(FADE_TIMER);
        self.look.replace(None);
        self.opacity.set(0);
        [self.shade, self.buttons].into_iter().for_each(hide);
    }

    fn present_the_buttons(&self, painter: &ChromePainter) {
        let look = self.look.borrow();

        let (Some(shade), Some(buttons), Some(look)) = (self.shade, self.buttons, look.as_ref()) else {
            return;
        };

        let opacity = self.opacity.get();
        let surface = self.on_the_screen(painter.pill_surface(look.panel));

        if let Ok((shadow, corner)) = painter.shade_of(surface.area, surface.radius) {
            let _ = show_layered_at(shade, &shadow, corner, opacity);
        }

        let _ = present_faded(buttons, surface, opacity, |scene| painter.paint_pill(scene, look));

        for window in [shade, buttons] {
            let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        }
    }

    fn on_the_screen(&self, surface: Surface) -> Surface {
        Surface {
            area: surface.area.translated(client_origin(self.pin)),
            ..surface
        }
    }

    fn ring(&self, timer: usize, after: u32) {
        unsafe { SetTimer(Some(self.pin), timer, after, None) };
    }

    fn silence(&self, timer: usize) {
        let _ = unsafe { KillTimer(Some(self.pin), timer) };
    }
}

impl Drop for PinPill {
    fn drop(&mut self) {
        self.vanish();

        for window in [self.shade, self.buttons, self.words].into_iter().flatten() {
            let _ = unsafe { DestroyWindow(window) };
        }
    }
}

fn hide(window: Option<HWND>) {
    if let Some(window) = window {
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
    }
}
