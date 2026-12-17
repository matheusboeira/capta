use std::cell::RefCell;

use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            ANTIALIASED_QUALITY, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontW,
            DEFAULT_CHARSET, DT_CALCRECT, DT_NOCLIP, DT_NOPREFIX, DeleteDC, DeleteObject, FONT_QUALITY, FW_NORMAL,
            FW_SEMIBOLD, HDC, HFONT, OUT_DEFAULT_PRECIS, SetBkMode, SetTextColor, TRANSPARENT,
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    frame::Frame,
    gdi::{colorref, draw_text, win_rect, with_selected},
};
use crate::{
    application::ports::TextMeasure,
    domain::{
        geometry::{Point, Rect, Size},
        shapes::{Color, Font},
    },
};

const PROBE_INK: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const COLOR_BITS: u32 = 0x00FF_FFFF;

#[derive(Clone, Copy)]
pub struct Typeface {
    name: PCWSTR,
    weight: i32,
    quality: FONT_QUALITY,
}

pub const TEXT_FACE: Typeface = Typeface {
    name: w!("Segoe UI"),
    weight: FW_SEMIBOLD.0 as i32,
    quality: ANTIALIASED_QUALITY,
};

pub const CHROME_FACE: Typeface = Typeface {
    name: w!("Segoe UI"),
    weight: FW_NORMAL.0 as i32,
    quality: CLEARTYPE_QUALITY,
};

pub const HEADING_FACE: Typeface = Typeface {
    name: w!("Segoe UI"),
    weight: FW_SEMIBOLD.0 as i32,
    quality: CLEARTYPE_QUALITY,
};

#[cfg(test)]
pub const CODE_FACE: Typeface = Typeface {
    name: w!("Consolas"),
    weight: FW_NORMAL.0 as i32,
    quality: ANTIALIASED_QUALITY,
};

pub struct Fonts {
    typeface: Typeface,
    measure_dc: HDC,
    by_height: RefCell<Vec<(i32, HFONT)>>,
}

impl Fonts {
    pub fn new(typeface: Typeface) -> Result<Fonts> {
        let measure_dc = unsafe { CreateCompatibleDC(None) };

        if measure_dc.is_invalid() {
            return Err(Error::from_thread());
        }

        Ok(Fonts { typeface, measure_dc, by_height: RefCell::new(Vec::new()) })
    }

    pub fn font(&self, height: i32) -> HFONT {
        let cached = self.by_height.borrow().iter().find(|(size, _)| *size == height).map(|(_, font)| *font);

        cached.unwrap_or_else(|| self.create(height))
    }

    pub fn forget(&self) {
        for (_, font) in self.by_height.borrow_mut().drain(..) {
            let _ = unsafe { DeleteObject(font.into()) };
        }
    }

    pub fn write(&self, dc: HDC, corner: Point, text: &str, font: Font) {
        let mut area = win_rect(Rect::sized(corner, Size::default()));

        unsafe {
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, colorref(font.color));
        }

        with_selected(dc, self.font(font.height).into(), || draw_text(dc, text, &mut area, DT_NOCLIP | DT_NOPREFIX));
    }

    pub fn ink(&self, text: &str, height: i32) -> Option<Rect> {
        let scratch = Frame::blank(self.measure(text, height)).ok()?;
        self.write(scratch.dc(), Point::default(), text, Font { color: PROBE_INK, height });
        let width = scratch.size().width;
        let place = |index: usize| Point { x: index as i32 % width, y: index as i32 / width };
        let lit = scratch.pixels().iter().enumerate().filter(|(_, pixel)| *pixel & COLOR_BITS != 0);
        let inked: Vec<Point> = lit.map(|(index, _)| place(index)).collect();
        let span = (!inked.is_empty()).then(|| Rect::around(&inked))?;

        Some(Rect { right: span.right + 1, bottom: span.bottom + 1, ..span })
    }

    fn create(&self, height: i32) -> HFONT {
        let font = unsafe {
            CreateFontW(
                -height,
                0,
                0,
                0,
                self.typeface.weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                self.typeface.quality,
                0,
                self.typeface.name,
            )
        };

        self.by_height.borrow_mut().push((height, font));

        font
    }
}

impl TextMeasure for Fonts {
    fn measure(&self, text: &str, height: i32) -> Size {
        let mut area = RECT::default();
        let measure = || draw_text(self.measure_dc, text, &mut area, DT_CALCRECT | DT_NOPREFIX);
        with_selected(self.measure_dc, self.font(height).into(), measure);

        Size {
            width: area.right - area.left,
            height: area.bottom - area.top,
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        self.forget();
        let _ = unsafe { DeleteDC(self.measure_dc) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taller_text_and_more_lines_measure_larger() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let small = fonts.measure("capta", 12);
        let large = fonts.measure("capta", 24);
        let two_lines = fonts.measure("capta\ncapta", 12);

        assert!(small.width > 0 && large.width > small.width);
        assert_eq!(two_lines.width, small.width);
        assert!(two_lines.height > small.height);
    }

    #[test]
    fn ink_is_the_painted_part_of_the_cell() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let cell = fonts.measure("1", 20);
        let ink = fonts.ink("1", 20).unwrap();

        assert!(ink.left > 0 && ink.top > 0 && ink.right < cell.width && ink.bottom < cell.height);
        assert_eq!(fonts.ink("", 20), None);
    }

    #[test]
    fn empty_text_measures_nothing() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();

        assert_eq!(fonts.measure("", 20), Size::default());
    }

    #[test]
    fn each_height_is_created_once() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();

        assert_eq!(fonts.font(12), fonts.font(12));
        assert_eq!(fonts.by_height.borrow().len(), 1);
    }

    #[test]
    fn forgetting_empties_the_cache_and_fonts_come_back_on_use() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        fonts.font(12);
        fonts.font(13);
        fonts.forget();

        assert!(fonts.by_height.borrow().is_empty());
        assert!(fonts.measure("capta", 12).width > 0);
        assert_eq!(fonts.by_height.borrow().len(), 1);
    }
}
