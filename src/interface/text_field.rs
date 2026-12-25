use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{DC_BRUSH, GetStockObject, HDC, InvalidateRect, SetBkColor, SetDCBrushColor, SetTextColor},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN, VK_TAB},
            WindowsAndMessaging::{
                CreateWindowExW, GetParent, GetWindowTextLengthW, GetWindowTextW, MSG, MoveWindow, SW_HIDE, SW_SHOW,
                SendMessageW, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_KEYDOWN, WM_SETFONT,
                WS_CHILD, WS_TABSTOP,
            },
        },
    },
    core::{HSTRING, PCWSTR, Result, w},
};

use super::settings_painter::palette_for;
use crate::{
    application::ports::TextMeasure,
    domain::{
        geometry::{Rect, Scale},
        shapes::Color,
    },
    infrastructure::{fonts::Fonts, gdi::colorref, screen_areas::class_of, theme::Theme},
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
const TEXT_SIZE: i32 = 13;
const LEAVING_KEYS: [VIRTUAL_KEY; 3] = [VK_TAB, VK_ESCAPE, VK_RETURN];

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
        let end = text.encode_utf16().count();
        unsafe { SendMessageW(self.edit, SELECT_TEXT, Some(WPARAM(end)), Some(LPARAM(end as isize))) };
    }

    pub fn choose_everything(self) {
        unsafe { SendMessageW(self.edit, SELECT_TEXT, Some(WPARAM(0)), Some(LPARAM(-1))) };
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
        let (mut start, mut end) = (0_u32, 0_u32);
        let places = (WPARAM(&raw mut start as usize), LPARAM(&raw mut end as isize));

        unsafe {
            SendMessageW(self.edit, READ_SELECTION, Some(places.0), Some(places.1));
            SendMessageW(self.edit, SELECT_TEXT, Some(WPARAM(0)), Some(LPARAM(0)));
            SendMessageW(self.edit, SELECT_TEXT, Some(WPARAM(start as usize)), Some(LPARAM(end as isize)));
        }
    }

    pub fn take_focus(self) {
        let _ = unsafe { SetFocus(Some(self.edit)) };
    }

    pub fn has_focus(self) -> bool {
        unsafe { GetFocus() == self.edit }
    }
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
    let is_leaving_key = LEAVING_KEYS.contains(&VIRTUAL_KEY(message.wParam.0 as u16));

    if message.message != WM_KEYDOWN || !is_leaving_key {
        return false;
    }

    let Ok(parent) = (unsafe { GetParent(message.hwnd) }) else {
        return false;
    };

    if class_of(parent) != class {
        return false;
    }

    unsafe { SendMessageW(parent, WM_KEYDOWN, Some(message.wParam), Some(message.lParam)) };

    true
}
