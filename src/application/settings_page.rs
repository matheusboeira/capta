use super::{
    ports::TextMeasure,
    tips::{name_and_key, tool_tip},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    recent::{KEPT_CAPTURES, moment_label},
    release::{OlderCopy, UpdateStatus, Version},
    settings::{
        COLOR_FORMATS, ColorFormat, Field, IMAGE_FORMATS, ImageFormat, JPEG_QUALITIES, Language, Moment, Settings,
        TOKENS, Token,
    },
    shapes::{Color, Stroke, Tool},
    texts::{PATH, PLACEHOLDER, Texts, VERSION},
};

const SIDEBAR_WIDTH: i32 = 168;
const CONTENT_WIDTH: i32 = 560;
const WIDTH: i32 = SIDEBAR_WIDTH + CONTENT_WIDTH;
const PADDING: i32 = 20;
const CONTENT_LEFT: i32 = SIDEBAR_WIDTH + PADDING;
const SIDE_TABS_TOP: i32 = 12;
const SIDE_TAB_INSET: i32 = 8;
const SIDE_TAB_HEIGHT: i32 = 36;
const SIDE_TAB_GAP: i32 = 2;
const HEADING_TOP: i32 = 16;
const HEADING_HEIGHT: i32 = 28;
const HAIRLINE: i32 = 1;
const PANEL_TOP: i32 = 60;
const APP_ROWS: i32 = 2;
const AFTER_ROWS: i32 = 1;
const CAPTURE_ROWS: i32 = 4;
const LOUPE_ROW: i32 = 1;
const WHERE_ROWS: i32 = 2;
const FILE_ROWS: i32 = 3;
const UPDATE_ROWS: i32 = 2;
const NEWS_ROW_HEIGHT: i32 = 27;
const NEWS_PADDING: i32 = 8;
const MARK_GAP: i32 = 10;
const HOTKEY_ROWS: i32 = 3;
const KEY_GROUPS: i32 = 2;
const KEY_ROWS: i32 = 7;
const PANEL_HEIGHT: i32 = HOTKEY_ROWS * HOTKEY_ROW_HEIGHT
    + KEY_GROUPS * (GROUP_GAP + GROUP_LABEL_HEIGHT + GROUP_LABEL_GAP + 2 * KEY_CARD_PADDING)
    + KEY_ROWS * KEY_ROW_HEIGHT;
const GROUP_LABEL_HEIGHT: i32 = 18;
const GROUP_LABEL_GAP: i32 = 8;
const GROUP_GAP: i32 = 16;
const CARD_PADDING: i32 = 16;
const ROW_HEIGHT: i32 = 56;
const TITLE_TOP: i32 = 9;
const TITLE_HEIGHT: i32 = 20;
const HINT_TOP: i32 = 31;
const HINT_HEIGHT: i32 = 16;
const SWATCH_SIZE: i32 = 10;
const SWATCH_GAP: i32 = 6;
const SWITCH: Size = Size { width: 40, height: 20 };
const BUTTON_HEIGHT: i32 = 30;
const BUTTON_PADDING: i32 = 14;
pub const GLYPH_SIZE: i32 = 16;
pub const GLYPH_GAP: i32 = 8;
const WELL_PADDING: i32 = 2;
const SEGMENT_HEIGHT: i32 = 28;
const SEGMENT_PADDING: i32 = 12;
const BADGE_HEIGHT: i32 = 18;
const BADGE_PADDING: i32 = 7;
const THUMBNAIL_BADGE_INSET: i32 = 6;
const RESET_SIZE: i32 = 24;
const RESET_GAP: i32 = 4;
const STARTS_WITH_WINDOWS_BY_DEFAULT: bool = true;
const KEY_HEIGHT: i32 = 26;
const KEY_PADDING: i32 = 8;
const KEY_GAP: i32 = 4;
const HOTKEY_ROW_HEIGHT: i32 = 46;
const KEY_COLUMNS: i32 = 2;
const KEY_COLUMN_GAP: i32 = 32;
const KEY_ROW_HEIGHT: i32 = 30;
const KEY_CARD_PADDING: i32 = 7;
const COPY_KEY: &str = "Enter";
const APP_NAME: &str = "capta";
const LAST_AREA_KEY: &str = "U";
const STACKED_TEXT_TOP: i32 = (HOTKEY_ROW_HEIGHT - TITLE_HEIGHT - HINT_HEIGHT) / 2;
const TRAILING_GAP: i32 = 12;
const FILE_NAME_HEIGHT: i32 = 108;
const FILE_TITLE_TOP: i32 = 12;
const FIELD_TOP: i32 = 38;
const FIELD_HEIGHT: i32 = 32;
const FIELD_GAP: i32 = 8;
const PREVIEW_TOP: i32 = 78;
pub const SMALL_TEXT: i32 = 12;
pub const TITLE_TEXT: i32 = 14;
const GRID_COLUMNS: i32 = 3;
const TILE_GAP: i32 = 12;
const TILE_PADDING: i32 = 6;
const TILE_LABEL_GAP: i32 = 8;
const TILE_LABEL_HEIGHT: i32 = 18;
const TILE_LABEL_INSET: i32 = 4;
const TILE_BOTTOM_PADDING: i32 = 8;
const THUMBNAIL_RATIO: Size = Size { width: 16, height: 10 };
const ACTION_SIZE: i32 = 28;
const ACTION_INSET: i32 = 4;
const ACTION_GAP: i32 = 4;
const EMPTY_ICON_SIZE: i32 = 32;
const EMPTY_GAP: i32 = 8;
const EMPTY_HINT_GAP: i32 = 4;
const SLIDER: Size = Size { width: 180, height: 28 };
const SLIDER_KNOB: i32 = 18;
const SLIDER_TRACK_HEIGHT: i32 = 4;
const WIDEST_QUALITY: &str = "100";
const LANGUAGES: [(Language, &str); 2] = [(Language::Portuguese, "Português"), (Language::English, "English")];
const FORMAT_LABELS: [&str; 2] = ["PNG", "JPEG"];
const COLOR_FORMAT_LABELS: [&str; 3] = ["HEX", "RGB", "HSL"];
const DRAWING_TOOLS: [Tool; 10] = [
    Tool::Stroke(Stroke::Pen),
    Tool::Stroke(Stroke::Marker),
    Tool::Stroke(Stroke::Arrow),
    Tool::Stroke(Stroke::Line),
    Tool::Stroke(Stroke::Rectangle),
    Tool::Stroke(Stroke::Ellipse),
    Tool::Text,
    Tool::Badge,
    Tool::Stroke(Stroke::Pixelate),
    Tool::Stroke(Stroke::Spotlight),
];
const EXAMPLE_COLOR: Color = Color { red: 0xF9, green: 0x73, blue: 0x16 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    General,
    Capturing,
    Hotkeys,
    Saving,
    Recent,
    About,
}

pub const TABS: [Tab; 6] = [Tab::General, Tab::Capturing, Tab::Hotkeys, Tab::Saving, Tab::Recent, Tab::About];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureAction {
    Copy,
    Reveal,
}

pub const CAPTURE_ACTIONS: [CaptureAction; 2] = [CaptureAction::Copy, CaptureAction::Reveal];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Tab(Tab),
    Language(Language),
    Startup,
    ChecksUpdates,
    CheckUpdates,
    InstallUpdate,
    Notifies,
    RemembersArea,
    ShowsLoupe,
    CapturesCursor,
    DetectsElements,
    KeepsCopies,
    AsksWhereToSave,
    Folder,
    FileName,
    AddToken(Token),
    Format(ImageFormat),
    JpegQuality,
    ShrinksZoomed,
    ColorFormat(ColorFormat),
    ChangeHotkey(usize),
    Reset(Field),
    ResetStartup,
    ShowThisCopy,
    UpdateOlderCopy,
    Capture(usize),
    CaptureAction(usize, CaptureAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Refresh,
    Folder,
    Check,
}

impl Control {
    pub fn capture(self) -> Option<usize> {
        match self {
            Control::Capture(index) | Control::CaptureAction(index, _) => Some(index),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    Heading,
    Group,
    Title,
    Hint,
    Warning,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Sidebar,
    Card,
    Well,
    Divider,
    SideTab(SideTab),
    Text(String, TextStyle),
    Segment(String, bool),
    Switch(bool),
    Slider(u8),
    Button(String),
    GlyphButton(Glyph, String),
    Mark(Glyph),
    Key(String),
    Prompt(String),
    Badge(String),
    Reset,
    Field,
    Tile,
    Thumbnail(usize),
    CaptureAction(CaptureAction),
    EmptyIcon,
    Swatch(Color),
    Veil,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideTab {
    pub tab: Tab,
    pub label: String,
    pub is_chosen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentCapture {
    pub size: String,
    pub saved: String,
    pub is_copy: bool,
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
    pub captures: &'a [RecentCapture],
    pub update: UpdateStatus,
    pub about: &'a About,
}

#[derive(Clone, Debug, Default)]
pub struct About {
    pub last_check: Option<Moment>,
    pub now: Moment,
    pub this_copy: String,
    pub older_copy: Option<OlderCopy>,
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
    let mut page = Page { scale, measure, settings: state.settings, pieces: Vec::new() };
    page.sidebar(state.tab, texts);
    page.heading(texts.tabs[state.tab as usize]);

    match state.tab {
        Tab::General => page.general(state, texts),
        Tab::Capturing => page.capturing(state.settings, texts),
        Tab::Hotkeys => page.hotkeys(state, texts),
        Tab::Saving => page.saving(state, texts),
        Tab::Recent => page.recent(state, texts),
        Tab::About => page.about(state, texts),
    }

    page.pieces
}

fn toggled_field(control: Control) -> Option<Field> {
    match control {
        Control::Notifies => Some(Field::Notifies),
        Control::ChecksUpdates => Some(Field::ChecksUpdates),
        Control::RemembersArea => Some(Field::RemembersArea),
        Control::ShowsLoupe => Some(Field::ShowsLoupe),
        Control::CapturesCursor => Some(Field::CapturesCursor),
        Control::DetectsElements => Some(Field::DetectsElements),
        Control::KeepsCopies => Some(Field::KeepsCopies),
        Control::AsksWhereToSave => Some(Field::AsksWhereToSave),
        Control::ShrinksZoomed => Some(Field::ShrinksZoomed),
        _ => None,
    }
}

struct UpdateLine {
    hint: String,
    style: TextStyle,
    button: String,
    control: Option<Control>,
}

fn update_line(status: UpdateStatus, about: &About, texts: &Texts) -> UpdateLine {
    let check = |hint: String, style: TextStyle, button: &str| UpdateLine {
        hint,
        style,
        button: button.into(),
        control: Some(Control::CheckUpdates),
    };

    match status {
        UpdateStatus::Unknown => check(texts.not_checked.into(), TextStyle::Hint, texts.check_now),
        UpdateStatus::Checking => UpdateLine {
            hint: texts.checking_updates.into(),
            style: TextStyle::Hint,
            button: texts.checking.into(),
            control: None,
        },
        UpdateStatus::Current => check(checked_label(about, texts), TextStyle::Hint, texts.check_now),
        UpdateStatus::Available(version) => UpdateLine {
            hint: texts.update_ready.replace(PLACEHOLDER, &version.to_string()),
            style: TextStyle::Hint,
            button: texts.update_now.replace(PLACEHOLDER, &version.to_string()),
            control: Some(Control::InstallUpdate),
        },
        UpdateStatus::Unreachable => check(texts.check_failed.into(), TextStyle::Warning, texts.retry_check),
    }
}

fn checked_label(about: &About, texts: &Texts) -> String {
    let checked = about.last_check.unwrap_or(about.now);
    let sentence = [texts.checked_before, texts.checked_today][usize::from(checked.is_same_day(about.now))];

    sentence.replace(PLACEHOLDER, &moment_label(checked, about.now, texts))
}

fn older_copy_label(copy: &OlderCopy, texts: &Texts) -> String {
    let place = match copy.version {
        Some(version) => texts.copy_at.replace(VERSION, &version.to_string()),
        None => texts.unversioned_copy_at.into(),
    };

    place.replace(PATH, &copy.path) + ["", texts.copy_updates_itself][usize::from(copy.updates_itself)]
}

pub fn thumbnail_size(scale: Scale) -> Size {
    let width = tile_width(scale) - 2 * scale.px(TILE_PADDING);

    Size {
        width,
        height: width * THUMBNAIL_RATIO.height / THUMBNAIL_RATIO.width,
    }
}

fn content_width(scale: Scale) -> i32 {
    scale.px(CONTENT_WIDTH) - 2 * scale.px(PADDING)
}

fn tile_width(scale: Scale) -> i32 {
    (content_width(scale) - (GRID_COLUMNS - 1) * scale.px(TILE_GAP)) / GRID_COLUMNS
}

pub fn slider_track(slider: Rect, scale: Scale) -> Rect {
    let (inset, height) = (scale.px(SLIDER_KNOB) / 2, scale.px(SLIDER_TRACK_HEIGHT));
    let top = slider.top + (slider.height() - height) / 2;

    Rect {
        left: slider.left + inset,
        top,
        right: slider.right - inset,
        bottom: top + height,
    }
}

pub fn slider_knob(slider: Rect, quality: u8, scale: Scale) -> Rect {
    let track = slider_track(slider, scale);
    let (lowest, steps) = quality_steps();
    let center = track.left + (i32::from(quality) - lowest) * track.width() / steps;
    let side = scale.px(SLIDER_KNOB);
    let corner = Point {
        x: center - side / 2,
        y: slider.top + (slider.height() - side) / 2,
    };

    Rect::sized(corner, Size { width: side, height: side })
}

pub fn quality_at(slider: Rect, x: i32, scale: Scale) -> u8 {
    let track = slider_track(slider, scale);
    let span = track.width().max(1);
    let offset = (x - track.left).clamp(0, span);
    let (lowest, steps) = quality_steps();

    (lowest + (offset * steps + span / 2) / span) as u8
}

fn quality_steps() -> (i32, i32) {
    let lowest = i32::from(*JPEG_QUALITIES.start());

    (lowest, i32::from(*JPEG_QUALITIES.end()) - lowest)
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

struct KeyHint {
    name: &'static str,
    keys: Vec<&'static str>,
}

impl KeyHint {
    fn of(tip: &'static str) -> KeyHint {
        let (name, key) = name_and_key(tip);

        KeyHint {
            name,
            keys: key.into_iter().flat_map(|key| key.split('+')).collect(),
        }
    }
}

struct RowButton<'a> {
    glyph: Option<Glyph>,
    label: &'a str,
    control: Option<Control>,
}

type Toggle<'a> = (&'a str, &'a str, Control, bool);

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
    settings: &'a Settings,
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
        content_width(self.scale)
    }

    fn sidebar(&mut self, chosen: Tab, texts: &Texts) {
        let height = client_size(self.scale).height;
        let panel = Rect {
            left: 0,
            top: 0,
            right: self.px(SIDEBAR_WIDTH),
            bottom: height,
        };
        self.add(panel, Look::Sidebar, None);
        let size = self.size(SIDEBAR_WIDTH - 2 * SIDE_TAB_INSET, SIDE_TAB_HEIGHT);

        for (index, (tab, label)) in TABS.into_iter().zip(texts.tabs).enumerate() {
            let top = SIDE_TABS_TOP + index as i32 * (SIDE_TAB_HEIGHT + SIDE_TAB_GAP);
            let corner = Point { x: self.px(SIDE_TAB_INSET), y: self.px(top) };
            let look = Look::SideTab(SideTab { tab, label: label.into(), is_chosen: tab == chosen });
            self.add(Rect::sized(corner, size), look, Some(Control::Tab(tab)));
        }
    }

    fn heading_row(&self) -> Rect {
        Rect {
            left: self.px(CONTENT_LEFT),
            top: self.px(HEADING_TOP),
            right: self.px(WIDTH - PADDING),
            bottom: self.px(HEADING_TOP + HEADING_HEIGHT),
        }
    }

    fn heading(&mut self, text: &str) {
        self.text(self.heading_row(), text, TextStyle::Heading);
    }

    fn size(&self, width: i32, height: i32) -> Size {
        Size { width: self.px(width), height: self.px(height) }
    }

    fn card(&mut self, top: i32, height: i32) -> Rect {
        let corner = Point { x: self.px(CONTENT_LEFT), y: top };
        let area = Rect::sized(corner, Size { width: self.content_width(), height });
        self.add(area, Look::Card, None);

        area
    }

    fn group_label(&mut self, top: i32, label: &str) -> i32 {
        let area = Rect {
            left: self.px(CONTENT_LEFT),
            top,
            right: self.px(WIDTH - PADDING),
            bottom: top + self.px(GROUP_LABEL_HEIGHT),
        };

        self.text(area, label, TextStyle::Group);

        area.bottom + self.px(GROUP_LABEL_GAP)
    }

    fn group(&mut self, top: i32, label: &str, rows: i32) -> Rect {
        let card_top = self.group_label(top, label);

        self.rows(card_top, rows)
    }

    fn rows(&mut self, top: i32, rows: i32) -> Rect {
        let card = self.card(top, rows * self.px(ROW_HEIGHT));

        for index in 1..rows {
            let row = self.row_at(card, index);
            self.divider_above(row);
        }

        card
    }

    fn row_at(&self, card: Rect, index: i32) -> Rect {
        let top = card.top + index * self.px(ROW_HEIGHT);

        Rect { top, bottom: top + self.px(ROW_HEIGHT), ..card }
    }

    fn divider_above(&mut self, row: Rect) {
        let line = Rect {
            left: row.left + self.px(CARD_PADDING),
            top: row.top,
            right: row.right - self.px(CARD_PADDING),
            bottom: row.top + self.px(HAIRLINE),
        };

        self.add(line, Look::Divider, None);
    }

    fn next_group_top(&self, card: Rect) -> i32 {
        card.bottom + self.px(GROUP_GAP)
    }

    fn row_text(&mut self, row: Rect, title: &str, hint: &str) {
        self.card_text(row, TITLE_TOP, TITLE_HEIGHT, title, TextStyle::Title);
        self.card_text(row, HINT_TOP, HINT_HEIGHT, hint, TextStyle::Hint);
    }

    fn toggles(&mut self, card: Rect, first: i32, toggles: &[Toggle]) {
        for (index, toggle) in (first..).zip(toggles) {
            self.toggle(self.row_at(card, index), toggle);
        }
    }

    fn toggle(&mut self, row: Rect, &(title, hint, control, is_on): &Toggle) {
        self.row_text(row, title, hint);
        self.reset_after_title(row, title, toggled_field(control));
        self.switch(row, control, is_on);
    }

    fn reset_after_title(&mut self, row: Rect, title: &str, field: Option<Field>) {
        let line = self.card_line(row, TITLE_TOP, TITLE_HEIGHT);
        self.reset_after(line, line.left + self.width_of(title, TITLE_TEXT), field);
    }

    fn reset_after(&mut self, line: Rect, end: i32, field: Option<Field>) {
        let Some(field) = field.filter(|field| !self.settings.is_default(*field)) else {
            return;
        };

        self.reset_button(line, end, Control::Reset(field));
    }

    fn reset_button(&mut self, line: Rect, end: i32, control: Control) {
        let side = self.px(RESET_SIZE);

        let corner = Point {
            x: end + self.px(RESET_GAP),
            y: line.top + (line.height() - side) / 2,
        };

        self.add(Rect::sized(corner, Size { width: side, height: side }), Look::Reset, Some(control));
    }

    fn startup_row(&mut self, row: Rect, is_on: bool, texts: &Texts) {
        self.row_text(row, texts.startup, texts.startup_hint);
        let line = self.card_line(row, TITLE_TOP, TITLE_HEIGHT);

        if is_on != STARTS_WITH_WINDOWS_BY_DEFAULT {
            self.reset_button(line, line.left + self.width_of(texts.startup, TITLE_TEXT), Control::ResetStartup);
        }

        self.switch(row, Control::Startup, is_on);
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

    fn general(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let app = self.group(self.px(PANEL_TOP), texts.app_group, APP_ROWS);
        let language = self.row_at(app, 0);
        self.row_text(language, texts.language, texts.language_hint);
        self.reset_after_title(language, texts.language, Some(Field::Language));
        self.languages(language, settings.language);

        self.startup_row(self.row_at(app, 1), state.starts_with_windows, texts);
        let after = self.group(self.next_group_top(app), texts.after_group, AFTER_ROWS);
        self.toggles(after, 0, &[(texts.notifies, texts.notifies_hint, Control::Notifies, settings.notifies)]);
    }

    fn capturing(&mut self, settings: &Settings, texts: &Texts) {
        let card = self.rows(self.px(PANEL_TOP), CAPTURE_ROWS);
        let loupe_hint = [texts.shows_loupe_hint, ""][usize::from(settings.shows_loupe)];

        let toggles = [
            (texts.remembers_area, texts.remembers_area_hint, Control::RemembersArea, settings.remembers_area),
            (texts.shows_loupe, loupe_hint, Control::ShowsLoupe, settings.shows_loupe),
            (texts.captures_cursor, texts.captures_cursor_hint, Control::CapturesCursor, settings.captures_cursor),
            (texts.detects_elements, texts.detects_elements_hint, Control::DetectsElements, settings.detects_elements),
        ];

        self.toggles(card, 0, &toggles);

        if settings.shows_loupe {
            self.loupe_color(self.row_at(card, LOUPE_ROW), settings.color_format, texts);
        }
    }

    fn about(&mut self, state: &PageState, texts: &Texts) {
        let updates = self.rows(self.px(PANEL_TOP), UPDATE_ROWS);
        self.version_row(self.row_at(updates, 0), state, texts);
        let checks = state.settings.checks_updates;
        let toggle = (texts.checks_updates, texts.checks_updates_hint, Control::ChecksUpdates, checks);
        self.toggle(self.row_at(updates, 1), &toggle);
        let news = self.news(self.next_group_top(updates), texts);
        self.copies(self.next_group_top(news), state.about, texts);
    }

    fn version_row(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let line = update_line(state.update, state.about, texts);

        let button = RowButton {
            glyph: Some(Glyph::Refresh),
            label: &line.button,
            control: line.control,
        };

        let title = format!("{APP_NAME} {}", Version::of_this_build());
        self.row_with_button(row, [(&title, TextStyle::Title), (&line.hint, line.style)], &button);
    }

    fn news(&mut self, top: i32, texts: &Texts) -> Rect {
        let title = texts.news_group.replace(PLACEHOLDER, &Version::of_this_build().to_string());
        let card_top = self.group_label(top, &title);
        let height = texts.news.len() as i32 * NEWS_ROW_HEIGHT + 2 * NEWS_PADDING;
        let card = self.card(card_top, self.px(height));

        for (index, news) in (0..).zip(texts.news) {
            let line = self.card_line(card, NEWS_PADDING + index * NEWS_ROW_HEIGHT, NEWS_ROW_HEIGHT);
            let side = self.px(GLYPH_SIZE);
            let corner = Point { x: line.left, y: line.top + (line.height() - side) / 2 };
            let mark = Rect::sized(corner, Size { width: side, height: side });
            self.add(mark, Look::Mark(Glyph::Check), None);
            self.text(Rect { left: mark.right + self.px(MARK_GAP), ..line }, news, TextStyle::Title);
        }

        card
    }

    fn copies(&mut self, top: i32, about: &About, texts: &Texts) {
        let card = self.group(top, texts.computer_group, 1 + i32::from(about.older_copy.is_some()));

        let show = RowButton {
            glyph: Some(Glyph::Folder),
            label: texts.show_in_folder,
            control: Some(Control::ShowThisCopy),
        };

        let this = [(texts.this_copy, TextStyle::Title), (&about.this_copy, TextStyle::Path)];
        self.row_with_button(self.row_at(card, 0), this, &show);

        let Some(older) = &about.older_copy else {
            return;
        };

        let update = RowButton {
            glyph: None,
            label: texts.update_copy,
            control: Some(Control::UpdateOlderCopy),
        };

        let place = older_copy_label(older, texts);
        let older = [(texts.older_copy, TextStyle::Title), (place.as_str(), TextStyle::Path)];
        self.row_with_button(self.row_at(card, 1), older, &update);
    }

    fn row_with_button(&mut self, row: Rect, lines: [(&str, TextStyle); 2], button: &RowButton) {
        let glyph_width = button.glyph.map_or(0, |_| self.px(GLYPH_SIZE + GLYPH_GAP));
        let width = self.button_width(button.label) + glyph_width;
        let area = self.trailing(row, Size { width, height: self.px(BUTTON_HEIGHT) });
        let places = [(TITLE_TOP, TITLE_HEIGHT), (HINT_TOP, HINT_HEIGHT)];

        for ((top, height), (text, style)) in places.into_iter().zip(lines) {
            let line = self.card_line(row, top, height);
            self.text(Rect { right: area.left - self.px(TRAILING_GAP), ..line }, text, style);
        }

        let label = button.label.to_string();

        let look = match button.glyph {
            Some(glyph) => Look::GlyphButton(glyph, label),
            None => Look::Button(label),
        };

        self.add(area, look, button.control);
    }

    fn loupe_color(&mut self, row: Rect, chosen: ColorFormat, texts: &Texts) {
        let example = texts.loupe_color.replace(PLACEHOLDER, &chosen.write(EXAMPLE_COLOR));
        let line = self.example_color(row, &example);
        self.reset_after(line, line.left + self.width_of(&example, SMALL_TEXT), Some(Field::ColorFormat));
        let switch = self.trailing(row, self.size(SWITCH.width, SWITCH.height));
        let before_switch = Rect {
            right: switch.left - self.px(TRAILING_GAP) + self.px(CARD_PADDING),
            ..row
        };
        let label = |format: ColorFormat| COLOR_FORMAT_LABELS[format as usize];
        let option = |format: ColorFormat| (Control::ColorFormat(format), label(format), format == chosen);
        self.segments(before_switch, &COLOR_FORMATS.map(option));
    }

    fn button_width(&self, label: &str) -> i32 {
        self.width_of(label, SMALL_TEXT) + 2 * self.px(BUTTON_PADDING)
    }

    fn switch(&mut self, card: Rect, control: Control, is_on: bool) {
        let area = self.trailing(card, self.size(SWITCH.width, SWITCH.height));
        self.add(area, Look::Switch(is_on), Some(control));
    }

    fn languages(&mut self, card: Rect, chosen: Language) {
        let options = LANGUAGES.map(|(language, label)| (Control::Language(language), label, language == chosen));
        self.segments(card, &options);
    }

    fn segment_width(&self, label: &str) -> i32 {
        self.width_of(label, SMALL_TEXT) + 2 * self.px(SEGMENT_PADDING)
    }

    fn segments(&mut self, card: Rect, options: &[(Control, &str, bool)]) {
        let widths: Vec<i32> = options.iter().map(|(_, label, _)| self.segment_width(label)).collect();
        let inner = widths.iter().sum::<i32>() + self.px(WELL_PADDING) * (widths.len() as i32 - 1);
        let outer = Size {
            width: inner + 2 * self.px(WELL_PADDING),
            height: self.px(SEGMENT_HEIGHT + 2 * WELL_PADDING),
        };
        let well = self.trailing(card, outer);
        self.add(well, Look::Well, None);
        let mut left = well.left + self.px(WELL_PADDING);

        for ((control, label, is_chosen), width) in options.iter().zip(widths) {
            let corner = Point { x: left, y: well.top + self.px(WELL_PADDING) };
            let area = Rect::sized(corner, Size { width, height: self.px(SEGMENT_HEIGHT) });
            self.add(area, Look::Segment((*label).into(), *is_chosen), Some(*control));
            left = area.right + self.px(WELL_PADDING);
        }
    }

    fn hotkeys(&mut self, state: &PageState, texts: &Texts) {
        let height = texts.hotkeys.len() as i32 * self.px(HOTKEY_ROW_HEIGHT);
        let card = self.card(self.px(PANEL_TOP), height);
        let mut top = card.top;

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

        let drawing = DRAWING_TOOLS.map(|tool| KeyHint::of(tool_tip(tool, texts)));
        let card = self.key_hints(self.next_group_top(card), texts.drawing_keys_group, &drawing);

        let capturing = [
            KeyHint { name: name_and_key(texts.copy).0, keys: vec![COPY_KEY] },
            KeyHint::of(texts.pin),
            KeyHint { name: texts.last_area, keys: vec![LAST_AREA_KEY] },
            KeyHint::of(texts.undo),
        ];

        self.key_hints(self.next_group_top(card), texts.capture_keys_group, &capturing);
    }

    fn key_hints(&mut self, top: i32, label: &str, hints: &[KeyHint]) -> Rect {
        let rows = (hints.len() as i32 + KEY_COLUMNS - 1) / KEY_COLUMNS;
        let card_top = self.group_label(top, label);
        let card = self.card(card_top, self.px(rows * KEY_ROW_HEIGHT + 2 * KEY_CARD_PADDING));
        let gap = self.px(KEY_COLUMN_GAP);
        let width = (card.width() - 2 * self.px(CARD_PADDING) - (KEY_COLUMNS - 1) * gap) / KEY_COLUMNS;
        let size = Size { width, height: self.px(KEY_ROW_HEIGHT) };

        for (index, hint) in (0..).zip(hints) {
            let corner = Point {
                x: card.left + self.px(CARD_PADDING) + index % KEY_COLUMNS * (width + gap),
                y: card.top + self.px(KEY_CARD_PADDING) + index / KEY_COLUMNS * size.height,
            };

            self.key_hint(Rect::sized(corner, size), hint);
        }

        card
    }

    fn key_hint(&mut self, row: Rect, hint: &KeyHint) {
        let keys_left = self.keycaps(row, row.right, &hint.keys);
        self.text(Rect { right: keys_left - self.px(TRAILING_GAP), ..row }, hint.name, TextStyle::Title);
    }

    fn hotkey_row(&mut self, card: Rect, hotkey: &HotkeyRow, texts: &Texts) {
        let top = hotkey.top;
        let row = Rect { top, bottom: top + self.px(HOTKEY_ROW_HEIGHT), ..card };

        if hotkey.index > 0 {
            self.divider_above(row);
        }

        let button_width = self.button_width(texts.change_hotkey);
        let button = self.trailing(row, Size { width: button_width, height: self.px(BUTTON_HEIGHT) });
        let control = Some(Control::ChangeHotkey(hotkey.index));
        self.add(button, Look::Button(texts.change_hotkey.into()), control);
        let keys_left = self.hotkey_keys(row, button.left - self.px(TRAILING_GAP), hotkey, texts);

        let label = Rect {
            left: row.left + self.px(CARD_PADDING),
            right: keys_left - self.px(TRAILING_GAP),
            ..row
        };

        let name = self.hotkey_name(label, hotkey);
        let field = (!hotkey.is_recording).then_some(Field::Hotkey(hotkey.index));
        self.reset_after(name, name.left + self.width_of(hotkey.name, TITLE_TEXT), field);
    }

    fn hotkey_keys(&mut self, row: Rect, right: i32, hotkey: &HotkeyRow, texts: &Texts) -> i32 {
        if hotkey.is_recording {
            return self.keycap(row, right, texts.press_keys, Look::Prompt);
        }

        self.keycaps(row, right, hotkey.keycaps)
    }

    fn keycaps<T: AsRef<str>>(&mut self, row: Rect, right: i32, keys: &[T]) -> i32 {
        let gap = self.px(KEY_GAP);

        keys.iter().rev().fold(right, |right, key| self.keycap(row, right, key.as_ref(), Look::Key) - gap) + gap
    }

    fn keycap(&mut self, row: Rect, right: i32, text: &str, look: fn(String) -> Look) -> i32 {
        let height = self.px(KEY_HEIGHT);
        let width = (self.width_of(text, SMALL_TEXT) + 2 * self.px(KEY_PADDING)).max(height);
        let corner = Point { x: right - width, y: row.top + (row.height() - height) / 2 };
        self.add(Rect::sized(corner, Size { width, height }), look(text.into()), None);

        corner.x
    }

    fn hotkey_name(&mut self, label: Rect, hotkey: &HotkeyRow) -> Rect {
        let Some(warning) = &hotkey.warning else {
            self.text(label, hotkey.name, TextStyle::Title);
            return label;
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

        name
    }

    fn saving(&mut self, state: &PageState, texts: &Texts) {
        let place = self.group(self.px(PANEL_TOP), texts.where_group, WHERE_ROWS);
        let (title, hint) = (texts.asks_where_to_save, texts.asks_where_to_save_hint);
        self.toggle(self.row_at(place, 0), &(title, hint, Control::AsksWhereToSave, state.settings.asks_where_to_save));
        self.folder(self.row_at(place, 1), state, texts);
        self.file(self.next_group_top(place), state, texts);
    }

    fn file(&mut self, top: i32, state: &PageState, texts: &Texts) {
        let card_top = self.group_label(top, texts.file_group);
        let card = self.card(card_top, self.px(FILE_NAME_HEIGHT + FILE_ROWS * ROW_HEIGHT));
        self.file_name(card, state, texts);
        let below_name = Rect { top: card.top + self.px(FILE_NAME_HEIGHT), ..card };
        let [format, quality, shrinking] = [0, 1, 2].map(|index| self.row_at(below_name, index));

        for row in [format, quality, shrinking] {
            self.divider_above(row);
        }

        self.image_format(format, state.settings.format, texts);
        self.jpeg_quality(quality, state, texts);
        let (title, hint) = (texts.shrinks_zoomed, texts.shrinks_zoomed_hint);
        self.toggle(shrinking, &(title, hint, Control::ShrinksZoomed, state.settings.shrinks_zoomed));
    }

    fn image_format(&mut self, row: Rect, chosen: ImageFormat, texts: &Texts) {
        self.row_text(row, texts.image_format, texts.image_format_hint);
        self.reset_after_title(row, texts.image_format, Some(Field::Format));
        let option = |format: ImageFormat| (Control::Format(format), FORMAT_LABELS[format as usize], format == chosen);
        self.segments(row, &IMAGE_FORMATS.map(option));
    }

    fn folder(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let is_disabled = state.settings.asks_where_to_save;
        let button_width = self.button_width(texts.change_folder);
        let button = self.trailing(row, Size { width: button_width, height: self.px(BUTTON_HEIGHT) });
        self.add(button, Look::Button(texts.change_folder.into()), (!is_disabled).then_some(Control::Folder));
        self.card_text(row, TITLE_TOP, TITLE_HEIGHT, texts.folder, TextStyle::Title);
        self.reset_after_title(row, texts.folder, (!is_disabled).then_some(Field::Folder));
        let path = self.card_line(row, HINT_TOP, HINT_HEIGHT);
        self.text(Rect { right: button.left - self.px(TRAILING_GAP), ..path }, state.folder, TextStyle::Path);

        if is_disabled {
            self.add(row, Look::Veil, None);
        }
    }

    fn file_name(&mut self, card: Rect, state: &PageState, texts: &Texts) {
        let title = self.card_line(card, FILE_TITLE_TOP, TITLE_HEIGHT);
        self.text(title, texts.file_name, TextStyle::Title);
        self.reset_after(title, title.left + self.width_of(texts.file_name, TITLE_TEXT), Some(Field::FileName));
        let line = self.card_line(card, FIELD_TOP, FIELD_HEIGHT);
        let widths = TOKENS.map(|token| self.button_width(texts.adds_tokens[token as usize]) + self.px(FIELD_GAP));
        let field = Rect { right: line.right - widths.iter().sum::<i32>(), ..line };
        self.add(field, Look::Field, Some(Control::FileName));
        let mut left = field.right;

        for (token, width) in TOKENS.into_iter().zip(widths) {
            let button = Rect { left: left + self.px(FIELD_GAP), right: left + width, ..line };
            self.add(button, Look::Button(texts.adds_tokens[token as usize].into()), Some(Control::AddToken(token)));
            left = button.right;
        }

        let preview = format!("{} {}", texts.preview, state.preview);
        self.card_text(card, PREVIEW_TOP, HINT_HEIGHT, &preview, TextStyle::Hint);
    }

    fn example_color(&mut self, row: Rect, example: &str) -> Rect {
        let line = self.card_line(row, HINT_TOP, HINT_HEIGHT);
        let side = self.px(SWATCH_SIZE);
        let corner = Point { x: line.left, y: line.top + (line.height() - side) / 2 };
        self.add(Rect::sized(corner, Size { width: side, height: side }), Look::Swatch(EXAMPLE_COLOR), None);
        let text = Rect { left: corner.x + side + self.px(SWATCH_GAP), ..line };
        self.text(text, example, TextStyle::Hint);

        text
    }

    fn jpeg_quality(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let is_disabled = state.settings.format != ImageFormat::Jpeg;
        let quality = state.settings.jpeg_quality;
        self.row_text(row, texts.jpeg_quality, texts.jpeg_quality_hint);
        self.reset_after_title(row, texts.jpeg_quality, (!is_disabled).then_some(Field::JpegQuality));
        let value = self.quality_value(row, quality);
        let slider = self.slider_before(row, value);
        self.add(slider, Look::Slider(quality), (!is_disabled).then_some(Control::JpegQuality));

        if is_disabled {
            self.add(row, Look::Veil, None);
        }
    }

    fn quality_value(&mut self, card: Rect, quality: u8) -> Rect {
        let height = self.px(SEGMENT_HEIGHT + 2 * WELL_PADDING);
        let well = self.trailing(card, Size { width: self.segment_width(WIDEST_QUALITY), height });
        self.add(well, Look::Well, None);
        self.add(well.deflated(self.px(WELL_PADDING)), Look::Segment(quality.to_string(), false), None);

        well
    }

    fn slider_before(&self, card: Rect, next: Rect) -> Rect {
        let size = self.size(SLIDER.width, SLIDER.height);

        let corner = Point {
            x: next.left - self.px(TRAILING_GAP) - size.width,
            y: card.top + (card.height() - size.height) / 2,
        };

        Rect::sized(corner, size)
    }

    fn recent(&mut self, state: &PageState, texts: &Texts) {
        let keeps_copies = state.settings.keeps_copies;
        let card = self.card(self.px(PANEL_TOP), self.px(ROW_HEIGHT));
        self.toggle(card, &(texts.keeps_copies, texts.keeps_copies_hint, Control::KeepsCopies, keeps_copies));
        let top = self.next_group_top(card);

        if state.captures.is_empty() {
            self.no_captures(top, texts, keeps_copies);
            return;
        }

        let hint = [texts.recent_hint, texts.recent_copies_hint][usize::from(keeps_copies)];
        let hint = hint.replace(PLACEHOLDER, &KEPT_CAPTURES.to_string());
        let row = self.heading_row();
        self.text(Rect { left: row.right - self.width_of(&hint, SMALL_TEXT), ..row }, &hint, TextStyle::Hint);
        let (size, gap) = (self.tile_size(), self.px(TILE_GAP));
        let first = Point { x: self.px(CONTENT_LEFT), y: top };

        for (index, capture) in state.captures.iter().enumerate() {
            let (column, line) = (index as i32 % GRID_COLUMNS, index as i32 / GRID_COLUMNS);
            let x = first.x + column * (size.width + gap);
            let y = first.y + line * (size.height + gap);
            self.tile(Rect::sized(Point { x, y }, size), index, capture, texts);
        }
    }

    fn tile_size(&self) -> Size {
        let thumbnail = thumbnail_size(self.scale);
        let below = self.px(TILE_LABEL_GAP + TILE_LABEL_HEIGHT + TILE_BOTTOM_PADDING);

        Size {
            width: tile_width(self.scale),
            height: self.px(TILE_PADDING) + thumbnail.height + below,
        }
    }

    fn tile(&mut self, area: Rect, index: usize, capture: &RecentCapture, texts: &Texts) {
        self.add(area, Look::Tile, Some(Control::Capture(index)));
        let inset = self.px(TILE_PADDING);
        let thumbnail = Rect::sized(Point { x: area.left + inset, y: area.top + inset }, thumbnail_size(self.scale));
        self.add(thumbnail, Look::Thumbnail(index), None);

        if capture.is_copy {
            self.copy_badge(thumbnail, texts.copy_badge);
        }

        self.tile_labels(thumbnail, capture);
        self.capture_actions(thumbnail, index);
    }

    fn copy_badge(&mut self, thumbnail: Rect, label: &str) {
        let width = self.width_of(label, SMALL_TEXT) + 2 * self.px(BADGE_PADDING);
        let inset = self.px(THUMBNAIL_BADGE_INSET);
        let corner = Point { x: thumbnail.left + inset, y: thumbnail.top + inset };
        self.add(Rect::sized(corner, Size { width, height: self.px(BADGE_HEIGHT) }), Look::Badge(label.into()), None);
    }

    fn tile_labels(&mut self, thumbnail: Rect, capture: &RecentCapture) {
        let inset = self.px(TILE_LABEL_INSET);

        let line = Rect {
            left: thumbnail.left + inset,
            top: thumbnail.bottom,
            right: thumbnail.right - inset,
            bottom: thumbnail.bottom + self.px(TILE_LABEL_GAP + TILE_LABEL_HEIGHT),
        };

        let saved_width = self.width_of(&capture.saved, SMALL_TEXT);
        let saved = Rect { left: line.right - saved_width, ..line };
        let size = Rect { right: saved.left - inset, ..line };
        self.text(self.on_bottom(saved, &capture.saved, SMALL_TEXT), &capture.saved, TextStyle::Hint);
        self.text(self.on_bottom(size, &capture.size, TITLE_TEXT), &capture.size, TextStyle::Title);
    }

    fn on_bottom(&self, area: Rect, text: &str, size: i32) -> Rect {
        let height = self.measure.measure(text, self.px(size)).height;

        Rect { top: area.bottom - height, ..area }
    }

    fn capture_actions(&mut self, thumbnail: Rect, index: usize) {
        let (side, gap) = (self.px(ACTION_SIZE), self.px(ACTION_GAP));
        let count = CAPTURE_ACTIONS.len() as i32;
        let mut left = thumbnail.right - self.px(ACTION_INSET) - count * side - (count - 1) * gap;

        for action in CAPTURE_ACTIONS {
            let corner = Point { x: left, y: thumbnail.top + self.px(ACTION_INSET) };
            let area = Rect::sized(corner, Size { width: side, height: side });
            self.add(area, Look::CaptureAction(action), Some(Control::CaptureAction(index, action)));
            left = area.right + gap;
        }
    }

    fn no_captures(&mut self, below: i32, texts: &Texts, keeps_copies: bool) {
        let side = self.px(EMPTY_ICON_SIZE);
        let block = side + self.px(EMPTY_GAP + TITLE_HEIGHT + EMPTY_HINT_GAP + HINT_HEIGHT);
        let bottom = self.px(PANEL_TOP) + self.px(PANEL_HEIGHT);
        let corner = Point {
            x: self.px(CONTENT_LEFT),
            y: below + (bottom - below - block) / 2,
        };
        let panel = Rect::sized(corner, Size { width: self.content_width(), height: block });
        let icon_corner = Point { x: panel.left + (panel.width() - side) / 2, y: panel.top };
        let icon = Rect::sized(icon_corner, Size { width: side, height: side });
        self.add(icon, Look::EmptyIcon, None);
        let title = self.line_below(icon, EMPTY_GAP, TITLE_HEIGHT, panel);
        let copies = usize::from(keeps_copies);
        self.centered_text(title, [texts.no_recent, texts.no_recent_copies][copies], TextStyle::Title, TITLE_TEXT);
        let hint = self.line_below(title, EMPTY_HINT_GAP, HINT_HEIGHT, panel);
        self.centered_text(
            hint,
            [texts.no_recent_hint, texts.no_recent_copies_hint][copies],
            TextStyle::Hint,
            SMALL_TEXT,
        );
    }

    fn line_below(&self, above: Rect, gap: i32, height: i32, panel: Rect) -> Rect {
        let top = above.bottom + self.px(gap);

        Rect { top, bottom: top + self.px(height), ..panel }
    }

    fn centered_text(&mut self, row: Rect, text: &str, style: TextStyle, size: i32) {
        let width = self.width_of(text, size);
        let left = row.left + (row.width() - width) / 2;
        self.text(Rect { left, right: left + width, ..row }, text, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        settings::{DEFAULT_HOTKEYS, DEFAULT_JPEG_QUALITY},
        styles::TOOL_ORDER,
        texts::PORTUGUESE,
    };

    struct TenPixelsPerCharacter;

    impl TextMeasure for TenPixelsPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 10 * text.chars().count() as i32, height }
        }
    }

    const STANDARD_DPI: i32 = 96;
    const NEWS_VERSION: &str = "0.9.0";
    const KEYS_OF_THE_HINTS: usize = DRAWING_TOOLS.len() + 5;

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
        let captures = captures(KEPT_CAPTURES);

        let bench = Bench {
            recording,
            refusal,
            captures: &captures,
            ..bare_bench(UpdateStatus::Unknown)
        };

        recent_page(tab, settings, bench)
    }

    fn update_page(update: UpdateStatus) -> Vec<Piece> {
        about_page(update, About::default())
    }

    fn about_page(update: UpdateStatus, about: About) -> Vec<Piece> {
        recent_page(Tab::About, &Settings::default(), Bench { about, ..bare_bench(update) })
    }

    fn bare_bench(update: UpdateStatus) -> Bench<'static> {
        Bench {
            recording: None,
            refusal: None,
            captures: &[],
            update,
            about: About::default(),
        }
    }

    struct Bench<'a> {
        recording: Option<usize>,
        refusal: Option<Refusal>,
        captures: &'a [RecentCapture],
        update: UpdateStatus,
        about: About,
    }

    fn captures(count: usize) -> Vec<RecentCapture> {
        let capture = RecentCapture {
            size: "1920 × 1080".into(),
            saved: "14:32".into(),
            is_copy: false,
        };

        vec![capture; count]
    }

    fn recent_page(tab: Tab, settings: &Settings, bench: Bench) -> Vec<Piece> {
        let keycaps = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let hotkeys = [keycaps(&["PrtSc"]), keycaps(&["Shift", "PrtSc"]), keycaps(&["Alt", "PrtSc"])];

        let state = PageState {
            tab,
            settings,
            starts_with_windows: true,
            folder: "C:\\Fotos",
            preview: "x.png",
            hotkeys: &hotkeys,
            recording: bench.recording,
            refusal: bench.refusal,
            captures: bench.captures,
            update: bench.update,
            about: &bench.about,
        };

        pieces(&state, &PORTUGUESE, scale(), &TenPixelsPerCharacter)
    }

    fn looks(pieces: &[Piece]) -> Vec<&Look> {
        pieces.iter().map(|piece| &piece.look).collect()
    }

    #[test]
    fn the_capture_tab_turns_on_and_off_what_happens_while_capturing() {
        let page = page_of(Tab::Capturing, &Settings { remembers_area: true, ..Settings::default() });
        let card = areas_of(&page, &Look::Card)[0];

        assert_eq!(
            switches(&page),
            [
                (Control::RemembersArea, true),
                (Control::ShowsLoupe, false),
                (Control::CapturesCursor, false),
                (Control::DetectsElements, true)
            ]
        );

        assert_eq!(areas_of(&page, &Look::Card).len(), 1);
        assert_eq!(card.height(), CAPTURE_ROWS * scale().px(ROW_HEIGHT));
    }

    fn switches(pieces: &[Piece]) -> Vec<(Control, bool)> {
        let switch = |piece: &Piece| match piece.look {
            Look::Switch(is_on) => piece.control.map(|control| (control, is_on)),
            _ => None,
        };

        pieces.iter().filter_map(switch).collect()
    }

    #[test]
    fn the_general_tab_marks_the_chosen_language_and_shows_every_switch() {
        let settings = Settings {
            language: Language::English,
            notifies: false,
            ..Settings::default()
        };
        let page = page_of(Tab::General, &settings);

        assert!(looks(&page).contains(&&Look::Segment("English".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("Português".into(), false)));
        assert_eq!(switches(&page), [(Control::Startup, true), (Control::Notifies, false)]);
    }

    #[test]
    fn only_a_changed_field_shows_the_reset_right_after_its_title() {
        let page = page_of(Tab::Capturing, &Settings { detects_elements: false, ..Settings::default() });

        let resets: Vec<Control> =
            controls(&page).into_iter().filter(|control| matches!(control, Control::Reset(_))).collect();

        let reset = area_of(&page, Control::Reset(Field::DetectsElements)).unwrap();
        let title = last_area_of(&page, Look::Text(PORTUGUESE.detects_elements.into(), TextStyle::Title));
        let title_end = title.left + 10 * PORTUGUESE.detects_elements.chars().count() as i32;
        let pair = [Control::Reset(Field::DetectsElements), Control::DetectsElements];

        assert_eq!(resets, [Control::Reset(Field::DetectsElements)]);
        assert_eq!(reset.left - title_end, scale().px(RESET_GAP));
        assert_eq!(reset.top + reset.bottom, title.top + title.bottom);
        assert!(controls(&page).windows(2).any(|neighbors| neighbors == pair));
    }

    #[test]
    fn starting_with_windows_is_on_by_default_so_only_turning_it_off_shows_its_reset() {
        let hotkeys = [Vec::new(), Vec::new(), Vec::new()];

        let state = PageState {
            tab: Tab::General,
            settings: &Settings::default(),
            starts_with_windows: false,
            folder: "C:\\Fotos",
            preview: "x.png",
            hotkeys: &hotkeys,
            recording: None,
            refusal: None,
            captures: &[],
            update: UpdateStatus::Unknown,
            about: &About::default(),
        };

        let page = pieces(&state, &PORTUGUESE, scale(), &TenPixelsPerCharacter);
        let title = last_area_of(&page, Look::Text(PORTUGUESE.startup.into(), TextStyle::Title));
        let reset = area_of(&page, Control::ResetStartup).unwrap();

        assert_eq!(reset.left, title.left + 10 * PORTUGUESE.startup.chars().count() as i32 + scale().px(RESET_GAP));
        assert!(controls(&page).windows(2).any(|pair| pair == [Control::ResetStartup, Control::Startup]));
        assert_eq!(area_of(&page_of(Tab::General, &Settings::default()), Control::ResetStartup), None);
    }

    #[test]
    fn the_file_name_reset_follows_its_title_and_a_veiled_folder_has_none() {
        let settings = Settings {
            folder: Some("D:\\Capturas".into()),
            file_name: "tela".into(),
            ..Settings::default()
        };

        let page = page_of(Tab::Saving, &settings);
        let title = last_area_of(&page, Look::Text(PORTUGUESE.file_name.into(), TextStyle::Title));
        let reset = area_of(&page, Control::Reset(Field::FileName)).unwrap();

        assert_eq!(reset.left, title.left + 10 * PORTUGUESE.file_name.chars().count() as i32 + scale().px(RESET_GAP));
        assert_eq!(reset.top + reset.bottom, title.top + title.bottom);
        assert_eq!(area_of(&page, Control::Reset(Field::Folder)), None);
    }

    #[test]
    fn a_changed_hotkey_shows_its_reset_unless_it_is_being_recorded() {
        let settings = Settings {
            hotkeys: [DEFAULT_HOTKEYS[0], DEFAULT_HOTKEYS[0], DEFAULT_HOTKEYS[2]],
            ..Settings::default()
        };

        let page = page_with(Tab::Hotkeys, &settings, None, None);
        let recording = page_with(Tab::Hotkeys, &settings, Some(1), None);

        assert!(area_of(&page, Control::Reset(Field::Hotkey(1))).is_some());
        assert_eq!(area_of(&page, Control::Reset(Field::Hotkey(0))), None);
        assert_eq!(area_of(&recording, Control::Reset(Field::Hotkey(1))), None);
    }

    #[test]
    fn the_general_tab_groups_its_rows_into_two_cards_under_their_labels() {
        let page = page_of(Tab::General, &Settings::default());
        let cards = areas_of(&page, &Look::Card);
        let label = |text: &str| last_area_of(&page, Look::Text(text.into(), TextStyle::Group));
        let labels = [label(PORTUGUESE.app_group), label(PORTUGUESE.after_group)];

        let inside = |card: &Rect, look: fn(&Look) -> bool| {
            page.iter().filter(|piece| look(&piece.look) && card.contains(piece.area.origin())).count()
        };

        let switches: Vec<usize> =
            cards.iter().map(|card| inside(card, |look| matches!(look, Look::Switch(_)))).collect();

        let dividers: Vec<usize> = cards.iter().map(|card| inside(card, |look| *look == Look::Divider)).collect();

        assert_eq!(cards.len(), 2);
        assert!(labels.iter().zip(&cards).all(|(label, card)| label.left == card.left && label.bottom < card.top));
        assert!(labels[1].top > cards[0].bottom);
        assert_eq!(switches, [1, 1]);
        assert_eq!(dividers, [1, 0]);
    }

    fn side_tabs(pieces: &[Piece]) -> Vec<(Rect, &SideTab)> {
        pieces.iter().filter_map(side_tab).collect()
    }

    fn side_tab(piece: &Piece) -> Option<(Rect, &SideTab)> {
        match &piece.look {
            Look::SideTab(side_tab) => Some((piece.area, side_tab)),
            _ => None,
        }
    }

    #[test]
    fn the_sidebar_stacks_the_sections_and_marks_only_the_chosen_one() {
        let page = page_of(Tab::Hotkeys, &Settings::default());
        let tabs = side_tabs(&page);
        let chosen: Vec<Tab> =
            tabs.iter().filter(|(_, side_tab)| side_tab.is_chosen).map(|(_, side_tab)| side_tab.tab).collect();
        let labels: Vec<&str> = tabs.iter().map(|(_, side_tab)| side_tab.label.as_str()).collect();

        assert_eq!(labels, PORTUGUESE.tabs);
        assert_eq!(chosen, [Tab::Hotkeys]);
        assert!(tabs.windows(2).all(|pair| pair[0].0.bottom < pair[1].0.top && pair[0].0.left == pair[1].0.left));
        assert!(tabs.iter().all(|(area, _)| area.right < scale().px(SIDEBAR_WIDTH)));
    }

    #[test]
    fn the_heading_names_the_chosen_section_beside_the_sidebar() {
        let page = page_of(Tab::Saving, &Settings::default());
        let heading = last_area_of(&page, Look::Text("Salvar".into(), TextStyle::Heading));
        let first_card = page.iter().find(|piece| piece.look == Look::Card).unwrap().area;

        assert_eq!(heading.left, first_card.left);
        assert!(heading.left > scale().px(SIDEBAR_WIDTH) && heading.bottom < first_card.top);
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
        assert_eq!(order[..TABS.len()], TABS.map(Control::Tab));
        assert_eq!(
            order[TABS.len()..],
            [
                Control::Language(Language::Portuguese),
                Control::Language(Language::English),
                Control::Startup,
                Control::Notifies,
            ]
        );
    }

    #[test]
    fn the_saving_tab_shows_the_folder_the_field_and_the_preview() {
        let page = page_of(Tab::Saving, &Settings { asks_where_to_save: false, ..Settings::default() });

        assert!(looks(&page).contains(&&Look::Text("C:\\Fotos".into(), TextStyle::Path)));
        assert!(looks(&page).contains(&&Look::Text("Fica assim: x.png".into(), TextStyle::Hint)));
        let reset = Control::Reset(Field::AsksWhereToSave);
        let place = [reset, Control::AsksWhereToSave, Control::Folder, Control::FileName];
        assert_eq!(controls(&page)[TABS.len()..][..place.len()], place);
        assert_eq!(areas_of(&page, &Look::Veil).len(), 1);
    }

    #[test]
    fn the_buttons_that_add_the_date_and_the_time_stand_in_line_after_the_file_name_field() {
        let page = page_of(Tab::Saving, &Settings::default());
        let field = area_of(&page, Control::FileName).unwrap();
        let [date, time] = TOKENS.map(|token| area_of(&page, Control::AddToken(token)).unwrap());
        let card = areas_of(&page, &Look::Card)[1];

        assert_eq!([date.left - field.right, time.left - date.right], [scale().px(FIELD_GAP); 2]);
        assert_eq!(card.right - time.right, scale().px(CARD_PADDING));
        assert!([date, time].iter().all(|button| button.top == field.top && button.bottom == field.bottom));
        assert!(looks(&page).contains(&&Look::Button("+ data".into())));
    }

    #[test]
    fn asking_where_to_save_is_the_default_and_veils_the_folder_taking_its_button_away() {
        let page = page_of(Tab::Saving, &Settings::default());
        let path = page.iter().find(|piece| piece.look == Look::Text("C:\\Fotos".into(), TextStyle::Path)).unwrap();
        let veil = areas_of(&page, &Look::Veil)[0];
        let asking = area_of(&page, Control::AsksWhereToSave).unwrap();

        assert!(looks(&page).contains(&&Look::Switch(true)));
        assert_eq!(veil.intersection(asking), None);
        assert_eq!(controls(&page)[TABS.len()..][..2], [Control::AsksWhereToSave, Control::FileName]);
        assert_eq!(veil.intersection(path.area), Some(path.area));
        assert!(page.iter().position(|piece| piece.look == Look::Veil) > page.iter().position(|piece| piece == path));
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

        assert_eq!(keycaps, 3 + KEYS_OF_THE_HINTS);
        assert!(looks(&page).contains(&&Look::Prompt("Aperte as teclas (Esc cancela)".into())));
        assert!(alt.right < print_screen.left && alt.top == print_screen.top);
        assert_eq!(controls(&page)[TABS.len()..], [0, 1, 2].map(Control::ChangeHotkey));
    }

    #[test]
    fn every_drawing_tool_and_capture_key_is_listed_in_two_columns() {
        let page = hotkeys_page(None, None);
        let cards = areas_of(&page, &Look::Card);
        let name = |text: &str| last_area_of(&page, Look::Text(text.into(), TextStyle::Title));
        let key = |text: &str| last_area_of(&page, Look::Key(text.into()));
        let (pen, marker, arrow) = (name("Caneta"), name("Marca-texto"), name("Seta"));
        let is_beside = |name: Rect, key: Rect| name.right + scale().px(TRAILING_GAP) == key.left && name.top < key.top;

        assert_eq!(cards.len(), 3);
        assert!(TOOL_ORDER.iter().all(|tool| DRAWING_TOOLS.contains(tool)));
        assert!(pen.top == marker.top && pen.right < marker.left && pen.left == arrow.left && pen.bottom == arrow.top);
        assert!(is_beside(name("Copiar"), key("Enter")) && is_beside(name("Fixar na tela"), key("F")));
        assert!(is_beside(name("Área anterior"), key("U")) && is_beside(name("Desfazer"), key("Ctrl")));
        assert_eq!(key("Ctrl").right + scale().px(KEY_GAP), key("Z").left);
        assert_eq!(cards[2].right - key("Z").right, scale().px(CARD_PADDING));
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

    fn areas_of(pieces: &[Piece], look: &Look) -> Vec<Rect> {
        pieces.iter().filter(|piece| piece.look == *look).map(|piece| piece.area).collect()
    }

    fn capture_controls(index: usize) -> [Control; 3] {
        [
            Control::Capture(index),
            Control::CaptureAction(index, CaptureAction::Copy),
            Control::CaptureAction(index, CaptureAction::Reveal),
        ]
    }

    #[test]
    fn the_recent_section_lays_the_captures_in_rows_of_three_with_their_actions_on_the_picture() {
        let page = page_of(Tab::Recent, &Settings::default());
        let tiles = areas_of(&page, &Look::Tile);
        let thumbnail = areas_of(&page, &Look::Thumbnail(4))[0];
        let actions = CAPTURE_ACTIONS.map(|action| areas_of(&page, &Look::CaptureAction(action))[4]);
        let expected: Vec<Control> = (0..KEPT_CAPTURES).flat_map(capture_controls).collect();

        assert_eq!(tiles.len(), KEPT_CAPTURES);
        assert!(tiles[..3].iter().all(|tile| tile.top == tiles[0].top) && tiles[3].left == tiles[0].left);
        assert!(tiles[3].top > tiles[0].bottom && tiles[1].left > tiles[0].right);
        assert_eq!(thumbnail.size(), thumbnail_size(scale()));
        assert!(actions.iter().all(|action| thumbnail.intersection(*action) == Some(*action)));
        assert!(actions[0].right < actions[1].left && actions[1].top - thumbnail.top == scale().px(ACTION_INSET));
        assert_eq!(thumbnail.right - actions[1].right, scale().px(ACTION_INSET));
        assert!(looks(&page).contains(&&Look::Text("Guarda as 5 últimas copiadas ou salvas".into(), TextStyle::Hint)));
        assert_eq!(controls(&page)[TABS.len()..], [vec![Control::KeepsCopies], expected].concat());
        assert_eq!(Control::CaptureAction(4, CaptureAction::Reveal).capture(), Some(4));
        assert_eq!(Control::Startup.capture(), None);
    }

    #[test]
    fn without_captures_the_recent_section_says_so_in_the_middle() {
        let page = recent_page(Tab::Recent, &Settings::default(), bare_bench(UpdateStatus::Unknown));
        let title = last_area_of(&page, Look::Text(PORTUGUESE.no_recent_copies.into(), TextStyle::Title));
        let icon = areas_of(&page, &Look::EmptyIcon)[0];
        let middle_twice = 2 * scale().px(CONTENT_LEFT) + scale().px(CONTENT_WIDTH) - 2 * scale().px(PADDING);
        let is_centered = |area: Rect| (area.left + area.right - middle_twice).abs() <= 1;
        let hint = Look::Text(PORTUGUESE.no_recent_copies_hint.into(), TextStyle::Hint);
        let card = areas_of(&page, &Look::Card)[0];

        assert!(is_centered(title) && is_centered(icon));
        assert!(card.bottom < icon.top && icon.bottom < title.top && looks(&page).contains(&&hint));
        assert_eq!(controls(&page)[TABS.len()..], [Control::KeepsCopies]);
    }

    #[test]
    fn with_copies_off_the_recent_section_speaks_only_of_saved_captures() {
        let settings = Settings { keeps_copies: false, ..Settings::default() };
        let page = recent_page(Tab::Recent, &settings, bare_bench(UpdateStatus::Unknown));

        assert!(looks(&page).contains(&&Look::Switch(false)));
        assert!(looks(&page).contains(&&Look::Text(PORTUGUESE.no_recent.into(), TextStyle::Title)));
        assert!(looks(&page).contains(&&Look::Text(PORTUGUESE.no_recent_hint.into(), TextStyle::Hint)));
    }

    #[test]
    fn the_copies_switch_sits_above_the_grid_and_a_copy_wears_its_badge_on_the_picture() {
        let mut shelf = captures(2);
        shelf[1].is_copy = true;
        let bench = Bench { captures: &shelf, ..bare_bench(UpdateStatus::Unknown) };
        let page = recent_page(Tab::Recent, &Settings::default(), bench);
        let card = areas_of(&page, &Look::Card)[0];
        let tile = areas_of(&page, &Look::Tile)[0];
        let badges = areas_of(&page, &Look::Badge(PORTUGUESE.copy_badge.into()));
        let thumbnail = areas_of(&page, &Look::Thumbnail(1))[0];
        let inset = scale().px(THUMBNAIL_BADGE_INSET);

        assert_eq!(tile.top - card.bottom, scale().px(GROUP_GAP));
        assert!(looks(&page).contains(&&Look::Switch(true)));
        assert_eq!(badges.len(), 1);
        assert_eq!((badges[0].left - thumbnail.left, badges[0].top - thumbnail.top), (inset, inset));
    }

    #[test]
    fn the_saving_tab_offers_png_and_jpeg_and_veils_the_quality_while_png_is_chosen() {
        let page = page_of(Tab::Saving, &Settings::default());

        assert!(looks(&page).contains(&&Look::Segment("PNG".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("JPEG".into(), false)));
        assert!(looks(&page).contains(&&Look::Slider(DEFAULT_JPEG_QUALITY)));
        assert!(looks(&page).contains(&&Look::Veil));

        assert_eq!(
            controls(&page)[TABS.len()..],
            [
                Control::AsksWhereToSave,
                Control::FileName,
                Control::AddToken(Token::Date),
                Control::AddToken(Token::Time),
                Control::Format(ImageFormat::Png),
                Control::Format(ImageFormat::Jpeg),
                Control::ShrinksZoomed,
            ]
        );
    }

    #[test]
    fn with_jpeg_chosen_the_slider_takes_the_pointer_and_its_value_shows_beside_it() {
        let settings = Settings {
            format: ImageFormat::Jpeg,
            jpeg_quality: 75,
            ..Settings::default()
        };

        let page = page_of(Tab::Saving, &settings);
        let slider = area_of(&page, Control::JpegQuality).unwrap();
        let value = last_area_of(&page, Look::Segment("75".into(), false));

        assert_eq!(areas_of(&page, &Look::Veil).len(), 1);
        assert!(slider.right < value.left && slider.top + slider.bottom == value.top + value.bottom);

        assert_eq!(
            controls(&page)[TABS.len() + 4..],
            [
                Control::Reset(Field::Format),
                Control::Format(ImageFormat::Png),
                Control::Format(ImageFormat::Jpeg),
                Control::Reset(Field::JpegQuality),
                Control::JpegQuality,
                Control::ShrinksZoomed
            ]
        );
    }

    #[test]
    fn the_loupe_color_row_shows_a_swatch_and_an_example_in_the_chosen_format() {
        let settings = Settings {
            color_format: ColorFormat::Rgb,
            shows_loupe: true,
            ..Settings::default()
        };
        let page = page_of(Tab::Capturing, &settings);
        let example = last_area_of(&page, Look::Text("C copia a cor: rgb(249, 115, 22)".into(), TextStyle::Hint));
        let switch = area_of(&page, Control::ShowsLoupe).unwrap();
        let last_segment = area_of(&page, Control::ColorFormat(ColorFormat::Hsl)).unwrap();
        let without_loupe = page_of(Tab::Capturing, &Settings::default());
        let swatch = last_area_of(&page, Look::Swatch(EXAMPLE_COLOR));

        assert!(swatch.right < example.left);
        assert_eq!(swatch.top + swatch.bottom, example.top + example.bottom);
        assert!(looks(&page).contains(&&Look::Segment("RGB".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("HEX".into(), false)));
        assert_eq!(switch.left - last_segment.right, scale().px(TRAILING_GAP + WELL_PADDING));
        assert!(!looks(&without_loupe).iter().any(|look| matches!(look, Look::Swatch(_))));
    }

    #[test]
    fn the_slider_ends_give_the_lowest_and_highest_quality_and_the_knob_follows_the_pointer() {
        let slider = Rect::sized(Point { x: 300, y: 100 }, Size { width: SLIDER.width, height: SLIDER.height });
        let track = slider_track(slider, scale());
        let knob_center = |x: i32| {
            let knob = slider_knob(slider, quality_at(slider, x, scale()), scale());

            (knob.left + knob.right) / 2
        };

        assert_eq!(quality_at(slider, slider.left, scale()), *JPEG_QUALITIES.start());
        assert_eq!(quality_at(slider, slider.right, scale()), *JPEG_QUALITIES.end());
        assert!((track.left..=track.right).all(|x| (knob_center(x) - x).abs() <= 1));
        assert_eq!(slider_knob(slider, *JPEG_QUALITIES.end(), scale()).right, slider.right);
    }

    #[test]
    fn every_tab_fits_inside_the_window() {
        let window = client_size(scale());
        let bottom = window.height - scale().px(PADDING);

        for tab in TABS {
            let page = page_of(tab, &Settings::default());
            let mut content = page.iter().filter(|piece| piece.area.left >= scale().px(SIDEBAR_WIDTH));

            assert!(page.iter().all(|piece| piece.area.bottom <= window.height && piece.area.right <= window.width));
            assert!(content.all(|piece| piece.area.bottom <= bottom));
        }
    }

    fn update_button(pieces: &[Piece]) -> (&Piece, String) {
        let button = pieces.iter().find(|piece| matches!(piece.look, Look::GlyphButton(Glyph::Refresh, _))).unwrap();
        let Look::GlyphButton(_, label) = &button.look else {
            unreachable!();
        };

        (button, label.clone())
    }

    fn version_title(pieces: &[Piece]) -> usize {
        let title = Look::Text(format!("capta {}", env!("CARGO_PKG_VERSION")), TextStyle::Title);

        pieces.iter().position(|piece| piece.look == title).unwrap()
    }

    fn hint_after(pieces: &[Piece], title: usize) -> (String, TextStyle) {
        let Look::Text(hint, style) = &pieces[title + 1].look else {
            panic!("no hint under the title");
        };

        (hint.clone(), *style)
    }

    #[test]
    fn each_update_answer_shows_its_own_hint_and_button() {
        let newer = Version::parse("9.1.0").unwrap();

        let cases = [
            (UpdateStatus::Unknown, "Nenhuma procura desde que o capta abriu", TextStyle::Hint, "Procurar agora"),
            (UpdateStatus::Checking, "Procurando atualizações…", TextStyle::Hint, "Procurando…"),
            (UpdateStatus::Current, "Em dia. Última procura hoje às 14:02", TextStyle::Hint, "Procurar agora"),
            (
                UpdateStatus::Available(newer),
                "A versão 9.1.0 está disponível",
                TextStyle::Hint,
                "Atualizar para a 9.1.0",
            ),
            (
                UpdateStatus::Unreachable,
                "Não foi possível procurar. Verifique a conexão.",
                TextStyle::Warning,
                "Tentar de novo",
            ),
        ];

        for (status, hint, style, label) in cases {
            let pieces = about_page(status, checked_at(CHECKED));

            assert_eq!(hint_after(&pieces, version_title(&pieces)), (hint.to_string(), style), "{status:?}");
            assert_eq!(update_button(&pieces).1, label, "{status:?}");
        }
    }

    const CHECKED: Moment = Moment {
        year: 2026,
        month: 12,
        day: 16,
        hour: 14,
        minute: 2,
        second: 9,
    };

    fn checked_at(now: Moment) -> About {
        About { last_check: Some(CHECKED), now, ..About::default() }
    }

    #[test]
    fn a_check_made_on_another_day_shows_its_date() {
        let pieces = about_page(UpdateStatus::Current, checked_at(Moment { day: 17, ..CHECKED }));

        assert_eq!(hint_after(&pieces, version_title(&pieces)).0, "Em dia. Última procura em 16/12");
    }

    #[test]
    fn the_update_button_checks_installs_or_waits_for_the_running_check() {
        let control = |status| update_button(&update_page(status)).0.control;

        assert_eq!(control(UpdateStatus::Unknown), Some(Control::CheckUpdates));
        assert_eq!(control(UpdateStatus::Current), Some(Control::CheckUpdates));
        assert_eq!(control(UpdateStatus::Unreachable), Some(Control::CheckUpdates));
        assert_eq!(control(UpdateStatus::Available(Version::parse("9.1.0").unwrap())), Some(Control::InstallUpdate));
        assert_eq!(control(UpdateStatus::Checking), None);
    }

    #[test]
    fn a_button_ends_its_row_and_the_texts_stop_short_of_it() {
        let pieces = update_page(UpdateStatus::Unreachable);
        let button = update_button(&pieces).0.area;
        let card = areas_of(&pieces, &Look::Card)[0];
        let title = version_title(&pieces);
        let texts = [&pieces[title], &pieces[title + 1]];

        assert_eq!(card.right - button.right, scale().px(CARD_PADDING));
        assert_eq!(button.top + button.bottom, 2 * card.top + scale().px(ROW_HEIGHT));
        assert!(texts.iter().all(|text| text.area.right + TRAILING_GAP == button.left));
    }

    #[test]
    fn the_about_tab_lists_what_is_new_in_this_version_each_with_its_mark() {
        let pieces = update_page(UpdateStatus::Unknown);
        let marks = areas_of(&pieces, &Look::Mark(Glyph::Check));
        let title = format!("Novidades da {}", env!("CARGO_PKG_VERSION"));
        let news = PORTUGUESE.news.map(|news| last_area_of(&pieces, Look::Text(news.into(), TextStyle::Title)));

        assert!(looks(&pieces).contains(&&Look::Text(title, TextStyle::Group)));
        assert_eq!(marks.len(), news.len());

        assert!(marks.iter().zip(news).all(|(mark, text)| {
            mark.right < text.left && (mark.top + mark.bottom - text.top - text.bottom).abs() <= 1
        }));
    }

    #[test]
    fn the_news_are_rewritten_for_every_release() {
        assert_eq!(env!("CARGO_PKG_VERSION"), NEWS_VERSION);
    }

    fn older(version: Option<&str>, updates_itself: bool) -> About {
        let older_copy = OlderCopy {
            path: "D:\\capta.exe".into(),
            version: version.and_then(Version::parse),
            updates_itself,
        };

        About {
            this_copy: "C:\\capta.exe".into(),
            older_copy: Some(older_copy),
            ..About::default()
        }
    }

    #[test]
    fn this_copy_and_an_older_one_show_where_they_are_and_what_to_do_with_them() {
        let alone = about_page(UpdateStatus::Unknown, About { older_copy: None, ..older(None, false) });
        let both = about_page(UpdateStatus::Unknown, older(Some("0.8.3"), false));
        let place = |text: &str| Look::Text(text.into(), TextStyle::Path);
        let show = Look::GlyphButton(Glyph::Folder, "Mostrar na pasta".into());

        assert!(looks(&alone).contains(&&place("C:\\capta.exe")) && looks(&alone).contains(&&show));
        assert_eq!(area_of(&alone, Control::UpdateOlderCopy), None);
        assert!(looks(&both).contains(&&place("0.8.3 em D:\\capta.exe")));
        assert_eq!(controls(&both)[TABS.len() + 2..], [Control::ShowThisCopy, Control::UpdateOlderCopy]);
    }

    #[test]
    fn an_older_copy_says_whether_it_updates_itself_and_one_with_no_version_is_from_before_0_9() {
        let hint = |about: &About| older_copy_label(about.older_copy.as_ref().unwrap(), &PORTUGUESE);
        let itself = "0.9.0 em D:\\capta.exe. Ela se atualiza sozinha ao abrir";

        assert_eq!(hint(&older(Some("0.9.0"), true)), itself);
        assert_eq!(hint(&older(None, false)), "Anterior à 0.9.0, em D:\\capta.exe");
    }
}
