use std::rc::Rc;

use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{HDC, IntersectClipRect},
};

use super::{CHIP_FILLS, ChromePainter, HAIRLINE, WHITE, with_viewport, write_centered, write_left};
use crate::{
    application::{
        chrome::Label,
        text_card::{CardButton, Presence, TextAction, TextBody, TextCard},
    },
    domain::geometry::{Point, Rect},
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::colorref,
        icons,
    },
};

const KEY_FILL: Tint = Tint { color: WHITE, opacity: 0x2E };
const KEY_RADIUS: f32 = 5.0;

pub struct CardFonts {
    pub code: Rc<Fonts>,
    pub strong: Rc<Fonts>,
}

impl ChromePainter {
    pub fn paint_text_card(
        &self,
        scene: &mut Frame,
        origin: Point,
        (card, shown): (&TextCard, Presence),
        fonts: &CardFonts,
    ) {
        let Ok((mut picture, corner)) = self.shade_of(card.panel, self.scale.exact_px(card.radius as f32)) else {
            return;
        };

        let place = corner.translated(Point { x: 0, y: shown.drop });
        let dc = picture.dc();
        let mut canvas = ChromeCanvas::new(&mut picture, corner);
        with_viewport(dc, corner, || self.draw_text_card(dc, &mut canvas, card, fonts));
        let written = self.written_on(card).map(|area| area.translated(corner.opposite()));
        written.for_each(|area| picture.make_opaque(area));
        picture.fade(shown.opacity);
        scene.blend(&picture, place, origin);
    }

    fn draw_text_card(&self, dc: HDC, canvas: &mut ChromeCanvas, card: &TextCard, fonts: &CardFonts) {
        let radius = self.scale.exact_px(card.radius as f32);
        let colors = &self.window.floating;
        let quiet = self.window.titles[1].info;
        canvas.fill_rounded(card.panel, radius, Tint::opaque(self.window.surface));
        canvas.outline_rounded(card.panel, radius, Tint::opaque(colors.edge), self.scale.exact_px(HAIRLINE));
        card.divider.iter().for_each(|divider| canvas.fill_rounded(*divider, 0.0, Tint::opaque(colors.edge)));
        card.icon.iter().for_each(|icon| canvas.icon(icons::COPY_TEXT, *icon, Tint::opaque(quiet)));

        for button in &card.buttons {
            self.paint_text_button((dc, canvas), button, card.hovered, &fonts.strong);
        }

        for (label, color) in [(&card.words, self.window.text), (&card.count, quiet)] {
            label.iter().for_each(|label| self.write_plain(dc, label, colorref(color)));
        }

        if let Some(body) = &card.body {
            self.paint_text_body(dc, canvas, body, fonts);
        }
    }

    fn paint_text_body(&self, dc: HDC, canvas: &mut ChromeCanvas, body: &TextBody, fonts: &CardFonts) {
        let corner = body.area.origin();
        let rows_font = [&self.fonts, &fonts.code][usize::from(body.is_code)];
        let ink = colorref(self.window.text);

        if let Some(more) = &body.more {
            let words = more.words.area.translated(corner);
            let font = fonts.strong.font(more.words.text_height);
            let color = Tint::opaque(self.window.floating.divider);
            more.rules.iter().for_each(|rule| canvas.fill_rounded(rule.translated(corner), 0.0, color));
            write_centered(dc, &more.words.text, words, font, colorref(self.window.floating.more));
        }

        if let Some(thumb) = body.thumb(self.scale) {
            canvas.fill_rounded(thumb, CIRCLE, Tint::opaque(self.window.floating.divider));
        }

        let Rect { left, top, right, bottom } = body.area;
        unsafe { IntersectClipRect(dc, left, top, right, bottom) };

        for (row, area) in body.rows_in_sight() {
            write_left(dc, &row.text, area, rows_font.font(row.text_height), ink);
        }
    }

    fn paint_text_button(
        &self,
        (dc, canvas): (HDC, &mut ChromeCanvas),
        button: &CardButton,
        hovered: Option<TextAction>,
        fonts: &Fonts,
    ) {
        let state = usize::from(hovered == Some(button.action));
        let is_primary = button.action == TextAction::Copy;
        let fill = [self.window.floating.fills[state], Tint::opaque(CHIP_FILLS[state])][usize::from(is_primary)];
        let ink = colorref([self.window.text, WHITE][usize::from(is_primary)]);
        let words = &button.words;
        canvas.fill_rounded(button.area, CIRCLE, fill);
        write_centered(dc, &words.text, words.area, fonts.font(words.text_height), ink);

        if let Some(key) = &button.key {
            canvas.fill_rounded(key.area, self.scale.exact_px(KEY_RADIUS), KEY_FILL);
            write_centered(dc, &key.text, key.area, fonts.font(key.text_height), ink);
        }
    }

    fn write_plain(&self, dc: HDC, label: &Label, ink: COLORREF) {
        write_centered(dc, &label.text, label.area, self.fonts.font(label.text_height), ink);
    }

    fn written_on(&self, card: &TextCard) -> impl Iterator<Item = Rect> {
        let words = [card.words.as_ref(), card.count.as_ref()].into_iter().flatten().map(|label| label.area);
        let buttons = card.buttons.iter().flat_map(|button| [Some(&button.words), button.key.as_ref()]);
        let body = card.body.as_ref().map(|body| body.text_area(self.scale));

        words.chain(buttons.flatten().map(|label| label.area)).chain(body)
    }
}
