use super::ports::TextMeasure;
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    settings::{Language, Settings},
    texts::Texts,
};

const WIDTH: i32 = 500;
const PADDING: i32 = 20;
const HEADING_TOP: i32 = 8;
const HEADING_HEIGHT: i32 = 32;
const TABS_TOP: i32 = 48;
const TAB_HEIGHT: i32 = 38;
const TAB_PADDING: i32 = 12;
const TAB_GAP: i32 = 4;
const UNDERLINE: Size = Size { width: 20, height: 3 };
const DIVIDER_HEIGHT: i32 = 1;
const PANEL_TOP: i32 = 98;
const GENERAL_CARDS: i32 = 5;
const PANEL_HEIGHT: i32 = GENERAL_CARDS * ROW_CARD_HEIGHT + (GENERAL_CARDS - 1) * CARD_GAP;
const CARD_GAP: i32 = 4;
const CARD_PADDING: i32 = 16;
const ROW_CARD_HEIGHT: i32 = 62;
const TITLE_TOP: i32 = 12;
const TITLE_HEIGHT: i32 = 20;
const HINT_TOP: i32 = 34;
const HINT_HEIGHT: i32 = 16;
const SWITCH: Size = Size { width: 40, height: 20 };
const BUTTON_HEIGHT: i32 = 30;
const BUTTON_PADDING: i32 = 14;
const WELL_PADDING: i32 = 2;
const SEGMENT_HEIGHT: i32 = 28;
const SEGMENT_PADDING: i32 = 12;
const KEY_HEIGHT: i32 = 26;
const KEY_PADDING: i32 = 8;
const KEY_GAP: i32 = 4;
const HOTKEY_ROW_HEIGHT: i32 = 52;
const HOTKEY_LIST_PADDING: i32 = 4;
const HOTKEY_HINT_GAP: i32 = 6;
const STACKED_TEXT_TOP: i32 = (HOTKEY_ROW_HEIGHT - TITLE_HEIGHT - HINT_HEIGHT) / 2;
const TRAILING_GAP: i32 = 12;
const FILE_CARD_HEIGHT: i32 = 126;
const FIELD_TOP: i32 = 58;
const FIELD_HEIGHT: i32 = 32;
const PREVIEW_TOP: i32 = 98;
const SMALL_TEXT: i32 = 12;
const BODY_TEXT: i32 = 14;
const LANGUAGES: [(Language, &str); 2] = [(Language::Portuguese, "Português"), (Language::English, "English")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    General,
    Hotkeys,
    Saving,
}

pub const TABS: [Tab; 3] = [Tab::General, Tab::Hotkeys, Tab::Saving];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Tab(Tab),
    Language(Language),
    Startup,
    Notifies,
    RemembersArea,
    ShowsLoupe,
    Folder,
    FileName,
    ChangeHotkey(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    Heading,
    Tab,
    ChosenTab,
    Title,
    Hint,
    Warning,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Card,
    Well,
    Divider,
    Underline,
    Text(String, TextStyle),
    Segment(String, bool),
    Switch(bool),
    Button(String),
    Key(String),
    Prompt(String),
    Field,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub area: Rect,
    pub look: Look,
    pub control: Option<Control>,
}

pub struct PageState<'a> {
    pub tab: Tab,
    pub settings: &'a Settings,
    pub starts_with_windows: bool,
    pub folder: &'a str,
    pub preview: &'a str,
    pub hotkeys: &'a [Vec<String>; 3],
    pub recording: Option<usize>,
    pub refusal: Option<Refusal>,
}

pub struct Refusal {
    pub index: usize,
    pub hotkey: String,
}

pub fn client_size(scale: Scale) -> Size {
    Size {
        width: scale.px(WIDTH),
        height: scale.px(PANEL_TOP + PANEL_HEIGHT + PADDING),
    }
}

pub fn pieces(state: &PageState, texts: &Texts, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
    let mut page = Page { scale, measure, pieces: Vec::new() };
    page.header(state.tab, texts);

    match state.tab {
        Tab::General => page.general(state, texts),
        Tab::Hotkeys => page.hotkeys(state, texts),
        Tab::Saving => page.saving(state, texts),
    }

    page.pieces
}

pub fn control_at(pieces: &[Piece], at: Point) -> Option<Control> {
    pieces.iter().rev().filter(|piece| piece.area.contains(at)).find_map(|piece| piece.control)
}

pub fn controls(pieces: &[Piece]) -> Vec<Control> {
    pieces.iter().filter_map(|piece| piece.control).collect()
}

pub fn area_of(pieces: &[Piece], control: Control) -> Option<Rect> {
    pieces.iter().find(|piece| piece.control == Some(control)).map(|piece| piece.area)
}

struct HotkeyRow<'a> {
    top: i32,
    index: usize,
    name: &'a str,
    keycaps: &'a [String],
    is_recording: bool,
    warning: Option<String>,
}

struct Page<'a> {
    scale: Scale,
    measure: &'a dyn TextMeasure,
    pieces: Vec<Piece>,
}

impl Page<'_> {
    fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }

    fn add(&mut self, area: Rect, look: Look, control: Option<Control>) {
        self.pieces.push(Piece { area, look, control });
    }

    fn text(&mut self, area: Rect, text: &str, style: TextStyle) {
        self.add(area, Look::Text(text.into(), style), None);
    }

    fn width_of(&self, text: &str, size: i32) -> i32 {
        self.measure.measure(text, self.px(size)).width
    }

    fn content_width(&self) -> i32 {
        self.px(WIDTH) - 2 * self.px(PADDING)
    }

    fn header(&mut self, chosen: Tab, texts: &Texts) {
        let (left, right) = (self.px(PADDING), self.px(WIDTH - PADDING));
        let heading = Rect {
            left,
            top: self.px(HEADING_TOP),
            right,
            bottom: self.px(HEADING_TOP + HEADING_HEIGHT),
        };
        self.text(heading, texts.settings_heading, TextStyle::Heading);
        let tabs_bottom = self.px(TABS_TOP + TAB_HEIGHT);
        let divider = Rect {
            left,
            top: tabs_bottom - self.px(DIVIDER_HEIGHT),
            right,
            bottom: tabs_bottom,
        };
        self.add(divider, Look::Divider, None);
        let mut left = left;

        for (tab, label) in TABS.into_iter().zip(texts.tabs) {
            left = self.tab(tab, label, left, tab == chosen) + self.px(TAB_GAP);
        }
    }

    fn tab(&mut self, tab: Tab, label: &str, left: i32, is_chosen: bool) -> i32 {
        let width = self.width_of(label, BODY_TEXT) + 2 * self.px(TAB_PADDING);
        let area = Rect::sized(Point { x: left, y: self.px(TABS_TOP) }, Size { width, height: self.px(TAB_HEIGHT) });
        let style = [TextStyle::Tab, TextStyle::ChosenTab][usize::from(is_chosen)];
        self.add(area, Look::Text(label.into(), style), Some(Control::Tab(tab)));

        if is_chosen {
            let line = Size {
                width: self.px(UNDERLINE.width),
                height: self.px(UNDERLINE.height),
            };
            let corner = Point {
                x: left + (width - line.width) / 2,
                y: area.bottom - line.height,
            };
            self.add(Rect::sized(corner, line), Look::Underline, None);
        }

        area.right
    }

    fn size(&self, width: i32, height: i32) -> Size {
        Size { width: self.px(width), height: self.px(height) }
    }

    fn card(&mut self, top: i32, height: i32) -> Rect {
        let corner = Point { x: self.px(PADDING), y: top };
        let area = Rect::sized(corner, Size { width: self.content_width(), height: self.px(height) });
        self.add(area, Look::Card, None);

        area
    }

    fn row_card(&mut self, top: i32, title: &str, hint: &str) -> Rect {
        let card = self.card(top, ROW_CARD_HEIGHT);
        self.card_text(card, TITLE_TOP, TITLE_HEIGHT, title, TextStyle::Title);
        self.card_text(card, HINT_TOP, HINT_HEIGHT, hint, TextStyle::Hint);

        card
    }

    fn card_line(&self, card: Rect, top: i32, height: i32) -> Rect {
        Rect {
            left: card.left + self.px(CARD_PADDING),
            top: card.top + self.px(top),
            right: card.right - self.px(CARD_PADDING),
            bottom: card.top + self.px(top + height),
        }
    }

    fn card_text(&mut self, card: Rect, top: i32, height: i32, text: &str, style: TextStyle) {
        let area = self.card_line(card, top, height);
        self.text(area, text, style);
    }

    fn trailing(&self, card: Rect, size: Size) -> Rect {
        let corner = Point {
            x: card.right - self.px(CARD_PADDING) - size.width,
            y: card.top + (card.height() - size.height) / 2,
        };

        Rect::sized(corner, size)
    }

    fn next_card_top(&self, card: Rect) -> i32 {
        card.bottom + self.px(CARD_GAP)
    }

    fn general(&mut self, state: &PageState, texts: &Texts) {
        let language = self.row_card(self.px(PANEL_TOP), texts.language, texts.language_hint);
        self.languages(language, state.settings.language);
        let startup = self.row_card(self.next_card_top(language), texts.startup, texts.startup_hint);
        self.switch(startup, Control::Startup, state.starts_with_windows);
        let notifies = self.row_card(self.next_card_top(startup), texts.notifies, texts.notifies_hint);
        self.switch(notifies, Control::Notifies, state.settings.notifies);
        let remembers = self.row_card(self.next_card_top(notifies), texts.remembers_area, texts.remembers_area_hint);
        self.switch(remembers, Control::RemembersArea, state.settings.remembers_area);
        let loupe = self.row_card(self.next_card_top(remembers), texts.shows_loupe, texts.shows_loupe_hint);
        self.switch(loupe, Control::ShowsLoupe, state.settings.shows_loupe);
    }

    fn switch(&mut self, card: Rect, control: Control, is_on: bool) {
        let area = self.trailing(card, self.size(SWITCH.width, SWITCH.height));
        self.add(area, Look::Switch(is_on), Some(control));
    }

    fn languages(&mut self, card: Rect, chosen: Language) {
        let widths = LANGUAGES.map(|(_, label)| self.width_of(label, SMALL_TEXT) + 2 * self.px(SEGMENT_PADDING));
        let inner = widths.iter().sum::<i32>() + self.px(WELL_PADDING) * (widths.len() as i32 - 1);
        let outer = Size {
            width: inner + 2 * self.px(WELL_PADDING),
            height: self.px(SEGMENT_HEIGHT + 2 * WELL_PADDING),
        };
        let well = self.trailing(card, outer);
        self.add(well, Look::Well, None);
        let mut left = well.left + self.px(WELL_PADDING);

        for ((language, label), width) in LANGUAGES.into_iter().zip(widths) {
            let corner = Point { x: left, y: well.top + self.px(WELL_PADDING) };
            let area = Rect::sized(corner, Size { width, height: self.px(SEGMENT_HEIGHT) });
            self.add(area, Look::Segment(label.into(), language == chosen), Some(Control::Language(language)));
            left = area.right + self.px(WELL_PADDING);
        }
    }

    fn hotkeys(&mut self, state: &PageState, texts: &Texts) {
        let height = 2 * HOTKEY_LIST_PADDING + HOTKEY_ROW_HEIGHT * texts.hotkeys.len() as i32;
        let card = self.card(self.px(PANEL_TOP), height);
        let mut top = card.top + self.px(HOTKEY_LIST_PADDING);

        for (index, name) in texts.hotkeys.into_iter().enumerate() {
            let refusal = state.refusal.as_ref().filter(|refusal| refusal.index == index);

            let row = HotkeyRow {
                top,
                index,
                name,
                keycaps: &state.hotkeys[index],
                is_recording: state.recording == Some(index),
                warning: refusal.map(|refusal| format!("{} {}", refusal.hotkey, texts.hotkey_refused)),
            };

            self.hotkey_row(card, &row, texts);
            top += self.px(HOTKEY_ROW_HEIGHT);
        }

        let hint = Rect {
            top: card.bottom + self.px(HOTKEY_HINT_GAP),
            bottom: 0,
            ..card
        };
        self.text(Rect { bottom: hint.top + self.px(HINT_HEIGHT), ..hint }, texts.hotkey_hint, TextStyle::Hint);
    }

    fn hotkey_row(&mut self, card: Rect, hotkey: &HotkeyRow, texts: &Texts) {
        let top = hotkey.top;
        let row = Rect { top, bottom: top + self.px(HOTKEY_ROW_HEIGHT), ..card };

        if hotkey.index > 0 {
            let line = Rect {
                left: row.left + self.px(CARD_PADDING),
                right: row.right - self.px(CARD_PADDING),
                ..row
            };
            self.add(Rect { bottom: top + self.px(DIVIDER_HEIGHT), ..line }, Look::Divider, None);
        }

        let button_width = self.width_of(texts.change_hotkey, SMALL_TEXT) + 2 * self.px(BUTTON_PADDING);
        let button = self.trailing(row, Size { width: button_width, height: self.px(BUTTON_HEIGHT) });
        let control = Some(Control::ChangeHotkey(hotkey.index));
        self.add(button, Look::Button(texts.change_hotkey.into()), control);
        let keys_left = self.hotkey_keys(row, button.left - self.px(TRAILING_GAP), hotkey, texts);

        let label = Rect {
            left: row.left + self.px(CARD_PADDING),
            right: keys_left - self.px(TRAILING_GAP),
            ..row
        };

        self.hotkey_name(label, hotkey);
    }

    fn hotkey_keys(&mut self, row: Rect, right: i32, hotkey: &HotkeyRow, texts: &Texts) -> i32 {
        if hotkey.is_recording {
            return self.keycap(row, right, texts.press_keys, Look::Prompt);
        }

        let gap = self.px(KEY_GAP);

        hotkey.keycaps.iter().rev().fold(right, |right, key| self.keycap(row, right, key, Look::Key) - gap) + gap
    }

    fn keycap(&mut self, row: Rect, right: i32, text: &str, look: fn(String) -> Look) -> i32 {
        let height = self.px(KEY_HEIGHT);
        let width = (self.width_of(text, SMALL_TEXT) + 2 * self.px(KEY_PADDING)).max(height);
        let corner = Point { x: right - width, y: row.top + (row.height() - height) / 2 };
        self.add(Rect::sized(corner, Size { width, height }), look(text.into()), None);

        corner.x
    }

    fn hotkey_name(&mut self, label: Rect, hotkey: &HotkeyRow) {
        let Some(warning) = &hotkey.warning else {
            self.text(label, hotkey.name, TextStyle::Title);
            return;
        };

        let top = label.top + self.px(STACKED_TEXT_TOP);
        let name = Rect { top, bottom: top + self.px(TITLE_HEIGHT), ..label };
        self.text(name, hotkey.name, TextStyle::Title);

        let below = Rect {
            top: name.bottom,
            bottom: name.bottom + self.px(HINT_HEIGHT),
            ..label
        };

        self.text(below, warning, TextStyle::Warning);
    }

    fn saving(&mut self, state: &PageState, texts: &Texts) {
        let folder = self.card(self.px(PANEL_TOP), ROW_CARD_HEIGHT);
        let button_width = self.width_of(texts.change_folder, SMALL_TEXT) + 2 * self.px(BUTTON_PADDING);
        let button = self.trailing(folder, Size { width: button_width, height: self.px(BUTTON_HEIGHT) });
        self.add(button, Look::Button(texts.change_folder.into()), Some(Control::Folder));
        self.card_text(folder, TITLE_TOP, TITLE_HEIGHT, texts.folder, TextStyle::Title);
        let path = self.card_line(folder, HINT_TOP, HINT_HEIGHT);
        self.text(Rect { right: button.left - self.px(TRAILING_GAP), ..path }, state.folder, TextStyle::Path);
        self.file_name(self.next_card_top(folder), state, texts);
    }

    fn file_name(&mut self, top: i32, state: &PageState, texts: &Texts) {
        let card = self.card(top, FILE_CARD_HEIGHT);
        self.card_text(card, TITLE_TOP, TITLE_HEIGHT, texts.file_name, TextStyle::Title);
        self.card_text(card, HINT_TOP, HINT_HEIGHT, texts.file_name_hint, TextStyle::Hint);
        let field = self.card_line(card, FIELD_TOP, FIELD_HEIGHT);
        self.add(field, Look::Field, Some(Control::FileName));
        let preview = format!("{} {}", texts.preview, state.preview);
        self.card_text(card, PREVIEW_TOP, HINT_HEIGHT, &preview, TextStyle::Hint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::PORTUGUESE;

    struct TenPixelsPerCharacter;

    impl TextMeasure for TenPixelsPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 10 * text.chars().count() as i32, height }
        }
    }

    const STANDARD_DPI: i32 = 96;

    fn scale() -> Scale {
        Scale::from_dpi(STANDARD_DPI)
    }

    fn page_of(tab: Tab, settings: &Settings) -> Vec<Piece> {
        page_with(tab, settings, None, None)
    }

    fn hotkeys_page(recording: Option<usize>, refusal: Option<Refusal>) -> Vec<Piece> {
        page_with(Tab::Hotkeys, &Settings::default(), recording, refusal)
    }

    fn page_with(tab: Tab, settings: &Settings, recording: Option<usize>, refusal: Option<Refusal>) -> Vec<Piece> {
        let keycaps = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let hotkeys = [keycaps(&["PrtSc"]), keycaps(&["Shift", "PrtSc"]), keycaps(&["Alt", "PrtSc"])];

        let state = PageState {
            tab,
            settings,
            starts_with_windows: true,
            folder: "C:\\Fotos",
            preview: "x.png",
            hotkeys: &hotkeys,
            recording,
            refusal,
        };

        pieces(&state, &PORTUGUESE, scale(), &TenPixelsPerCharacter)
    }

    fn looks(pieces: &[Piece]) -> Vec<&Look> {
        pieces.iter().map(|piece| &piece.look).collect()
    }

    #[test]
    fn the_general_tab_marks_the_chosen_language_and_shows_every_switch() {
        let settings = Settings {
            language: Language::English,
            notifies: false,
            remembers_area: true,
            shows_loupe: false,
            ..Settings::default()
        };
        let page = page_of(Tab::General, &settings);

        assert!(looks(&page).contains(&&Look::Segment("English".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("Português".into(), false)));
        assert!(looks(&page).contains(&&Look::Text("Geral".into(), TextStyle::ChosenTab)));
        assert_eq!(page.iter().filter(|piece| piece.look == Look::Switch(true)).count(), 2);
        assert_eq!(page.iter().filter(|piece| piece.look == Look::Switch(false)).count(), 2);
    }

    #[test]
    fn controls_are_found_where_they_are_drawn_and_tabs_come_first() {
        let page = page_of(Tab::General, &Settings::default());
        let startup = area_of(&page, Control::Startup).unwrap();
        let center = Point {
            x: (startup.left + startup.right) / 2,
            y: (startup.top + startup.bottom) / 2,
        };
        let order = controls(&page);

        assert_eq!(control_at(&page, center), Some(Control::Startup));
        assert_eq!(control_at(&page, Point { x: 1, y: 1 }), None);
        assert_eq!(order[..3], TABS.map(Control::Tab));
        assert_eq!(
            order[3..],
            [
                Control::Language(Language::Portuguese),
                Control::Language(Language::English),
                Control::Startup,
                Control::Notifies,
                Control::RemembersArea,
                Control::ShowsLoupe,
            ]
        );
    }

    #[test]
    fn the_saving_tab_shows_the_folder_the_field_and_the_preview() {
        let page = page_of(Tab::Saving, &Settings::default());

        assert!(looks(&page).contains(&&Look::Text("C:\\Fotos".into(), TextStyle::Path)));
        assert!(looks(&page).contains(&&Look::Text("Fica assim: x.png".into(), TextStyle::Hint)));
        assert_eq!(controls(&page)[3..], [Control::Folder, Control::FileName]);
    }

    fn last_area_of(pieces: &[Piece], look: Look) -> Rect {
        pieces.iter().rev().find(|piece| piece.look == look).unwrap().area
    }

    #[test]
    fn each_key_is_its_own_keycap_and_the_hotkey_being_recorded_asks_for_keys() {
        let page = hotkeys_page(Some(1), None);
        let keycaps = page.iter().filter(|piece| matches!(piece.look, Look::Key(_))).count();
        let alt = last_area_of(&page, Look::Key("Alt".into()));
        let print_screen = last_area_of(&page, Look::Key("PrtSc".into()));

        assert_eq!(keycaps, 3);
        assert!(looks(&page).contains(&&Look::Prompt("Aperte as teclas…".into())));
        assert!(alt.right < print_screen.left && alt.top == print_screen.top);
        assert_eq!(controls(&page)[3..], [0, 1, 2].map(Control::ChangeHotkey));
    }

    #[test]
    fn a_refused_hotkey_is_named_under_its_row_title() {
        let page = hotkeys_page(None, Some(Refusal { index: 2, hotkey: "Ctrl + F9".into() }));
        let warnings = page.iter().filter(|piece| matches!(piece.look, Look::Text(_, TextStyle::Warning))).count();
        let title = last_area_of(&page, Look::Text(PORTUGUESE.hotkeys[2].into(), TextStyle::Title));
        let warning = last_area_of(&page, Look::Text("Ctrl + F9 já está em uso".into(), TextStyle::Warning));

        assert_eq!(warnings, 1);
        assert!(title.bottom <= warning.top && title.left == warning.left);
    }

    #[test]
    fn every_tab_fits_inside_the_window() {
        let bottom = client_size(scale()).height - scale().px(PADDING);

        for tab in TABS {
            let page = page_of(tab, &Settings::default());

            assert!(page.iter().all(|piece| piece.area.bottom <= bottom && piece.area.right <= scale().px(WIDTH)));
        }
    }
}
