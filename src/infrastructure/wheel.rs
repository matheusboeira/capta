use windows::Win32::{
    Foundation::{LPARAM, POINT, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_MOUSEWHEEL, WindowFromPoint},
};

use crate::{application::ports::Wheel, domain::geometry::Point};

const HIGH_WORD: u32 = 16;
const WORD: u32 = 0xFFFF;

pub struct PostedWheel;

impl Wheel for PostedWheel {
    fn turn(&self, at: Point, delta: i32) {
        let target = unsafe { WindowFromPoint(POINT { x: at.x, y: at.y }) };
        let turn = WPARAM(words(delta, 0));
        let place = LPARAM(words(at.y, at.x) as isize);
        let _ = unsafe { PostMessageW(Some(target), WM_MOUSEWHEEL, turn, place) };
    }
}

fn words(high: i32, low: i32) -> usize {
    (((high as u32 & WORD) << HIGH_WORD) | (low as u32 & WORD)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_values_keep_their_sign_in_each_word() {
        assert_eq!(words(-16, 0), 0xFFF0_0000);
        assert_eq!(words(-3, -2), 0xFFFD_FFFE);
        assert_eq!(words(300, 1200), 0x012C_04B0);
    }
}
