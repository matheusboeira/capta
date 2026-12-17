use super::{chrome::Label, ports::TextMeasure};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const WINDOW_BUTTON_WIDTH: i32 = 40;
const ICON_WIDTH: i32 = 36;
const ZOOM_STEP_WIDTH: i32 = 24;
const PERCENT_WIDTH: i32 = 38;
const LABEL_GAP: i32 = 10;
const TEXT_HEIGHT: i32 = 13;
const DIVIDER: Size = Size { width: 1, height: 20 };
const DIVIDER_GAP: i32 = 8;
const GROUPS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionAction {
    ZoomOut,
    ActualSize,
    ZoomIn,
    Draw,
    CopyText,
    Pin,
    Save,
    Copy,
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

pub type Groups = [&'static [CaptionAction]; GROUPS];

pub struct Mark {
    pub side: i32,
    pub center: Point,
    pub words_left: i32,
}

pub struct BarParts {
    pub mark: Mark,
    pub beside_the_size: &'static [CaptionAction],
    pub groups: [Groups; 2],
}

const ZOOM: &[CaptionAction] = &[CaptionAction::ZoomOut, CaptionAction::ActualSize, CaptionAction::ZoomIn];
const PAGE_ENDINGS: &[CaptionAction] =
    &[CaptionAction::CopyText, CaptionAction::Pin, CaptionAction::Save, CaptionAction::Copy];
const DRAWING_ENDINGS: &[CaptionAction] =
    &[CaptionAction::Draw, CaptionAction::CopyText, CaptionAction::Save, CaptionAction::Copy];
const PIN_ENDINGS: &[CaptionAction] = &[CaptionAction::Draw, CaptionAction::Copy];
const RESTORED: &[CaptionAction] = &[CaptionAction::Minimize, CaptionAction::Maximize, CaptionAction::Close];
const MAXIMIZED: &[CaptionAction] = &[CaptionAction::Minimize, CaptionAction::Restore, CaptionAction::Close];

const OVER_THE_SPINE: Mark = Mark { side: 22, center: Point { x: 28, y: 22 }, words_left: 70 };
const AT_THE_START: Mark = Mark { side: 19, center: Point { x: 19, y: 18 }, words_left: 38 };

pub const PAGE_PARTS: BarParts = BarParts {
    mark: OVER_THE_SPINE,
    beside_the_size: &[],
    groups: [[ZOOM, PAGE_ENDINGS, RESTORED], [ZOOM, PAGE_ENDINGS, MAXIMIZED]],
};

pub const DRAWING_PARTS: BarParts = BarParts {
    groups: [[ZOOM, DRAWING_ENDINGS, RESTORED], [ZOOM, DRAWING_ENDINGS, MAXIMIZED]],
    ..PAGE_PARTS
};

pub const PIN_PARTS: BarParts = BarParts {
    mark: AT_THE_START,
    beside_the_size: ZOOM,
    groups: [[&[], PIN_ENDINGS, RESTORED], [&[], PIN_ENDINGS, MAXIMIZED]],
};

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
    pub icon: Rect,
    pub title: Option<Label>,
    pub info: Option<Label>,
    pub dividers: Vec<Rect>,
    pub buttons: Vec<CaptionButton>,
    pub tip: Option<Label>,
    pub is_active: bool,
}

#[derive(Clone, Copy, Default)]
pub struct CaptionState {
    pub hovered: Option<CaptionAction>,
    pub lit: Option<CaptionAction>,
    pub is_tip_shown: bool,
}

pub struct TitleRow<'a> {
    pub area: Rect,
    pub scale: Scale,
    pub mark: &'a Mark,
    pub title: Option<Words<'a>>,
    pub info: Option<Words<'a>>,
    pub beside_the_size: &'static [CaptionAction],
    pub groups: Groups,
}

pub struct Words<'a> {
    pub text: String,
    pub measure: &'a dyn TextMeasure,
}

impl CaptionAction {
    pub fn belongs_to_the_window(self) -> bool {
        RESTORED.contains(&self) || MAXIMIZED.contains(&self)
    }

    pub fn ends_or_draws(self) -> bool {
        PAGE_ENDINGS.contains(&self) || DRAWING_ENDINGS.contains(&self)
    }

    fn width(self) -> i32 {
        match self {
            CaptionAction::ZoomOut | CaptionAction::ZoomIn => ZOOM_STEP_WIDTH,
            CaptionAction::ActualSize => PERCENT_WIDTH,
            CaptionAction::Draw
            | CaptionAction::CopyText
            | CaptionAction::Pin
            | CaptionAction::Save
            | CaptionAction::Copy => ICON_WIDTH,
            CaptionAction::Minimize | CaptionAction::Maximize | CaptionAction::Restore | CaptionAction::Close => {
                WINDOW_BUTTON_WIDTH
            }
        }
    }
}

impl<'a> TitleRow<'a> {
    pub fn fitted(self) -> TitleRow<'a> {
        let drops: [fn(TitleRow<'a>) -> TitleRow<'a>; 4] = [
            |row| TitleRow { title: None, ..row },
            |row| TitleRow { beside_the_size: &[], ..row },
            |row| TitleRow { info: None, ..row },
            |row| TitleRow { groups: [&[], row.groups[1], row.groups[2]], ..row },
        ];

        drops.into_iter().fold(self, |row, drop| if row.fits() { row } else { drop(row) })
    }

    pub fn narrowest(self) -> i32 {
        let bare = TitleRow { title: None, info: None, beside_the_size: &[], ..self };

        bare.labels_end() - bare.area.left + bare.groups_width()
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
            text: words(action).map(|text| Label { text, area, text_height }),
        };

        self.places().into_iter().map(button).collect()
    }

    pub fn icon(&self) -> Rect {
        let side = self.scale.px(self.mark.side);

        let origin = Point {
            x: self.area.left + self.scale.px(self.mark.center.x) - side / 2,
            y: self.area.top + self.scale.px(self.mark.center.y) - side / 2,
        };

        Rect::sized(origin, Size { width: side, height: side })
    }

    pub fn labels(&self) -> (Option<Label>, Option<Label>) {
        let first = self.words_left();
        let title = self.title.as_ref().map(|title| self.label(title, first));
        let after_title = title.as_ref().map_or(first, |label| label.area.right + self.scale.px(LABEL_GAP));
        let info = self.info.as_ref().map(|info| self.label(info, after_title));

        (title, info)
    }

    pub fn dividers(&self) -> Vec<Rect> {
        let size = Size {
            width: self.scale.px(DIVIDER.width),
            height: self.scale.px(DIVIDER.height),
        };

        let top = self.area.top + (self.area.height() - size.height) / 2;
        let before = |start: i32| Point { x: start - self.scale.px(DIVIDER_GAP) - size.width, y: top };

        self.group_starts().into_iter().skip(1).map(|(_, start)| Rect::sized(before(start), size)).collect()
    }

    fn fits(&self) -> bool {
        self.beside_the_size_start() + self.width_of(self.beside_the_size) <= self.groups_start()
    }

    fn places(&self) -> Vec<(CaptionAction, Rect)> {
        let beside = self.side_by_side(self.beside_the_size, self.beside_the_size_start());
        let grouped = self.group_starts().into_iter().flat_map(|(group, start)| self.side_by_side(group, start));

        beside.into_iter().chain(grouped).collect()
    }

    fn group_starts(&self) -> Vec<(&'static [CaptionAction], i32)> {
        let place = |start: &mut i32, group: &'static [CaptionAction]| {
            let left = *start;
            *start += self.width_of(group) + self.between_groups();

            Some((group, left))
        };

        self.shown_groups().scan(self.groups_start(), place).collect()
    }

    fn shown_groups(&self) -> impl Iterator<Item = &'static [CaptionAction]> {
        self.groups.into_iter().filter(|group| !group.is_empty())
    }

    fn groups_start(&self) -> i32 {
        self.area.right - self.groups_width()
    }

    fn groups_width(&self) -> i32 {
        let widths: i32 = self.shown_groups().map(|group| self.width_of(group)).sum();

        widths + self.between_groups() * (self.shown_groups().count() as i32 - 1).max(0)
    }

    fn between_groups(&self) -> i32 {
        2 * self.scale.px(DIVIDER_GAP) + self.scale.px(DIVIDER.width)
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

    fn width_of(&self, actions: &[CaptionAction]) -> i32 {
        actions.iter().map(|action| self.scale.px(action.width())).sum()
    }

    fn beside_the_size_start(&self) -> i32 {
        self.labels_end() + self.scale.px(LABEL_GAP)
    }

    fn labels_end(&self) -> i32 {
        let (title, info) = self.labels();

        info.or(title).map_or(self.words_left() - self.scale.px(LABEL_GAP), |label| label.area.right)
    }

    fn words_left(&self) -> i32 {
        self.area.left + self.scale.px(self.mark.words_left)
    }

    fn label(&self, words: &Words, left: i32) -> Label {
        let text_height = self.scale.px(TEXT_HEIGHT);
        let width = words.measure.measure(&words.text, text_height).width;

        Label {
            text: words.text.clone(),
            area: Rect { left, right: left + width, ..self.area },
            text_height,
        }
    }
}
