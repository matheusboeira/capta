use windows::Win32::Graphics::Gdi::HDC;

use super::{
    ACCENT, BLACK, CAPTION_LINE, CHIP_EDGE, CHIP_FILLS, ChromePainter, HAIRLINE, PRIMARY, WHITE, centered_square,
    write_centered,
};
use crate::{
    application::{
        chrome::Label,
        cutting::{CutChrome, CutPart, ReturnChip, StripChrome, TakeButton},
    },
    domain::{
        geometry::{Point, Rect},
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Dashes, Tint},
        frame::Frame,
        gdi::colorref,
        icons,
    },
};

const SHADE: Tint = Tint {
    color: Color { red: 0x14, green: 0x16, blue: 0x1A },
    opacity: 0xA8,
};
const LIT_FILL: Tint = Tint { color: PRIMARY, opacity: 0x2E };
const LIT_LINE: i32 = 2;
const MAP_LINE: i32 = 1;
const GRIP_RING: i32 = 2;
const KEY_FILL: Tint = Tint { color: BLACK, opacity: 0x40 };
const GIVE_UP_FILL: Tint = Tint { color: WHITE, opacity: 0x1F };
const GIVE_UP_ICON: i32 = 14;
const QUIET: Color = Color { red: 0xD6, green: 0xD6, blue: 0xD6 };
const RETURN_DASH: f32 = 5.0;

impl ChromePainter {
    pub(super) fn paint_cuts(&self, dc: HDC, canvas: &mut ChromeCanvas, cut: &CutChrome) {
        if let Some(lit) = cut.lit {
            canvas.fill_rounded(lit, 0.0, LIT_FILL);
            self.paint_lines_of(canvas, lit);
        }

        cut.chips.iter().for_each(|chip| self.paint_return_chip(dc, canvas, chip, cut.hovered));

        if let Some(strip) = &cut.strip {
            self.paint_strip(dc, canvas, strip, cut.hovered);
        }
    }

    fn paint_lines_of(&self, canvas: &mut ChromeCanvas, lit: Rect) {
        let line = self.scale.px(LIT_LINE);

        for line in [Rect { bottom: lit.top + line, ..lit }, Rect { top: lit.bottom - line, ..lit }] {
            canvas.fill_rounded(line, 0.0, Tint::opaque(ACCENT));
        }
    }

    pub fn paint_strip_on_the_map(&self, scene: &mut Frame, origin: Point, strip: Rect) {
        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.fill_rounded(strip, 0.0, SHADE);

        for line in [Rect { bottom: strip.top + MAP_LINE, ..strip }, Rect { top: strip.bottom - MAP_LINE, ..strip }] {
            canvas.fill_rounded(line, 0.0, Tint::opaque(ACCENT));
        }
    }

    fn paint_return_chip(&self, dc: HDC, canvas: &mut ChromeCanvas, chip: &ReturnChip, hovered: Option<CutPart>) {
        let is_hovered = hovered == Some(CutPart::Return(chip.index));

        if is_hovered {
            let end = Point { x: chip.line.right, y: chip.line.top };
            let dashes = Dashes {
                width: self.scale.px(LIT_LINE) as f32,
                length: self.scale.exact_px(RETURN_DASH),
            };
            canvas.line_dashed(chip.line.origin(), end, Tint::opaque(ACCENT), dashes);
        }

        canvas.fill_rounded(chip.area, CIRCLE, Tint::opaque(self.window.chips[usize::from(is_hovered)]));
        canvas.outline_rounded(chip.area, CIRCLE, CHIP_EDGE, self.scale.exact_px(HAIRLINE));
        canvas.icon_lined(icons::UNDO, chip.icon, Tint::opaque(WHITE), self.scale.exact_px(CAPTION_LINE));
        self.write_cut(dc, &chip.height, WHITE);
    }

    fn paint_strip(&self, dc: HDC, canvas: &mut ChromeCanvas, strip: &StripChrome, hovered: Option<CutPart>) {
        canvas.fill_rounded(strip.shade, 0.0, SHADE);
        strip.edges.iter().for_each(|edge| canvas.fill_rounded(*edge, 0.0, Tint::opaque(ACCENT)));

        for grip in &strip.grips {
            canvas.fill_rounded(*grip, CIRCLE, Tint::opaque(ACCENT));
            canvas.fill_rounded(grip.inflated(-self.scale.px(GRIP_RING)), CIRCLE, Tint::opaque(WHITE));
        }

        self.cast_shadow(canvas, strip.pill, CIRCLE);
        canvas.fill_rounded(strip.pill, CIRCLE, Tint::opaque(self.window.chips[0]));
        canvas.outline_rounded(strip.pill, CIRCLE, CHIP_EDGE, self.scale.exact_px(HAIRLINE));
        self.write_cut(dc, &strip.height, WHITE);

        if let Some(take) = &strip.take {
            self.paint_take_button(dc, canvas, take, hovered == Some(CutPart::Take));
        }

        self.paint_give_up(canvas, strip.give_up, hovered == Some(CutPart::GiveUp));
    }

    fn paint_take_button(&self, dc: HDC, canvas: &mut ChromeCanvas, take: &TakeButton, is_hovered: bool) {
        canvas.fill_rounded(take.area, CIRCLE, Tint::opaque(CHIP_FILLS[usize::from(is_hovered)]));
        canvas.fill_rounded(take.key.area, CIRCLE, KEY_FILL);
        self.write_cut(dc, &take.words, WHITE);
        self.write_cut(dc, &take.key, WHITE);
    }

    fn paint_give_up(&self, canvas: &mut ChromeCanvas, area: Rect, is_hovered: bool) {
        if is_hovered {
            canvas.fill_rounded(area, CIRCLE, GIVE_UP_FILL);
        }

        let icon = centered_square(area, self.scale.px(GIVE_UP_ICON));
        canvas.icon_lined(icons::CLOSE, icon, Tint::opaque(QUIET), self.scale.exact_px(CAPTION_LINE));
    }

    fn write_cut(&self, dc: HDC, label: &Label, color: Color) {
        write_centered(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(color));
    }
}
