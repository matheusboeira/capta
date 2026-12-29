use std::mem::transmute;

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            DC_BRUSH, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, GetDC, GetStockObject, HDC, HGDIOBJ, InvalidateRect,
            ReleaseDC, SetBkColor, SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                GetFocus, SetFocus, VIRTUAL_KEY, VK_A, VK_BACK, VK_DELETE, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
                VK_TAB,
            },
            WindowsAndMessaging::{
                CallWindowProcW, CreateWindowExW, GCLP_WNDPROC, GetClassLongPtrW, GetParent, GetWindowTextLengthW,
                GetWindowTextW, HideCaret, MSG, MoveWindow, SW_HIDE, SW_SHOW, SendMessageW, SetWindowTextW, ShowCaret,
                ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_GETFONT, WM_KEYDOWN, WM_PAINT, WM_SETFONT, WNDPROC,
                WS_CHILD, WS_TABSTOP,
            },
        },
    },
    core::{HSTRING, PCWSTR, Result, w},
};

use super::{
    editor_window::size_of_client,
    settings_painter::palette_for,
    window_state::{self, Message},
};
use crate::{
    application::ports::TextMeasure,
    domain::{
        geometry::{Point, Rect, Scale},
        shapes::Color,
    },
    infrastructure::{
        fonts::Fonts,
        gdi::{colorref, draw_text, win_rect, with_selected},
        keys,
        screen_areas::class_of,
        theme::{Theme, system_theme},
    },
};

pub const TEXT_CHANGED: usize = 0x0300;
pub const FOCUS_TAKEN: usize = 0x0100;
pub const FOCUS_LOST: usize = 0x0200;

const EDIT_STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CHILD.0 | WS_TABSTOP.0 | AUTO_SCROLL_SIDEWAYS);
const AUTO_SCROLL_SIDEWAYS: u32 = 0x0080;
const SET_TEXT_LIMIT: u32 = 0x00C5;
const SELECT_TEXT: u32 = 0x00B1;
const REPLACE_SELECTION: u32 = 0x00C2;
const READ_SELECTION: u32 = 0x00B0;
const SET_MARGINS: u32 = 0x00D3;
const BOTH_MARGINS: usize = 0x0003;
const TEXT_SIZE: i32 = 13;
const LEAVING_KEYS: [VIRTUAL_KEY; 3] = [VK_TAB, VK_ESCAPE, VK_RETURN];
const WORD_ERASERS: [(VIRTUAL_KEY, VIRTUAL_KEY); 2] = [(VK_BACK, VK_LEFT), (VK_DELETE, VK_RIGHT)];

struct Hint(&'static str);

#[derive(Clone, Copy)]
pub struct TextField {
    pub edit: HWND,
}

impl TextField {
    pub fn create(parent: HWND, limit: usize) -> Result<TextField> {
        let edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                PCWSTR::null(),
                EDIT_STYLE,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?
        };

        unsafe { SendMessageW(edit, SET_TEXT_LIMIT, Some(WPARAM(limit)), None) };

        Ok(TextField { edit })
    }

    pub fn hint(self, words: &'static str) {
        window_state::become_window_of(self.edit, Hint(words), hinted_field);
    }

    pub fn show(self, is_shown: bool) {
        let _ = unsafe { ShowWindow(self.edit, [SW_HIDE, SW_SHOW][usize::from(is_shown)]) };
    }

    pub fn place(self, slot: Rect, fonts: &Fonts, scale: Scale) {
        let font = fonts.font(scale.px(TEXT_SIZE));
        let line = fonts.measure("Ag", scale.px(TEXT_SIZE)).height;
        let top = slot.top + (slot.height() - line) / 2;

        unsafe {
            SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            let _ = MoveWindow(self.edit, slot.left, top, slot.width(), line, true);
        }

        self.scroll_to_the_caret_from_the_start();
    }

    pub fn text(self) -> String {
        let length = unsafe { GetWindowTextLengthW(self.edit) } as usize;
        let mut text = vec![0u16; length + 1];
        let copied = unsafe { GetWindowTextW(self.edit, &mut text) } as usize;

        String::from_utf16_lossy(&text[..copied])
    }

    pub fn write(self, text: &str) {
        let _ = unsafe { SetWindowTextW(self.edit, &HSTRING::from(text)) };
        let end = text.encode_utf16().count() as isize;
        self.choose(end, end);
    }

    pub fn choose_everything(self) {
        self.choose(0, -1);
    }

    fn choose(self, from: isize, to: isize) {
        unsafe { SendMessageW(self.edit, SELECT_TEXT, Some(WPARAM(from as usize)), Some(LPARAM(to))) };
    }

    fn chosen(self) -> [isize; 2] {
        let (mut start, mut end) = (0_u32, 0_u32);
        let places = (WPARAM(&raw mut start as usize), LPARAM(&raw mut end as isize));
        unsafe { SendMessageW(self.edit, READ_SELECTION, Some(places.0), Some(places.1)) };

        [start as isize, end as isize]
    }

    fn answers_with_ctrl(self, key: VIRTUAL_KEY) -> bool {
        if key == VK_A {
            self.choose_everything();

            return true;
        }

        let step = WORD_ERASERS.iter().find(|(eraser, _)| *eraser == key).map(|(_, step)| *step);
        step.into_iter().for_each(|step| self.erase_a_word(step));

        step.is_some()
    }

    fn erase_a_word(self, step: VIRTUAL_KEY) {
        let [start, end] = self.chosen();

        if start == end {
            unsafe { SendMessageW(self.edit, WM_KEYDOWN, Some(WPARAM(step.0 as usize)), Some(LPARAM(1))) };
            let [reached_start, reached_end] = self.chosen();
            self.choose(start.min(reached_start), end.max(reached_end));
        }

        self.insert("");
    }

    pub fn insert(self, text: &str) {
        let text = HSTRING::from(text);
        let typed = LPARAM(text.as_ptr() as isize);
        unsafe { SendMessageW(self.edit, REPLACE_SELECTION, Some(WPARAM(1)), Some(typed)) };
        self.take_focus();
    }

    pub fn repaint(self) {
        let _ = unsafe { InvalidateRect(Some(self.edit), None, true) };
    }

    fn scroll_to_the_caret_from_the_start(self) {
        let [start, end] = self.chosen();
        self.choose(0, 0);
        self.choose(start, end);
    }

    pub fn take_focus(self) {
        let _ = unsafe { SetFocus(Some(self.edit)) };
    }

    pub fn has_focus(self) -> bool {
        unsafe { GetFocus() == self.edit }
    }

    fn start_at_the_edge(self) {
        unsafe { SendMessageW(self.edit, SET_MARGINS, Some(WPARAM(BOTH_MARGINS)), Some(LPARAM(0))) };
    }

    fn paint_the_hint(self) {
        let is_empty = unsafe { GetWindowTextLengthW(self.edit) } == 0;

        let Some(Hint(words)) = window_state::state_of(self.edit).filter(|_| is_empty) else {
            return;
        };

        let font = HGDIOBJ(unsafe { SendMessageW(self.edit, WM_GETFONT, None, None) }.0 as _);
        let mut area = win_rect(Rect::sized(Point::default(), size_of_client(self.edit)));
        let has_caret = unsafe { HideCaret(Some(self.edit)) }.is_ok();
        let dc = unsafe { GetDC(Some(self.edit)) };

        with_selected(dc, font, || {
            unsafe { SetTextColor(dc, colorref(palette_for(system_theme()).muted)) };
            unsafe { SetBkMode(dc, TRANSPARENT) };
            draw_text(dc, words, &mut area, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        });

        unsafe { ReleaseDC(Some(self.edit), dc) };

        if has_caret {
            let _ = unsafe { ShowCaret(Some(self.edit)) };
        }
    }
}

unsafe extern "system" fn hinted_field(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let windows_own = unsafe { transmute::<usize, WNDPROC>(GetClassLongPtrW(window, GCLP_WNDPROC)) };
    let answer = unsafe { CallWindowProcW(windows_own, window, id, wparam, lparam) };

    match id {
        WM_SETFONT => TextField { edit: window }.start_at_the_edge(),
        WM_PAINT => TextField { edit: window }.paint_the_hint(),
        _ => {}
    }

    window_state::release_on_destroy::<Hint>(Message { window, id, wparam, lparam });

    answer
}

pub fn color_for(dc: HDC, theme: Theme) -> LRESULT {
    let palette = palette_for(theme);

    paint_over(dc, palette.text, palette.field)
}

pub fn color_for_a_name(dc: HDC, theme: Theme) -> LRESULT {
    let palette = palette_for(theme);

    paint_over(dc, palette.text, palette.name_field)
}

pub fn paint_over(dc: HDC, text: Color, field: Color) -> LRESULT {
    unsafe {
        SetTextColor(dc, colorref(text));
        SetBkColor(dc, colorref(field));
        SetDCBrushColor(dc, colorref(field));
        LRESULT(GetStockObject(DC_BRUSH).0 as isize)
    }
}

pub fn forward_key(message: &MSG, class: &str) -> bool {
    if message.message != WM_KEYDOWN {
        return false;
    }

    let Ok(parent) = (unsafe { GetParent(message.hwnd) }) else {
        return false;
    };

    if class_of(parent) != class {
        return false;
    }

    let held = keys::held_with(message.wParam.0 as u16);
    let key = VIRTUAL_KEY(held.key);

    if !LEAVING_KEYS.contains(&key) {
        return held.is_control && !held.is_alt && TextField { edit: message.hwnd }.answers_with_ctrl(key);
    }

    unsafe { SendMessageW(parent, WM_KEYDOWN, Some(message.wParam), Some(message.lParam)) };

    true
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{SetKeyboardState, VK_CONTROL, VK_MENU, VK_SHIFT},
        WindowsAndMessaging::{DestroyWindow, WM_UNDO},
    };

    use super::*;

    const PARENT_CLASS: &str = "Static";
    const KEYS: usize = 256;
    const DOWN: u8 = 0x80;

    fn field_over(parent: HWND) -> TextField {
        let field = TextField::create(parent, KEYS).unwrap();
        field.hint("Procurar");

        field
    }

    fn parent() -> HWND {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        }
    }

    fn press(field: TextField, key: VIRTUAL_KEY, held: &[VIRTUAL_KEY]) -> bool {
        let mut keys = [0; KEYS];
        held.iter().for_each(|held| keys[held.0 as usize] = DOWN);
        unsafe { SetKeyboardState(&keys).unwrap() };
        let message = MSG {
            hwnd: field.edit,
            message: WM_KEYDOWN,
            wParam: WPARAM(key.0 as usize),
            ..MSG::default()
        };
        let is_answered = forward_key(&message, PARENT_CLASS);
        unsafe { SetKeyboardState(&[0; KEYS]).unwrap() };

        is_answered
    }

    #[test]
    fn ctrl_chooses_everything_and_erases_a_word_to_each_side_and_undo_brings_it_back() {
        let parent = parent();
        let field = field_over(parent);

        let after = |key: VIRTUAL_KEY, held: &[VIRTUAL_KEY], chosen: [isize; 2]| {
            field.write("nota fiscal, item dois");
            field.choose(chosen[0], chosen[1]);
            let is_answered = press(field, key, held);

            (is_answered, field.text(), field.chosen())
        };

        let (is_everything_chosen, _, everything) = after(VK_A, &[VK_CONTROL], [4, 4]);
        let (_, without_the_word_before, caret) = after(VK_BACK, &[VK_CONTROL], [11, 11]);
        unsafe { SendMessageW(field.edit, WM_UNDO, None, None) };
        let undone = field.text();
        let (_, without_the_next_word, _) = after(VK_DELETE, &[VK_CONTROL], [5, 5]);
        let (_, with_shift_too, _) = after(VK_DELETE, &[VK_CONTROL, VK_SHIFT], [5, 5]);
        let (_, without_the_choice, _) = after(VK_BACK, &[VK_CONTROL], [2, 7]);
        let left_to_windows = [after(VK_A, &[], [4, 4]).0, after(VK_A, &[VK_CONTROL, VK_MENU], [4, 4]).0];
        unsafe { DestroyWindow(parent).unwrap() };

        assert_eq!((is_everything_chosen, everything), (true, [0, 22]));
        assert_eq!((without_the_word_before.as_str(), caret), ("nota , item dois", [5, 5]));
        assert_eq!(undone, "nota fiscal, item dois");
        assert_eq!([without_the_next_word, with_shift_too], ["nota item dois"; 2]);
        assert_eq!(without_the_choice, "noscal, item dois");
        assert_eq!(left_to_windows, [false; 2]);
    }
}
