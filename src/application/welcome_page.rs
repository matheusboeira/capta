use super::{
    page::{
        BUTTON_PADDING, Control, GLYPH_GAP, GLYPH_SIZE, Glyph, HINT_HEIGHT, HINT_TOP, Look, Page, Piece, ROW_HEIGHT,
        TITLE_HEIGHT, TITLE_TOP, TextStyle,
    },
    ports::TextMeasure,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    reader_parts::{READER, READER_PARTS},
    settings::{PRINT_SCREEN_HOTKEYS, Settings},
    texts::{PLACEHOLDER, Texts},
};

pub const BIG_KEY_TEXT: i32 = 21;

const CLIENT: Size = Size { width: 544, height: 509 };
const SIDE: i32 = 35;
const TOP: i32 = 25;
const BOTTOM: i32 = 26;
const GAP: i32 = 19;
const GREETING_HEIGHT: i32 = 40;
const LEAD_HEIGHT: i32 = 22;
const LEAD_GAP: i32 = 14;
const KEY_HEIGHT: i32 = 47;
const KEY_PADDING: i32 = 17;
const KEY_GAP: i32 = 10;
const ACTION_HEIGHT: i32 = 35;
const ACTION_GAP: i32 = 10;

pub struct WelcomeState<'a> {
    pub settings: &'a Settings,
    pub keycaps: &'a [String],
    pub starts_with_windows: bool,
    pub is_print_screen_taken: bool,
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
        let greeting = self.full_line(self.px(TOP), GREETING_HEIGHT);
        self.text(greeting, texts.welcome, TextStyle::Greeting);
        let lead = self.full_line(greeting.bottom + self.px(LEAD_GAP), LEAD_HEIGHT);
        let press = texts.press_to_capture[usize::from(uses_print_screen(state.settings))];
        self.text(lead, press, TextStyle::Lead);
        let keys_top = lead.bottom + self.px(GAP);
        self.big_keys(keys_top, state.keycaps);
        let choices = self.choices(keys_top + self.px(KEY_HEIGHT + GAP), state, texts);
        self.reader_on_its_way(choices.bottom + self.px(GAP), texts);
        self.ways_out(texts);
    }

    fn reader_on_its_way(&mut self, top: i32, texts: &Texts) {
        let megabytes = READER_PARTS[READER].megabytes().to_string();

        for (index, line) in (0..).zip(texts.downloads_reader) {
            let area = self.full_line(top + index * self.px(HINT_HEIGHT), HINT_HEIGHT);
            self.text(area, &line.replace(PLACEHOLDER, &megabytes), TextStyle::Hint);
        }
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
        let tall = self.px(ROW_HEIGHT + HINT_HEIGHT);
        let card = self.card(top, tall + 2 * self.px(ROW_HEIGHT));
        let print_screen = Rect { bottom: card.top + tall, ..card };
        let startup = Rect {
            top: print_screen.bottom,
            bottom: print_screen.bottom + self.px(ROW_HEIGHT),
            ..card
        };
        let language = Rect { top: startup.bottom, ..card };
        self.print_screen_row(print_screen, state, texts);
        self.divider_above(startup);
        self.row_text(startup, texts.startup, texts.startup_hint);
        self.switch(startup, Control::Startup, state.starts_with_windows);
        self.divider_above(language);
        self.row_text(language, texts.language, texts.language_hint);
        self.languages(language, state.settings.language);

        card
    }

    fn print_screen_row(&mut self, row: Rect, state: &WelcomeState, texts: &Texts) {
        let (lines, style) = match state.is_print_screen_taken {
            true => (texts.print_screen_taken, TextStyle::Warning),
            false => (texts.uses_print_screen_hint, TextStyle::Hint),
        };

        self.card_text(row, TITLE_TOP, TITLE_HEIGHT, texts.uses_print_screen, TextStyle::Title);

        for (index, line) in (0..).zip(lines) {
            self.card_text(row, HINT_TOP + index * HINT_HEIGHT, HINT_HEIGHT, line, style);
        }

        self.switch(row, Control::PrintScreen, uses_print_screen(state.settings));
    }

    fn ways_out(&mut self, texts: &Texts) {
        let bottom = self.px(CLIENT.height - BOTTOM);
        let top = bottom - self.px(ACTION_HEIGHT);
        let right = self.left + self.width;
        let glyph = self.px(GLYPH_SIZE + GLYPH_GAP);
        let capture_width = self.button_width(texts.capture_now) + glyph + self.px(BUTTON_PADDING) / 2;
        let capture = Rect { left: right - capture_width, top, right, bottom };
        let close_right = capture.left - self.px(ACTION_GAP);
        let close = Rect {
            left: close_right - self.button_width(texts.close_window),
            right: close_right,
            ..capture
        };

        self.add(close, Look::Button(texts.close_window.into()), Some(Control::CloseWindow));
        let look = Look::PrimaryButton(Glyph::Viewfinder, texts.capture_now.into());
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

    fn page(settings: &Settings, keycaps: &[&str], is_print_screen_taken: bool) -> Vec<Piece> {
        let keycaps: Vec<String> = keycaps.iter().map(|key| key.to_string()).collect();

        let state = WelcomeState {
            settings,
            keycaps: &keycaps,
            starts_with_windows: true,
            is_print_screen_taken,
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
    fn print_screen_still_held_by_windows_is_said_in_its_row() {
        let settings = Settings { hotkeys: PRINT_SCREEN_HOTKEYS, ..Settings::default() };
        let page = page(&settings, &["PrtSc"], true);

        assert!(PORTUGUESE.print_screen_taken.iter().all(|line| shows(&page, line, TextStyle::Warning)));
        assert!(!shows(&page, PORTUGUESE.uses_print_screen_hint[0], TextStyle::Hint));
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

        for line in PORTUGUESE.downloads_reader {
            let look = Look::Text(line.replace(PLACEHOLDER, &megabytes), TextStyle::Hint);
            let told = page.iter().find(|piece| piece.look == look).unwrap().area;

            assert!(told.top > card.bottom && told.bottom < capture.top, "{line}");
        }
    }
}
