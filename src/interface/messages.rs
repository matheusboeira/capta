use std::cell::Cell;

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::{ClientToScreen, ScreenToClient},
        UI::{
            Input::KeyboardAndMouse::{
                GetDoubleClickTime, GetKeyState, MAPVK_VK_TO_CHAR, MapVirtualKeyW, TME_LEAVE, TME_NONCLIENT,
                TRACKMOUSEEVENT, TRACKMOUSEEVENT_FLAGS, TrackMouseEvent, VIRTUAL_KEY, VK_A, VK_B, VK_C, VK_CONTROL,
                VK_D, VK_DELETE, VK_DOWN, VK_E, VK_END, VK_ESCAPE, VK_F, VK_G, VK_HOME, VK_J, VK_K, VK_L, VK_LEFT,
                VK_M, VK_MENU, VK_N, VK_P, VK_R, VK_RETURN, VK_RIGHT, VK_S, VK_SHIFT, VK_SPACE, VK_T, VK_TAB, VK_U,
                VK_UP, VK_V, VK_X, VK_Y, VK_Z,
            },
            WindowsAndMessaging::{
                GetCursorPos, GetMessageTime, GetSystemMetrics, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_IBEAM, IDC_SIZEALL,
                IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW, SM_CXDOUBLECLK, SetCursor,
            },
        },
    },
    core::{PCWSTR, Result},
};

use crate::domain::{
    geometry::Point,
    input::{Cursor, Key, Modifiers},
};

pub const WM_MOUSELEAVE: u32 = 0x02A3;

const WAS_ALREADY_DOWN: isize = 1 << 30;
const ACCIDENTAL_SECOND_CLICK_MS: i32 = 200;
const DEAD_KEY_BIT: u32 = 1 << 31;
const LOW_WORD: usize = 0xFFFF;
const HIGH_WORD_SHIFT: usize = 16;
const POINTER_SHIFT: usize = 0x0004;
const POINTER_CONTROL: usize = 0x0008;
const WHEEL_NOTCH: i32 = 120;
const THEME_CHANGE: &str = "ImmersiveColorSet";

#[derive(Default)]
pub struct LastPress {
    time: Cell<i32>,
}

impl LastPress {
    pub fn note(&self) {
        self.time.set(unsafe { GetMessageTime() });
    }

    pub fn is_close_behind(&self) -> bool {
        is_accidental_second_click(self.time.get(), unsafe { GetMessageTime() })
    }
}

#[derive(Default)]
pub struct LastDoublePress {
    made: Cell<Option<(i32, Point)>>,
}

impl LastDoublePress {
    pub fn note(&self, at: Point) {
        self.made.set(Some((unsafe { GetMessageTime() }, at)));
    }

    pub fn is_followed_at(&self, at: Point) -> bool {
        let now = unsafe { GetMessageTime() };
        let (time, reach) = unsafe { (GetDoubleClickTime() as i32, GetSystemMetrics(SM_CXDOUBLECLK)) };

        self.made.get().is_some_and(|made| is_one_more_click(made, (now, at), (time, reach)))
    }
}

fn is_one_more_click(first: (i32, Point), second: (i32, Point), (time, reach): (i32, i32)) -> bool {
    let away = second.1.translated(first.1.opposite());

    second.0.wrapping_sub(first.0) <= time && away.x.abs().max(away.y.abs()) <= reach
}

fn is_accidental_second_click(first: i32, second: i32) -> bool {
    second.wrapping_sub(first) < ACCIDENTAL_SECOND_CLICK_MS
}

pub fn is_held_down(lparam: LPARAM) -> bool {
    lparam.0 & WAS_ALREADY_DOWN != 0
}

pub fn low_word(value: usize) -> u32 {
    (value & LOW_WORD) as u32
}

pub fn point_from(lparam: LPARAM) -> Point {
    let packed = lparam.0 as usize;

    Point {
        x: (packed & LOW_WORD) as i16 as i32,
        y: ((packed >> HIGH_WORD_SHIFT) & LOW_WORD) as i16 as i32,
    }
}

pub fn packed(at: Point) -> LPARAM {
    LPARAM(((at.y as u16 as usize) << HIGH_WORD_SHIFT | at.x as u16 as usize) as isize)
}

pub fn is_theme_change(lparam: LPARAM) -> bool {
    let area = PCWSTR(lparam.0 as *const u16);

    if area.is_null() {
        return false;
    }

    unsafe { area.to_string() }.is_ok_and(|area| area == THEME_CHANGE)
}

pub fn wheel_delta(wparam: WPARAM) -> i32 {
    i32::from(((wparam.0 >> HIGH_WORD_SHIFT) & LOW_WORD) as i16)
}

pub fn whole_notches(delta: i32) -> (i32, i32) {
    (delta / WHEEL_NOTCH, delta % WHEEL_NOTCH)
}

pub fn key_from(wparam: WPARAM) -> Key {
    match VIRTUAL_KEY(wparam.0 as u16) {
        VK_ESCAPE => Key::Escape,
        VK_RETURN => Key::Enter,
        VK_DELETE => Key::Delete,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_A => Key::A,
        VK_B => Key::B,
        VK_V => Key::V,
        VK_G => Key::G,
        VK_E => Key::E,
        VK_L => Key::L,
        VK_M => Key::M,
        VK_N => Key::N,
        VK_P => Key::P,
        VK_R => Key::R,
        VK_T => Key::T,
        VK_U => Key::U,
        VK_X => Key::X,
        VK_C => Key::C,
        VK_F => Key::F,
        VK_S => Key::S,
        VK_Y => Key::Y,
        VK_Z => Key::Z,
        VK_D => Key::D,
        VK_J => Key::J,
        VK_K => Key::K,
        VK_TAB => Key::Tab,
        VK_SPACE => Key::Space,
        other => key_by_character(other),
    }
}

fn key_by_character(key: VIRTUAL_KEY) -> Key {
    let character = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_CHAR) } & !DEAD_KEY_BIT;

    match char::from_u32(character) {
        Some('[') => Key::OpenBracket,
        Some(']') => Key::CloseBracket,
        Some(',') => Key::Comma,
        Some('.') => Key::Period,
        _ => Key::Other,
    }
}

pub fn is_modifier_key(wparam: WPARAM) -> bool {
    [VK_CONTROL, VK_SHIFT].contains(&VIRTUAL_KEY(wparam.0 as u16))
}

pub fn pointer_modifiers(wparam: WPARAM) -> Modifiers {
    Modifiers {
        is_control: wparam.0 & POINTER_CONTROL != 0,
        is_shift: wparam.0 & POINTER_SHIFT != 0,
    }
}

pub fn held_modifiers() -> Modifiers {
    modifiers_among(is_held)
}

fn modifiers_among(is_held: impl Fn(VIRTUAL_KEY) -> bool) -> Modifiers {
    Modifiers {
        is_control: is_held(VK_CONTROL) && !is_held(VK_MENU),
        is_shift: is_held(VK_SHIFT),
    }
}

pub fn is_alt_key(wparam: WPARAM) -> bool {
    VIRTUAL_KEY(wparam.0 as u16) == VK_MENU
}

pub fn is_alt_held() -> bool {
    is_held(VK_MENU)
}

fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0.into()) < 0 }
}

pub fn ask_for_leave_notice(window: HWND) -> Result<()> {
    track_leaving(window, TME_LEAVE)
}

pub fn ask_for_leave_notice_from_the_frame(window: HWND) -> Result<()> {
    track_leaving(window, TME_LEAVE | TME_NONCLIENT)
}

fn track_leaving(window: HWND, flags: TRACKMOUSEEVENT_FLAGS) -> Result<()> {
    let mut tracking = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: flags,
        hwndTrack: window,
        ..Default::default()
    };

    unsafe { TrackMouseEvent(&mut tracking) }
}

pub fn client_origin(window: HWND) -> Point {
    let mut origin = POINT::default();
    let _ = unsafe { ClientToScreen(window, &mut origin) };

    Point { x: origin.x, y: origin.y }
}

pub fn cursor_position(window: HWND) -> Point {
    let mut point = POINT::default();

    unsafe {
        let _ = GetCursorPos(&mut point);
        let _ = ScreenToClient(window, &mut point);
    }

    Point { x: point.x, y: point.y }
}

pub fn show_cursor(cursor: Cursor) {
    if let Ok(loaded) = unsafe { LoadCursorW(None, cursor_resource(cursor)) } {
        unsafe { SetCursor(Some(loaded)) };
    }
}

fn cursor_resource(cursor: Cursor) -> PCWSTR {
    match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Crosshair => IDC_CROSS,
        Cursor::TextBeam => IDC_IBEAM,
        Cursor::Move => IDC_SIZEALL,
        Cursor::ResizeHorizontal => IDC_SIZEWE,
        Cursor::ResizeVertical => IDC_SIZENS,
        Cursor::ResizeDiagonal => IDC_SIZENWSE,
        Cursor::ResizeAntiDiagonal => IDC_SIZENESW,
        Cursor::Hand => IDC_HAND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_left_and_above_the_window_come_out_negative() {
        let packed = LPARAM(((-5i16 as u16 as isize) << 16) | (-3i16 as u16 as isize));

        assert_eq!(point_from(packed), Point { x: -3, y: -5 });
    }

    #[test]
    fn only_a_second_click_quicker_than_a_person_reading_is_taken_for_an_accident() {
        assert!(is_accidental_second_click(1_000, 1_150));
        assert!(!is_accidental_second_click(1_000, 1_250));
        assert!(is_accidental_second_click(i32::MAX - 50, i32::MIN + 50));
    }

    #[test]
    fn one_more_click_counts_only_soon_after_the_double_one_and_in_its_place() {
        let made = (1_000, Point { x: 50, y: 50 });
        let follows = |time: i32, x: i32| is_one_more_click(made, (time, Point { x, y: 50 }), (500, 4));

        assert!(follows(1_400, 50) && follows(1_500, 46));
        assert!(!follows(1_501, 50) && !follows(1_400, 55));
    }

    #[test]
    fn only_the_color_set_notice_is_a_theme_change() {
        let notice = |area: &windows::core::HSTRING| LPARAM(area.as_ptr() as isize);

        assert!(is_theme_change(notice(&"ImmersiveColorSet".into())));
        assert!(!is_theme_change(notice(&"Policy".into())));
        assert!(!is_theme_change(LPARAM(0)));
    }

    #[test]
    fn the_key_that_types_a_third_character_is_not_taken_for_control() {
        let held = |keys: &'static [VIRTUAL_KEY]| modifiers_among(|key| keys.contains(&key));

        assert!(held(&[VK_CONTROL]).is_control);
        assert!(!held(&[VK_CONTROL, VK_MENU]).is_control);
        assert!(held(&[VK_CONTROL, VK_SHIFT]).is_shift);
    }

    #[test]
    fn the_wheel_delta_keeps_its_sign() {
        assert_eq!(wheel_delta(WPARAM((240usize) << 16)), 240);
        assert_eq!(wheel_delta(WPARAM((-120i16 as u16 as usize) << 16)), -120);
    }

    #[test]
    fn a_key_kept_down_repeats_and_its_first_press_does_not() {
        let first_escape = LPARAM(0x0001_0001);
        let repeated_escape = LPARAM(0x4001_0001);

        assert!(!is_held_down(first_escape));
        assert!(is_held_down(repeated_escape));
    }

    #[test]
    fn small_touchpad_deltas_add_up_to_one_notch() {
        let (steps, rest) = (0..3).fold((0, 0), |(steps, rest), _| {
            let (more, left) = whole_notches(rest + 40);

            (steps + more, left)
        });

        assert_eq!((steps, rest), (1, 0));
        assert_eq!(whole_notches(30), (0, 30));
        assert_eq!(whole_notches(-130), (-1, -10));
        assert_eq!(whole_notches(240), (2, 0));
    }
}
