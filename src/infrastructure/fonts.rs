use std::cell::RefCell;

use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            ANTIALIASED_QUALITY, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontW,
            DEFAULT_CHARSET, DT_CALCRECT, DT_NOCLIP, DT_NOPREFIX, DeleteDC, DeleteObject, FONT_QUALITY, FW_NORMAL,
            FW_SEMIBOLD, GetTextMetricsW, HDC, HFONT, OUT_DEFAULT_PRECIS, SetBkMode, SetTextColor, TEXTMETRICW,
            TRANSPARENT,
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    emoji::{EmojiFace, LayerInk, Piece, may_have_emoji},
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
const ONE_LINE: &str = "x";

#[derive(Clone, Copy)]
pub struct Typeface {
    name: PCWSTR,
    weight: i32,
    quality: FONT_QUALITY,
    colors_emoji: bool,
}

pub const TEXT_FACE: Typeface = Typeface {
    name: w!("Segoe UI"),
    weight: FW_SEMIBOLD.0 as i32,
    quality: ANTIALIASED_QUALITY,
    colors_emoji: true,
};

pub const CHROME_FACE: Typeface = Typeface {
    name: w!("Segoe UI"),
    weight: FW_NORMAL.0 as i32,
    quality: CLEARTYPE_QUALITY,
    colors_emoji: false,
};

pub const HEADING_FACE: Typeface = Typeface {
    name: w!("Segoe UI"),
    weight: FW_SEMIBOLD.0 as i32,
    quality: CLEARTYPE_QUALITY,
    colors_emoji: false,
};

pub const BUTTON_FACE: Typeface = Typeface {
    name: w!("Segoe UI Semibold"),
    weight: FW_SEMIBOLD.0 as i32,
    quality: CLEARTYPE_QUALITY,
    colors_emoji: false,
};

pub const CODE_FACE: Typeface = Typeface {
    name: w!("Consolas"),
    weight: FW_NORMAL.0 as i32,
    quality: ANTIALIASED_QUALITY,
    colors_emoji: false,
};

pub struct Fonts {
    typeface: Typeface,
    measure_dc: HDC,
    by_height: RefCell<Vec<(i32, HFONT)>>,
    emoji: RefCell<Option<EmojiFace>>,
}

pub enum Placed<'a> {
    Words(Point, &'a str),
    Emoji(Point, Vec<LayerInk>),
}

impl Fonts {
    pub fn new(typeface: Typeface) -> Result<Fonts> {
        let measure_dc = unsafe { CreateCompatibleDC(None) };

        if measure_dc.is_invalid() {
            return Err(Error::from_thread());
        }

        Ok(Fonts {
            typeface,
            measure_dc,
            by_height: RefCell::new(Vec::new()),
            emoji: RefCell::new(None),
        })
    }

    pub fn font(&self, height: i32) -> HFONT {
        let cached = self.by_height.borrow().iter().find(|(size, _)| *size == height).map(|(_, font)| *font);

        cached.unwrap_or_else(|| self.create(height))
    }

    pub fn forget(&self) {
        for (_, font) in self.by_height.borrow_mut().drain(..) {
            let _ = unsafe { DeleteObject(font.into()) };
        }

        self.emoji.take();
    }

    pub fn placed<'a>(&self, text: &'a str, height: i32) -> Vec<Placed<'a>> {
        self.with_emoji(text, |face| self.placed_with(face, text, height))
            .unwrap_or_else(|| vec![Placed::Words(Point::default(), text)])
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

    fn with_emoji<T>(&self, text: &str, act: impl FnOnce(&mut EmojiFace) -> T) -> Option<T> {
        if !self.typeface.colors_emoji || !may_have_emoji(text) {
            return None;
        }

        let mut face = self.emoji.borrow_mut();

        if face.is_none() {
            *face = EmojiFace::load();
        }

        face.as_mut().map(act)
    }

    fn placed_with<'a>(&self, face: &mut EmojiFace, text: &'a str, height: i32) -> Vec<Placed<'a>> {
        let row = self.plain_size(ONE_LINE, height).height;
        let lines = text.split('\n').zip((0..).step_by(row.max(1) as usize));

        lines.flat_map(|(line, top)| self.placed_line(face, (line, top), height)).collect()
    }

    fn placed_line<'a>(&self, face: &mut EmojiFace, (line, top): (&'a str, i32), height: i32) -> Vec<Placed<'a>> {
        let baseline = top + self.ascent(height);
        let pieces = face.pieces(line);
        let mut x = 0;

        let place = |piece| {
            let left = x;
            x += self.piece_width(face, &piece, height);

            match piece {
                Piece::Words(words) => Placed::Words(Point { x: left, y: top }, words),
                Piece::Emoji(glyph) => Placed::Emoji(Point { x: left, y: baseline }, face.inks(glyph, height)),
            }
        };

        pieces.into_iter().map(place).collect()
    }

    fn piece_width(&self, face: &mut EmojiFace, piece: &Piece<'_>, height: i32) -> i32 {
        match piece {
            Piece::Words(words) => self.plain_size(words, height).width,
            Piece::Emoji(glyph) => face.width(*glyph, height),
        }
    }

    fn size_with(&self, face: &mut EmojiFace, text: &str, height: i32) -> Size {
        let row = self.plain_size(ONE_LINE, height).height;

        let widths = text.split('\n').map(|line| {
            let pieces = face.pieces(line);

            pieces.iter().map(|piece| self.piece_width(face, piece, height)).sum::<i32>()
        });

        Size {
            width: widths.max().unwrap_or_default(),
            height: row * text.split('\n').count() as i32,
        }
    }

    pub fn ascent(&self, height: i32) -> i32 {
        let mut metrics = TEXTMETRICW::default();

        with_selected(self.measure_dc, self.font(height).into(), || {
            let _ = unsafe { GetTextMetricsW(self.measure_dc, &mut metrics) };
        });

        metrics.tmAscent
    }

    fn plain_size(&self, text: &str, height: i32) -> Size {
        let mut area = RECT::default();
        let measure = || draw_text(self.measure_dc, text, &mut area, DT_CALCRECT | DT_NOPREFIX);
        with_selected(self.measure_dc, self.font(height).into(), measure);

        Size {
            width: area.right - area.left,
            height: area.bottom - area.top,
        }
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
        self.with_emoji(text, |face| self.size_with(face, text, height))
            .unwrap_or_else(|| self.plain_size(text, height))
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
    fn a_word_on_a_button_is_as_wide_as_its_font_was_designed() {
        let fonts = Fonts::new(BUTTON_FACE).unwrap();
        let width = |height: i32| fonts.measure("Enter", height).width;

        assert!((width(17) * 10 - width(170)).abs() <= 10, "{} {}", width(17), width(170));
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
    fn spaces_at_the_end_and_each_new_line_count_in_the_measure() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let width = |text: &str| fonts.measure(text, 24).width;
        let height = |text: &str| fonts.measure(text, 24).height;

        assert!(width("capta ") > width("capta") && width("capta  ") > width("capta "));
        assert_eq!([height("a\nb"), height("a\n"), height("a\nb\nc")], [2, 2, 3].map(|rows| rows * height("a")));
    }

    #[test]
    fn a_text_with_emoji_is_as_tall_as_one_without_and_keeps_its_words_in_place() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let text = "ok 👍 já\nfim 🚀";
        let words: Vec<_> = fonts
            .placed(text, 24)
            .into_iter()
            .filter_map(|piece| match piece {
                Placed::Words(at, words) => Some((at, words)),
                Placed::Emoji(..) => None,
            })
            .collect();
        let row = fonts.measure("x", 24).height;
        let after = fonts.measure("ok 👍", 24).width;

        assert_eq!(fonts.measure(text, 24).height, 2 * row);
        assert_eq!(
            words,
            [(Point::default(), "ok "), (Point { x: after, y: 0 }, " já"), (Point { x: 0, y: row }, "fim "),]
        );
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
