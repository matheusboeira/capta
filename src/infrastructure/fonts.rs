use std::cell::RefCell;

use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            ANTIALIASED_QUALITY, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontW,
            DEFAULT_CHARSET, DT_CALCRECT, DT_NOPREFIX, DeleteDC, DeleteObject, FONT_QUALITY, FW_NORMAL, FW_SEMIBOLD,
            HDC, HFONT, OUT_DEFAULT_PRECIS,
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::gdi::{draw_text, with_selected};
use crate::{application::ports::TextMeasure, domain::geometry::Size};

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
        for (_, font) in self.by_height.get_mut().drain(..) {
            let _ = unsafe { DeleteObject(font.into()) };
        }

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
}
