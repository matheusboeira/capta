use std::ffi::c_void;

use tiny_skia::{Path, PathBuilder};
use windows::{
    Win32::Graphics::Gdi::{
        CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateFontW, DEFAULT_CHARSET, DEFAULT_QUALITY, DeleteDC, DeleteObject,
        FIXED, FW_NORMAL, GDI_ERROR, GET_GLYPH_OUTLINE_FORMAT, GGO_GLYPH_INDEX, GGO_METRICS, GGO_NATIVE, GGO_UNHINTED,
        GLYPHMETRICS, GetFontData, GetGlyphOutlineW, HDC, HFONT, MAT2, OUT_TT_ONLY_PRECIS, TT_PRIM_LINE,
    },
    core::w,
};

use super::gdi::with_selected;
use crate::domain::{letters::is_emoji_part, shapes::Color};

const COLOR_LAYERS: u32 = u32::from_le_bytes(*b"COLR");
const PALETTES: u32 = u32::from_le_bytes(*b"CPAL");
const LETTERS: u32 = u32::from_le_bytes(*b"cmap");
const BASE_SIZE: usize = 6;
const LAYER_SIZE: usize = 4;
const COLOR_SIZE: usize = 4;
const GROUP_SIZE: usize = 12;
const GROUPS_START: usize = 16;
const EVERY_LETTER: u16 = 12;
const INK_OF_THE_TEXT: u16 = 0xFFFF;
const FIRST_EMOJI: char = '\u{231A}';
const FIRST_PICTOGRAPH: char = '\u{1F000}';
const AS_EMOJI: char = '\u{FE0F}';
const AS_TEXT: char = '\u{FE0E}';
const SMOOTH_OUTLINE: GET_GLYPH_OUTLINE_FORMAT = GET_GLYPH_OUTLINE_FORMAT(GGO_NATIVE.0 | GGO_UNHINTED.0);
const CONTOUR_START: usize = 16;
const CURVE_START: usize = 4;
const POINT_SIZE: usize = 8;
const FRACTION: f32 = 65536.0;
const HALF: f32 = 0.5;

const COLORED_BY_THEMSELVES: [(char, char); 30] = [
    ('\u{231A}', '\u{231B}'),
    ('\u{23E9}', '\u{23EC}'),
    ('\u{23F0}', '\u{23F0}'),
    ('\u{23F3}', '\u{23F3}'),
    ('\u{25FD}', '\u{25FE}'),
    ('\u{2614}', '\u{2615}'),
    ('\u{2648}', '\u{2653}'),
    ('\u{267F}', '\u{267F}'),
    ('\u{2693}', '\u{2693}'),
    ('\u{26A1}', '\u{26A1}'),
    ('\u{26AA}', '\u{26AB}'),
    ('\u{26BD}', '\u{26BE}'),
    ('\u{26C4}', '\u{26C5}'),
    ('\u{26CE}', '\u{26CE}'),
    ('\u{26D4}', '\u{26D4}'),
    ('\u{26EA}', '\u{26EA}'),
    ('\u{26F2}', '\u{26F3}'),
    ('\u{26F5}', '\u{26F5}'),
    ('\u{26FA}', '\u{26FA}'),
    ('\u{26FD}', '\u{26FD}'),
    ('\u{2705}', '\u{2705}'),
    ('\u{270A}', '\u{270B}'),
    ('\u{2728}', '\u{2728}'),
    ('\u{274C}', '\u{274C}'),
    ('\u{274E}', '\u{274E}'),
    ('\u{2753}', '\u{2757}'),
    ('\u{2795}', '\u{2797}'),
    ('\u{27B0}', '\u{27BF}'),
    ('\u{2B1B}', '\u{2B1C}'),
    ('\u{2B50}', '\u{2B55}'),
];

const UPSIDE_DOWN: MAT2 = MAT2 {
    eM11: FIXED { fract: 0, value: 1 },
    eM12: FIXED { fract: 0, value: 0 },
    eM21: FIXED { fract: 0, value: 0 },
    eM22: FIXED { fract: 0, value: -1 },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph(u16);

#[derive(Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Words(&'a str),
    Emoji(Glyph),
}

pub struct LayerInk {
    pub path: Path,
    pub color: Option<Color>,
    pub opacity: u8,
}

pub struct EmojiFace {
    dc: HDC,
    fonts: Vec<(i32, HFONT)>,
    bases: Vec<u8>,
    layers: Vec<u8>,
    colors: Vec<u8>,
    groups: Vec<u8>,
}

pub fn may_have_emoji(text: &str) -> bool {
    text.chars().any(|letter| letter >= FIRST_EMOJI)
}

impl EmojiFace {
    pub fn load() -> Option<EmojiFace> {
        let dc = unsafe { CreateCompatibleDC(None) };

        let mut face = EmojiFace {
            dc,
            fonts: Vec::new(),
            bases: Vec::new(),
            layers: Vec::new(),
            colors: Vec::new(),
            groups: Vec::new(),
        };

        let font = face.font(1);
        with_selected(dc, font.into(), || face.read_tables())?;

        Some(face)
    }

    pub fn pieces<'a>(&self, text: &'a str) -> Vec<Piece<'a>> {
        let nexts = text.chars().skip(1).map(Some).chain([None]);
        let mut pieces = Vec::new();
        let mut start = 0;

        for ((at, letter), next) in text.char_indices().zip(nexts) {
            let glyph = self.glyph_of(letter, next);

            if glyph.is_none() && !is_emoji_part(letter) {
                continue;
            }

            pieces.extend(words_between(text, start, at));
            pieces.extend(glyph.map(Piece::Emoji));
            start = at + letter.len_utf8();
        }

        pieces.extend(words_between(text, start, text.len()));

        pieces
    }

    pub fn width(&mut self, glyph: Glyph, height: i32) -> i32 {
        let font = self.font(height);

        with_selected(self.dc, font.into(), || self.outline(glyph.0, GGO_METRICS))
            .map_or(0, |(metrics, _)| i32::from(metrics.gmCellIncX))
    }

    pub fn inks(&mut self, glyph: Glyph, height: i32) -> Vec<LayerInk> {
        let font = self.font(height);

        with_selected(self.dc, font.into(), || {
            self.layers_of(glyph).into_iter().flatten().filter_map(|layer| self.ink(layer)).collect()
        })
    }

    fn read_tables(&mut self) -> Option<()> {
        let header = self.table(COLOR_LAYERS, 0, 14)?;
        let (base_count, layer_count) = (short(&header, 2)?, short(&header, 12)?);
        self.bases = self.table(COLOR_LAYERS, long(&header, 4)?, usize::from(base_count) * BASE_SIZE)?;
        self.layers = self.table(COLOR_LAYERS, long(&header, 8)?, usize::from(layer_count) * LAYER_SIZE)?;

        let header = self.table(PALETTES, 0, 12)?;
        self.colors = self.table(PALETTES, long(&header, 8)?, usize::from(short(&header, 2)?) * COLOR_SIZE)?;

        let count = short(&self.table(LETTERS, 0, 4)?, 2)?;
        let maps = self.table(LETTERS, 4, usize::from(count) * 8)?;
        let places = (0..usize::from(count)).filter_map(|index| long(&maps, index * 8 + 4));
        let has_every_letter =
            |at: &u32| self.table(LETTERS, *at, 2).and_then(|format| short(&format, 0)) == Some(EVERY_LETTER);
        let map = places.into_iter().find(has_every_letter)?;
        let group_count = long(&self.table(LETTERS, map, GROUPS_START)?, 12)?;
        self.groups = self.table(LETTERS, map + GROUPS_START as u32, group_count as usize * GROUP_SIZE)?;

        Some(())
    }

    fn table(&self, name: u32, start: u32, length: usize) -> Option<Vec<u8>> {
        let mut bytes = vec![0; length];
        let read = unsafe { GetFontData(self.dc, name, start, Some(bytes.as_mut_ptr().cast()), length as u32) };

        (read as usize == length).then_some(bytes)
    }

    fn glyph_of(&self, letter: char, next: Option<char>) -> Option<Glyph> {
        let is_colored = COLORED_BY_THEMSELVES.iter().any(|(first, last)| (*first..=*last).contains(&letter));
        let is_an_emoji = next == Some(AS_EMOJI) || letter >= FIRST_PICTOGRAPH || is_colored;

        if !is_an_emoji || next == Some(AS_TEXT) || is_emoji_part(letter) {
            return None;
        }

        let glyph = Glyph(self.glyph_number(letter)?);

        self.layers_of(glyph).map(|_| glyph)
    }

    fn glyph_number(&self, letter: char) -> Option<u16> {
        let letter = u32::from(letter);

        let group = self
            .groups
            .as_chunks::<GROUP_SIZE>()
            .0
            .iter()
            .filter_map(|group| Some((long(group, 0)?, long(group, 4)?, long(group, 8)?)))
            .find(|(first, last, _)| (*first..=*last).contains(&letter));

        group.and_then(|(first, _, glyph)| u16::try_from(glyph + letter - first).ok())
    }

    fn layers_of(&self, glyph: Glyph) -> Option<impl Iterator<Item = (u16, u16)>> {
        let base = self.bases.as_chunks::<BASE_SIZE>().0.iter().find(|base| short(*base, 0) == Some(glyph.0))?;
        let (first, count) = (usize::from(short(base, 2)?), usize::from(short(base, 4)?));
        let layers = self.layers.as_chunks::<LAYER_SIZE>().0.iter().skip(first).take(count);

        Some(layers.filter_map(|layer| Some((short(layer, 0)?, short(layer, 2)?))))
    }

    fn ink(&self, (glyph, entry): (u16, u16)) -> Option<LayerInk> {
        let (_, bytes) = self.outline(glyph, SMOOTH_OUTLINE)?;
        let color =
            self.colors.as_chunks::<COLOR_SIZE>().0.get(usize::from(entry)).filter(|_| entry != INK_OF_THE_TEXT);

        Some(LayerInk {
            path: path_from(&bytes)?,
            color: color.map(|channels| Color { red: channels[2], green: channels[1], blue: channels[0] }),
            opacity: color.map_or(u8::MAX, |channels| channels[3]),
        })
    }

    fn outline(&self, glyph: u16, format: GET_GLYPH_OUTLINE_FORMAT) -> Option<(GLYPHMETRICS, Vec<u8>)> {
        let mut metrics = GLYPHMETRICS::default();
        let format = GET_GLYPH_OUTLINE_FORMAT(format.0 | GGO_GLYPH_INDEX.0);

        let mut read = |bytes: Option<&mut [u8]>| {
            let length = bytes.as_ref().map_or(0, |bytes| bytes.len() as u32);
            let place = bytes.map(|bytes| bytes.as_mut_ptr().cast::<c_void>());
            let read =
                unsafe { GetGlyphOutlineW(self.dc, glyph.into(), format, &mut metrics, length, place, &UPSIDE_DOWN) };

            (read != GDI_ERROR as u32).then_some(read as usize)
        };

        let mut bytes = vec![0; read(None)?];

        if !bytes.is_empty() {
            read(Some(&mut bytes))?;
        }

        Some((metrics, bytes))
    }

    fn font(&mut self, height: i32) -> HFONT {
        if let Some((_, font)) = self.fonts.iter().find(|(size, _)| *size == height) {
            return *font;
        }

        let font = unsafe {
            CreateFontW(
                -height,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_ONLY_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                0,
                w!("Segoe UI Emoji"),
            )
        };

        self.fonts.push((height, font));

        font
    }
}

impl Drop for EmojiFace {
    fn drop(&mut self) {
        for (_, font) in self.fonts.drain(..) {
            let _ = unsafe { DeleteObject(font.into()) };
        }

        let _ = unsafe { DeleteDC(self.dc) };
    }
}

fn words_between(text: &str, start: usize, end: usize) -> Option<Piece<'_>> {
    (start < end).then(|| Piece::Words(&text[start..end]))
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..at + 2).and_then(|pair| pair.try_into().ok()).map(u16::from_be_bytes)
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at + 4).and_then(|four| four.try_into().ok()).map(u32::from_be_bytes)
}

fn path_from(outline: &[u8]) -> Option<Path> {
    let mut builder = PathBuilder::new();
    let mut rest = outline;

    while let Some(length) = own_long(rest, 0).map(|length| length as usize) {
        let contour = rest.get(..length)?;
        trace_contour(&mut builder, contour)?;
        rest = &rest[length..];
    }

    builder.finish()
}

fn trace_contour(builder: &mut PathBuilder, contour: &[u8]) -> Option<()> {
    let (x, y) = point_at(contour, CONTOUR_START - POINT_SIZE)?;
    let mut rest = contour.get(CONTOUR_START..)?;
    builder.move_to(x, y);

    while !rest.is_empty() {
        let kind = u32::from(own_short(rest, 0)?);
        let count = usize::from(own_short(rest, 2)?);
        let points: Vec<(f32, f32)> =
            (0..count).map(|index| point_at(rest, CURVE_START + index * POINT_SIZE)).collect::<Option<_>>()?;

        match kind == TT_PRIM_LINE {
            true => points.iter().for_each(|(x, y)| builder.line_to(*x, *y)),
            false => trace_curve(builder, &points),
        }

        rest = rest.get(CURVE_START + count * POINT_SIZE..)?;
    }

    builder.close();

    Some(())
}

fn trace_curve(builder: &mut PathBuilder, points: &[(f32, f32)]) {
    let last = points.len().saturating_sub(2);

    for (index, pair) in points.windows(2).enumerate() {
        let ((bend_x, bend_y), (next_x, next_y)) = (pair[0], pair[1]);
        let middle = ((bend_x + next_x) * HALF, (bend_y + next_y) * HALF);
        let (x, y) = [middle, (next_x, next_y)][usize::from(index == last)];
        builder.quad_to(bend_x, bend_y, x, y);
    }
}

fn point_at(bytes: &[u8], at: usize) -> Option<(f32, f32)> {
    let coordinate = |at: usize| own_long(bytes, at).map(|value| value as i32 as f32 / FRACTION);

    Some((coordinate(at)?, coordinate(at + 4)?))
}

fn own_short(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..at + 2).and_then(|pair| pair.try_into().ok()).map(u16::from_ne_bytes)
}

fn own_long(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at + 4).and_then(|four| four.try_into().ok()).map(u32::from_ne_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<String> {
        let face = EmojiFace::load().unwrap();

        let name = |piece: Piece| match piece {
            Piece::Words(words) => words.to_owned(),
            Piece::Emoji(_) => "*".to_owned(),
        };

        face.pieces(text).into_iter().map(name).collect()
    }

    #[test]
    fn only_emoji_leave_the_words_and_their_loose_parts_are_dropped() {
        assert_eq!(kinds("ok 👍 já"), ["ok ", "*", " já"]);
        assert_eq!(kinds("👍🏽🚀"), ["*", "*"]);
        assert_eq!(kinds("❤ ❤️ ✅"), ["❤ ", "*", " ", "*"]);
        assert_eq!(kinds("a → b ✓ 1"), ["a → b ✓ 1"]);
        assert!(kinds("").is_empty());
        assert!(!may_have_emoji("Olá, 10 € → já"));
    }

    #[test]
    fn an_emoji_has_colored_layers_about_as_tall_as_the_text() {
        let mut face = EmojiFace::load().unwrap();
        let Piece::Emoji(glyph) = face.pieces("🚀").remove(0) else {
            panic!("a rocket is an emoji");
        };
        let inks = face.inks(glyph, 40);
        let tallest = inks.iter().map(|ink| ink.path.bounds().height()).fold(0.0, f32::max);

        assert!(inks.len() > 2 && inks.iter().filter(|ink| ink.color.is_some()).count() > 1);
        assert!((20.0..60.0).contains(&tallest), "{tallest}");
        assert!((40..70).contains(&face.width(glyph, 40)));
    }
}
