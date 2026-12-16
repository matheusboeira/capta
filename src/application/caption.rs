use super::{chrome::Label, pin::PinKind, ports::TextMeasure};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const CLOSE_WIDTH: i32 = 46;
const WORD_WIDTH: i32 = 52;
const ICON_WIDTH: i32 = 36;
const TITLE_ICON: i32 = 16;
const TITLE_ICON_LEFT: i32 = 12;
const TITLE_GAP: i32 = 10;
const TEXT_HEIGHT: i32 = 12;
const TEXT_DROP: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionAction {
    ZoomOut,
    ActualSize,
    ZoomIn,
    Fit,
    Copy,
    Save,
    Draw,
    Close,
}

pub const PIN_ACTIONS: [CaptionAction; 4] =
    [CaptionAction::Copy, CaptionAction::Save, CaptionAction::Draw, CaptionAction::Close];

pub const PAGE_ACTIONS: [CaptionAction; 5] = [
    CaptionAction::ZoomOut,
    CaptionAction::ActualSize,
    CaptionAction::ZoomIn,
    CaptionAction::Fit,
    CaptionAction::Close,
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
    pub buttons: Vec<CaptionButton>,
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
    pub actions: &'static [CaptionAction],
}

impl CaptionAction {
    fn width(self) -> i32 {
        match self {
            CaptionAction::Close => CLOSE_WIDTH,
            CaptionAction::ActualSize | CaptionAction::Fit => WORD_WIDTH,
            _ => ICON_WIDTH,
        }
    }
}

impl TitleRow<'_> {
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

    pub fn labels(&self, title: Option<&str>, info: String) -> (Option<Label>, Option<Label>) {
        let title = title.and_then(|title| self.label(title.to_string(), self.icon().right));
        let after_title = title.as_ref().map_or(self.icon().right, |label| label.area.right);

        (title, self.label(info, after_title))
    }

    fn places(&self) -> Vec<(CaptionAction, Rect)> {
        let widths = self.actions.iter().map(|action| self.scale.px(action.width()));
        let first = self.area.right - widths.sum::<i32>();

        let place = |left: &mut i32, action: &CaptionAction| {
            let area = Rect {
                left: *left,
                right: *left + self.scale.px(action.width()),
                ..self.area
            };
            *left = area.right;

            Some((*action, area))
        };

        self.actions.iter().scan(first, place).collect()
    }

    fn buttons_start(&self) -> i32 {
        self.places().first().map_or(self.area.right, |(_, area)| area.left)
    }

    fn label(&self, text: String, after: i32) -> Option<Label> {
        let text_height = self.scale.px(TEXT_HEIGHT);
        let gap = self.scale.px(TITLE_GAP);
        let width = self.measure.measure(&text, text_height).width;
        let left = after + gap;
        let fits = left + width + gap <= self.buttons_start();

        fits.then(|| Label {
            text,
            area: self.dropped(Rect { left, right: left + width, ..self.area }),
            text_height,
        })
    }

    fn dropped(&self, area: Rect) -> Rect {
        area.translated(Point { x: 0, y: self.scale.px(TEXT_DROP) })
    }
}
