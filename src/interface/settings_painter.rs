use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, HFONT,
        SetBkMode, SetTextColor, TRANSPARENT,
    },
};

use crate::{
    application::settings_page::{Control, Look, Piece, TextStyle},
    domain::{
        geometry::{Point, Rect, Scale, Size},
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::{colorref, draw_text, win_rect, with_selected},
    },
};

const BACKGROUND: Color = Color { red: 0x20, green: 0x20, blue: 0x20 };
pub const FIELD: Color = Color { red: 0x1C, green: 0x1C, blue: 0x1C };
pub const LIGHT: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const CARD: Color = Color { red: 0x2B, green: 0x2B, blue: 0x2B };
const BUTTON: Color = Color { red: 0x37, green: 0x37, blue: 0x37 };
const MUTED: Color = Color { red: 0xA3, green: 0xA3, blue: 0xA3 };
const WARNING: Color = Color { red: 0xFF, green: 0x99, blue: 0xA4 };
const KEY_SIDE: Color = Color { red: 0x1C, green: 0x1C, blue: 0x1C };
const CHOSEN: Color = Color { red: 0x25, green: 0x63, blue: 0xEB };
const ACCENT: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };
const FOCUS: Color = Color { red: 0x60, green: 0xA5, blue: 0xFA };
const SWITCH_OFF_EDGE: Color = Color { red: 0x9C, green: 0xA3, blue: 0xAF };
const SWITCH_OFF_KNOB: Color = Color { red: 0xD4, green: 0xD4, blue: 0xD4 };
const EDGE: Tint = Tint { color: LIGHT, opacity: 0x29 };
const KEY_EDGE: Tint = Tint { color: LIGHT, opacity: 0x2E };
const DIVIDER: Tint = Tint { color: LIGHT, opacity: 0x1A };
const HOVER: Tint = Tint { color: LIGHT, opacity: 0x14 };
const CARD_RADIUS: f32 = 6.0;
const CONTROL_RADIUS: f32 = 6.0;
const WELL_RADIUS: f32 = 8.0;
const KEY_RADIUS: f32 = 4.0;
const KEY_DEPTH: i32 = 2;
const FOCUS_RADIUS: f32 = 8.0;
const HAIRLINE: f32 = 1.0;
const FOCUS_WIDTH: f32 = 2.0;
const FOCUS_GAP: i32 = 3;
const FIELD_LINE: i32 = 2;
const KNOB_SIZE: i32 = 12;
const KNOB_INSET: i32 = 4;
const HEADING_TEXT: i32 = 22;
const BODY_TEXT: i32 = 14;
const SMALL_TEXT: i32 = 12;

pub struct Highlight {
    pub hovered: Option<Control>,
    pub focused: Option<Control>,
}

pub struct SettingsPainter<'a> {
    pub fonts: &'a Fonts,
    pub heading_fonts: &'a Fonts,
    pub scale: Scale,
}

impl SettingsPainter<'_> {
    pub fn paint(&self, frame: &mut Frame, pieces: &[Piece], highlight: &Highlight) {
        let whole = frame.bounds();
        ChromeCanvas::new(frame, Point::default()).fill_rounded(whole, 0.0, Tint::opaque(BACKGROUND));
        unsafe { SetBkMode(frame.dc(), TRANSPARENT) };

        for piece in pieces {
            let is_hovered = piece.control.is_some() && piece.control == highlight.hovered;
            self.paint_piece(frame, piece, is_hovered);
        }

        let focused = highlight.focused.and_then(|control| pieces.iter().find(|piece| piece.control == Some(control)));

        if let Some(piece) = focused {
            let ring = piece.area.inflated(self.scale.px(FOCUS_GAP));
            let mut canvas = ChromeCanvas::new(frame, Point::default());
            canvas.outline_rounded(ring, self.radius(FOCUS_RADIUS), Tint::opaque(FOCUS), self.radius(FOCUS_WIDTH));
        }
    }

    fn radius(&self, logical: f32) -> f32 {
        self.scale.exact_px(logical)
    }

    fn paint_piece(&self, frame: &mut Frame, piece: &Piece, is_hovered: bool) {
        let area = piece.area;

        match &piece.look {
            Look::Card => self.fill(frame, area, CARD_RADIUS, Tint::opaque(CARD)),
            Look::Well => self.fill(frame, area, WELL_RADIUS, Tint::opaque(FIELD)),
            Look::Divider => self.fill(frame, area, 0.0, DIVIDER),
            Look::Underline => self.fill(frame, area, CIRCLE, Tint::opaque(ACCENT)),
            Look::Text(text, style) => self.paint_text(frame, area, text, *style, is_hovered),
            Look::Segment(label, is_chosen) => self.paint_segment(frame, area, label, *is_chosen, is_hovered),
            Look::Switch(is_on) => self.paint_switch(frame, area, *is_on),
            Look::Button(label) => self.paint_button(frame, area, label, is_hovered),
            Look::Key(label) => self.paint_key(frame, area, label),
            Look::Prompt(label) => self.paint_prompt(frame, area, label),
            Look::Field => self.paint_field(frame, area),
        }
    }

    fn fill(&self, frame: &mut Frame, area: Rect, radius: f32, tint: Tint) {
        ChromeCanvas::new(frame, Point::default()).fill_rounded(area, self.radius(radius), tint);
    }

    fn outline(&self, frame: &mut Frame, area: Rect, radius: f32, tint: Tint) {
        ChromeCanvas::new(frame, Point::default()).outline_rounded(area, self.radius(radius), tint, HAIRLINE);
    }

    fn paint_text(&self, frame: &Frame, area: Rect, text: &str, style: TextStyle, is_hovered: bool) {
        let (font, color, format) = match style {
            TextStyle::Heading => (self.heading_fonts.font(self.scale.px(HEADING_TEXT)), LIGHT, DT_END_ELLIPSIS),
            TextStyle::ChosenTab => (self.heading_fonts.font(self.scale.px(BODY_TEXT)), LIGHT, DT_CENTER),
            TextStyle::Tab => {
                (self.fonts.font(self.scale.px(BODY_TEXT)), [MUTED, LIGHT][usize::from(is_hovered)], DT_CENTER)
            }
            TextStyle::Title => (self.fonts.font(self.scale.px(BODY_TEXT)), LIGHT, DT_END_ELLIPSIS),
            TextStyle::Hint => (self.fonts.font(self.scale.px(SMALL_TEXT)), MUTED, DT_END_ELLIPSIS),
            TextStyle::Warning => (self.fonts.font(self.scale.px(SMALL_TEXT)), WARNING, DT_END_ELLIPSIS),
            TextStyle::Path => (self.fonts.font(self.scale.px(SMALL_TEXT)), MUTED, DT_PATH_ELLIPSIS),
        };

        write(frame, Written { text, area, font, color: colorref(color), format });
    }

    fn small_centered(&self, frame: &Frame, area: Rect, text: &str) {
        let font = self.fonts.font(self.scale.px(SMALL_TEXT));
        write(frame, Written { text, area, font, color: colorref(LIGHT), format: DT_CENTER });
    }

    fn paint_segment(&self, frame: &mut Frame, area: Rect, label: &str, is_chosen: bool, is_hovered: bool) {
        let tint = match (is_chosen, is_hovered) {
            (true, _) => Some(Tint::opaque(CHOSEN)),
            (false, true) => Some(HOVER),
            (false, false) => None,
        };

        if let Some(tint) = tint {
            self.fill(frame, area, CONTROL_RADIUS, tint);
        }

        self.small_centered(frame, area, label);
    }

    fn paint_switch(&self, frame: &mut Frame, area: Rect, is_on: bool) {
        let knob_size = self.scale.px(KNOB_SIZE);
        let inset = self.scale.px(KNOB_INSET);
        let left = [area.left + inset, area.right - inset - knob_size][usize::from(is_on)];
        let knob = Rect::sized(
            Point { x: left, y: area.top + (area.height() - knob_size) / 2 },
            Size { width: knob_size, height: knob_size },
        );

        match is_on {
            true => self.fill(frame, area, CIRCLE, Tint::opaque(CHOSEN)),
            false => self.outline(frame, area, CIRCLE, Tint::opaque(SWITCH_OFF_EDGE)),
        }

        self.fill(frame, knob, CIRCLE, Tint::opaque([SWITCH_OFF_KNOB, LIGHT][usize::from(is_on)]));
    }

    fn paint_button(&self, frame: &mut Frame, area: Rect, label: &str, is_hovered: bool) {
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(BUTTON));

        if is_hovered {
            self.fill(frame, area, CONTROL_RADIUS, HOVER);
        }

        self.outline(frame, area, CONTROL_RADIUS, EDGE);
        self.small_centered(frame, area, label);
    }

    fn paint_key(&self, frame: &mut Frame, area: Rect, label: &str) {
        let face = Rect { bottom: area.bottom - self.scale.px(KEY_DEPTH), ..area };
        self.fill(frame, area, KEY_RADIUS, Tint::opaque(KEY_SIDE));
        self.fill(frame, face, KEY_RADIUS, Tint::opaque(BUTTON));
        self.outline(frame, area, KEY_RADIUS, KEY_EDGE);
        self.small_centered(frame, face, label);
    }

    fn paint_prompt(&self, frame: &mut Frame, area: Rect, label: &str) {
        self.fill(frame, area, KEY_RADIUS, Tint::opaque(FIELD));
        self.outline(frame, area, KEY_RADIUS, Tint::opaque(ACCENT));
        self.small_centered(frame, area, label);
    }

    fn paint_field(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(FIELD));
        self.outline(frame, area, CONTROL_RADIUS, EDGE);
        let line = Rect {
            top: area.bottom - self.scale.px(FIELD_LINE),
            ..area.inflated(-self.scale.px(1))
        };
        self.fill(frame, line, 0.0, Tint::opaque(ACCENT));
    }
}

struct Written<'a> {
    text: &'a str,
    area: Rect,
    font: HFONT,
    color: COLORREF,
    format: DRAW_TEXT_FORMAT,
}

fn write(frame: &Frame, written: Written) {
    let dc = frame.dc();
    let mut bounds = win_rect(written.area);
    let format = written.format | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    unsafe { SetTextColor(dc, written.color) };
    with_selected(dc, written.font.into(), || draw_text(dc, written.text, &mut bounds, format));
}
