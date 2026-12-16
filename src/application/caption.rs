use super::{chrome::Label, pin::PinKind, ports::TextMeasure};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const WINDOW_BUTTON_WIDTH: i32 = 46;
const WORD_WIDTH: i32 = 52;
const ICON_WIDTH: i32 = 36;
const TITLE_ICON: i32 = 16;
const TITLE_ICON_LEFT: i32 = 12;
const TITLE_GAP: i32 = 10;
const TEXT_HEIGHT: i32 = 12;
const TEXT_DROP: i32 = 1;
const DIVIDER: Size = Size { width: 1, height: 18 };
const DIVIDER_GAP: i32 = 12;
const TOOLS_GAP: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionAction {
    ZoomOut,
    ActualSize,
    ZoomIn,
    Fit,
    Draw,
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Restored,
    Maximized,
}

pub type StateActions = [&'static [CaptionAction]; 2];

pub const PAGE_TOOLS: [CaptionAction; 4] =
    [CaptionAction::ZoomOut, CaptionAction::ActualSize, CaptionAction::ZoomIn, CaptionAction::Fit];

pub const PIN_TOOLS: [CaptionAction; 3] = [CaptionAction::ZoomOut, CaptionAction::ActualSize, CaptionAction::ZoomIn];

pub const PAGE_ACTIONS: StateActions = [
    &[CaptionAction::Minimize, CaptionAction::Maximize, CaptionAction::Close],
    &[CaptionAction::Minimize, CaptionAction::Restore, CaptionAction::Close],
];

pub const PIN_ACTIONS: StateActions = [
    &[CaptionAction::Draw, CaptionAction::Minimize, CaptionAction::Maximize, CaptionAction::Close],
    &[CaptionAction::Draw, CaptionAction::Minimize, CaptionAction::Restore, CaptionAction::Close],
];

#[derive(Clone, Debug, PartialEq)]
pub struct CaptionButton {
    pub action: CaptionAction,
    pub area: Rect,
    pub is_hovered: bool,
    pub is_lit: bool,
    pub text: Option<Label>,
}

pub struct TitleBar {
    pub area: Rect,
    pub kind: PinKind,
    pub icon: Rect,
    pub title: Option<Label>,
    pub info: Option<Label>,
    pub divider: Option<Rect>,
    pub buttons: Vec<CaptionButton>,
    pub is_active: bool,
}

#[derive(Clone, Copy, Default)]
pub struct CaptionState {
    pub hovered: Option<CaptionAction>,
    pub lit: Option<CaptionAction>,
}

pub struct TitleRow<'a> {
    pub area: Rect,
    pub scale: Scale,
    pub measure: &'a dyn TextMeasure,
    pub title: Option<&'a str>,
    pub info: Option<String>,
    pub tools: &'static [CaptionAction],
    pub actions: &'static [CaptionAction],
}

impl CaptionAction {
    fn width(self) -> i32 {
        match self {
            CaptionAction::Minimize | CaptionAction::Maximize | CaptionAction::Restore | CaptionAction::Close => {
                WINDOW_BUTTON_WIDTH
            }
            CaptionAction::ActualSize | CaptionAction::Fit => WORD_WIDTH,
            _ => ICON_WIDTH,
        }
    }
}

impl<'a> TitleRow<'a> {
    pub fn fitted(self) -> TitleRow<'a> {
        let drops: [fn(TitleRow<'a>) -> TitleRow<'a>; 3] = [
            |row| TitleRow { title: None, ..row },
            |row| TitleRow { tools: &[], ..row },
            |row| TitleRow { info: None, ..row },
        ];

        drops.into_iter().fold(self, |row, drop| if row.fits() { row } else { drop(row) })
    }

    pub fn action_at(&self, at: Point) -> Option<CaptionAction> {
        self.places().into_iter().find(|(_, area)| area.contains(at)).map(|(action, _)| action)
    }

    pub fn buttons(&self, state: CaptionState, words: impl Fn(CaptionAction) -> Option<String>) -> Vec<CaptionButton> {
        let text_height = self.scale.px(TEXT_HEIGHT);

        let button = |(action, area)| CaptionButton {
            action,
            area,
            is_hovered: state.hovered == Some(action),
            is_lit: state.lit == Some(action),
            text: words(action).map(|text| Label { text, area: self.dropped(area), text_height }),
        };

        self.places().into_iter().map(button).collect()
    }

    pub fn icon(&self) -> Rect {
        let side = self.scale.px(TITLE_ICON);

        let origin = Point {
            x: self.area.left + self.scale.px(TITLE_ICON_LEFT),
            y: self.area.top + (self.area.height() - side) / 2,
        };

        Rect::sized(origin, Size { width: side, height: side })
    }

    pub fn labels(&self) -> (Option<Label>, Option<Label>) {
        let title = self.title.and_then(|title| self.label(title, self.icon().right));
        let after_title = title.as_ref().map_or(self.icon().right, |label| label.area.right);
        let info = self.info.as_ref().and_then(|info| self.label(info, after_title));

        (title, info)
    }

    pub fn divider(&self) -> Option<Rect> {
        let size = Size {
            width: self.scale.px(DIVIDER.width),
            height: self.scale.px(DIVIDER.height),
        };

        let origin = Point {
            x: self.labels_end() + self.scale.px(DIVIDER_GAP),
            y: self.area.top + (self.area.height() - size.height) / 2,
        };

        (!self.tools.is_empty()).then(|| Rect::sized(origin, size))
    }

    fn fits(&self) -> bool {
        let (title, info) = self.labels();

        title.is_some() == self.title.is_some() && info.is_some() == self.info.is_some()
    }

    fn places(&self) -> Vec<(CaptionAction, Rect)> {
        let after_divider = self.divider().map_or(self.area.left, |divider| divider.right + self.scale.px(TOOLS_GAP));
        let tools = self.side_by_side(self.tools, after_divider);

        tools.into_iter().chain(self.side_by_side(self.actions, self.actions_start())).collect()
    }

    fn side_by_side(&self, actions: &[CaptionAction], first: i32) -> Vec<(CaptionAction, Rect)> {
        let place = |left: &mut i32, action: &CaptionAction| {
            let area = Rect {
                left: *left,
                right: *left + self.scale.px(action.width()),
                ..self.area
            };
            *left = area.right;

            Some((*action, area))
        };

        actions.iter().scan(first, place).collect()
    }

    fn actions_start(&self) -> i32 {
        self.area.right - self.width_of(self.actions)
    }

    fn width_of(&self, actions: &[CaptionAction]) -> i32 {
        actions.iter().map(|action| self.scale.px(action.width())).sum()
    }

    fn labels_end(&self) -> i32 {
        let (title, info) = self.labels();

        info.or(title).map_or(self.icon().right, |label| label.area.right)
    }

    fn labels_limit(&self) -> i32 {
        self.actions_start() - self.tools_width()
    }

    fn tools_width(&self) -> i32 {
        if self.tools.is_empty() {
            return 0;
        }

        self.scale.px(DIVIDER_GAP) + self.scale.px(DIVIDER.width) + self.scale.px(TOOLS_GAP) + self.width_of(self.tools)
    }

    fn label(&self, text: &str, after: i32) -> Option<Label> {
        let text_height = self.scale.px(TEXT_HEIGHT);
        let gap = self.scale.px(TITLE_GAP);
        let width = self.measure.measure(text, text_height).width;
        let left = after + gap;
        let fits = left + width + gap <= self.labels_limit();

        fits.then(|| Label {
            text: text.to_string(),
            area: self.dropped(Rect { left, right: left + width, ..self.area }),
            text_height,
        })
    }

    fn dropped(&self, area: Rect) -> Rect {
        area.translated(Point { x: 0, y: self.scale.px(TEXT_DROP) })
    }
}
