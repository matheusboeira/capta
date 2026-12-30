use super::{
    page::{
        BUTTON_TEXT, CARD_PADDING, Control, GLYPH_SIZE, Glyph, HAIRLINE, HINT_HEIGHT, Look, Page, Piece, ROW_HEIGHT,
        RowButton, Rows, SMALL_KEY_TEXT, SMALL_TEXT, SideTab, TABS, TITLE_HEIGHT, TITLE_TEXT, TRAILING_GAP, Tab,
        TextStyle, Words,
    },
    ports::TextMeasure,
    tips::{name_and_key, tool_tip},
    update::{Installation, UpdateFailure},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    graphics_card::GraphicsCard,
    reader_parts::PartStatus,
    recent::moment_label,
    release::{BUILD_NAME, OlderCopy, UpdateStatus, Version},
    settings::{
        COLOR_FORMATS, ColorFormat, FRAME_RATES, Field, FrameRate, HOTKEY_COUNT, IMAGE_FORMATS, ImageFormat, Moment,
        Settings, Slider, Startup, Switch, TOKENS, VIDEO_ENCODERS, VIDEO_FORMATS, VIDEO_QUALITIES, VideoEncoder,
        VideoFormat, VideoQuality,
    },
    shapes::{Color, Stroke, Tool},
    texts::{PATH, PLACEHOLDER, Texts, VERSION, between},
};

pub(super) const CONTENT_TOP: i32 = 47;
pub(super) const GAP: i32 = 9;
pub(super) const GROUP_SPACE: i32 = 4;

const CLIENT: Size = Size { width: 728, height: 652 };
const SIDEBAR_WIDTH: i32 = 168;
const PADDING: i32 = 20;
const CONTENT_LEFT: i32 = SIDEBAR_WIDTH + PADDING;
const SIDE_TABS_TOP: i32 = 12;
const SIDE_TAB_INSET: i32 = 8;
const SIDE_TAB_HEIGHT: i32 = 36;
const SIDE_TAB_GAP: i32 = 2;
const HEADING_TOP: i32 = 16;
const HEADING_HEIGHT: i32 = 28;
const RECORDING_GAP: i32 = 7;
const RECORDING_ROW: i32 = 52;
const HOTKEYS_GAP: i32 = 5;
const HOTKEY_ROW: i32 = 40;
const HOTKEY_ROW_WITH_HINT: i32 = 48;
const PAUSE_ROW: usize = 4;
const HOTKEY_BUTTON_GAP: i32 = 12;
const NEWS_LINE: i32 = 20;
const NEWS_STEP: f32 = 28.6;
const NEWS_PADDING: i32 = 14;
const MARK_GAP: i32 = 12;
const SWATCH_SIZE: i32 = 10;
const SWATCH_GAP: i32 = 6;
const RESET_SIZE: i32 = 24;
const RESET_GAP: i32 = 4;
const KEY_HEIGHT: i32 = 27;
const KEY_PADDING: i32 = 9;
const KEY_GAP: i32 = 4;
const PROMPT_HEIGHT: i32 = 30;
const PROMPT_PADDING: i32 = 10;
const SMALL_KEY_HEIGHT: f32 = 21.5;
const SMALL_KEY_PADDING: i32 = 8;
const KEY_ROW_STEP: f32 = 25.5;
const KEY_CARD_PADDING: i32 = 8;
const KEY_COLUMN_GAP: i32 = 16;
const DRAWING_COLUMNS: usize = 4;
const CAPTURE_COLUMNS: usize = 2;
const EDITOR_COLUMNS: usize = 3;
const NOTE_GAP: i32 = 14;
const HOTKEYS_NOTE_HEIGHT: i32 = 17;
const COPY_KEY: &str = "Enter";
const APP_NAME: &str = "capta";
const LAST_AREA_KEY: &str = "U";
const FILE_NAME_HEIGHT: i32 = 109;
const FILE_TITLE_TOP: i32 = 12;
const FIELD_TOP: i32 = 40;
const FIELD_HEIGHT: i32 = 32;
const FIELD_GAP: i32 = 8;
const PREVIEW_TOP: i32 = 80;
const TOKEN_BUTTON_PADDING: i32 = 17;
const SLIDER: Size = Size { width: 164, height: 28 };
const SLIDER_KNOB: i32 = 14;
const SLIDER_TRACK_HEIGHT: i32 = 4;
const SLIDER_GAP: i32 = 7;
const SLIDER_VALUE: Size = Size { width: 44, height: 30 };
const FORMAT_LABELS: [&str; 2] = ["PNG", "JPEG"];
const COLOR_FORMAT_LABELS: [&str; 3] = ["HEX", "RGB", "HSL"];
const FRAME_RATE_LABELS: [&str; 3] = ["15", "30", "60"];
const VIDEO_FORMAT_LABELS: [&str; 3] = ["H.264", "H.265", "AV1"];
const FORMATS_FOR_ANY_CARD: usize = 2;
const FULL_HD: Size = Size { width: 1920, height: 1080 };
const DRAWING_TOOLS: [Tool; 12] = [
    Tool::Stroke(Stroke::Pen),
    Tool::Stroke(Stroke::Arrow),
    Tool::Stroke(Stroke::Line),
    Tool::Stroke(Stroke::Rectangle),
    Tool::Stroke(Stroke::Ellipse),
    Tool::Stroke(Stroke::Marker),
    Tool::Text,
    Tool::Badge,
    Tool::Stroke(Stroke::Magnifier),
    Tool::Stroke(Stroke::Pixelate),
    Tool::Stroke(Stroke::Blur),
    Tool::Stroke(Stroke::Spotlight),
];
const EXAMPLE_COLOR: Color = Color { red: 0xF9, green: 0x73, blue: 0x16 };

pub struct PageState<'a> {
    pub tab: Tab,
    pub settings: &'a Settings,
    pub startup: Startup,
    pub asking: Option<Switch>,
    pub kept_copies: usize,
    pub folder: &'a str,
    pub video_folder: &'a str,
    pub preview: &'a str,
    pub hotkeys: &'a [Vec<String>; HOTKEY_COUNT],
    pub recording: Option<usize>,
    pub wants_a_modifier: bool,
    pub taken: [Option<HotkeyWarning>; HOTKEY_COUNT],
    pub update: UpdateStatus,
    pub installation: Installation,
    pub about: &'a About,
    pub reader: &'a [PartStatus],
    pub card: Option<GraphicsCard>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyWarning {
    pub text: String,
    pub is_by_windows: bool,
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
        width: scale.px(CLIENT.width),
        height: scale.px(CLIENT.height),
    }
}

pub fn pieces(state: &PageState, texts: &Texts, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
    let shown = Settings { video_format: format_shown(state), ..state.settings.clone() };

    let mut page = Page {
        scale,
        measure,
        settings: &shown,
        left: scale.px(CONTENT_LEFT),
        width: scale.px(CLIENT.width - PADDING) - scale.px(CONTENT_LEFT),
        pieces: Vec::new(),
    };

    page.sidebar(state.tab, texts);
    page.heading(texts.tabs[state.tab as usize]);

    match state.tab {
        Tab::General => page.general(state, texts),
        Tab::Capturing => page.capturing(state, texts),
        Tab::Hotkeys => page.hotkeys(state, texts),
        Tab::Saving => page.saving(state, texts),
        Tab::Recording => page.recording(state, texts),
        Tab::Text => page.reader(scale.px(CONTENT_TOP + GAP), state.reader, &texts.reader),
        Tab::About => page.about(state, texts),
    }

    page.pieces
}

struct UpdateLine {
    hint: String,
    style: TextStyle,
    button: RowButton,
}

impl UpdateLine {
    fn new(hint: String, style: TextStyle, button: RowButton) -> UpdateLine {
        UpdateLine { hint, style, button }
    }

    fn of(state: &PageState, texts: &Texts) -> UpdateLine {
        match (state.installation, state.update) {
            (Installation::Downloading(version), _) => {
                UpdateLine::on_its_way(texts.installing, version, texts.installing_now)
            }
            (Installation::Waiting(version), _) => {
                UpdateLine::on_its_way(texts.update_waiting, version, texts.waiting_now)
            }
            (Installation::Failed(failure), UpdateStatus::Available(_)) => UpdateLine::failed(failure, texts),
            (_, UpdateStatus::Available(version)) => UpdateLine::available(version, texts),
            (_, UpdateStatus::Unreachable) => {
                let button = RowButton::new(texts.retry_check, Control::CheckUpdates);

                UpdateLine::new(texts.check_failed.into(), TextStyle::Warning, button)
            }
            (_, UpdateStatus::Checking) => {
                let button = RowButton { look: Look::Button(texts.checking.into()), control: None };

                UpdateLine::new(texts.checking_updates.into(), TextStyle::Hint, button)
            }
            (_, UpdateStatus::Unknown) => UpdateLine::at_rest(texts.not_checked.into(), texts),
            (_, UpdateStatus::Current) => UpdateLine::at_rest(checked_label(state.about, texts), texts),
        }
    }

    fn at_rest(hint: String, texts: &Texts) -> UpdateLine {
        let look = Look::GlyphButton(Glyph::Refresh, texts.check_now.into());

        UpdateLine::new(hint, TextStyle::Hint, RowButton { look, control: Some(Control::CheckUpdates) })
    }

    fn available(version: Version, texts: &Texts) -> UpdateLine {
        let [hint, label] =
            [texts.update_ready, texts.update_now].map(|text| text.replace(PLACEHOLDER, &version.to_string()));
        let look = Look::PrimaryButton(Glyph::Refresh, label);

        UpdateLine::new(hint, TextStyle::Hint, RowButton { look, control: Some(Control::InstallUpdate) })
    }

    fn on_its_way(hint: &str, version: Version, state: &str) -> UpdateLine {
        let button = RowButton { look: Look::Button(state.into()), control: None };

        UpdateLine::new(hint.replace(PLACEHOLDER, &version.to_string()), TextStyle::Progress, button)
    }

    fn failed(failure: UpdateFailure, texts: &Texts) -> UpdateLine {
        let button = RowButton::new(texts.retry_check, Control::InstallUpdate);

        UpdateLine::new(texts.install_failures[failure as usize].into(), TextStyle::Warning, button)
    }
}

fn checked_label(about: &About, texts: &Texts) -> String {
    let checked = about.last_check.unwrap_or(about.now);
    let sentence = [texts.checked_before, texts.checked_today][usize::from(checked.is_same_day(about.now))];

    sentence.replace(PLACEHOLDER, &moment_label(checked, about.now, texts))
}

fn offers_av1(state: &PageState) -> bool {
    let is_chosen = state.settings.video_format == VideoFormat::Av1;
    let can_record = state.card.map_or(is_chosen, |card| card.records_av1);

    can_record && state.settings.video_encoder == VideoEncoder::Automatic
}

fn format_shown(state: &PageState) -> VideoFormat {
    match state.settings.video_format {
        VideoFormat::Av1 if !offers_av1(state) => VideoFormat::default(),
        chosen => chosen,
    }
}

fn card_in_use(card: GraphicsCard, texts: &Texts) -> String {
    let named = |maker| texts.card_of.replace(PLACEHOLDER, maker);
    let card = card.maker.map_or(texts.some_card.into(), named);

    texts.video_encoder_card_hint.replace(PLACEHOLDER, &card)
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('\\').map_or(file, |(folder, _)| folder)
}

fn older_copy_label(copy: &OlderCopy, texts: &Texts) -> String {
    let place = match copy.version {
        Some(version) => texts.copy_at.replace(VERSION, &version.to_string()),
        None => texts.unversioned_copy_at.into(),
    };

    place.replace(PATH, &copy.path) + ["", texts.copy_updates_itself][usize::from(copy.updates_itself)]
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
        KeyHint::named(name_and_key(tip).0, tip)
    }

    fn named(name: &'static str, tip: &'static str) -> KeyHint {
        let key = name_and_key(tip).1;

        KeyHint {
            name,
            keys: key.into_iter().flat_map(|key| key.split('+')).collect(),
        }
    }
}

#[derive(Clone, Copy)]
struct Toggle<'a> {
    title: &'a str,
    hint: &'a str,
    switch: Switch,
    is_on: bool,
}

impl<'a> Toggle<'a> {
    fn new((title, hint): (&'a str, &'a str), switch: Switch, is_on: bool) -> Toggle<'a> {
        Toggle { title, hint, switch, is_on }
    }
}

struct Choice<'a> {
    title: &'a str,
    hint: &'a str,
    field: Field,
}

struct HotkeyRow<'a> {
    row: Rect,
    index: usize,
    name: &'a str,
    keycaps: &'a [String],
    is_recording: bool,
    note: Option<(&'a str, TextStyle)>,
    is_by_windows: bool,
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

    fn heading(&mut self, text: &str) {
        let area = Rect {
            left: self.left,
            top: self.px(HEADING_TOP),
            right: self.left + self.width,
            bottom: self.px(HEADING_TOP + HEADING_HEIGHT),
        };

        self.text(area, text, TextStyle::Heading);
    }

    pub(super) fn group(&mut self, top: i32, label: &str, heights: &[i32]) -> Rows {
        self.group_spaced(top, GAP, (label, heights))
    }

    fn group_spaced(&mut self, top: i32, gap: i32, (label, heights): (&str, &[i32])) -> Rows {
        let label = self.group_label(top, label);

        self.rows(label.bottom + self.px(gap), heights)
    }

    pub(super) fn after_a_space(&self, card: Rect, gap: i32) -> i32 {
        card.bottom + self.px(2 * gap + GROUP_SPACE)
    }

    fn toggles(&mut self, rows: &[Rect], toggles: &[Toggle]) {
        for (row, toggle) in rows.iter().zip(toggles) {
            self.toggle(*row, toggle);
        }
    }

    fn toggle(&mut self, row: Rect, toggle: &Toggle) {
        let words = Words::new(toggle.title, &[toggle.hint]);
        self.row_with_switch(row, &words, Control::Switch(toggle.switch), toggle.is_on);
    }

    fn reset_after_title(&mut self, row: Rect, title: &str, field: Field) {
        let line = self.title_line(row, 1);
        self.reset_after(line, line.left + self.width_of(title, TITLE_TEXT), field);
    }

    fn reset_after(&mut self, line: Rect, end: i32, field: Field) {
        if self.settings.is_default(field) {
            return;
        }

        let side = self.px(RESET_SIZE);

        let corner = Point {
            x: end + self.px(RESET_GAP),
            y: line.top + (line.height() - side) / 2,
        };

        self.add(Rect::sized(corner, Size { width: side, height: side }), Look::Reset, Some(Control::Reset(field)));
    }

    fn general(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let app = self.group(self.px(CONTENT_TOP + GAP), texts.app_group, &[ROW_HEIGHT; 2]);
        self.language_row(app.rows[0], texts);
        self.startup_row(app.rows[1], state.startup, texts);
        let after = self.group(self.after_a_space(app.card, GAP), texts.after_group, &[ROW_HEIGHT; 2]);

        let toggles = [
            Toggle::new((texts.shows_copy, texts.shows_copy_hint), Switch::ShowsCopy, settings.shows_copy),
            Toggle::new((texts.notifies, texts.notifies_hint), Switch::Notifies, settings.notifies),
        ];

        self.toggles(&after.rows, &toggles);
    }

    fn capturing(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let area = self.group(self.px(CONTENT_TOP + GAP), texts.area_group, &[ROW_HEIGHT; 5]);
        let on = Toggle::new;

        let toggles = [
            on((texts.remembers_area, texts.remembers_area_hint), Switch::RemembersArea, settings.remembers_area),
            on((texts.shows_loupe, texts.shows_loupe_hint), Switch::ShowsLoupe, settings.shows_loupe),
            on((texts.captures_cursor, texts.captures_cursor_hint), Switch::CapturesCursor, settings.captures_cursor),
            on(
                (texts.detects_elements, texts.detects_elements_hint),
                Switch::DetectsElements,
                settings.detects_elements,
            ),
            on((texts.shrinks_zoomed, texts.shrinks_zoomed_hint), Switch::ShrinksZoomed, settings.shrinks_zoomed),
        ];

        for (row, toggle) in area.rows.iter().zip(&toggles) {
            match toggle.switch {
                Switch::ShowsLoupe if toggle.is_on => self.loupe(*row, toggle, texts),
                _ => self.toggle(*row, toggle),
            }
        }

        self.recent_captures(area.card.bottom + self.px(GAP), state, texts);
    }

    fn recent_captures(&mut self, top: i32, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let recent = self.group(top, texts.recent_menu, &[ROW_HEIGHT; 3]);
        let words = Words::new(texts.latest_captures, &[texts.recent_hint]);
        self.row_with_button(recent.rows[0], &words, RowButton::new(texts.all_captures_menu, Control::AllCaptures));
        let copies =
            Toggle::new((texts.keeps_copies, texts.keeps_copies_hint), Switch::KeepsCopies, settings.keeps_copies);
        self.kept_row(recent.rows[1], &copies, state, texts);
        let hints = (texts.keeps_drawings, texts.keeps_drawings_hint);
        let drawings = Toggle::new(hints, Switch::KeepsDrawings, settings.keeps_drawings);
        self.kept_row(recent.rows[2], &drawings, state, texts);
    }

    fn kept_row(&mut self, row: Rect, toggle: &Toggle, state: &PageState, texts: &Texts) {
        if state.asking != Some(toggle.switch) {
            self.toggle(row, toggle);
            return;
        }

        let warning = match toggle.switch {
            Switch::KeepsCopies => texts.recycles_copies[usize::from(state.kept_copies != 1)],
            _ => texts.erases_drawings,
        };

        let warning = warning.replace(PLACEHOLDER, &state.kept_copies.to_string());
        let words = Words::new(toggle.title, &[&warning]).styled(TextStyle::Warning);
        let look = Look::SoftDangerButton(texts.turn_off_and_delete.into());
        self.row_with_button(row, &words, RowButton { look, control: Some(Control::Switch(toggle.switch)) });
    }

    fn loupe(&mut self, row: Rect, toggle: &Toggle, texts: &Texts) {
        let switch = self.switch_area(row);
        let before_switch = Rect {
            right: switch.left - self.px(TRAILING_GAP) + self.px(CARD_PADDING),
            ..row
        };
        let chosen = self.settings.color_format;
        let label = |format: ColorFormat| COLOR_FORMAT_LABELS[format as usize];
        let option = |format: ColorFormat| (Control::ColorFormat(format), label(format), format == chosen);
        let options = COLOR_FORMATS.map(option);
        self.words_beside(self.segments_area(before_switch, &options), row, &Words::new(toggle.title, &[""]));
        let example = texts.loupe_color.replace(PLACEHOLDER, &chosen.write(EXAMPLE_COLOR));
        let line = self.example_color(row, &example);
        self.reset_after(line, line.left + self.width_of(&example, SMALL_TEXT), Field::ColorFormat);
        self.segments(before_switch, &options);
        self.add(switch, Look::Switch(toggle.is_on), Some(Control::Switch(toggle.switch)));
    }

    fn example_color(&mut self, row: Rect, example: &str) -> Rect {
        let line = self.hint_line(row, 1, 0);
        let side = self.px(SWATCH_SIZE);
        let corner = Point { x: line.left, y: line.top + (line.height() - side) / 2 };
        self.add(Rect::sized(corner, Size { width: side, height: side }), Look::Swatch(EXAMPLE_COLOR), None);
        let text = Rect { left: corner.x + side + self.px(SWATCH_GAP), ..line };
        self.text(text, example, TextStyle::Hint);

        text
    }

    fn about(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let count = 2 + usize::from(settings.checks_updates);
        let updates = self.rows(self.px(CONTENT_TOP + GAP), &[ROW_HEIGHT; 3][..count]);
        self.version_row(updates.rows[0], state, texts);
        let checks = (texts.checks_updates, texts.checks_updates_hint);
        let installs = (texts.installs_updates, texts.installs_updates_hint);

        let toggles = [
            Toggle::new(checks, Switch::ChecksUpdates, settings.checks_updates),
            Toggle::new(installs, Switch::InstallsUpdates, settings.installs_updates),
        ];

        self.toggles(&updates.rows[1..], &toggles);
        let news = self.news(self.after_a_space(updates.card, GAP), texts);
        self.copies(self.after_a_space(news, GAP), state.about, texts);
    }

    fn version_row(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let line = UpdateLine::of(state, texts);
        let title = format!("{APP_NAME} {BUILD_NAME}");
        self.row_with_button(row, &Words::new(&title, &[&line.hint]).styled(line.style), line.button);
    }

    fn news(&mut self, top: i32, texts: &Texts) -> Rect {
        let title = texts.news_group.replace(PLACEHOLDER, &Version::of_this_build().to_string());
        let label = self.group_label(top, &title);
        let last = (texts.news.len() - 1) as f32 * NEWS_STEP;
        let height = self.scale.exact_px(last) as i32 + self.px(NEWS_LINE + 2 * NEWS_PADDING);
        let card = self.card(label.bottom + self.px(GAP), height);

        for (index, news) in texts.news.into_iter().enumerate() {
            let top = card.top + self.px(NEWS_PADDING) + self.scale.exact_px(index as f32 * NEWS_STEP) as i32;
            let line = self.inner_line(card, top, NEWS_LINE);
            let side = self.px(GLYPH_SIZE);
            let corner = Point { x: line.left, y: line.top + (line.height() - side) / 2 };
            let mark = Rect::sized(corner, Size { width: side, height: side });
            self.add(mark, Look::Mark(Glyph::Check), None);
            self.text(Rect { left: mark.right + self.px(MARK_GAP), ..line }, news, TextStyle::Title);
        }

        card
    }

    fn inner_line(&self, card: Rect, top: i32, height: i32) -> Rect {
        Rect {
            left: card.left + self.px(CARD_PADDING),
            top,
            right: card.right - self.px(CARD_PADDING),
            bottom: top + self.px(height),
        }
    }

    fn copies(&mut self, top: i32, about: &About, texts: &Texts) {
        let count = 1 + usize::from(about.older_copy.is_some());
        let card = self.group(top, texts.computer_group, &[ROW_HEIGHT; 2][..count]);

        let show = RowButton {
            look: Look::GlyphButton(Glyph::Folder, texts.show_in_folder.into()),
            control: Some(Control::ShowThisCopy),
        };

        let this = Words::new(texts.this_copy, &[folder_of(&about.this_copy)]).styled(TextStyle::Path);
        self.row_with_button(card.rows[0], &this, show);

        let Some(older) = &about.older_copy else {
            return;
        };

        let place = older_copy_label(older, texts);
        let words = Words::new(texts.older_copy, &[&place]).styled(TextStyle::Path);
        self.row_with_button(card.rows[1], &words, RowButton::new(texts.update_copy, Control::UpdateOlderCopy));
    }

    fn hotkeys(&mut self, state: &PageState, texts: &Texts) {
        let warning_on = |index: usize| match state.recording == Some(index) {
            true => state.wants_a_modifier.then_some(texts.letter_alone),
            false => state.taken[index].as_ref().map(|warning| warning.text.as_str()),
        };

        let notes: [Option<(&str, TextStyle)>; HOTKEY_COUNT] = std::array::from_fn(|index| {
            let hint = (index == PAUSE_ROW).then_some((texts.pause_hotkey_hint, TextStyle::Hint));

            warning_on(index).map(|warning| (warning, TextStyle::Warning)).or(hint)
        });

        let heights = notes.map(|note| [HOTKEY_ROW, HOTKEY_ROW_WITH_HINT][usize::from(note.is_some())]);
        let card = self.rows(self.px(CONTENT_TOP + HOTKEYS_GAP), &heights);

        for (index, row) in card.rows.iter().enumerate() {
            let hotkey = HotkeyRow {
                row: *row,
                index,
                name: texts.hotkeys[index],
                keycaps: &state.hotkeys[index],
                is_recording: state.recording == Some(index),
                note: notes[index],
                is_by_windows: state.taken[index].as_ref().is_some_and(|warning| warning.is_by_windows),
            };

            self.hotkey_row(&hotkey, texts);
        }

        self.key_lists(card.card.bottom + self.px(HOTKEYS_GAP), texts);
    }

    fn key_lists(&mut self, top: i32, texts: &Texts) {
        let gap = self.px(HOTKEYS_GAP);
        let note = Rect {
            bottom: top + self.px(HOTKEYS_NOTE_HEIGHT),
            ..self.full_width(top)
        };
        self.text(note, texts.hotkeys_note, TextStyle::Hint);
        let mut drawing: Vec<KeyHint> = DRAWING_TOOLS.map(|tool| KeyHint::of(tool_tip(tool, texts))).into();
        drawing.push(KeyHint::named(texts.select_key, texts.select));
        let label = self.group_label(note.bottom + gap, texts.drawing_keys_group);
        let card = self.key_hints(label.bottom + gap, DRAWING_COLUMNS, &drawing);

        let capturing = [
            KeyHint { name: name_and_key(texts.copy).0, keys: vec![COPY_KEY] },
            KeyHint::of(texts.save),
            KeyHint::of(texts.copy_text),
            KeyHint::of(texts.pin),
            KeyHint { name: texts.last_area, keys: vec![LAST_AREA_KEY] },
            KeyHint::of(texts.measure),
        ];

        let label = self.group_label(card.bottom + gap, texts.capture_keys_group);
        let card = self.key_hints(label.bottom + gap, CAPTURE_COLUMNS, &capturing);
        let tips = [texts.backdrop, texts.join.tool, texts.strip.tool];
        let editing: Vec<_> =
            texts.editor_keys.into_iter().zip(tips).map(|(name, tip)| KeyHint::named(name, tip)).collect();
        let label = self.noted_group_label(card.bottom + gap, texts.editor_keys_group, texts.editor_keys_hint);
        self.key_hints(label.bottom + gap, EDITOR_COLUMNS, &editing);
    }

    fn noted_group_label(&mut self, top: i32, label: &str, note: &str) -> Rect {
        let area = self.group_label(top, label);
        let left = area.left + self.width_of(label, BUTTON_TEXT) + self.px(NOTE_GAP);
        self.text(Rect { left, ..area }, note, TextStyle::Note);

        area
    }

    fn full_width(&self, top: i32) -> Rect {
        Rect {
            left: self.left,
            top,
            right: self.left + self.width,
            bottom: top,
        }
    }

    fn key_hints(&mut self, top: i32, columns: usize, hints: &[KeyHint]) -> Rect {
        let rows = hints.len().div_ceil(columns);
        let scale = self.scale;
        let row_top = |row: usize| scale.exact_px(row as f32 * KEY_ROW_STEP).round() as i32;
        let height = scale.exact_px(SMALL_KEY_HEIGHT).round() as i32;
        let (padding, gap) = (self.px(KEY_CARD_PADDING), self.px(KEY_COLUMN_GAP));
        let card = self.card(top, row_top(rows - 1) + height + 2 * padding);
        let inner = self.inner_line(card, card.top + padding, 0);
        let width = (inner.width() - (columns as i32 - 1) * gap) / columns as i32;

        for (index, hint) in hints.iter().enumerate() {
            let column = (index % columns) as i32;

            let corner = Point {
                x: inner.left + column * (width + gap),
                y: inner.top + row_top(index / columns),
            };

            self.key_hint(Rect::sized(corner, Size { width, height }), hint);
        }

        card
    }

    fn key_hint(&mut self, row: Rect, hint: &KeyHint) {
        let gap = self.px(KEY_GAP);
        let size = self.scale.exact_px(SMALL_KEY_TEXT).round() as i32;

        let left = hint.keys.iter().rev().fold(row.right + gap, |right, key| {
            let width = self.measure.measure(key, size).width + 2 * self.px(SMALL_KEY_PADDING);
            let area = Rect { left: right - gap - width, right: right - gap, ..row };
            self.add(area, Look::SmallKey((*key).into()), None);

            area.left
        });

        self.text(Rect { right: left - gap, ..row }, hint.name, TextStyle::KeyName);
    }

    fn hotkey_row(&mut self, hotkey: &HotkeyRow, texts: &Texts) {
        let trailing = match hotkey.is_recording {
            true => self.prompt(hotkey.row, texts),
            false => self.hotkey_keys(hotkey, texts),
        };

        let hints: Vec<&str> = hotkey.note.map(|(text, _)| text).into_iter().collect();
        let style = hotkey.note.map_or(TextStyle::Hint, |(_, style)| style);
        self.words_beside(trailing, hotkey.row, &Words::new(hotkey.name, &hints).styled(style));

        if !hotkey.is_recording {
            let name = self.title_line(hotkey.row, hints.len());
            let end = name.left + self.width_of(hotkey.name, TITLE_TEXT);
            self.reset_after(name, end, Field::Hotkey(hotkey.index));
        }
    }

    fn prompt(&mut self, row: Rect, texts: &Texts) -> Rect {
        let width = self.width_of(texts.press_keys, BUTTON_TEXT) + 2 * self.px(PROMPT_PADDING);
        let area = self.trailing(row, Size { width, height: self.px(PROMPT_HEIGHT) });
        self.add(area, Look::Prompt(texts.press_keys.into()), None);

        area
    }

    fn hotkey_keys(&mut self, hotkey: &HotkeyRow, texts: &Texts) -> Rect {
        let change = Control::ChangeHotkey(hotkey.index);

        let button = match hotkey.is_by_windows {
            true => RowButton::new(texts.open_in_windows, Control::FreePrintScreen),
            false => RowButton::new(texts.change_hotkey, change),
        };

        let area = self.button_area(hotkey.row, &button);
        self.button(area, button);
        let right = area.left - self.px(HOTKEY_BUTTON_GAP);
        let keys = Rect {
            left: self.keycaps(hotkey.row, right, hotkey.keycaps, texts),
            right,
            ..area
        };

        if hotkey.is_by_windows {
            self.add(keys, Look::PressArea, Some(change));
        }

        keys
    }

    fn keycaps(&mut self, row: Rect, right: i32, keys: &[String], texts: &Texts) -> i32 {
        if keys.is_empty() {
            let left = right - self.width_of(texts.no_hotkey, SMALL_TEXT);
            self.text(Rect { left, right, ..row }, texts.no_hotkey, TextStyle::Hint);

            return left;
        }

        let gap = self.px(KEY_GAP);
        let height = self.px(KEY_HEIGHT);

        keys.iter().rev().fold(right + gap, |right, key| {
            let width = self.width_of(key, SMALL_TEXT) + 2 * self.px(KEY_PADDING);
            let corner = Point {
                x: right - gap - width,
                y: row.top + (row.height() - height) / 2,
            };
            self.add(Rect::sized(corner, Size { width, height }), Look::Key(key.clone()), None);

            corner.x
        })
    }

    fn saving(&mut self, state: &PageState, texts: &Texts) {
        let place = self.group(self.px(CONTENT_TOP + GAP), texts.where_group, &[ROW_HEIGHT; 2]);
        let asks = (texts.asks_where_to_save, texts.asks_where_to_save_hint);
        self.toggle(place.rows[0], &Toggle::new(asks, Switch::AsksWhereToSave, state.settings.asks_where_to_save));
        self.folder(place.rows[1], state, texts);
        let top = self.after_a_space(place.card, GAP);
        let file = self.group(top, texts.file_group, &[FILE_NAME_HEIGHT, ROW_HEIGHT, ROW_HEIGHT]);
        self.file_name(file.rows[0], state, texts);
        let choice = Choice {
            title: texts.image_format,
            hint: texts.image_format_hint,
            field: Field::Format,
        };
        let chosen = state.settings.format;
        let option = |format: ImageFormat| (Control::Format(format), FORMAT_LABELS[format as usize], format == chosen);
        self.choice(file.rows[1], &choice, &IMAGE_FORMATS.map(option));
        self.jpeg_quality(file.rows[2], state, texts);
    }

    fn choice(&mut self, row: Rect, choice: &Choice, options: &[(Control, &str, bool)]) {
        self.words_beside(self.segments_area(row, options), row, &Words::new(choice.title, &[choice.hint]));
        self.reset_after_title(row, choice.title, choice.field);
        self.segments(row, options);
    }

    fn folder(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        if !state.settings.asks_where_to_save {
            let words = Words::new(texts.folder, &[state.folder]).styled(TextStyle::Path);
            self.folder_row(row, &words, (Field::Folder, Control::Folder), texts);
            return;
        }

        let button = RowButton {
            look: Look::Button(texts.change_folder.into()),
            control: None,
        };
        self.row_with_button(row, &Words::new(texts.folder, &[texts.folder_when_asking]).dimmed(), button);
    }

    fn folder_row(&mut self, row: Rect, words: &Words, (field, change): (Field, Control), texts: &Texts) {
        self.row_with_button(row, words, RowButton::new(texts.change_folder, change));
        self.reset_after_title(row, words.title.0, field);
    }

    fn recording(&mut self, state: &PageState, texts: &Texts) {
        let settings = state.settings;
        let top = self.px(CONTENT_TOP + RECORDING_GAP);
        let video = self.group_spaced(top, RECORDING_GAP, (texts.video_group, &[RECORDING_ROW; 5]));
        self.video_choices([video.rows[0], video.rows[1]], texts);
        let computer = (texts.hears_computer, texts.hears_computer_hint);
        let microphone = (texts.hears_microphone, texts.hears_microphone_hint);

        let toggles = [
            Toggle::new((texts.marks_clicks, texts.marks_clicks_hint), Switch::MarksClicks, settings.marks_clicks),
            Toggle::new(computer, Switch::HearsComputer, settings.hears_computer),
            Toggle::new(microphone, Switch::HearsMicrophone, settings.hears_microphone),
        ];

        self.toggles(&video.rows[2..], &toggles);
        let top = self.after_a_space(video.card, RECORDING_GAP);
        let file = self.group_spaced(top, RECORDING_GAP, (texts.file_group, &[RECORDING_ROW; 4]));
        self.smaller_share(file.rows[0], settings.smaller_share, texts);
        let words = Words::new(texts.video_folder, &[state.video_folder]).styled(TextStyle::Path);
        self.folder_row(file.rows[1], &words, (Field::VideoFolder, Control::VideoFolder), texts);
        self.video_format(file.rows[2], offers_av1(state), texts);
        self.video_encoder(file.rows[3], state.card, texts);
    }

    fn video_choices(&mut self, [quality, rate]: [Rect; 2], texts: &Texts) {
        let settings = self.settings;

        let choice = Choice {
            title: texts.video_quality,
            hint: &between(texts.video_quality_hint, settings.megabytes_a_minute(FULL_HD)),
            field: Field::VideoQuality,
        };

        let chosen = settings.video_quality;
        let label = |quality: VideoQuality| texts.video_qualities[quality as usize];
        let option = |quality: VideoQuality| (Control::VideoQuality(quality), label(quality), quality == chosen);
        self.choice(quality, &choice, &VIDEO_QUALITIES.map(option));
        let choice = Choice {
            title: texts.video_rate,
            hint: texts.video_rate_hint,
            field: Field::VideoRate,
        };
        let chosen = settings.video_rate;
        let option = |rate: FrameRate| (Control::VideoRate(rate), FRAME_RATE_LABELS[rate as usize], rate == chosen);
        self.choice(rate, &choice, &FRAME_RATES.map(option));
    }

    fn video_format(&mut self, row: Rect, offers_av1: bool, texts: &Texts) {
        let (formats, hint) = match offers_av1 {
            true => (&VIDEO_FORMATS[..], texts.video_format_av1_hint),
            false => (&VIDEO_FORMATS[..FORMATS_FOR_ANY_CARD], texts.video_format_hint),
        };

        let choice = Choice { title: texts.video_format, hint, field: Field::VideoFormat };

        let chosen = self.settings.video_format;
        let label = |format: VideoFormat| VIDEO_FORMAT_LABELS[format as usize];
        let option = |format: VideoFormat| (Control::VideoFormat(format), label(format), format == chosen);
        let options: Vec<_> = formats.iter().copied().map(option).collect();
        self.choice(row, &choice, &options);
    }

    fn video_encoder(&mut self, row: Rect, card: Option<GraphicsCard>, texts: &Texts) {
        let chosen = self.settings.video_encoder;
        let card = card.filter(|_| chosen == VideoEncoder::Automatic);

        let choice = Choice {
            title: texts.video_encoder,
            hint: &card.map_or(texts.video_encoder_hint.into(), |card| card_in_use(card, texts)),
            field: Field::VideoEncoder,
        };

        let label = |encoder: VideoEncoder| texts.video_encoders[encoder as usize];
        let option = |encoder: VideoEncoder| (Control::VideoEncoder(encoder), label(encoder), encoder == chosen);
        self.choice(row, &choice, &VIDEO_ENCODERS.map(option));
    }

    fn file_name(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let title = self.inner_line(row, row.top + self.px(FILE_TITLE_TOP), TITLE_HEIGHT);
        self.text(title, texts.file_name, TextStyle::Title);
        self.reset_after(title, title.left + self.width_of(texts.file_name, TITLE_TEXT), Field::FileName);
        let line = self.inner_line(row, row.top + self.px(FIELD_TOP), FIELD_HEIGHT);
        let labels = TOKENS.map(|token| texts.adds_tokens[token as usize]);
        let padding = 2 * self.px(TOKEN_BUTTON_PADDING);
        let widths = labels.map(|label| self.width_of(label, BUTTON_TEXT) + padding + self.px(FIELD_GAP));
        let field = Rect { right: line.right - widths.iter().sum::<i32>(), ..line };
        self.add(field, Look::Field, Some(Control::FileName));
        let mut left = field.right;

        for ((token, label), width) in TOKENS.into_iter().zip(labels).zip(widths) {
            let button = Rect { left: left + self.px(FIELD_GAP), right: left + width, ..line };
            self.add(button, Look::Button(label.into()), Some(Control::AddToken(token)));
            left = button.right;
        }

        let preview = self.inner_line(row, row.top + self.px(PREVIEW_TOP), HINT_HEIGHT + HAIRLINE);
        self.text(preview, &texts.preview.replace(PLACEHOLDER, state.preview), TextStyle::Hint);
    }

    fn jpeg_quality(&mut self, row: Rect, state: &PageState, texts: &Texts) {
        let words = Words::new(texts.jpeg_quality, &[texts.jpeg_quality_hint]);
        let quality = state.settings.jpeg_quality;
        let look = Look::Slider(quality, Slider::JpegQuality);

        if state.settings.format == ImageFormat::Jpeg {
            self.reset_after_title(row, texts.jpeg_quality, Field::JpegQuality);
            self.slider_row(row, &words, (look, Some(Control::JpegQuality)), quality.to_string());
            return;
        }

        let slider = self.slider_row(row, &words.dimmed(), (look, None), quality.to_string());
        self.veil(slider);
    }

    fn smaller_share(&mut self, row: Rect, share: u8, texts: &Texts) {
        let words = Words::new(texts.smaller_share, &[texts.smaller_share_hint]);
        let slider = (Look::Slider(share, Slider::SmallerShare), Some(Control::SmallerShare));
        self.reset_after_title(row, texts.smaller_share, Field::SmallerShare);
        self.slider_row(row, &words, slider, format!("{share}%"));
    }

    fn slider_row(&mut self, row: Rect, words: &Words, slider: (Look, Option<Control>), value: String) -> Rect {
        let well = self.trailing(row, self.size(SLIDER_VALUE.width, SLIDER_VALUE.height));
        let size = self.size(SLIDER.width, SLIDER.height);

        let corner = Point {
            x: well.left - self.px(SLIDER_GAP) - size.width,
            y: row.top + (row.height() - size.height) / 2,
        };

        let track = Rect::sized(corner, size);
        self.words_beside(track, row, words);
        self.add(track, slider.0, slider.1);
        self.add(well, Look::Well, None);
        self.add(well, Look::Segment(value, false), None);

        Rect { left: track.left, ..well }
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
    const BOTTOM_PADDING: i32 = 16;
    const NEWS_VERSION: &str = "0.16.2";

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
        Bench { update, ..Bench::default() }
    }

    type Taken = [Option<HotkeyWarning>; HOTKEY_COUNT];

    #[derive(Default)]
    struct Bench {
        recording: Option<usize>,
        wants_a_modifier: bool,
        taken: Taken,
        update: UpdateStatus,
        installation: Installation,
        about: About,
        startup: Startup,
        asking: Option<Switch>,
        kept_copies: usize,
        card: Option<GraphicsCard>,
    }

    fn page_on_bench(tab: Tab, settings: &Settings, bench: Bench) -> Vec<Piece> {
        let keycaps = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let captures = [&["PrtSc"][..], &["Shift", "PrtSc"], &["Alt", "PrtSc"]];
        let [area, screen, window] = captures.map(keycaps);
        let [record, pause] = [["Ctrl", "Shift", "G"], ["Ctrl", "Alt", "G"]].map(|names| keycaps(&names));
        let hotkeys = [area, screen, window, record, pause];

        pieces(&state_on(tab, settings, &hotkeys, &bench), &PORTUGUESE, scale(), &TenPixelsPerCharacter)
    }

    fn state_on<'a>(
        tab: Tab,
        settings: &'a Settings,
        hotkeys: &'a [Vec<String>; HOTKEY_COUNT],
        bench: &'a Bench,
    ) -> PageState<'a> {
        PageState {
            tab,
            settings,
            startup: bench.startup,
            asking: bench.asking,
            kept_copies: bench.kept_copies,
            folder: "C:\\Fotos",
            video_folder: "C:\\Videos",
            preview: "x.png",
            hotkeys,
            recording: bench.recording,
            wants_a_modifier: bench.wants_a_modifier,
            taken: bench.taken.clone(),
            update: bench.update,
            installation: bench.installation,
            about: &bench.about,
            reader: &[PartStatus::Missing; READER_PARTS.len()],
            card: bench.card,
        }
    }

    fn looks(pieces: &[Piece]) -> Vec<&Look> {
        pieces.iter().map(|piece| &piece.look).collect()
    }

    #[test]
    fn the_capture_tab_turns_on_and_off_what_happens_while_capturing_and_what_is_kept() {
        let page = page_of(Tab::Capturing, &Settings { remembers_area: true, ..Settings::default() });

        assert_eq!(
            switches(&page),
            [
                (Control::Switch(Switch::RemembersArea), true),
                (Control::Switch(Switch::ShowsLoupe), false),
                (Control::Switch(Switch::CapturesCursor), false),
                (Control::Switch(Switch::DetectsElements), true),
                (Control::Switch(Switch::ShrinksZoomed), false),
                (Control::Switch(Switch::KeepsCopies), true),
                (Control::Switch(Switch::KeepsDrawings), true)
            ]
        );
    }

    #[test]
    fn turning_off_the_copies_says_how_many_go_to_the_recycle_bin_beside_the_button_that_confirms_it() {
        let asking = |kept_copies: usize| {
            let asking = Some(Switch::KeepsCopies);
            page_on_bench(Tab::Capturing, &Settings::default(), Bench { asking, kept_copies, ..Bench::default() })
        };
        let page = asking(23);
        let warning = |text: &str| Look::Text(text.into(), TextStyle::Warning);
        let button = page.iter().find(|piece| piece.control == Some(Control::Switch(Switch::KeepsCopies))).unwrap();

        assert!(looks(&page).contains(&&warning("Desligar manda as 23 cópias guardadas para a Lixeira")));
        assert!(looks(&asking(1)).contains(&&warning("Desligar manda a cópia guardada para a Lixeira")));
        assert_eq!(button.look, Look::SoftDangerButton("Desligar e apagar".into()));
        assert!(switches(&page).contains(&(Control::Switch(Switch::KeepsDrawings), true)));
    }

    #[test]
    fn turning_off_the_drawings_says_they_are_erased_for_good() {
        let bench = Bench { asking: Some(Switch::KeepsDrawings), ..Bench::default() };
        let page = page_on_bench(Tab::Capturing, &Settings::default(), bench);
        let warning = Look::Text(PORTUGUESE.erases_drawings.into(), TextStyle::Warning);

        assert!(PORTUGUESE.erases_drawings.contains("de vez"));
        assert!(looks(&page).contains(&&warning));
        assert_eq!(page.iter().filter(|piece| matches!(piece.look, Look::SoftDangerButton(_))).count(), 1);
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
        let page = page_on_bench(Tab::General, &settings, Bench { startup: Startup::On, ..Bench::default() });

        assert!(looks(&page).contains(&&Look::Segment("English".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("Português".into(), false)));
        assert_eq!(
            switches(&page),
            [
                (Control::Startup, true),
                (Control::Switch(Switch::ShowsCopy), true),
                (Control::Switch(Switch::Notifies), false)
            ]
        );
    }

    #[test]
    fn only_a_changed_field_shows_the_reset_right_after_its_title_and_no_switch_has_one() {
        let settings = Settings {
            video_rate: FrameRate::Sixty,
            hears_microphone: true,
            ..Settings::default()
        };
        let page = page_of(Tab::Recording, &settings);

        let resets: Vec<Control> =
            controls(&page).into_iter().filter(|control| matches!(control, Control::Reset(_))).collect();

        let reset = area_of(&page, Control::Reset(Field::VideoRate)).unwrap();
        let title = last_area_of(&page, Look::Text(PORTUGUESE.video_rate.into(), TextStyle::Title));
        let title_end = title.left + 10 * PORTUGUESE.video_rate.chars().count() as i32;

        assert_eq!(resets, [Control::Reset(Field::VideoRate)]);
        assert_eq!(reset.left - title_end, scale().px(RESET_GAP));
        assert_eq!(reset.top + reset.bottom, title.top + title.bottom);
    }

    #[test]
    fn a_startup_turned_off_in_windows_sends_there_instead_of_showing_a_switch() {
        let page_when =
            |startup| page_on_bench(Tab::General, &Settings::default(), Bench { startup, ..Bench::default() });
        let blocked = page_when(Startup::TurnedOffByWindows);
        let button = blocked.iter().find(|piece| piece.control == Some(Control::OpenStartupSetting)).unwrap();
        let warning = Look::Text("Desligado nas configurações do Windows".into(), TextStyle::Warning);

        assert_eq!(button.look, Look::Button("Abrir no Windows".into()));
        assert!(looks(&blocked).contains(&&warning) && area_of(&blocked, Control::Startup).is_none());
        assert!(switches(&page_when(Startup::Off)).contains(&(Control::Startup, false)));
    }

    #[test]
    fn the_file_name_reset_follows_its_title_and_a_folder_out_of_use_has_none() {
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
    fn the_hotkey_that_pauses_says_it_works_only_while_recording_unless_it_is_taken() {
        let hint = Look::Text(PORTUGUESE.pause_hotkey_hint.into(), TextStyle::Hint);
        let warning = HotkeyWarning { text: "Ctrl + Alt + G em uso".into(), is_by_windows: false };
        let resting = hotkeys_page(None, Taken::default());
        let taken = hotkeys_page(None, [None, None, None, None, Some(warning)]);
        let title = last_area_of(&resting, Look::Text(PORTUGUESE.hotkeys[PAUSE_ROW].into(), TextStyle::Title));

        assert!(title.bottom <= last_area_of(&resting, hint.clone()).top + 1);
        assert!(areas_of(&taken, &hint).is_empty());
    }

    #[test]
    fn a_changed_hotkey_shows_its_reset_unless_it_is_being_recorded() {
        let settings = Settings {
            hotkeys: [0, 0, 2, 3, 4].map(|index| DEFAULT_HOTKEYS[index]),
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
        assert_eq!(switches, [1, 2]);
        assert_eq!(dividers, [1, 1]);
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
                Control::Switch(Switch::Notifies),
            ]
        );
    }

    #[test]
    fn the_saving_tab_shows_the_folder_the_field_and_the_preview() {
        let page = page_of(Tab::Saving, &Settings { asks_where_to_save: false, ..Settings::default() });

        assert!(looks(&page).contains(&&Look::Text("C:\\Fotos".into(), TextStyle::Path)));
        assert!(
            looks(&page)
                .contains(&&Look::Text("Fica assim: x.png. Vale também para os vídeos".into(), TextStyle::Hint))
        );
        let place = [Control::Switch(Switch::AsksWhereToSave), Control::Folder, Control::FileName];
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
    fn the_recording_tab_offers_the_picture_and_the_sounds_first_and_the_file_after() {
        let page = page_of(Tab::Recording, &Settings::default());
        let qualities = VIDEO_QUALITIES.map(Control::VideoQuality);
        let rates = FRAME_RATES.map(Control::VideoRate);
        let formats = [VideoFormat::H264, VideoFormat::H265].map(Control::VideoFormat);
        let encoders = VIDEO_ENCODERS.map(Control::VideoEncoder);
        let sounds = [Switch::HearsComputer, Switch::HearsMicrophone].map(Control::Switch);
        let video = qualities.into_iter().chain(rates).chain([Control::Switch(Switch::MarksClicks)]).chain(sounds);
        let file = [Control::SmallerShare, Control::VideoFolder].into_iter().chain(formats).chain(encoders);
        let expected: Vec<Control> = video.chain(file).collect();

        assert_eq!(controls(&page)[TABS.len()..], expected);
        assert!(looks(&page).contains(&&Look::Segment("Normal".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("30".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("H.264".into(), true)));
        assert!(looks(&page).contains(&&Look::Segment("Automático".into(), true)));
        assert!(looks(&page).contains(&&Look::Text("De 5 a 23 MB por minuto em Full HD".into(), TextStyle::Hint)));
        assert!(looks(&page).contains(&&Look::Text("C:\\Videos".into(), TextStyle::Path)));
        assert!(looks(&page).contains(&&Look::Slider(50, Slider::SmallerShare)));
        assert!(looks(&page).contains(&&Look::Segment("50%".into(), false)));
        assert!(!controls(&page).contains(&Control::Reset(Field::SmallerShare)));

        let changed = page_of(Tab::Recording, &Settings { smaller_share: 40, ..Settings::default() });
        assert!(controls(&changed).contains(&Control::Reset(Field::SmallerShare)));
    }

    #[test]
    fn the_encoder_says_which_card_it_uses_only_when_it_may_use_one() {
        let hint = |video_encoder, card| {
            let settings = Settings { video_encoder, ..Settings::default() };
            let page = page_on_bench(Tab::Recording, &settings, Bench { card, ..Bench::default() });

            let mut hints = looks(&page).into_iter().filter_map(|look| match look {
                Look::Text(text, TextStyle::Hint) => Some(text.clone()),
                _ => None,
            });

            hints.next_back().unwrap()
        };

        let [nvidia, unknown] = [Some("NVIDIA"), None].map(|maker| Some(GraphicsCard { maker, records_av1: false }));

        assert_eq!(hint(VideoEncoder::Automatic, nvidia), "Usando a placa NVIDIA. Se der defeito, troque");
        assert_eq!(hint(VideoEncoder::Automatic, unknown), "Usando a placa de vídeo. Se der defeito, troque");
        assert_eq!(hint(VideoEncoder::Automatic, None), PORTUGUESE.video_encoder_hint);
        assert_eq!(hint(VideoEncoder::Processor, nvidia), PORTUGUESE.video_encoder_hint);
    }

    #[test]
    fn av1_is_offered_only_when_the_card_records_it_and_may_be_used() {
        let page = |video_encoder, card| {
            let settings = Settings {
                video_format: VideoFormat::Av1,
                video_encoder,
                ..Settings::default()
            };

            page_on_bench(Tab::Recording, &settings, Bench { card, ..Bench::default() })
        };

        let [with_av1, without] =
            [true, false].map(|records_av1| Some(GraphicsCard { maker: Some("NVIDIA"), records_av1 }));
        let offered = [page(VideoEncoder::Automatic, with_av1), page(VideoEncoder::Automatic, None)];
        let hidden = [page(VideoEncoder::Automatic, without), page(VideoEncoder::Processor, with_av1)];

        for page in offered {
            assert!(looks(&page).contains(&&Look::Segment("AV1".into(), true)));
            assert!(looks(&page).contains(&&Look::Text(PORTUGUESE.video_format_av1_hint.into(), TextStyle::Hint)));
            assert!(looks(&page).contains(&&Look::Text("De 4 a 8 MB por minuto em Full HD".into(), TextStyle::Hint)));
        }

        for page in hidden {
            assert!(!controls(&page).contains(&Control::VideoFormat(VideoFormat::Av1)));
            assert!(looks(&page).contains(&&Look::Segment("H.264".into(), true)));
            assert!(looks(&page).contains(&&Look::Text(PORTUGUESE.video_format_hint.into(), TextStyle::Hint)));
            assert!(looks(&page).contains(&&Look::Text("De 5 a 23 MB por minuto em Full HD".into(), TextStyle::Hint)));
        }
    }

    #[test]
    fn a_changed_frame_rate_gets_a_reset_and_changes_the_size_of_a_minute() {
        let page = page_of(Tab::Recording, &Settings { video_rate: FrameRate::Sixty, ..Settings::default() });

        assert!(controls(&page).contains(&Control::Reset(Field::VideoRate)));
        assert!(looks(&page).contains(&&Look::Segment("60".into(), true)));
        assert!(looks(&page).contains(&&Look::Text("De 5 a 34 MB por minuto em Full HD".into(), TextStyle::Hint)));
    }

    #[test]
    fn a_changed_video_choice_gets_a_reset_and_its_new_size() {
        let settings = Settings { video_quality: VideoQuality::Sharp, ..Settings::default() };
        let page = page_of(Tab::Recording, &settings);

        assert!(controls(&page).contains(&Control::Reset(Field::VideoQuality)));
        assert!(!controls(&page).contains(&Control::Reset(Field::VideoFormat)));
        assert!(looks(&page).contains(&&Look::Text("De 5 a 40 MB por minuto em Full HD".into(), TextStyle::Hint)));
    }

    #[test]
    fn asking_where_to_save_is_the_default_and_says_so_in_the_place_of_the_folder() {
        let page = page_of(Tab::Saving, &Settings::default());
        let button = last_area_of(&page, Look::Button("Alterar…".into()));
        let veils = areas_of(&page, &Look::Veil);

        assert!(looks(&page).contains(&&Look::Text("Pasta das capturas".into(), TextStyle::Dimmed)));
        assert!(looks(&page).contains(&&Look::Text("Você escolhe a pasta a cada captura".into(), TextStyle::Hint)));
        assert!(!looks(&page).contains(&&Look::Text("C:\\Fotos".into(), TextStyle::Path)));
        assert!(veils.iter().any(|veil| veil.intersection(button) == Some(button)));
        assert_eq!(controls(&page)[TABS.len()..][..2], [Control::Switch(Switch::AsksWhereToSave), Control::FileName]);
    }

    fn last_area_of(pieces: &[Piece], look: Look) -> Rect {
        pieces.iter().rev().find(|piece| piece.look == look).unwrap().area
    }

    #[test]
    fn each_key_is_its_own_keycap_and_the_hotkey_being_recorded_asks_for_keys_with_no_button() {
        let page = hotkeys_page(Some(1), Taken::default());
        let keycaps = page.iter().filter(|piece| matches!(piece.look, Look::Key(_))).count();
        let alt = areas_of(&page, &Look::Key("Alt".into()))[0];
        let print_screen = last_area_of(&page, Look::Key("PrtSc".into()));

        assert_eq!(keycaps, 9);
        assert!(looks(&page).contains(&&Look::Prompt("Aperte as teclas (Esc cancela)".into())));
        assert!(alt.right < print_screen.left && alt.top == print_screen.top);
        assert_eq!(controls(&page)[TABS.len()..], [0, 2, 3, 4].map(Control::ChangeHotkey));
    }

    #[test]
    fn a_letter_pressed_alone_is_answered_under_the_row_being_recorded() {
        let bench = Bench {
            recording: Some(1),
            wants_a_modifier: true,
            ..Bench::default()
        };
        let page = page_on_bench(Tab::Hotkeys, &Settings::default(), bench);
        let warning = last_area_of(&page, Look::Text("Use Ctrl ou Alt junto com a letra".into(), TextStyle::Warning));
        let title = last_area_of(&page, Look::Text(PORTUGUESE.hotkeys[1].into(), TextStyle::Title));

        assert!(title.bottom <= warning.top + 1 && title.left == warning.left);
    }

    #[test]
    fn print_screen_held_by_windows_offers_its_setting_and_the_keys_still_change() {
        let warning = HotkeyWarning {
            text: PORTUGUESE.taken_by_windows.into(),
            is_by_windows: true,
        };
        let page = hotkeys_page(None, [Some(warning), None, None, None, None]);
        let button = page.iter().find(|piece| piece.control == Some(Control::FreePrintScreen)).unwrap();
        let change = area_of(&page, Control::ChangeHotkey(0)).unwrap();

        assert_eq!(button.look, Look::Button("Abrir no Windows".into()));
        assert!(change.right < button.area.left);
        assert_eq!(
            control_at(&page, areas_of(&page, &Look::Key("PrtSc".into()))[0].center()),
            Some(Control::ChangeHotkey(0))
        );
    }

    #[test]
    fn a_row_with_no_hotkey_says_so_where_its_keys_would_be() {
        let mut hotkeys: [Vec<String>; HOTKEY_COUNT] = Default::default();
        hotkeys[1] = vec!["PrtSc".into()];
        let settings = Settings::default();
        let bench = Bench::default();
        let state = state_on(Tab::Hotkeys, &settings, &hotkeys, &bench);
        let page = pieces(&state, &PORTUGUESE, scale(), &TenPixelsPerCharacter);
        let change = area_of(&page, Control::ChangeHotkey(0)).unwrap();
        let empty = areas_of(&page, &Look::Text("Sem atalho".into(), TextStyle::Hint));

        assert_eq!(empty.len(), 4);
        assert!(empty[0].right < change.left && empty[0].top < change.top);
    }

    #[test]
    fn every_drawing_tool_and_key_of_a_capture_and_of_the_editor_is_listed() {
        let page = hotkeys_page(None, Taken::default());
        let cards = areas_of(&page, &Look::Card);
        let name = |text: &str| last_area_of(&page, Look::Text(text.into(), TextStyle::KeyName));
        let key = |text: &str| last_area_of(&page, Look::SmallKey(text.into()));
        let is_beside = |name: Rect, key: Rect| name.right < key.left && name.top == key.top;
        let (pen, arrow, line, ellipse) = (name("Caneta"), name("Seta"), name("Linha"), name("Elipse"));
        let listed = |tool: &Tool| DRAWING_TOOLS.contains(tool) || *tool == Tool::Select;

        assert_eq!(cards.len(), 4);
        assert!(TOOL_ORDER.iter().all(listed));
        assert!(pen.top == arrow.top && arrow.top == line.top && pen.right < arrow.left && arrow.right < line.left);
        assert!(pen.left == ellipse.left && pen.bottom < ellipse.top);
        assert!(is_beside(name("Selecionar"), key("V")) && is_beside(name("Copiar"), key("Enter")));
        assert!(is_beside(name("Copiar o texto"), key("C")) && is_beside(name("Fixar na tela"), key("F")));
        assert!(is_beside(name("Área anterior"), key("U")) && is_beside(name("Medir distâncias"), key("Alt")));
        assert!(is_beside(name("Fundo"), key("D")) && is_beside(name("Juntar"), key("J")));
        assert!(cards[3].right - key("K").right <= scale().px(CARD_PADDING) + EDITOR_COLUMNS as i32);
    }

    #[test]
    fn every_taken_hotkey_is_named_under_its_row_title() {
        let warning = |text: &str| Some(HotkeyWarning { text: text.into(), is_by_windows: false });
        let page = hotkeys_page(None, [None, None, warning("Ctrl + F9 em uso"), warning("Ctrl + F8 em uso"), None]);
        let warnings = page.iter().filter(|piece| matches!(piece.look, Look::Text(_, TextStyle::Warning))).count();

        assert_eq!(warnings, 2);

        for (index, warning) in [(2, "Ctrl + F9 em uso"), (3, "Ctrl + F8 em uso")] {
            let title = last_area_of(&page, Look::Text(PORTUGUESE.hotkeys[index].into(), TextStyle::Title));
            let warning = last_area_of(&page, Look::Text(warning.into(), TextStyle::Warning));

            assert!(title.bottom <= warning.top + 1 && title.left == warning.left);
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
        assert!(slider.right < value.left && slider.center().y == value.center().y);

        assert_eq!(
            controls(&page)[TABS.len() + 4..],
            [
                Control::Reset(Field::Format),
                Control::Format(ImageFormat::Png),
                Control::Format(ImageFormat::Jpeg),
                Control::Reset(Field::JpegQuality),
                Control::JpegQuality,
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
        assert_eq!(switch.left - last_segment.right, scale().px(TRAILING_GAP + 2));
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
        let bottom = window.height - scale().px(BOTTOM_PADDING);

        for tab in TABS {
            let page = page_of(tab, &Settings::default());
            let mut content = page.iter().filter(|piece| piece.area.left >= scale().px(SIDEBAR_WIDTH));

            assert!(page.iter().all(|piece| piece.area.bottom <= window.height && piece.area.right <= window.width));
            assert!(content.all(|piece| piece.area.bottom <= bottom));
        }
    }

    fn update_button(pieces: &[Piece]) -> (&Piece, String) {
        let button = &pieces[version_title(pieces) + 2];

        let label = match &button.look {
            Look::GlyphButton(Glyph::Refresh, label) => label,
            Look::PrimaryButton(Glyph::Refresh, label) => label,
            Look::Button(label) => label,
            _ => panic!("no button after the version"),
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
    fn an_update_on_its_way_says_so_and_one_that_failed_offers_the_same_again() {
        let newer = Version::parse("0.16.0").unwrap();
        let page = |installation| {
            let update = UpdateStatus::Available(newer);
            page_on_bench(Tab::About, &Settings::default(), Bench { update, installation, ..Bench::default() })
        };
        let downloading = page(Installation::Downloading(newer));
        let waiting = page(Installation::Waiting(newer));
        let failed = page(Installation::Failed(UpdateFailure::Download));
        let hint = |page: &[Piece]| hint_after(page, version_title(page));
        let on_its_way = "Baixando a 0.16.0. O capta fecha e abre sozinho no fim";
        let on_hold = "A 0.16.0 entra quando você fechar as janelas do capta";
        let not_downloaded = "Não foi possível baixar. Verifique a conexão e tente de novo.";

        assert_eq!(hint(&downloading), (on_its_way.into(), TextStyle::Progress));
        assert_eq!((update_button(&downloading).0.control, update_button(&downloading).1), (None, "Baixando…".into()));
        assert_eq!(hint(&waiting), (on_hold.into(), TextStyle::Progress));
        assert_eq!((update_button(&waiting).0.control, update_button(&waiting).1), (None, "Esperando…".into()));
        assert_eq!(hint(&failed), (not_downloaded.into(), TextStyle::Warning));
        assert_eq!(update_button(&failed).0.look, Look::Button("Tentar de novo".into()));
        assert_eq!(update_button(&failed).0.control, Some(Control::InstallUpdate));
        assert!(matches!(update_button(&page(Installation::Idle)).0.look, Look::PrimaryButton(..)));
    }

    #[test]
    fn a_button_ends_its_row_and_the_texts_stop_short_of_it() {
        let pieces = update_page(UpdateStatus::Unreachable);
        let button = update_button(&pieces).0.area;
        let card = areas_of(&pieces, &Look::Card)[0];
        let title = version_title(&pieces);
        let texts = [&pieces[title], &pieces[title + 1]];

        assert_eq!(card.right - button.right, scale().px(CARD_PADDING));
        assert_eq!(button.top + button.bottom, 2 * (card.top + scale().px(HAIRLINE)) + scale().px(ROW_HEIGHT));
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

        assert!(looks(&alone).contains(&&place("C:")) && looks(&alone).contains(&&show));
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
