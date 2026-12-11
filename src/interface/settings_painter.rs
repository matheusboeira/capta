use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, HFONT,
        SetBkMode, SetTextColor, TRANSPARENT,
    },
};

use crate::{
    application::settings_page::{CaptureAction, Control, Look, Piece, SideTab, TextStyle},
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::{colorref, draw_text, win_rect, with_selected},
        icons::{self, Icon},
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
const ACTIVE_TILE: Color = Color { red: 0x33, green: 0x33, blue: 0x33 };
const EMPTY_ICON: Color = Color { red: 0x8A, green: 0x8A, blue: 0x8A };
const FLOATING_SHADE: Color = Color { red: 0x18, green: 0x18, blue: 0x18 };
const FLOATING: Tint = Tint { color: FLOATING_SHADE, opacity: 0xE6 };
const EDGE: Tint = Tint { color: LIGHT, opacity: 0x29 };
const KEY_EDGE: Tint = Tint { color: LIGHT, opacity: 0x2E };
const DIVIDER: Tint = Tint { color: LIGHT, opacity: 0x1A };
const HOVER: Tint = Tint { color: LIGHT, opacity: 0x14 };
const CHOSEN_TAB: Tint = Tint { color: LIGHT, opacity: 0x14 };
const HOVERED_TAB: Tint = Tint { color: LIGHT, opacity: 0x0A };
const TAB_TEXT: [Color; 2] = [Color { red: 0xE0, green: 0xE0, blue: 0xE0 }, LIGHT];
const TAB_ICONS: [Icon; 4] = [icons::SLIDERS, icons::KEYBOARD, icons::SAVE, icons::RECENT];
const ACTION_ICONS: [Icon; 2] = [icons::COPY, icons::FOLDER];
const ACTION_ICON_SIZE: i32 = 16;
const THUMBNAIL_RADIUS: f32 = 4.0;
const TAB_PADDING: i32 = 10;
const TAB_ICON_SIZE: i32 = 18;
const TAB_ICON_GAP: i32 = 12;
const PILL: Size = Size { width: 3, height: 16 };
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
    pub thumbnails: &'a [Option<Image>],
}

#[derive(Clone, Copy)]
struct Lighting {
    is_hovered: bool,
    is_active: bool,
}

impl SettingsPainter<'_> {
    pub fn paint(&self, frame: &mut Frame, pieces: &[Piece], highlight: &Highlight) {
        let whole = frame.bounds();
        ChromeCanvas::new(frame, Point::default()).fill_rounded(whole, 0.0, Tint::opaque(BACKGROUND));
        unsafe { SetBkMode(frame.dc(), TRANSPARENT) };
        let focused_capture = highlight.focused.and_then(Control::capture);
        let active = highlight.hovered.and_then(Control::capture).or(focused_capture);

        for piece in pieces {
            let lighting = Lighting {
                is_hovered: piece.control.is_some() && piece.control == highlight.hovered,
                is_active: active.is_some() && piece.control.and_then(Control::capture) == active,
            };

            self.paint_piece(frame, piece, lighting);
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

    fn paint_piece(&self, frame: &mut Frame, piece: &Piece, lighting: Lighting) {
        let (area, is_hovered) = (piece.area, lighting.is_hovered);

        match &piece.look {
            Look::Card => self.fill(frame, area, CARD_RADIUS, Tint::opaque(CARD)),
            Look::Well => self.fill(frame, area, WELL_RADIUS, Tint::opaque(FIELD)),
            Look::Divider => self.fill(frame, area, 0.0, DIVIDER),
            Look::SideTab(side_tab) => self.paint_side_tab(frame, area, side_tab, is_hovered),
            Look::Text(text, style) => self.paint_text(frame, area, text, *style),
            Look::Segment(label, is_chosen) => self.paint_segment(frame, area, label, *is_chosen, is_hovered),
            Look::Switch(is_on) => self.paint_switch(frame, area, *is_on),
            Look::Button(label) => self.paint_button(frame, area, label, is_hovered),
            Look::Key(label) => self.paint_key(frame, area, label),
            Look::Prompt(label) => self.paint_prompt(frame, area, label),
            Look::Field => self.paint_field(frame, area),
            Look::Tile => self.paint_tile(frame, area, lighting.is_active),
            Look::Thumbnail(index) => self.paint_thumbnail(frame, area, *index),
            Look::CaptureAction(action) => self.paint_capture_action(frame, area, *action, lighting),
            Look::EmptyIcon => self.paint_empty_icon(frame, area),
        }
    }

    fn fill(&self, frame: &mut Frame, area: Rect, radius: f32, tint: Tint) {
        ChromeCanvas::new(frame, Point::default()).fill_rounded(area, self.radius(radius), tint);
    }

    fn outline(&self, frame: &mut Frame, area: Rect, radius: f32, tint: Tint) {
        ChromeCanvas::new(frame, Point::default()).outline_rounded(area, self.radius(radius), tint, HAIRLINE);
    }

    fn paint_text(&self, frame: &Frame, area: Rect, text: &str, style: TextStyle) {
        let (font, color, format) = match style {
            TextStyle::Heading => (self.heading_fonts.font(self.scale.px(HEADING_TEXT)), LIGHT, DT_END_ELLIPSIS),
            TextStyle::Title => (self.fonts.font(self.scale.px(BODY_TEXT)), LIGHT, DT_END_ELLIPSIS),
            TextStyle::Hint => (self.fonts.font(self.scale.px(SMALL_TEXT)), MUTED, DT_END_ELLIPSIS),
            TextStyle::Warning => (self.fonts.font(self.scale.px(SMALL_TEXT)), WARNING, DT_END_ELLIPSIS),
            TextStyle::Path => (self.fonts.font(self.scale.px(SMALL_TEXT)), MUTED, DT_PATH_ELLIPSIS),
        };

        write(frame, Written { text, area, font, color: colorref(color), format });
    }

    fn paint_side_tab(&self, frame: &mut Frame, area: Rect, side_tab: &SideTab, is_hovered: bool) {
        match (side_tab.is_chosen, is_hovered) {
            (true, _) => self.paint_chosen_tab(frame, area),
            (false, true) => self.fill(frame, area, CONTROL_RADIUS, HOVERED_TAB),
            (false, false) => {}
        }

        let color = TAB_TEXT[usize::from(side_tab.is_chosen)];
        let icon = self.tab_icon_area(area);
        ChromeCanvas::new(frame, Point::default()).icon(TAB_ICONS[side_tab.tab as usize], icon, Tint::opaque(color));
        let label = Rect {
            left: icon.right + self.scale.px(TAB_ICON_GAP),
            right: area.right - self.scale.px(TAB_PADDING),
            ..area
        };
        let font = self.fonts.font(self.scale.px(BODY_TEXT));

        write(
            frame,
            Written {
                text: &side_tab.label,
                area: label,
                font,
                color: colorref(color),
                format: DT_END_ELLIPSIS,
            },
        );
    }

    fn paint_chosen_tab(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CONTROL_RADIUS, CHOSEN_TAB);
        let pill = Size {
            width: self.scale.px(PILL.width),
            height: self.scale.px(PILL.height),
        };
        let corner = Point {
            x: area.left,
            y: area.top + (area.height() - pill.height) / 2,
        };
        self.fill(frame, Rect::sized(corner, pill), CIRCLE, Tint::opaque(ACCENT));
    }

    fn tab_icon_area(&self, area: Rect) -> Rect {
        let side = self.scale.px(TAB_ICON_SIZE);
        let corner = Point {
            x: area.left + self.scale.px(TAB_PADDING),
            y: area.top + (area.height() - side) / 2,
        };

        Rect::sized(corner, Size { width: side, height: side })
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

    fn paint_tile(&self, frame: &mut Frame, area: Rect, is_active: bool) {
        self.fill(frame, area, CARD_RADIUS, Tint::opaque([CARD, ACTIVE_TILE][usize::from(is_active)]));

        if is_active {
            self.outline(frame, area, CARD_RADIUS, EDGE);
        }
    }

    fn paint_thumbnail(&self, frame: &mut Frame, area: Rect, index: usize) {
        self.fill(frame, area, THUMBNAIL_RADIUS, Tint::opaque(FIELD));

        let Some(Some(picture)) = self.thumbnails.get(index) else {
            return;
        };

        let size = Size { width: picture.width, height: picture.height };
        let corner = centered(area, size).origin();
        ChromeCanvas::new(frame, Point::default()).picture(picture, corner, self.radius(THUMBNAIL_RADIUS));
    }

    fn paint_capture_action(&self, frame: &mut Frame, area: Rect, action: CaptureAction, lighting: Lighting) {
        if !lighting.is_active {
            return;
        }

        self.fill(frame, area, CONTROL_RADIUS, FLOATING);

        if lighting.is_hovered {
            self.fill(frame, area, CONTROL_RADIUS, HOVER);
        }

        self.outline(frame, area, CONTROL_RADIUS, KEY_EDGE);
        let side = self.scale.px(ACTION_ICON_SIZE);
        let icon = centered(area, Size { width: side, height: side });
        ChromeCanvas::new(frame, Point::default()).icon(ACTION_ICONS[action as usize], icon, Tint::opaque(LIGHT));
    }

    fn paint_empty_icon(&self, frame: &mut Frame, area: Rect) {
        ChromeCanvas::new(frame, Point::default()).icon(icons::RECENT, area, Tint::opaque(EMPTY_ICON));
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

fn centered(area: Rect, size: Size) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - size.width) / 2,
        y: area.top + (area.height() - size.height) / 2,
    };

    Rect::sized(corner, size)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::settings_page::{PageState, RecentCapture, Tab, client_size, pieces},
        domain::{settings::Settings, texts::PORTUGUESE},
        infrastructure::fonts::{CHROME_FACE, HEADING_FACE},
    };

    const DPIS: [i32; 3] = [96, 120, 144];
    const CENTERING_TOLERANCE: i32 = 1;
    const COLOR_BITS: u32 = 0x00FF_FFFF;

    struct Ink {
        top: i32,
        bottom: i32,
    }

    impl Ink {
        fn middle_twice(&self) -> i32 {
            self.top + self.bottom
        }
    }

    fn page(scale: Scale, fonts: &Fonts) -> Vec<Piece> {
        page_of(Tab::General, scale, fonts, &[])
    }

    fn page_of(tab: Tab, scale: Scale, fonts: &Fonts, captures: &[RecentCapture]) -> Vec<Piece> {
        let keycaps =
            [vec!["PrtSc".to_string()], vec!["Shift".into(), "PrtSc".into()], vec!["Alt".into(), "PrtSc".into()]];

        let state = PageState {
            tab,
            settings: &Settings::default(),
            starts_with_windows: false,
            folder: "C:\\Fotos",
            preview: "x.png",
            hotkeys: &keycaps,
            recording: None,
            refusal: None,
            captures,
        };

        pieces(&state, &PORTUGUESE, scale, fonts)
    }

    fn ink_rows(frame: &Frame, area: Rect, columns: [i32; 2]) -> Ink {
        let inked =
            |y: i32| (columns[0]..columns[1]).any(|x| frame.pixel(Point { x, y }).unwrap_or(0) & COLOR_BITS > 0);
        let rows: Vec<i32> = (area.top..area.bottom).filter(|y| inked(*y)).collect();

        Ink { top: rows[0], bottom: rows[rows.len() - 1] }
    }

    fn painter_for<'a>(scale: Scale, fonts: &'a Fonts, heading_fonts: &'a Fonts) -> SettingsPainter<'a> {
        SettingsPainter { fonts, heading_fonts, scale, thumbnails: &[] }
    }

    fn text_area(pieces: &[Piece], text: &str, style: TextStyle) -> Rect {
        let look = Look::Text(text.into(), style);

        pieces.iter().find(|piece| piece.look == look).map(|piece| piece.area).unwrap()
    }

    #[test]
    fn a_tile_size_and_time_stand_on_one_baseline() {
        let (fonts, heading_fonts) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());
        let captures = [RecentCapture { size: "1920 × 1080".into(), saved: "14:32".into() }];

        for dpi in DPIS {
            let scale = Scale::from_dpi(dpi);
            let painter = painter_for(scale, &fonts, &heading_fonts);
            let frame = Frame::blank(client_size(scale)).unwrap();
            let pieces = page_of(Tab::Recent, scale, &fonts, &captures);
            let size = text_area(&pieces, "1920 × 1080", TextStyle::Title);
            let saved = text_area(&pieces, "14:32", TextStyle::Hint);
            painter.paint_text(&frame, size, "1920 × 1080", TextStyle::Title);
            painter.paint_text(&frame, saved, "14:32", TextStyle::Hint);
            let size_ink = ink_rows(&frame, size, [size.left, size.right]);
            let saved_ink = ink_rows(&frame, saved, [saved.left, saved.right]);

            assert!(
                (size_ink.bottom - saved_ink.bottom).abs() <= CENTERING_TOLERANCE,
                "{dpi}: {} vs {}",
                size_ink.bottom,
                saved_ink.bottom
            );
        }
    }

    #[test]
    fn each_sidebar_icon_and_name_share_the_middle_of_their_row() {
        let (fonts, heading_fonts) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());

        for dpi in DPIS {
            let scale = Scale::from_dpi(dpi);
            let painter = painter_for(scale, &fonts, &heading_fonts);
            let mut frame = Frame::blank(client_size(scale)).unwrap();

            for piece in page(scale, &fonts) {
                let Look::SideTab(side_tab) = &piece.look else {
                    continue;
                };

                let plain = SideTab { is_chosen: false, ..side_tab.clone() };
                painter.paint_side_tab(&mut frame, piece.area, &plain, false);
                let icon_area = painter.tab_icon_area(piece.area);
                let icon = ink_rows(&frame, piece.area, [icon_area.left, icon_area.right]);
                let name = ink_rows(&frame, piece.area, [icon_area.right + 1, piece.area.right]);
                let row_middle_twice = piece.area.top + piece.area.bottom - 1;

                assert!((icon.middle_twice() - row_middle_twice).abs() <= 2 * CENTERING_TOLERANCE, "{dpi}: icon");
                assert!(
                    (name.middle_twice() - icon.middle_twice()).abs() <= 2 * CENTERING_TOLERANCE,
                    "{dpi}: {} {}..{} vs {}..{}",
                    plain.label,
                    name.top,
                    name.bottom,
                    icon.top,
                    icon.bottom
                );
            }
        }
    }
}
