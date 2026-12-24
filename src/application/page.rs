use super::ports::TextMeasure;
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    settings::{
        ColorFormat, Field, FrameRate, ImageFormat, Language, Settings, Slider, Switch, Token, VideoEncoder,
        VideoFormat, VideoQuality,
    },
    shapes::Color,
};

pub(super) const HAIRLINE: i32 = 1;
pub(super) const GROUP_LABEL_HEIGHT: i32 = 18;
pub(super) const GROUP_LABEL_GAP: i32 = 8;
pub(super) const GROUP_GAP: i32 = 16;
pub(super) const CARD_PADDING: i32 = 16;
pub(super) const ROW_HEIGHT: i32 = 56;
pub(super) const TITLE_TOP: i32 = 9;
pub(super) const TITLE_HEIGHT: i32 = 20;
pub(super) const HINT_TOP: i32 = 31;
pub(super) const HINT_HEIGHT: i32 = 16;
pub(super) const SWITCH: Size = Size { width: 40, height: 20 };
pub(super) const BUTTON_HEIGHT: i32 = 30;
pub(super) const BUTTON_PADDING: i32 = 14;
pub const GLYPH_SIZE: i32 = 16;
pub const GLYPH_GAP: i32 = 8;
pub(super) const WELL_PADDING: i32 = 2;
pub(super) const SEGMENT_HEIGHT: i32 = 28;
pub(super) const SEGMENT_PADDING: i32 = 12;
pub(super) const TRAILING_GAP: i32 = 12;
pub const SMALL_TEXT: i32 = 12;
pub const TITLE_TEXT: i32 = 14;
pub(super) const LANGUAGES: [(Language, &str); 2] =
    [(Language::Portuguese, "Português"), (Language::English, "English")];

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
    ResetStartup,
    ShowThisCopy,
    UpdateOlderCopy,
    ReaderPart(usize),
    PrintScreen,
    CloseWindow,
    CaptureNow,
    Search,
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
}

impl Control {
    pub fn capture(self) -> Option<usize> {
        match self {
            Control::Capture(index) | Control::CaptureAction(index, _) => Some(index),
            _ => None,
        }
    }

    pub fn is_reset(self) -> bool {
        matches!(self, Control::Reset(_) | Control::ResetStartup)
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
    Group,
    Title,
    Small,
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
    Slider(u8, Slider),
    Button(String),
    GlyphButton(Glyph, String),
    PrimaryButton(Glyph, String),
    DangerButton(Glyph, String),
    Mark(Glyph),
    Key(String),
    BigKey(String),
    Prompt(String),
    Reset,
    Field,
    SearchField,
    Backdrop,
    ScrollThumb,
    Tile,
    Thumbnail(usize),
    ActionStrip(usize),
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
    match piece.look {
        Look::ActionStrip(index) => Some(index),
        _ => piece.control.and_then(Control::capture),
    }
}

pub fn controls(pieces: &[Piece]) -> Vec<Control> {
    pieces.iter().filter_map(|piece| piece.control).collect()
}

pub fn area_of(pieces: &[Piece], control: Control) -> Option<Rect> {
    pieces.iter().find(|piece| piece.control == Some(control)).map(|piece| piece.area)
}

pub(super) struct RowButton<'a> {
    pub(super) glyph: Option<Glyph>,
    pub(super) label: &'a str,
    pub(super) control: Option<Control>,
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
        self.measure.measure(text, self.px(size)).width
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

    pub(super) fn group_label(&mut self, top: i32, label: &str) -> i32 {
        let area = Rect {
            left: self.left,
            top,
            right: self.left + self.width,
            bottom: top + self.px(GROUP_LABEL_HEIGHT),
        };

        self.text(area, label, TextStyle::Group);

        area.bottom + self.px(GROUP_LABEL_GAP)
    }

    pub(super) fn group(&mut self, top: i32, label: &str, rows: i32) -> Rect {
        let card_top = self.group_label(top, label);

        self.rows(card_top, rows)
    }

    pub(super) fn rows(&mut self, top: i32, rows: i32) -> Rect {
        let card = self.card(top, rows * self.px(ROW_HEIGHT));

        for index in 1..rows {
            let row = self.row_at(card, index);
            self.divider_above(row);
        }

        card
    }

    pub(super) fn row_at(&self, card: Rect, index: i32) -> Rect {
        let top = card.top + index * self.px(ROW_HEIGHT);

        Rect { top, bottom: top + self.px(ROW_HEIGHT), ..card }
    }

    pub(super) fn divider_above(&mut self, row: Rect) {
        let line = Rect {
            left: row.left + self.px(CARD_PADDING),
            top: row.top,
            right: row.right - self.px(CARD_PADDING),
            bottom: row.top + self.px(HAIRLINE),
        };

        self.add(line, Look::Divider, None);
    }

    pub(super) fn next_group_top(&self, card: Rect) -> i32 {
        card.bottom + self.px(GROUP_GAP)
    }

    pub(super) fn row_text(&mut self, row: Rect, title: &str, hint: &str) {
        self.card_text(row, TITLE_TOP, TITLE_HEIGHT, title, TextStyle::Title);
        self.card_text(row, HINT_TOP, HINT_HEIGHT, hint, TextStyle::Hint);
    }

    pub(super) fn card_line(&self, card: Rect, top: i32, height: i32) -> Rect {
        Rect {
            left: card.left + self.px(CARD_PADDING),
            top: card.top + self.px(top),
            right: card.right - self.px(CARD_PADDING),
            bottom: card.top + self.px(top + height),
        }
    }

    pub(super) fn card_text(&mut self, card: Rect, top: i32, height: i32, text: &str, style: TextStyle) {
        let area = self.card_line(card, top, height);
        self.text(area, text, style);
    }

    pub(super) fn trailing(&self, card: Rect, size: Size) -> Rect {
        let corner = Point {
            x: card.right - self.px(CARD_PADDING) - size.width,
            y: card.top + (card.height() - size.height) / 2,
        };

        Rect::sized(corner, size)
    }

    pub(super) fn row_with_button(&mut self, row: Rect, lines: [(&str, TextStyle); 2], button: &RowButton) -> Rect {
        let glyph_width = button.glyph.map_or(0, |_| self.px(GLYPH_SIZE + GLYPH_GAP));
        let width = self.button_width(button.label) + glyph_width;
        let area = self.trailing(row, Size { width, height: self.px(BUTTON_HEIGHT) });
        self.lines_beside(area, row, lines);
        let label = button.label.to_string();

        let look = match button.glyph {
            Some(glyph) => Look::GlyphButton(glyph, label),
            None => Look::Button(label),
        };

        self.add(area, look, button.control);

        area
    }

    pub(super) fn row_with_state(&mut self, row: Rect, lines: [(&str, TextStyle); 2], state: &str) -> Rect {
        let size = Size {
            width: self.width_of(state, SMALL_TEXT),
            height: self.px(HINT_HEIGHT),
        };
        let area = self.trailing(row, size);
        self.lines_beside(area, row, lines);
        self.text(area, state, TextStyle::Hint);

        area
    }

    fn lines_beside(&mut self, trailing: Rect, row: Rect, lines: [(&str, TextStyle); 2]) {
        let places = [(TITLE_TOP, TITLE_HEIGHT), (HINT_TOP, HINT_HEIGHT)];

        for ((top, height), (text, style)) in places.into_iter().zip(lines) {
            let line = self.card_line(row, top, height);
            self.text(Rect { right: trailing.left - self.px(TRAILING_GAP), ..line }, text, style);
        }
    }

    pub(super) fn button_width(&self, label: &str) -> i32 {
        self.width_of(label, SMALL_TEXT) + 2 * self.px(BUTTON_PADDING)
    }

    pub(super) fn switch(&mut self, card: Rect, control: Control, is_on: bool) {
        let area = self.trailing(card, self.size(SWITCH.width, SWITCH.height));
        self.add(area, Look::Switch(is_on), Some(control));
    }

    pub(super) fn languages(&mut self, card: Rect, chosen: Language) {
        let options = LANGUAGES.map(|(language, label)| (Control::Language(language), label, language == chosen));
        self.segments(card, &options);
    }

    pub(super) fn segment_width(&self, label: &str) -> i32 {
        self.width_of(label, SMALL_TEXT) + 2 * self.px(SEGMENT_PADDING)
    }

    pub(super) fn segments(&mut self, card: Rect, options: &[(Control, &str, bool)]) {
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
}
