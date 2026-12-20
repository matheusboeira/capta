use std::cell::Cell;

use windows::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
        WindowsAndMessaging::{
            CallNextHookEx, HC_ACTION, HHOOK, LLMHF_INJECTED, MSLLHOOKSTRUCT, PostMessageW, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_MOUSE_LL, WM_MOUSEWHEEL, WindowFromPoint,
        },
    },
};

use crate::{
    application::ports::{Wheel, WheelHold},
    domain::geometry::{Point, Rect},
};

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

pub struct HookedWheel;

thread_local! {
    static HELD_AREA: Cell<Option<Rect>> = const { Cell::new(None) };
    static CAUGHT_TURNS: Cell<i32> = const { Cell::new(0) };
    static HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
}

impl WheelHold for HookedWheel {
    fn hold(&self, area: Rect) {
        HELD_AREA.set(Some(area));

        if HOOK.get().is_some() {
            return;
        }

        let instance = unsafe { GetModuleHandleW(None) }.ok();
        let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(catch_turns), instance.map(Into::into), 0) };
        HOOK.set(hook.ok());
    }

    fn let_go(&self) {
        if let Some(hook) = HOOK.take() {
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }

        HELD_AREA.set(None);
        CAUGHT_TURNS.set(0);
    }

    fn take(&self) -> i32 {
        CAUGHT_TURNS.replace(0)
    }
}

unsafe extern "system" fn catch_turns(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let event = unsafe { (lparam.0 as *const MSLLHOOKSTRUCT).as_ref() };
    let is_a_turn = code == HC_ACTION as i32 && wparam.0 == WM_MOUSEWHEEL as usize;
    let turn = event.filter(|_| is_a_turn).filter(|event| is_held(event));

    let Some(event) = turn else {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };

    CAUGHT_TURNS.set(CAUGHT_TURNS.get() + i32::from((event.mouseData >> HIGH_WORD) as u16 as i16));

    LRESULT(1)
}

fn is_held(event: &MSLLHOOKSTRUCT) -> bool {
    let at = Point { x: event.pt.x, y: event.pt.y };
    let is_inside = HELD_AREA.get().is_some_and(|area| area.contains(at));
    let is_injected = event.flags & LLMHF_INJECTED != 0;
    let has_a_modifier =
        [VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0);

    is_inside && !is_injected && !has_a_modifier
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
