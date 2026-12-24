use super::{
    page::{
        BUTTON_HEIGHT, CARD_PADDING, Control, GLYPH_SIZE, GROUP_GAP, GROUP_LABEL_GAP, GROUP_LABEL_HEIGHT, Glyph,
        HINT_HEIGHT, HINT_TOP, Look, Page, Piece, ROW_HEIGHT, RowButton, SEGMENT_HEIGHT, SMALL_TEXT, SWITCH, SideTab,
        TABS, TITLE_HEIGHT, TITLE_TEXT, TITLE_TOP, TRAILING_GAP, Tab, TextStyle, WELL_PADDING,
    },
    ports::TextMeasure,
    tips::{name_and_key, tool_tip},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    reader_parts::PartStatus,
    recent::moment_label,
    release::{BUILD_NAME, OlderCopy, UpdateStatus, Version},
    settings::{
        COLOR_FORMATS, ColorFormat, FRAME_RATES, Field, FrameRate, IMAGE_FORMATS, ImageFormat, Moment, Settings,
        Slider, Switch, TOKENS, VIDEO_ENCODERS, VIDEO_FORMATS, VIDEO_QUALITIES, VideoEncoder, VideoFormat,
        VideoQuality,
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
const PANEL_TOP: i32 = 60;
const APP_ROWS: i32 = 2;
const AFTER_ROWS: i32 = 4;
const CAPTURE_ROWS: i32 = 4;
const LOUPE_ROW: i32 = 1;
const WHERE_ROWS: i32 = 2;
const FILE_ROWS: i32 = 3;
const UPDATE_ROWS: i32 = 2;
const NEWS_ROW_HEIGHT: i32 = 27;
const NEWS_PADDING: i32 = 8;
const MARK_GAP: i32 = 10;
const HOTKEY_ROWS: i32 = 4;
const KEY_GROUPS: i32 = 2;
const KEY_ROWS: i32 = 11;
const HOTKEYS_HEIGHT: i32 = HOTKEY_ROWS * HOTKEY_ROW_HEIGHT
    + KEY_GROUPS * (GROUP_GAP + GROUP_LABEL_HEIGHT + GROUP_LABEL_GAP + 2 * KEY_CARD_PADDING)
    + KEY_ROWS * KEY_ROW_HEIGHT;
const RECORDING_HEIGHT: i32 =
    2 * (GROUP_LABEL_HEIGHT + GROUP_LABEL_GAP) + GROUP_GAP + (VIDEO_ROWS + SOUND_ROWS) * ROW_HEIGHT;
const SWATCH_SIZE: i32 = 10;
const SWATCH_GAP: i32 = 6;
const RESET_SIZE: i32 = 24;
const RESET_GAP: i32 = 4;
const STARTS_WITH_WINDOWS_BY_DEFAULT: bool = true;
const KEY_HEIGHT: i32 = 26;
const KEY_PADDING: i32 = 8;
const KEY_GAP: i32 = 4;
const HOTKEY_ROW_HEIGHT: i32 = 46;
const KEY_COLUMNS: i32 = 2;
const KEY_COLUMN_GAP: i32 = 32;
const KEY_ROW_HEIGHT: i32 = 25;
const KEY_ROW_GAP: i32 = 3;
const KEY_CARD_PADDING: i32 = 5;
const COPY_KEY: &str = "Enter";
const APP_NAME: &str = "capta";
const LAST_AREA_KEY: &str = "U";
const STACKED_TEXT_TOP: i32 = (HOTKEY_ROW_HEIGHT - TITLE_HEIGHT - HINT_HEIGHT) / 2;
const FILE_NAME_HEIGHT: i32 = 108;
const FILE_TITLE_TOP: i32 = 12;
const FIELD_TOP: i32 = 38;
const FIELD_HEIGHT: i32 = 32;
const FIELD_GAP: i32 = 8;
const PREVIEW_TOP: i32 = 78;
const SLIDER: Size = Size { width: 180, height: 28 };
const SLIDER_KNOB: i32 = 18;
const SLIDER_TRACK_HEIGHT: i32 = 4;
const WIDEST_SLIDER_VALUE: &str = "100";
const FORMAT_LABELS: [&str; 2] = ["PNG", "JPEG"];
const COLOR_FORMAT_LABELS: [&str; 3] = ["HEX", "RGB", "HSL"];
const FRAME_RATE_LABELS: [&str; 3] = ["15", "30", "60"];
const VIDEO_FORMAT_LABELS: [&str; 2] = ["MP4 H.264", "MP4 H.265"];
const VIDEO_ROWS: i32 = 7;
const SOUND_ROWS: i32 = 2;
const FULL_HD: Size = Size { width: 1920, height: 1080 };
const BITS_PER_BYTE: u64 = 8;
const SECONDS_PER_MINUTE: u64 = 60;
const BYTES_PER_MEGABYTE: u64 = 1_000_000;
const DRAWING_TOOLS: [Tool; 13] = [
    Tool::Stroke(Stroke::Pen),
    Tool::Stroke(Stroke::Marker),
    Tool::Stroke(Stroke::Arrow),
    Tool::Stroke(Stroke::Line),
    Tool::Stroke(Stroke::Rectangle),
    Tool::Stroke(Stroke::Ellipse),
    Tool::Text,
    Tool::Badge,
    Tool::Stroke(Stroke::Pixelate),
    Tool::Stroke(Stroke::Blur),
    Tool::Stroke(Stroke::Spotlight),
    Tool::Stroke(Stroke::Magnifier),
    Tool::Select,
];
const EXAMPLE_COLOR: Color = Color { red: 0xF9, green: 0x73, blue: 0x16 };

pub struct PageState<'a> {
    pub tab: Tab,
    pub settings: &'a Settings,
    pub starts_with_windows: bool,
    pub folder: &'a str,
    pub video_folder: &'a str,
    pub preview: &'a str,
    pub hotkeys: &'a [Vec<String>; 4],
    pub recording: Option<usize>,
    pub taken: [Option<String>; 4],
    pub update: UpdateStatus,
    pub about: &'a About,
    pub reader: &'a [PartStatus],
}

#[derive(Clone, Debug, Default)]
pub struct About {
    pub last_check: Option<Moment>,
    pub now: Moment,
    pub this_copy: String,
    pub older_copy: Option<OlderCopy>,
}

pub fn client_size(scale: Scale) -> Size {
    Size {
        width: scale.px(WIDTH),
        height: scale.px(PANEL_TOP + HOTKEYS_HEIGHT.max(RECORDING_HEIGHT) + PADDING),
    }
}

pub fn pieces(state: &PageState, texts: &Texts, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
    let mut page = Page {
        scale,
        measure,
        settings: state.settings,
        left: scale.px(CONTENT_LEFT),
        width: content_width(scale),
        pieces: Vec::new(),
    };

    page.sidebar(state.tab, texts);
    page.heading(texts.tabs[state.tab as usize]);

    match state.tab {
        Tab::General => page.general(state, texts),
        Tab::Capturing => page.capturing(state.settings, texts),
        Tab::Hotkeys => page.hotkeys(state, texts),
        Tab::Saving => page.saving(state, texts),
        Tab::Recording => page.recording(state, texts),
        Tab::Text => page.reader(scale.px(PANEL_TOP), state.reader, &texts.reader),
        Tab::About => page.about(state, texts),
    }

    page.pieces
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

fn megabytes_a_minute(settings: &Settings) -> u64 {
    u64::from(settings.recording_plan(FULL_HD).bitrate + settings.sound_bitrate()) * SECONDS_PER_MINUTE
        / BITS_PER_BYTE
        / BYTES_PER_MEGABYTE
}

fn content_width(scale: Scale) -> i32 {
    scale.px(CONTENT_WIDTH) - 2 * scale.px(PADDING)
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

pub fn slider_knob(slider: Rect, value: u8, kind: Slider, scale: Scale) -> Rect {
    let track = slider_track(slider, scale);
    let (lowest, steps) = slider_steps(kind);
    let center = track.left + (i32::from(value) - lowest) * track.width() / steps;
    let side = scale.px(SLIDER_KNOB);
    let corner = Point {
        x: center - side / 2,
        y: slider.top + (slider.height() - side) / 2,
    };

    Rect::sized(corner, Size { width: side, height: side })
}

pub fn value_at(slider: Rect, x: i32, kind: Slider, scale: Scale) -> u8 {
    let track = slider_track(slider, scale);
    let span = track.width().max(1);
    let offset = (x - track.left).clamp(0, span);
    let (lowest, steps) = slider_steps(kind);

    (lowest + (offset * steps + span / 2) / span) as u8
}

fn slider_steps(kind: Slider) -> (i32, i32) {
    let range = kind.range();
    let lowest = i32::from(*range.start());

    (lowest, i32::from(*range.end()) - lowest)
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

type Toggle<'a> = (&'a str, &'a str, Switch, bool);

struct HotkeyRow<'a> {
    top: i32,
    index: usize,
    name: &'a str,
    keycaps: &'a [String],
    is_recording: bool,
    warning: Option<String>,
}

impl Page<'_> {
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

    fn toggles(&mut self, card: Rect, first: i32, toggles: &[Toggle]) {
        for (index, toggle) in (first..).zip(toggles) {
            self.toggle(self.row_at(card, index), toggle);
        }
    }

    fn toggle(&mut self, row: Rect, &(title, hint, switch, is_on): &Toggle) {
        self.row_text(row, title, hint);
        self.reset_after_title(row, title, Some(Field::Switch(switch)));
        self.switch(row, Control::Switch(switch), is_on);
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

    fn general(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let app = self.group(self.px(PANEL_TOP), texts.app_group, APP_ROWS);
        let language = self.row_at(app, 0);
        self.row_text(language, texts.language, texts.language_hint);
        self.reset_after_title(language, texts.language, Some(Field::Language));
        self.languages(language, settings.language);

        self.startup_row(self.row_at(app, 1), state.starts_with_windows, texts);
        let after = self.group(self.next_group_top(app), texts.after_group, AFTER_ROWS);

        let toggles = [
            (texts.shows_copy, texts.shows_copy_hint, Switch::ShowsCopy, settings.shows_copy),
            (texts.keeps_copies, texts.keeps_copies_hint, Switch::KeepsCopies, settings.keeps_copies),
            (texts.keeps_drawings, texts.keeps_drawings_hint, Switch::KeepsDrawings, settings.keeps_drawings),
            (texts.notifies, texts.notifies_hint, Switch::Notifies, settings.notifies),
        ];

        self.toggles(after, 0, &toggles);
    }

    fn capturing(&mut self, settings: &Settings, texts: &Texts) {
        let card = self.rows(self.px(PANEL_TOP), CAPTURE_ROWS);
        let loupe_hint = [texts.shows_loupe_hint, ""][usize::from(settings.shows_loupe)];

        let toggles = [
            (texts.remembers_area, texts.remembers_area_hint, Switch::RemembersArea, settings.remembers_area),
            (texts.shows_loupe, loupe_hint, Switch::ShowsLoupe, settings.shows_loupe),
            (texts.captures_cursor, texts.captures_cursor_hint, Switch::CapturesCursor, settings.captures_cursor),
            (texts.detects_elements, texts.detects_elements_hint, Switch::DetectsElements, settings.detects_elements),
        ];

        self.toggles(card, 0, &toggles);

        if settings.shows_loupe {
            self.loupe_color(self.row_at(card, LOUPE_ROW), settings.color_format, texts);
        }

        self.all_captures(self.next_group_top(card), texts);
    }

    fn all_captures(&mut self, top: i32, texts: &Texts) {
        let card = self.rows(top, 1);
        let lines = [(texts.recent_menu, TextStyle::Title), (texts.recent_hint, TextStyle::Hint)];

        let button = RowButton {
            glyph: None,
            label: texts.all_captures_menu,
            control: Some(Control::AllCaptures),
        };

        self.row_with_button(card, lines, &button);
    }

    fn about(&mut self, state: &PageState, texts: &Texts) {
        let settings = &state.settings;
        let updates = self.rows(self.px(PANEL_TOP), UPDATE_ROWS + i32::from(settings.checks_updates));
        self.version_row(self.row_at(updates, 0), state, texts);

        let toggles = [
            (texts.checks_updates, texts.checks_updates_hint, Switch::ChecksUpdates, settings.checks_updates),
            (texts.installs_updates, texts.installs_updates_hint, Switch::InstallsUpdates, settings.installs_updates),
        ];

        self.toggles(updates, 1, &toggles[..1 + usize::from(settings.checks_updates)]);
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

        let title = format!("{APP_NAME} {BUILD_NAME}");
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

    fn hotkeys(&mut self, state: &PageState, texts: &Texts) {
        let height = texts.hotkeys.len() as i32 * self.px(HOTKEY_ROW_HEIGHT);
        let card = self.card(self.px(PANEL_TOP), height);
        let mut top = card.top;

        for (index, name) in texts.hotkeys.into_iter().enumerate() {
            let row = HotkeyRow {
                top,
                index,
                name,
                keycaps: &state.hotkeys[index],
                is_recording: state.recording == Some(index),
                warning: state.taken[index].as_ref().map(|hotkey| format!("{hotkey} {}", texts.hotkey_refused)),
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
            KeyHint::of(texts.measure),
            KeyHint::of(texts.backdrop),
            KeyHint::of(texts.join.tool),
            KeyHint::of(texts.strip.tool),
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
        let height = self.px(KEY_HEIGHT).min(row.height() - self.px(KEY_ROW_GAP));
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
        self.toggle(self.row_at(place, 0), &(title, hint, Switch::AsksWhereToSave, state.settings.asks_where_to_save));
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
        self.toggle(shrinking, &(title, hint, Switch::ShrinksZoomed, state.settings.shrinks_zoomed));
    }

    fn image_format(&mut self, row: Rect, chosen: ImageFormat, texts: &Texts) {
        self.row_text(row, texts.image_format, texts.image_format_hint);
        self.reset_after_title(row, texts.image_format, Some(Field::Format));
        let option = |format: ImageFormat| (Control::Format(format), FORMAT_LABELS[format as usize], format == chosen);
        self.segments(row, &IMAGE_FORMATS.map(option));
    }

    fn recording(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let video = self.group(self.px(PANEL_TOP), texts.video_group, VIDEO_ROWS);
        let [quality, rate, format, encoder, smaller, clicks, folder] =
            [0, 1, 2, 3, 4, 5, 6].map(|index| self.row_at(video, index));

        let hint = texts.video_quality_hint.replace(PLACEHOLDER, &megabytes_a_minute(settings).to_string());
        self.row_text(quality, texts.video_quality, &hint);
        self.reset_after_title(quality, texts.video_quality, Some(Field::VideoQuality));
        let chosen = settings.video_quality;
        let option = |quality: VideoQuality| {
            (Control::VideoQuality(quality), texts.video_qualities[quality as usize], quality == chosen)
        };
        self.segments(quality, &VIDEO_QUALITIES.map(option));

        self.row_text(rate, texts.video_rate, texts.video_rate_hint);
        self.reset_after_title(rate, texts.video_rate, Some(Field::VideoRate));
        let chosen = settings.video_rate;
        let option = |rate: FrameRate| (Control::VideoRate(rate), FRAME_RATE_LABELS[rate as usize], rate == chosen);
        self.segments(rate, &FRAME_RATES.map(option));

        self.row_text(format, texts.video_format, texts.video_format_hint);
        self.reset_after_title(format, texts.video_format, Some(Field::VideoFormat));
        let chosen = settings.video_format;
        let option = |format: VideoFormat| {
            (Control::VideoFormat(format), VIDEO_FORMAT_LABELS[format as usize], format == chosen)
        };
        self.segments(format, &VIDEO_FORMATS.map(option));

        self.row_text(encoder, texts.video_encoder, texts.video_encoder_hint);
        self.reset_after_title(encoder, texts.video_encoder, Some(Field::VideoEncoder));
        let chosen = settings.video_encoder;
        let option = |encoder: VideoEncoder| {
            (Control::VideoEncoder(encoder), texts.video_encoders[encoder as usize], encoder == chosen)
        };
        self.segments(encoder, &VIDEO_ENCODERS.map(option));
        self.smaller_share(smaller, settings.smaller_share, texts);
        let (title, hint) = (texts.marks_clicks, texts.marks_clicks_hint);
        self.toggle(clicks, &(title, hint, Switch::MarksClicks, settings.marks_clicks));
        self.video_folder(folder, state, texts);

        let sound = self.group(self.next_group_top(video), texts.sound_group, SOUND_ROWS);

        let toggles = [
            (texts.hears_computer, texts.hears_computer_hint, Switch::HearsComputer, settings.hears_computer),
            (texts.hears_microphone, texts.hears_microphone_hint, Switch::HearsMicrophone, settings.hears_microphone),
        ];

        self.toggles(sound, 0, &toggles);
    }

    fn video_folder(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let button_width = self.button_width(texts.change_folder);
        let button = self.trailing(row, Size { width: button_width, height: self.px(BUTTON_HEIGHT) });
        self.add(button, Look::Button(texts.change_folder.into()), Some(Control::VideoFolder));
        self.card_text(row, TITLE_TOP, TITLE_HEIGHT, texts.video_folder, TextStyle::Title);
        self.reset_after_title(row, texts.video_folder, Some(Field::VideoFolder));
        let path = self.card_line(row, HINT_TOP, HINT_HEIGHT);
        self.text(Rect { right: button.left - self.px(TRAILING_GAP), ..path }, state.video_folder, TextStyle::Path);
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
        let value = self.slider_value(row, quality.to_string());
        let slider = self.slider_before(row, value);
        self.add(slider, Look::Slider(quality, Slider::JpegQuality), (!is_disabled).then_some(Control::JpegQuality));

        if is_disabled {
            self.add(row, Look::Veil, None);
        }
    }

    fn smaller_share(&mut self, row: Rect, share: u8, texts: &Texts) {
        self.row_text(row, texts.smaller_share, texts.smaller_share_hint);
        self.reset_after_title(row, texts.smaller_share, Some(Field::SmallerShare));
        let value = self.slider_value(row, format!("{share}%"));
        let slider = self.slider_before(row, value);
        self.add(slider, Look::Slider(share, Slider::SmallerShare), Some(Control::SmallerShare));
    }

    fn slider_value(&mut self, card: Rect, value: String) -> Rect {
        let height = self.px(SEGMENT_HEIGHT + 2 * WELL_PADDING);
        let well = self.trailing(card, Size { width: self.segment_width(WIDEST_SLIDER_VALUE), height });
        self.add(well, Look::Well, None);
        self.add(well.deflated(self.px(WELL_PADDING)), Look::Segment(value, false), None);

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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::page::{area_of, control_at, controls};
    use crate::domain::{
        reader_parts::READER_PARTS,
        settings::{DEFAULT_HOTKEYS, DEFAULT_JPEG_QUALITY, JPEG_QUALITIES, Language, Token},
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
    const NEWS_VERSION: &str = "0.15.2";
    const KEYS_OF_THE_HINTS: usize = DRAWING_TOOLS.len() + 9;

    fn scale() -> Scale {
        Scale::from_dpi(STANDARD_DPI)
    }

    fn page_of(tab: Tab, settings: &Settings) -> Vec<Piece> {
        page_with(tab, settings, None, Taken::default())
    }

    fn hotkeys_page(recording: Option<usize>, taken: Taken) -> Vec<Piece> {
        page_with(Tab::Hotkeys, &Settings::default(), recording, taken)
    }

    fn page_with(tab: Tab, settings: &Settings, recording: Option<usize>, taken: Taken) -> Vec<Piece> {
        let bench = Bench { recording, taken, ..bare_bench(UpdateStatus::Unknown) };

        page_on_bench(tab, settings, bench)
    }

    fn update_page(update: UpdateStatus) -> Vec<Piece> {
        about_page(update, About::default())
    }

    fn about_page(update: UpdateStatus, about: About) -> Vec<Piece> {
        page_on_bench(Tab::About, &Settings::default(), Bench { about, ..bare_bench(update) })
    }

    fn bare_bench(update: UpdateStatus) -> Bench {
        Bench {
            recording: None,
            taken: Taken::default(),
            update,
            about: About::default(),
        }
    }

    type Taken = [Option<String>; 4];

    struct Bench {
        recording: Option<usize>,
        taken: Taken,
        update: UpdateStatus,
        about: About,
    }

    fn page_on_bench(tab: Tab, settings: &Settings, bench: Bench) -> Vec<Piece> {
        let keycaps = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let hotkeys = [&["PrtSc"][..], &["Shift", "PrtSc"], &["Alt", "PrtSc"], &["Ctrl", "Shift", "G"]].map(keycaps);

        let state = PageState {
            tab,
            settings,
            starts_with_windows: true,
            folder: "C:\\Fotos",
            video_folder: "C:\\Videos",
            preview: "x.png",
            hotkeys: &hotkeys,
            recording: bench.recording,
            taken: bench.taken,
            update: bench.update,
            about: &bench.about,
            reader: &vec![PartStatus::Missing; READER_PARTS.len()],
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
                (Control::Switch(Switch::RemembersArea), true),
                (Control::Switch(Switch::ShowsLoupe), false),
                (Control::Switch(Switch::CapturesCursor), false),
                (Control::Switch(Switch::DetectsElements), true)
            ]
        );

        assert_eq!(card.height(), CAPTURE_ROWS * scale().px(ROW_HEIGHT));
    }

    #[test]
    fn the_capture_tab_opens_every_capture_from_a_card_of_its_own() {
        let page = page_of(Tab::Capturing, &Settings::default());
        let cards = areas_of(&page, &Look::Card);
        let button = page.iter().find(|piece| piece.control == Some(Control::AllCaptures)).unwrap();

        assert_eq!(button.look, Look::Button("Ver todas".into()));
        assert_eq!(cards.len(), 2);
        assert!(cards[1].top > cards[0].bottom);
        assert!(cards[1].contains(Point { x: button.area.left, y: button.area.top }));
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
        assert_eq!(
            switches(&page),
            [
                (Control::Startup, true),
                (Control::Switch(Switch::ShowsCopy), true),
                (Control::Switch(Switch::KeepsCopies), true),
                (Control::Switch(Switch::KeepsDrawings), true),
                (Control::Switch(Switch::Notifies), false)
            ]
        );
    }

    #[test]
    fn only_a_changed_field_shows_the_reset_right_after_its_title() {
        let page = page_of(Tab::Capturing, &Settings { detects_elements: false, ..Settings::default() });

        let resets: Vec<Control> =
            controls(&page).into_iter().filter(|control| matches!(control, Control::Reset(_))).collect();

        let reset = area_of(&page, Control::Reset(Field::Switch(Switch::DetectsElements))).unwrap();
        let title = last_area_of(&page, Look::Text(PORTUGUESE.detects_elements.into(), TextStyle::Title));
        let title_end = title.left + 10 * PORTUGUESE.detects_elements.chars().count() as i32;
        let pair = [Control::Reset(Field::Switch(Switch::DetectsElements)), Control::Switch(Switch::DetectsElements)];

        assert_eq!(resets, [Control::Reset(Field::Switch(Switch::DetectsElements))]);
        assert_eq!(reset.left - title_end, scale().px(RESET_GAP));
        assert_eq!(reset.top + reset.bottom, title.top + title.bottom);
        assert!(controls(&page).windows(2).any(|neighbors| neighbors == pair));
    }

    #[test]
    fn starting_with_windows_is_on_by_default_so_only_turning_it_off_shows_its_reset() {
        let hotkeys = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];

        let state = PageState {
            tab: Tab::General,
            settings: &Settings::default(),
            starts_with_windows: false,
            folder: "C:\\Fotos",
            video_folder: "C:\\Videos",
            preview: "x.png",
            hotkeys: &hotkeys,
            recording: None,
            taken: Taken::default(),
            update: UpdateStatus::Unknown,
            about: &About::default(),
            reader: &[],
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
            hotkeys: [DEFAULT_HOTKEYS[0], DEFAULT_HOTKEYS[0], DEFAULT_HOTKEYS[2], DEFAULT_HOTKEYS[3]],
            ..Settings::default()
        };

        let page = page_with(Tab::Hotkeys, &settings, None, Taken::default());
        let recording = page_with(Tab::Hotkeys, &settings, Some(1), Taken::default());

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
        assert_eq!(switches, [1, 4]);
        assert_eq!(dividers, [1, 3]);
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
                Control::Switch(Switch::ShowsCopy),
                Control::Switch(Switch::KeepsCopies),
                Control::Switch(Switch::KeepsDrawings),
                Control::Switch(Switch::Notifies),
            ]
        );
    }

    #[test]
    fn the_saving_tab_shows_the_folder_the_field_and_the_preview() {
        let page = page_of(Tab::Saving, &Settings { asks_where_to_save: false, ..Settings::default() });

        assert!(looks(&page).contains(&&Look::Text("C:\\Fotos".into(), TextStyle::Path)));
        assert!(looks(&page).contains(&&Look::Text("Fica assim: x.png".into(), TextStyle::Hint)));
        let reset = Control::Reset(Field::Switch(Switch::AsksWhereToSave));
        let place = [reset, Control::Switch(Switch::AsksWhereToSave), Control::Folder, Control::FileName];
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
    fn the_recording_tab_offers_quality_rate_format_encoder_smaller_copy_size_clicks_its_own_folder_and_sounds() {
        let page = page_of(Tab::Recording, &Settings::default());
        let qualities = VIDEO_QUALITIES.map(Control::VideoQuality);
        let rates = FRAME_RATES.map(Control::VideoRate);
        let formats = VIDEO_FORMATS.map(Control::VideoFormat);
        let encoders = VIDEO_ENCODERS.map(Control::VideoEncoder);
        let sounds = [Switch::HearsComputer, Switch::HearsMicrophone].map(Control::Switch);
        let rest = [Control::SmallerShare, Control::Switch(Switch::MarksClicks), Control::VideoFolder];
        let choices = qualities.into_iter().chain(rates).chain(formats).chain(encoders);
        let expected: Vec<Control> = choices.chain(rest).chain(sounds).collect();

        assert_eq!(controls(&page)[TABS.len()..], expected);
        assert!(looks(&page).contains(&&Look::Segment("Normal".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("30".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("MP4 H.264".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("Automático".into(), true)));
        assert!(looks(&page).contains(&&Look::Text("Cerca de 33 MB por minuto em Full HD".into(), TextStyle::Hint)));
        assert!(looks(&page).contains(&&Look::Text("C:\\Videos".into(), TextStyle::Path)));
        assert!(looks(&page).contains(&&Look::Slider(50, Slider::SmallerShare)));
        assert!(looks(&page).contains(&&Look::Segment("50%".into(), false)));
        assert!(!controls(&page).contains(&Control::Reset(Field::SmallerShare)));

        let changed = page_of(Tab::Recording, &Settings { smaller_share: 40, ..Settings::default() });
        assert!(controls(&changed).contains(&Control::Reset(Field::SmallerShare)));
    }

    #[test]
    fn a_changed_frame_rate_gets_a_reset_and_changes_the_size_of_a_minute() {
        let page = page_of(Tab::Recording, &Settings { video_rate: FrameRate::Sixty, ..Settings::default() });

        assert!(controls(&page).contains(&Control::Reset(Field::VideoRate)));
        assert!(looks(&page).contains(&&Look::Segment("60".into(), true)));
        assert!(looks(&page).contains(&&Look::Text("Cerca de 66 MB por minuto em Full HD".into(), TextStyle::Hint)));
    }

    #[test]
    fn a_changed_video_choice_gets_a_reset_and_its_new_size() {
        let settings = Settings { video_quality: VideoQuality::Sharp, ..Settings::default() };
        let page = page_of(Tab::Recording, &settings);

        assert!(controls(&page).contains(&Control::Reset(Field::VideoQuality)));
        assert!(!controls(&page).contains(&Control::Reset(Field::VideoFormat)));
        assert!(looks(&page).contains(&&Look::Text("Cerca de 70 MB por minuto em Full HD".into(), TextStyle::Hint)));
    }

    #[test]
    fn asking_where_to_save_is_the_default_and_veils_the_folder_taking_its_button_away() {
        let page = page_of(Tab::Saving, &Settings::default());
        let path = page.iter().find(|piece| piece.look == Look::Text("C:\\Fotos".into(), TextStyle::Path)).unwrap();
        let veil = areas_of(&page, &Look::Veil)[0];
        let asking = area_of(&page, Control::Switch(Switch::AsksWhereToSave)).unwrap();

        assert!(looks(&page).contains(&&Look::Switch(true)));
        assert_eq!(veil.intersection(asking), None);
        assert_eq!(controls(&page)[TABS.len()..][..2], [Control::Switch(Switch::AsksWhereToSave), Control::FileName]);
        assert_eq!(veil.intersection(path.area), Some(path.area));
        assert!(page.iter().position(|piece| piece.look == Look::Veil) > page.iter().position(|piece| piece == path));
    }

    fn last_area_of(pieces: &[Piece], look: Look) -> Rect {
        pieces.iter().rev().find(|piece| piece.look == look).unwrap().area
    }

    #[test]
    fn each_key_is_its_own_keycap_and_the_hotkey_being_recorded_asks_for_keys() {
        let page = hotkeys_page(Some(1), Taken::default());
        let keycaps = page.iter().filter(|piece| matches!(piece.look, Look::Key(_))).count();
        let alt = areas_of(&page, &Look::Key("Alt".into()))[0];
        let print_screen = last_area_of(&page, Look::Key("PrtSc".into()));

        assert_eq!(keycaps, 6 + KEYS_OF_THE_HINTS);
        assert!(looks(&page).contains(&&Look::Prompt("Aperte as teclas (Esc cancela)".into())));
        assert!(alt.right < print_screen.left && alt.top == print_screen.top);
        assert_eq!(controls(&page)[TABS.len()..], [0, 1, 2, 3].map(Control::ChangeHotkey));
    }

    #[test]
    fn every_drawing_tool_and_capture_key_is_listed_in_two_columns() {
        let page = hotkeys_page(None, Taken::default());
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
        assert!(is_beside(name("Medir distâncias"), key("Alt")));
        assert!(is_beside(name("Juntar capturas"), key("J")) && is_beside(name("Tirar uma faixa"), key("K")));
    }

    #[test]
    fn every_taken_hotkey_is_named_under_its_row_title() {
        let page = hotkeys_page(None, [None, None, Some("Ctrl + F9".into()), Some("Ctrl + F8".into())]);
        let warnings = page.iter().filter(|piece| matches!(piece.look, Look::Text(_, TextStyle::Warning))).count();

        assert_eq!(warnings, 2);

        for (index, warning) in [(2, "Ctrl + F9 já está em uso"), (3, "Ctrl + F8 já está em uso")] {
            let title = last_area_of(&page, Look::Text(PORTUGUESE.hotkeys[index].into(), TextStyle::Title));
            let warning = last_area_of(&page, Look::Text(warning.into(), TextStyle::Warning));

            assert!(title.bottom <= warning.top && title.left == warning.left);
        }
    }

    fn areas_of(pieces: &[Piece], look: &Look) -> Vec<Rect> {
        pieces.iter().filter(|piece| piece.look == *look).map(|piece| piece.area).collect()
    }

    #[test]
    fn the_saving_tab_offers_png_and_jpeg_and_veils_the_quality_while_png_is_chosen() {
        let page = page_of(Tab::Saving, &Settings::default());

        assert!(looks(&page).contains(&&Look::Segment("PNG".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("JPEG".into(), false)));
        assert!(looks(&page).contains(&&Look::Slider(DEFAULT_JPEG_QUALITY, Slider::JpegQuality)));
        assert!(looks(&page).contains(&&Look::Veil));

        assert_eq!(
            controls(&page)[TABS.len()..],
            [
                Control::Switch(Switch::AsksWhereToSave),
                Control::FileName,
                Control::AddToken(Token::Date),
                Control::AddToken(Token::Time),
                Control::Format(ImageFormat::Png),
                Control::Format(ImageFormat::Jpeg),
                Control::Switch(Switch::ShrinksZoomed),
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
                Control::Switch(Switch::ShrinksZoomed)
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
        let switch = area_of(&page, Control::Switch(Switch::ShowsLoupe)).unwrap();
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
            let knob =
                slider_knob(slider, value_at(slider, x, Slider::JpegQuality, scale()), Slider::JpegQuality, scale());

            (knob.left + knob.right) / 2
        };

        assert_eq!(value_at(slider, slider.left, Slider::JpegQuality, scale()), *JPEG_QUALITIES.start());
        assert_eq!(value_at(slider, slider.right, Slider::JpegQuality, scale()), *JPEG_QUALITIES.end());
        assert!((track.left..=track.right).all(|x| (knob_center(x) - x).abs() <= 1));
        assert_eq!(slider_knob(slider, *JPEG_QUALITIES.end(), Slider::JpegQuality, scale()).right, slider.right);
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
        let title = Look::Text(format!("capta {BUILD_NAME}"), TextStyle::Title);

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
        assert_eq!(controls(&both)[TABS.len() + 3..], [Control::ShowThisCopy, Control::UpdateOlderCopy]);
    }

    #[test]
    fn installing_by_itself_shows_only_while_capta_checks_for_updates() {
        let checking = page_of(Tab::About, &Settings::default());
        let not_checking = page_of(Tab::About, &Settings { checks_updates: false, ..Settings::default() });
        let install = Control::Switch(Switch::InstallsUpdates);
        let check = area_of(&checking, Control::Switch(Switch::ChecksUpdates)).unwrap();

        assert!(area_of(&checking, install).is_some_and(|area| area.top > check.bottom));
        assert_eq!(area_of(&not_checking, install), None);
    }

    #[test]
    fn an_older_copy_says_whether_it_updates_itself_and_one_with_no_version_is_from_before_0_9() {
        let hint = |about: &About| older_copy_label(about.older_copy.as_ref().unwrap(), &PORTUGUESE);
        let itself = "0.9.0 em D:\\capta.exe. Ela se atualiza sozinha ao abrir";

        assert_eq!(hint(&older(Some("0.9.0"), true)), itself);
        assert_eq!(hint(&older(None, false)), "Anterior à 0.9.0, em D:\\capta.exe");
    }
}
