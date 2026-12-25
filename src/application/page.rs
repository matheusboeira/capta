use super::ports::TextMeasure;
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    settings::{
        ColorFormat, Field, FrameRate, ImageFormat, Language, Settings, Slider, Startup, Switch, Token, VideoEncoder,
        VideoFormat, VideoQuality,
    },
    shapes::Color,
    texts::Texts,
};

pub(super) const HAIRLINE: i32 = 1;
pub(super) const GROUP_LABEL_HEIGHT: i32 = 18;
pub(super) const CARD_PADDING: i32 = 17;
pub(super) const ROW_HEIGHT: i32 = 56;
pub(super) const TITLE_HEIGHT: i32 = 20;
pub(super) const HINT_HEIGHT: i32 = 16;
pub(super) const SWITCH: Size = Size { width: 40, height: 20 };
pub(super) const BUTTON_HEIGHT: i32 = 30;
pub(super) const BUTTON_PADDING: i32 = 16;
pub const GLYPH_SIZE: i32 = 16;
pub const GLYPH_GAP: i32 = 8;
pub(super) const WELL_PADDING: i32 = 2;
pub(super) const SEGMENT_HEIGHT: i32 = 28;
pub(super) const SEGMENT_PADDING: i32 = 14;
pub(super) const TRAILING_GAP: i32 = 16;
pub const SMALL_TEXT: i32 = 12;
pub const BUTTON_TEXT: i32 = 13;
pub const SMALL_KEY_TEXT: f32 = 10.5;
pub const SOFT_TEXT: i32 = 13;
pub const TITLE_TEXT: i32 = 14;
pub(super) const LANGUAGES: [(Language, &str); 2] =
    [(Language::Portuguese, "Português"), (Language::English, "English")];

const TITLE_LINE: f32 = 18.2;
const LINES_GAP: f32 = 3.0;
const HINT_LINE: f32 = 16.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    General,
    Capturing,
    Recording,
    Text,
    Hotkeys,
    Saving,
    About,
}

pub const TABS: [Tab; 7] =
    [Tab::General, Tab::Capturing, Tab::Recording, Tab::Text, Tab::Hotkeys, Tab::Saving, Tab::About];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureAction {
    Copy,
    Draw,
    Pin,
    Reveal,
    Delete,
}

pub const CAPTURE_ACTIONS: [CaptureAction; 5] =
    [CaptureAction::Copy, CaptureAction::Draw, CaptureAction::Pin, CaptureAction::Reveal, CaptureAction::Delete];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Copied,
    Saved,
}

impl Filter {
    pub const ALL: [Filter; 3] = [Filter::All, Filter::Copied, Filter::Saved];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Tab(Tab),
    Language(Language),
    Startup,
    Switch(Switch),
    CheckUpdates,
    InstallUpdate,
    AllCaptures,
    Folder,
    FileName,
    AddToken(Token),
    Format(ImageFormat),
    JpegQuality,
    SmallerShare,
    ColorFormat(ColorFormat),
    VideoQuality(VideoQuality),
    VideoRate(FrameRate),
    VideoFormat(VideoFormat),
    VideoEncoder(VideoEncoder),
    VideoFolder,
    ChangeHotkey(usize),
    Reset(Field),
    OpenStartupSetting,
    FreePrintScreen,
    ShowThisCopy,
    UpdateOlderCopy,
    ReaderPart(usize),
    PrintScreen,
    CloseWindow,
    CaptureNow,
    Search,
    ClearSearch,
    ShowAllAgain,
    UndoDelete,
    Filter(Filter),
    DeleteAll,
    Capture(usize),
    CaptureAction(usize, CaptureAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Refresh,
    Folder,
    Check,
    Viewfinder,
    Trash,
    ChevronUp,
    Speaker,
    Undo,
}

impl Control {
    pub fn capture(self) -> Option<usize> {
        match self {
            Control::Capture(index) | Control::CaptureAction(index, _) => Some(index),
            _ => None,
        }
    }

    pub fn is_reset(self) -> bool {
        matches!(self, Control::Reset(_))
    }

    pub fn slider(self) -> Option<Slider> {
        match self {
            Control::JpegQuality => Some(Slider::JpegQuality),
            Control::SmallerShare => Some(Slider::SmallerShare),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    Greeting,
    Lead,
    Heading,
    Subheading,
    Group,
    Title,
    Dimmed,
    Hint,
    Soft,
    Warning,
    Progress,
    Path,
    Note,
    KeyName,
    Ready,
    Aside,
    Tray,
    Clock,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Sidebar,
    Card,
    Well,
    Divider,
    SideTab(SideTab),
    Text(String, TextStyle),
    Centered(String, TextStyle),
    Segment(String, bool),
    Switch(bool),
    Slider(u8, Slider),
    Button(String),
    GlyphButton(Glyph, String),
    PrimaryButton(Glyph, String),
    DangerButton(Glyph, String),
    SoftDangerButton(String),
    LargeButton(String),
    LargePrimaryButton(Glyph, String),
    Mark(Glyph),
    ReadyMark,
    TrayBox,
    TrayTile,
    TraySign(Glyph),
    Key(String),
    SmallKey(String),
    BigKey(String),
    Prompt(String),
    PressArea,
    Reset,
    Field,
    SearchField,
    Backdrop,
    ScrollThumb,
    Tile,
    Thumbnail(usize),
    TileLabel(TileLabel),
    ActionStrip(usize),
    ActionDivider(usize),
    CaptureAction(CaptureAction),
    CopyDone,
    ClearSearch,
    Tip(Control, String),
    Notice,
    EmptyIcon(EmptyShelf),
    Swatch(Color),
    Veil,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideTab {
    pub tab: Tab,
    pub label: String,
    pub is_chosen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyShelf {
    WithoutCaptures,
    WithoutMatches,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileLabel {
    pub capture: usize,
    pub title: String,
    pub detail: String,
    pub moment: String,
    pub copied: Option<&'static str>,
    pub actions: [&'static str; CAPTURE_ACTIONS.len()],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub area: Rect,
    pub look: Look,
    pub control: Option<Control>,
}

pub fn control_at(pieces: &[Piece], at: Point) -> Option<Control> {
    let under = pieces.iter().rev().filter(|piece| piece.area.contains(at));

    under.take_while(|piece| piece.look != Look::Backdrop).find_map(|piece| piece.control)
}

pub fn capture_of(piece: &Piece) -> Option<usize> {
    match &piece.look {
        Look::ActionStrip(index) | Look::ActionDivider(index) => Some(*index),
        Look::TileLabel(label) => Some(label.capture),
        _ => piece.control.and_then(Control::capture),
    }
}

pub fn controls(pieces: &[Piece]) -> Vec<Control> {
    pieces.iter().filter_map(|piece| piece.control).collect()
}

pub fn area_of(pieces: &[Piece], control: Control) -> Option<Rect> {
    pieces.iter().find(|piece| piece.control == Some(control)).map(|piece| piece.area)
}

pub(super) struct RowButton {
    pub(super) look: Look,
    pub(super) control: Option<Control>,
}

impl RowButton {
    pub(super) fn new(label: &str, control: Control) -> RowButton {
        RowButton { look: Look::Button(label.into()), control: Some(control) }
    }

    fn label(&self) -> (&str, i32) {
        match &self.look {
            Look::GlyphButton(_, label) | Look::PrimaryButton(_, label) => (label, GLYPH_SIZE + GLYPH_GAP),
            Look::Button(label) | Look::SoftDangerButton(label) => (label, 0),
            _ => ("", 0),
        }
    }
}

pub(super) struct Words<'a> {
    pub(super) title: (&'a str, TextStyle),
    pub(super) hints: Vec<&'a str>,
    pub(super) hint_style: TextStyle,
}

impl<'a> Words<'a> {
    pub(super) fn new(title: &'a str, hints: &[&'a str]) -> Words<'a> {
        Words {
            title: (title, TextStyle::Title),
            hints: hints.to_vec(),
            hint_style: TextStyle::Hint,
        }
    }

    pub(super) fn styled(self, hint_style: TextStyle) -> Words<'a> {
        Words { hint_style, ..self }
    }

    pub(super) fn dimmed(self) -> Words<'a> {
        Words { title: (self.title.0, TextStyle::Dimmed), ..self }
    }
}

pub(super) struct Rows {
    pub(super) card: Rect,
    pub(super) rows: Vec<Rect>,
}

pub(super) struct Page<'a> {
    pub(super) scale: Scale,
    pub(super) measure: &'a dyn TextMeasure,
    pub(super) settings: &'a Settings,
    pub(super) left: i32,
    pub(super) width: i32,
    pub(super) pieces: Vec<Piece>,
}

impl Page<'_> {
    pub(super) fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }

    pub(super) fn add(&mut self, area: Rect, look: Look, control: Option<Control>) {
        self.pieces.push(Piece { area, look, control });
    }

    pub(super) fn text(&mut self, area: Rect, text: &str, style: TextStyle) {
        self.add(area, Look::Text(text.into(), style), None);
    }

    pub(super) fn width_of(&self, text: &str, size: i32) -> i32 {
        self.measure.measure(text, self.scale.exact_px(size as f32).round() as i32).width
    }

    pub(super) fn size(&self, width: i32, height: i32) -> Size {
        Size { width: self.px(width), height: self.px(height) }
    }

    pub(super) fn card(&mut self, top: i32, height: i32) -> Rect {
        let corner = Point { x: self.left, y: top };
        let area = Rect::sized(corner, Size { width: self.width, height });
        self.add(area, Look::Card, None);

        area
    }

    pub(super) fn group_label(&mut self, top: i32, label: &str) -> Rect {
        let area = Rect {
            left: self.left,
            top,
            right: self.left + self.width,
            bottom: top + self.px(GROUP_LABEL_HEIGHT),
        };

        self.text(area, label, TextStyle::Group);

        area
    }

    pub(super) fn rows(&mut self, top: i32, heights: &[i32]) -> Rows {
        let line = self.px(HAIRLINE);
        let height = heights.iter().map(|height| self.px(*height) + line).sum::<i32>() + line;
        let card = self.card(top, height);
        let mut rows: Vec<Rect> = Vec::new();

        for height in heights {
            let top = rows.last().map_or(card.top, |row| row.bottom) + line;
            rows.push(Rect { top, bottom: top + self.px(*height), ..card });
        }

        for row in rows.iter().skip(1) {
            self.divider_above(*row);
        }

        Rows { card, rows }
    }

    fn divider_above(&mut self, row: Rect) {
        let line = Rect {
            left: row.left + self.px(CARD_PADDING),
            top: row.top - self.px(HAIRLINE),
            right: row.right - self.px(CARD_PADDING),
            bottom: row.top,
        };

        self.add(line, Look::Divider, None);
    }

    fn row_line(&self, row: Rect, from_the_middle: f32, height: i32) -> Rect {
        let middle = (row.top + row.bottom) as f32 / 2.0 + self.scale.exact_px(from_the_middle);
        let height = self.px(height);
        let top = (middle - height as f32 / 2.0).round() as i32;

        Rect {
            left: row.left + self.px(CARD_PADDING),
            top,
            right: row.right - self.px(CARD_PADDING),
            bottom: top + height,
        }
    }

    pub(super) fn title_line(&self, row: Rect, hints: usize) -> Rect {
        let below = hints as f32 * HINT_LINE + [0.0, LINES_GAP][usize::from(hints > 0)];

        self.row_line(row, -below / 2.0, TITLE_HEIGHT)
    }

    pub(super) fn hint_line(&self, row: Rect, hints: usize, index: usize) -> Rect {
        let block = TITLE_LINE + LINES_GAP + hints as f32 * HINT_LINE;
        let top = TITLE_LINE + LINES_GAP + index as f32 * HINT_LINE;

        self.row_line(row, top + HINT_LINE / 2.0 - block / 2.0, HINT_HEIGHT)
    }

    pub(super) fn words_beside(&mut self, trailing: Rect, row: Rect, words: &Words) {
        let right = trailing.left - self.px(TRAILING_GAP);
        let (title, style) = words.title;
        let count = words.hints.len();
        self.text(Rect { right, ..self.title_line(row, count) }, title, style);

        for (index, hint) in words.hints.iter().enumerate() {
            self.text(Rect { right, ..self.hint_line(row, count, index) }, hint, words.hint_style);
        }
    }

    pub(super) fn trailing(&self, card: Rect, size: Size) -> Rect {
        let corner = Point {
            x: card.right - self.px(CARD_PADDING) - size.width,
            y: card.top + (card.height() - size.height) / 2,
        };

        Rect::sized(corner, size)
    }

    pub(super) fn button_area(&self, row: Rect, button: &RowButton) -> Rect {
        let (label, glyph) = button.label();
        let size = Size {
            width: self.button_width(label) + self.px(glyph),
            height: self.px(BUTTON_HEIGHT),
        };

        self.trailing(row, size)
    }

    pub(super) fn row_with_button(&mut self, row: Rect, words: &Words, button: RowButton) -> Rect {
        let area = self.button_area(row, &button);
        self.words_beside(area, row, words);
        self.button(area, button);

        area
    }

    pub(super) fn button(&mut self, area: Rect, button: RowButton) {
        let is_dimmed = button.control.is_none();
        self.add(area, button.look, button.control);

        if is_dimmed {
            self.veil(area);
        }
    }

    pub(super) fn veil(&mut self, area: Rect) {
        self.add(area.inflated(self.px(HAIRLINE)), Look::Veil, None);
    }

    pub(super) fn button_width(&self, label: &str) -> i32 {
        self.width_of(label, BUTTON_TEXT) + 2 * self.px(BUTTON_PADDING)
    }

    pub(super) fn switch_area(&self, row: Rect) -> Rect {
        self.trailing(row, self.size(SWITCH.width, SWITCH.height))
    }

    pub(super) fn row_with_switch(&mut self, row: Rect, words: &Words, control: Control, is_on: bool) {
        let area = self.switch_area(row);
        self.words_beside(area, row, words);
        self.add(area, Look::Switch(is_on), Some(control));
    }

    pub(super) fn startup_row(&mut self, row: Rect, startup: Startup, texts: &Texts) {
        if startup == Startup::TurnedOffByWindows {
            let words = Words::new(texts.startup, &[texts.startup_blocked]).styled(TextStyle::Warning);
            self.row_with_button(row, &words, RowButton::new(texts.open_in_windows, Control::OpenStartupSetting));
            return;
        }

        let words = Words::new(texts.startup, &[texts.startup_hint]);
        self.row_with_switch(row, &words, Control::Startup, startup == Startup::On);
    }

    pub(super) fn language_row(&mut self, row: Rect, texts: &Texts) {
        let chosen = self.settings.language;
        let options = LANGUAGES.map(|(language, label)| (Control::Language(language), label, language == chosen));
        self.words_beside(self.segments_area(row, &options), row, &Words::new(texts.language, &[texts.language_hint]));
        self.segments(row, &options);
    }

    pub(super) fn segment_width(&self, label: &str) -> i32 {
        self.width_of(label, BUTTON_TEXT) + 2 * self.px(SEGMENT_PADDING)
    }

    pub(super) fn segments_area(&self, card: Rect, options: &[(Control, &str, bool)]) -> Rect {
        let labels: i32 = options.iter().map(|(_, label, _)| self.segment_width(label)).sum();
        let outer = Size {
            width: labels + self.px(WELL_PADDING) * (options.len() as i32 + 1),
            height: self.px(SEGMENT_HEIGHT + 2 * WELL_PADDING),
        };

        self.trailing(card, outer)
    }

    pub(super) fn segments(&mut self, card: Rect, options: &[(Control, &str, bool)]) {
        let widths: Vec<i32> = options.iter().map(|(_, label, _)| self.segment_width(label)).collect();
        let well = self.segments_area(card, options);
        self.add(well, Look::Well, None);
        let mut left = well.left + self.px(WELL_PADDING);

        for ((control, label, is_chosen), width) in options.iter().zip(widths) {
            let corner = Point { x: left, y: well.top + self.px(WELL_PADDING) };
            let area = Rect::sized(corner, Size { width, height: self.px(SEGMENT_HEIGHT) });
            self.add(area, Look::Segment((*label).into(), *is_chosen), Some(*control));
            left = area.right + self.px(WELL_PADDING);
        }
    }
}
