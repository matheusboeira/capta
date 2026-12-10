use windows::Win32::{
    Foundation::{COLORREF, HWND, RECT},
    Graphics::Gdi::{
        CreateRectRgn, DRAW_TEXT_FORMAT, DeleteObject, DrawTextW, GetRegionData, GetUpdateRgn, HDC, HGDIOBJ, HRGN,
        RGNDATA, SelectObject,
    },
};

use crate::domain::{geometry::Rect, shapes::Color};

const GREEN_SHIFT: u32 = 8;
const BLUE_SHIFT: u32 = 16;
const REGION_WORD: usize = size_of::<u32>();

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

pub fn update_areas(window: HWND) -> Vec<Rect> {
    let region = unsafe { CreateRectRgn(0, 0, 0, 0) };
    unsafe { GetUpdateRgn(window, region, false) };
    let areas = region_areas(region);
    let _ = unsafe { DeleteObject(region.into()) };

    areas
}

pub fn region_areas(region: HRGN) -> Vec<Rect> {
    let size = unsafe { GetRegionData(region, 0, None) };
    let mut words = vec![0u32; (size as usize).div_ceil(REGION_WORD)];
    let data = words.as_mut_ptr().cast::<RGNDATA>();

    if size == 0 || unsafe { GetRegionData(region, size, Some(data)) } == 0 {
        return Vec::new();
    }

    let rects = unsafe {
        let (offset, count) = ((*data).rdh.dwSize as usize, (*data).rdh.nCount as usize);
        std::slice::from_raw_parts(data.cast::<u8>().add(offset).cast::<RECT>(), count)
    };

    rects.iter().copied().map(from_win_rect).collect()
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
    use windows::Win32::Graphics::Gdi::{CombineRgn, RGN_OR};

    use super::*;

    #[test]
    fn colors_are_packed_red_first() {
        assert_eq!(colorref(Color { red: 0x11, green: 0x22, blue: 0x33 }), COLORREF(0x0033_2211));
    }

    #[test]
    fn a_region_comes_back_as_the_rectangles_it_is_made_of() {
        let (left, right) = unsafe { (CreateRectRgn(0, 0, 10, 10), CreateRectRgn(20, 0, 30, 20)) };
        unsafe { CombineRgn(Some(left), Some(left), Some(right), RGN_OR) };
        let areas = region_areas(left);
        let _ = unsafe { [left, right].map(|region| DeleteObject(region.into())) };

        assert_eq!(
            areas,
            vec![
                Rect { left: 0, top: 0, right: 10, bottom: 10 },
                Rect { left: 20, top: 0, right: 30, bottom: 10 },
                Rect { left: 20, top: 10, right: 30, bottom: 20 },
            ]
        );
    }

    #[test]
    fn line_breaks_become_windows_line_breaks() {
        assert_eq!(wide_lines("a\nb"), "a\r\nb".encode_utf16().collect::<Vec<_>>());
    }
}
