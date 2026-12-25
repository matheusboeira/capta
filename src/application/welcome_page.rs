use super::{
    page::{Control, GLYPH_GAP, GLYPH_SIZE, Glyph, Look, Page, Piece, ROW_HEIGHT, TITLE_TEXT, TextStyle, Words},
    ports::TextMeasure,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    reader_parts::{READER, READER_PARTS},
    recent::{day_and_year, time_label},
    settings::{Moment, PRINT_SCREEN_HOTKEYS, Settings, Startup},
    texts::{PLACEHOLDER, Texts},
};

pub const BIG_KEY_TEXT: i32 = 21;
pub const TRAY_CLOCK_TEXT: f32 = 11.5;

const CLIENT: Size = Size { width: 544, height: 539 };
const SIDE: i32 = 35;
const GREETING_TOP: i32 = 26;
const GREETING_HEIGHT: i32 = 34;
const LEAD_TOP: i32 = 74;
const LEAD_HEIGHT: i32 = 20;
const KEYS_TOP: i32 = 109;
const KEY_HEIGHT: i32 = 48;
const KEY_PADDING: i32 = 17;
const KEY_GAP: i32 = 10;
const CHOICES_TOP: i32 = 175;
const PRINT_SCREEN_ROW: i32 = 72;
const GAP: i32 = 14;
const TRAY_HEIGHT: i32 = 57;
const TRAY_PADDING: i32 = 17;
const TRAY_GAP: i32 = 11;
const TRAY_LINE: i32 = 17;
const CLOCK_LINE: i32 = 16;
const TRAY_TILE: i32 = 30;
const TRAY_SIGN: i32 = 15;
const NOTE_HEIGHT: i32 = 18;
const ACTION_HEIGHT: i32 = 34;
const ACTION_PADDING: i32 = 18;
const ACTION_GAP: i32 = 10;
const BOTTOM: i32 = 26;

pub struct WelcomeState<'a> {
    pub settings: &'a Settings,
    pub keycaps: &'a [String],
    pub shortcut: &'a str,
    pub startup: Startup,
    pub is_waiting_for_print_screen: bool,
    pub now: Moment,
}

pub fn client_size(scale: Scale) -> Size {
    Size {
        width: scale.px(CLIENT.width),
        height: scale.px(CLIENT.height),
    }
}

pub fn uses_print_screen(settings: &Settings) -> bool {
    settings.hotkeys == PRINT_SCREEN_HOTKEYS
}

pub fn pieces(state: &WelcomeState, texts: &Texts, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
    let mut page = Page {
        scale,
        measure,
        settings: state.settings,
        left: scale.px(SIDE),
        width: scale.px(CLIENT.width - 2 * SIDE),
        pieces: Vec::new(),
    };

    page.welcome(state, texts);

    page.pieces
}

impl Page<'_> {
    fn welcome(&mut self, state: &WelcomeState, texts: &Texts) {
        self.text(self.full_line(self.px(GREETING_TOP), GREETING_HEIGHT), texts.welcome, TextStyle::Greeting);
        let press = texts.press_to_capture[usize::from(uses_print_screen(state.settings))];
        self.text(self.full_line(self.px(LEAD_TOP), LEAD_HEIGHT), press, TextStyle::Lead);
        self.big_keys(self.px(KEYS_TOP), state.keycaps);
        let choices = self.choices(self.px(CHOICES_TOP), state, texts);
        let tray = self.tray_place(choices.bottom + self.px(GAP), state.now, texts);
        let megabytes = READER_PARTS[READER].megabytes().to_string();
        let note = self.full_line(tray.bottom + self.px(GAP), NOTE_HEIGHT);
        self.text(note, &texts.downloads_reader.replace(PLACEHOLDER, &megabytes), TextStyle::Aside);
        self.ways_out(texts);
    }

    fn full_line(&self, top: i32, height: i32) -> Rect {
        Rect::sized(Point { x: self.left, y: top }, Size { width: self.width, height: self.px(height) })
    }

    fn big_keys(&mut self, top: i32, keycaps: &[String]) {
        let mut left = self.left;

        for key in keycaps {
            let width = self.width_of(key, BIG_KEY_TEXT) + 2 * self.px(KEY_PADDING);
            let area = Rect::sized(Point { x: left, y: top }, Size { width, height: self.px(KEY_HEIGHT) });
            self.add(area, Look::BigKey(key.clone()), None);
            left = area.right + self.px(KEY_GAP);
        }
    }

    fn choices(&mut self, top: i32, state: &WelcomeState, texts: &Texts) -> Rect {
        let card = self.rows(top, &[PRINT_SCREEN_ROW, ROW_HEIGHT, ROW_HEIGHT]);
        self.print_screen_row(card.rows[0], state, texts);
        self.startup_row(card.rows[1], state.startup, texts);
        self.language_row(card.rows[2], texts);

        card.card
    }

    fn print_screen_row(&mut self, row: Rect, state: &WelcomeState, texts: &Texts) {
        let (lines, style) = match state.is_waiting_for_print_screen {
            true => (texts.print_screen_taken, TextStyle::Warning),
            false => (texts.uses_print_screen_hint, TextStyle::Hint),
        };

        let lines = lines.map(|line| line.replace(PLACEHOLDER, state.shortcut));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let is_on = state.is_waiting_for_print_screen || uses_print_screen(state.settings);
        let words = Words::new(texts.uses_print_screen, &lines).styled(style);
        self.row_with_switch(row, &words, Control::PrintScreen, is_on);
    }

    fn tray_place(&mut self, top: i32, now: Moment, texts: &Texts) -> Rect {
        let area = self.full_line(top, TRAY_HEIGHT);
        self.add(area, Look::TrayBox, None);
        let padding = self.px(TRAY_PADDING);
        let inner = Rect {
            left: area.left + padding,
            right: area.right - padding,
            ..area
        };
        let middle = (inner.top + inner.bottom) / 2;

        for (line, bottom) in texts.tray_place.into_iter().zip([middle, middle + self.px(TRAY_LINE)]) {
            let line_area = Rect { top: bottom - self.px(TRAY_LINE), bottom, ..inner };
            self.text(line_area, line, TextStyle::Tray);
        }

        self.tray_corner(inner, now, texts);

        area
    }

    fn tray_corner(&mut self, inner: Rect, now: Moment, texts: &Texts) {
        let middle = (inner.top + inner.bottom) / 2;
        let size = self.scale.exact_px(TRAY_CLOCK_TEXT).round() as i32;
        let clock = [time_label(now), day_and_year(now, texts)];
        let mut left = inner.right;

        for (label, bottom) in clock.iter().zip([middle, middle + self.px(CLOCK_LINE)]) {
            let start = inner.right - self.measure.measure(label, size).width;
            let line = Rect {
                left: start,
                top: bottom - self.px(CLOCK_LINE),
                right: inner.right,
                bottom,
            };
            self.text(line, label, TextStyle::Clock);
            left = left.min(start);
        }

        let signs = [
            (Look::TraySign(Glyph::Speaker), TRAY_SIGN),
            (Look::TrayTile, TRAY_TILE),
            (Look::TraySign(Glyph::ChevronUp), TRAY_SIGN),
        ];

        for (look, side) in signs {
            let side = self.px(side);
            let corner = Point { x: left - self.px(TRAY_GAP) - side, y: middle - side / 2 };
            self.add(Rect::sized(corner, Size { width: side, height: side }), look, None);
            left = corner.x;
        }
    }

    fn ways_out(&mut self, texts: &Texts) {
        let bottom = self.px(CLIENT.height - BOTTOM);
        let top = bottom - self.px(ACTION_HEIGHT);
        let right = self.left + self.width;
        let padding = 2 * self.px(ACTION_PADDING);
        let capture_width = self.width_of(texts.capture_now, TITLE_TEXT) + self.px(GLYPH_SIZE + GLYPH_GAP) + padding;
        let capture = Rect { left: right - capture_width, top, right, bottom };
        let close_right = capture.left - self.px(ACTION_GAP);
        let close = Rect {
            left: close_right - self.width_of(texts.close_window, TITLE_TEXT) - padding,
            right: close_right,
            ..capture
        };

        self.add(close, Look::LargeButton(texts.close_window.into()), Some(Control::CloseWindow));
        let look = Look::LargePrimaryButton(Glyph::Viewfinder, texts.capture_now.into());
        self.add(capture, look, Some(Control::CaptureNow));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::page::{area_of, controls},
        domain::{settings::Language, texts::PORTUGUESE},
    };

    struct SixPixelsPerCharacter;

    impl TextMeasure for SixPixelsPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 6 * text.chars().count() as i32, height }
        }
    }

    fn page(settings: &Settings, keycaps: &[&str], is_waiting_for_print_screen: bool) -> Vec<Piece> {
        let keycaps: Vec<String> = keycaps.iter().map(|key| key.to_string()).collect();

        let state = WelcomeState {
            settings,
            keycaps: &keycaps,
            shortcut: "Ctrl + Shift + S",
            startup: Startup::On,
            is_waiting_for_print_screen,
            now: Moment {
                year: 2026,
                month: 12,
                day: 25,
                hour: 9,
                minute: 41,
                second: 0,
            },
        };

        pieces(&state, &PORTUGUESE, Scale::from_dpi(96), &SixPixelsPerCharacter)
    }

    fn shows(page: &[Piece], text: &str, style: TextStyle) -> bool {
        page.iter().any(|piece| piece.look == Look::Text(text.into(), style))
    }

    fn big_keys(page: &[Piece]) -> Vec<&str> {
        let key = |piece: &'_ Piece| matches!(piece.look, Look::BigKey(_));

        page.iter().filter(|piece| key(piece)).map(|piece| label_of(&piece.look)).collect()
    }

    fn label_of(look: &Look) -> &str {
        match look {
            Look::BigKey(label) => label,
            _ => "",
        }
    }

    #[test]
    fn it_shows_the_keys_to_press_the_three_choices_and_the_two_ways_out() {
        let page = page(&Settings::default(), &["Ctrl", "Shift", "S"], false);

        assert_eq!(big_keys(&page), ["Ctrl", "Shift", "S"]);
        assert!(shows(&page, "Aperte as três teclas para congelar a tela e escolher uma área.", TextStyle::Lead));

        assert_eq!(
            controls(&page),
            [
                Control::PrintScreen,
                Control::Startup,
                Control::Language(Language::Portuguese),
                Control::Language(Language::English),
                Control::CloseWindow,
                Control::CaptureNow
            ]
        );
    }

    #[test]
    fn with_print_screen_chosen_its_switch_is_on_and_one_key_is_asked_for() {
        let settings = Settings { hotkeys: PRINT_SCREEN_HOTKEYS, ..Settings::default() };
        let page = page(&settings, &["PrtSc"], false);
        let switch = page.iter().find(|piece| piece.control == Some(Control::PrintScreen)).unwrap();

        assert_eq!(switch.look, Look::Switch(true));
        assert!(shows(&page, "Aperte a tecla para congelar a tela e escolher uma área.", TextStyle::Lead));
    }

    #[test]
    fn while_windows_holds_print_screen_the_switch_stays_on_and_the_old_keys_are_the_ones_to_press() {
        let page = page(&Settings::default(), &["Ctrl", "Shift", "S"], true);
        let switch = page.iter().find(|piece| piece.control == Some(Control::PrintScreen)).unwrap();
        let first = "Falta desligar o Print Screen na tela do Windows que se abriu.";

        assert_eq!(switch.look, Look::Switch(true));
        assert!(shows(&page, first, TextStyle::Warning));
        assert!(shows(&page, "Até lá, vale Ctrl + Shift + S", TextStyle::Warning));
        assert_eq!(big_keys(&page), ["Ctrl", "Shift", "S"]);
        assert!(!shows(&page, PORTUGUESE.uses_print_screen_hint[0], TextStyle::Hint));
    }

    #[test]
    fn the_place_of_the_icon_is_shown_between_the_arrow_and_the_clock() {
        let page = page(&Settings::default(), &["Ctrl", "Shift", "S"], false);
        let place = |look: Look| page.iter().find(|piece| piece.look == look).unwrap().area;
        let tray = place(Look::TrayBox);
        let tile = place(Look::TrayTile);
        let clock = place(Look::Text("25/12/2026".into(), TextStyle::Clock));

        assert!(place(Look::TraySign(Glyph::ChevronUp)).right < tile.left);
        assert!(tile.right < place(Look::TraySign(Glyph::Speaker)).left && tile.right < clock.left);
        assert!(clock.right < tray.right && clock.bottom < tray.bottom && tile.top > tray.top);
    }

    #[test]
    fn nothing_leaves_the_window_and_the_buttons_stay_under_the_choices() {
        let page = page(&Settings::default(), &["Ctrl", "Shift", "S"], false);
        let window = client_size(Scale::from_dpi(96));
        let card = page.iter().find(|piece| piece.look == Look::Card).unwrap().area;
        let capture = area_of(&page, Control::CaptureNow).unwrap();

        assert!(page.iter().all(|piece| piece.area.right <= window.width && piece.area.bottom <= window.height));
        assert!(capture.top > card.bottom && capture.right == card.right);
    }

    #[test]
    fn the_download_of_the_reader_is_told_between_the_choices_and_the_buttons() {
        let page = page(&Settings::default(), &["Ctrl", "Shift", "S"], false);
        let card = page.iter().find(|piece| piece.look == Look::Card).unwrap().area;
        let capture = area_of(&page, Control::CaptureNow).unwrap();
        let megabytes = READER_PARTS[READER].megabytes().to_string();

        let look = Look::Text(PORTUGUESE.downloads_reader.replace(PLACEHOLDER, &megabytes), TextStyle::Aside);
        let told = page.iter().find(|piece| piece.look == look).unwrap().area;

        assert!(told.top > card.bottom && told.bottom < capture.top);
    }
}
