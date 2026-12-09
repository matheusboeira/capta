use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::{DRAW_TEXT_FORMAT, DrawTextW, HDC, HGDIOBJ, SelectObject},
};

use crate::domain::{geometry::Rect, shapes::Color};

const GREEN_SHIFT: u32 = 8;
const BLUE_SHIFT: u32 = 16;

pub const fn colorref(color: Color) -> COLORREF {
    COLORREF(color.red as u32 | (color.green as u32) << GREEN_SHIFT | (color.blue as u32) << BLUE_SHIFT)
}

pub fn win_rect(area: Rect) -> RECT {
    RECT {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

pub fn from_win_rect(area: RECT) -> Rect {
    Rect {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

pub fn draw_text(dc: HDC, text: &str, area: &mut RECT, format: DRAW_TEXT_FORMAT) {
    let mut wide = wide_lines(text);

    if wide.is_empty() {
        return;
    }

    unsafe { DrawTextW(dc, &mut wide, area, format) };
}

pub fn with_selected<T>(dc: HDC, object: HGDIOBJ, draw: impl FnOnce() -> T) -> T {
    let previous = unsafe { SelectObject(dc, object) };
    let drawn = draw();
    unsafe { SelectObject(dc, previous) };

    drawn
}

fn wide_lines(text: &str) -> Vec<u16> {
    text.replace('\n', "\r\n").encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_packed_red_first() {
        assert_eq!(colorref(Color { red: 0x11, green: 0x22, blue: 0x33 }), COLORREF(0x0033_2211));
    }

    #[test]
    fn line_breaks_become_windows_line_breaks() {
        assert_eq!(wide_lines("a\nb"), "a\r\nb".encode_utf16().collect::<Vec<_>>());
    }
}
