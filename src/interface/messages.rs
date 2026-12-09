use windows::{
    Win32::{
        Foundation::{LPARAM, POINT, WPARAM},
        Graphics::Gdi::ScreenToClient,
        UI::{
            Input::KeyboardAndMouse::{
                GetKeyState, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN,
                VK_RIGHT, VK_S, VK_SHIFT, VK_UP, VK_Y, VK_Z,
            },
            WindowsAndMessaging::{
                GetCursorPos, IDC_ARROW, IDC_CROSS, IDC_IBEAM, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE,
                IDC_SIZEWE,
            },
        },
    },
    core::PCWSTR,
};

use crate::domain::{
    geometry::Point,
    input::{Cursor, Key, Modifiers},
};

const LOW_WORD: usize = 0xFFFF;
const HIGH_WORD_SHIFT: usize = 16;
const POINTER_SHIFT: usize = 0x0004;
const POINTER_CONTROL: usize = 0x0008;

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

pub fn wheel_steps(wparam: WPARAM) -> i32 {
    let delta = ((wparam.0 >> HIGH_WORD_SHIFT) & LOW_WORD) as i16;

    i32::from(delta.signum())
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
        VK_C => Key::C,
        VK_S => Key::S,
        VK_Y => Key::Y,
        VK_Z => Key::Z,
        _ => Key::Other,
    }
}

pub fn pointer_modifiers(wparam: WPARAM) -> Modifiers {
    Modifiers {
        is_control: wparam.0 & POINTER_CONTROL != 0,
        is_shift: wparam.0 & POINTER_SHIFT != 0,
    }
}

pub fn held_modifiers() -> Modifiers {
    Modifiers { is_control: is_held(VK_CONTROL), is_shift: is_held(VK_SHIFT) }
}

fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0.into()) < 0 }
}

pub fn cursor_position(window: windows::Win32::Foundation::HWND) -> Point {
    let mut point = POINT::default();

    unsafe {
        let _ = GetCursorPos(&mut point);
        let _ = ScreenToClient(window, &mut point);
    }

    Point { x: point.x, y: point.y }
}

pub fn cursor_resource(cursor: Cursor) -> PCWSTR {
    match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Crosshair => IDC_CROSS,
        Cursor::TextBeam => IDC_IBEAM,
        Cursor::Move => IDC_SIZEALL,
        Cursor::ResizeHorizontal => IDC_SIZEWE,
        Cursor::ResizeVertical => IDC_SIZENS,
        Cursor::ResizeDiagonal => IDC_SIZENWSE,
        Cursor::ResizeAntiDiagonal => IDC_SIZENESW,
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
    fn the_wheel_moves_one_step_per_message() {
        assert_eq!(wheel_steps(WPARAM((240usize) << 16)), 1);
        assert_eq!(wheel_steps(WPARAM((-120i16 as u16 as usize) << 16)), -1);
    }
}
