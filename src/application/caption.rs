use super::{chrome::Label, pin::PinKind, ports::TextMeasure};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const WINDOW_BUTTON_WIDTH: i32 = 42;
const PERCENT_WIDTH: i32 = 69;
const ZOOM_WIDTH: i32 = 25;
const PAGE_ICON_WIDTH: i32 = 30;
const PIN_ICON_WIDTH: i32 = 32;
const ROUND_WIDTH: i32 = 28;
const WORD_PADDING: i32 = 15;
const TITLE_ICON: i32 = 16;
const TITLE_ICON_LEFT: i32 = 12;
const TITLE_GAP: i32 = 10;
const AFTER_THE_COLUMN: i32 = 14;
const TEXT_HEIGHT: f32 = 12.5;
const PERCENT_HEIGHT: f32 = 12.0;
const DIVIDER: Size = Size { width: 1, height: 18 };
const BEFORE_A_DIVIDER: i32 = 4;
const AFTER_A_DIVIDER: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionAction {
    ZoomOut,
    ActualSize,
    ZoomIn,
    Draw,
    Finish,
    CopyText,
    Pin,
    Save,
    Copy,
    More,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    Space(i32),
    Divider,
}

#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub before: Before,
    pub icon_width: i32,
    pub is_primary: bool,
    pub actions: &'static [CaptionAction],
}

pub type Groups = &'static [Group];

pub type StateActions = [Groups; 2];

pub const ZOOM: [CaptionAction; 3] = [CaptionAction::ZoomOut, CaptionAction::ActualSize, CaptionAction::ZoomIn];

const PAGE_ENDINGS: Group = Group {
    before: Before::Space(0),
    icon_width: PAGE_ICON_WIDTH,
    is_primary: false,
    actions: &[CaptionAction::CopyText, CaptionAction::Pin, CaptionAction::Save],
};

const PAGE_COPY: Group = Group {
    before: Before::Space(4),
    icon_width: ROUND_WIDTH,
    is_primary: true,
    actions: &[CaptionAction::Copy],
};

const PIN_PENCIL: Group = Group { actions: &[CaptionAction::Draw], ..PIN_ENDINGS };

const PIN_ENDINGS: Group = Group {
    icon_width: PIN_ICON_WIDTH,
    actions: &[CaptionAction::CopyText, CaptionAction::Save, CaptionAction::Copy],
    ..PAGE_ENDINGS
};

const PIN_FINISH: Group = Group {
    before: Before::Divider,
    is_primary: true,
    actions: &[CaptionAction::Finish],
    ..PIN_ENDINGS
};

const RESTORED: Group = Group {
    before: Before::Space(4),
    actions: &[CaptionAction::Minimize, CaptionAction::Maximize, CaptionAction::Close],
    ..PIN_ENDINGS
};

const MAXIMIZED: Group = Group {
    actions: &[CaptionAction::Minimize, CaptionAction::Restore, CaptionAction::Close],
    ..RESTORED
};

const AFTER_THE_COPY: Before = Before::Space(12);

pub const PAGE_ACTIONS: StateActions = [
    &[PAGE_ENDINGS, PAGE_COPY, Group { before: AFTER_THE_COPY, ..RESTORED }],
    &[PAGE_ENDINGS, PAGE_COPY, Group { before: AFTER_THE_COPY, ..MAXIMIZED }],
];

pub const PIN_ACTIONS: StateActions = [&[PIN_PENCIL, RESTORED], &[PIN_PENCIL, MAXIMIZED]];

pub const DRAWING_PIN_ACTIONS: StateActions =
    [&[PIN_ENDINGS, PIN_FINISH, RESTORED], &[PIN_ENDINGS, PIN_FINISH, MAXIMIZED]];

#[derive(Clone, Debug, PartialEq)]
pub struct CaptionButton {
    pub action: CaptionAction,
    pub area: Rect,
    pub is_hovered: bool,
    pub is_primary: bool,
    pub is_done: bool,
    pub text: Option<Label>,
}

pub struct TitleBar {
    pub area: Rect,
    pub kind: PinKind,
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
    pub done: Option<CaptionAction>,
    pub is_tip_shown: bool,
}

pub struct TitleRow<'a> {
    pub area: Rect,
    pub lead: i32,
    pub scale: Scale,
    pub measure: &'a dyn TextMeasure,
    pub title: Option<&'a str>,
    pub info: Option<String>,
    pub finish: &'static str,
    pub tools: &'static [CaptionAction],
    pub actions: Groups,
}

struct Placed {
    action: CaptionAction,
    area: Rect,
    is_primary: bool,
}

impl<'a> TitleRow<'a> {
    pub fn fitted(self) -> TitleRow<'a> {
        let drops: [fn(TitleRow<'a>) -> TitleRow<'a>; 3] = [
            |row| TitleRow { title: None, ..row },
            |row| TitleRow { info: None, ..row },
            |row| TitleRow { tools: &[], ..row },
        ];

        drops.into_iter().fold(self, |row, drop| if row.fits() { row } else { drop(row) })
    }

    pub fn action_at(&self, at: Point) -> Option<CaptionAction> {
        self.places().into_iter().find(|placed| placed.area.contains(at)).map(|placed| placed.action)
    }

    pub fn area_of(&self, wanted: CaptionAction) -> Option<Rect> {
        self.places().into_iter().find(|placed| placed.action == wanted).map(|placed| placed.area)
    }

    pub fn buttons(&self, state: CaptionState, words: impl Fn(CaptionAction) -> Option<String>) -> Vec<CaptionButton> {
        let button = |Placed { action, area, is_primary }| CaptionButton {
            action,
            area,
            is_hovered: state.hovered == Some(action),
            is_primary,
            is_done: state.done == Some(action),
            text: words(action).map(|text| Label { text, area, text_height: self.text_height_of(action) }),
        };

        self.places().into_iter().map(button).collect()
    }

    pub fn icon(&self) -> Rect {
        let side = self.scale.px(TITLE_ICON);

        let origin = Point {
            x: self.area.left + ((self.lead - side) / 2).max(self.scale.px(TITLE_ICON_LEFT)),
            y: self.area.top + (self.area.height() - side) / 2,
        };

        Rect::sized(origin, Size { width: side, height: side })
    }

    pub fn labels(&self) -> (Option<Label>, Option<Label>) {
        let start = self.labels_start();
        let title = self.title.and_then(|title| self.label(title, start));
        let after_title = title.as_ref().map_or(start, |label| label.area.right + self.scale.px(TITLE_GAP));
        let info = self.info.as_ref().and_then(|info| self.label(info, after_title));

        (title, info)
    }

    fn labels_start(&self) -> i32 {
        let after_the_icon = self.icon().right + self.scale.px(TITLE_GAP);

        after_the_icon.max(self.area.left + self.lead + self.scale.px(AFTER_THE_COLUMN))
    }

    pub fn dividers(&self) -> Vec<Rect> {
        let starts = self.actions.iter().zip(self.group_starts());
        let divided = starts.filter(|(group, _)| group.before == Before::Divider);
        let size = Size {
            width: self.scale.px(DIVIDER.width),
            height: self.scale.px(DIVIDER.height),
        };

        let at = |start: i32| Point {
            x: start - self.scale.px(AFTER_A_DIVIDER) - size.width,
            y: self.area.top + (self.area.height() - size.height) / 2,
        };

        divided.map(|(_, start)| Rect::sized(at(start), size)).collect()
    }

    pub fn narrowest(&self) -> i32 {
        self.icon().right - self.area.left + self.scale.px(TITLE_GAP) + self.actions_width()
    }

    pub fn zoom_width(&self) -> i32 {
        self.tools_width()
    }

    fn fits(&self) -> bool {
        let (title, info) = self.labels();

        title.is_some() == self.title.is_some() && info.is_some() == self.info.is_some() && self.has_room_for_tools()
    }

    fn has_room_for_tools(&self) -> bool {
        self.tools_start() + self.tools_width() <= self.actions_start()
    }

    fn tools_start(&self) -> i32 {
        self.labels_end() + self.scale.px(TITLE_GAP)
    }

    fn places(&self) -> Vec<Placed> {
        let zoom = Group { actions: self.tools, ..PAGE_ENDINGS };
        let starts = self.actions.iter().zip(self.group_starts());
        let groups = starts.flat_map(|(group, start)| self.side_by_side(group, start));

        self.side_by_side(&zoom, self.tools_start()).into_iter().chain(groups).collect()
    }

    fn side_by_side(&self, group: &Group, first: i32) -> Vec<Placed> {
        let place = |left: &mut i32, action: &CaptionAction| {
            let area = Rect {
                left: *left,
                right: *left + self.width_in(group, *action),
                ..self.area
            };
            *left = area.right;

            Some(Placed { action: *action, area, is_primary: group.is_primary })
        };

        group.actions.iter().scan(first, place).collect()
    }

    fn width_in(&self, group: &Group, action: CaptionAction) -> i32 {
        match action {
            CaptionAction::Minimize | CaptionAction::Maximize | CaptionAction::Restore | CaptionAction::Close => {
                self.scale.px(WINDOW_BUTTON_WIDTH)
            }
            CaptionAction::Finish => {
                self.measure.measure(self.finish, self.text_height_of(action)).width + 2 * self.scale.px(WORD_PADDING)
            }
            CaptionAction::ActualSize => self.scale.px(PERCENT_WIDTH),
            CaptionAction::ZoomOut | CaptionAction::ZoomIn => self.scale.px(ZOOM_WIDTH),
            _ => self.scale.px(group.icon_width),
        }
    }

    fn text_height_of(&self, action: CaptionAction) -> i32 {
        let is_a_percentage = action == CaptionAction::ActualSize;

        self.scale.nearest_px([TEXT_HEIGHT, PERCENT_HEIGHT][usize::from(is_a_percentage)])
    }

    fn group_starts(&self) -> Vec<i32> {
        let place = |left: &mut i32, group: &Group| {
            let start = *left + self.room_before(group);
            *left = start + self.width_of(group);

            Some(start)
        };

        self.actions.iter().scan(self.actions_start(), place).collect()
    }

    fn room_before(&self, group: &Group) -> i32 {
        match group.before {
            Before::Space(width) => self.scale.px(width),
            Before::Divider => {
                [BEFORE_A_DIVIDER, DIVIDER.width, AFTER_A_DIVIDER].map(|width| self.scale.px(width)).iter().sum()
            }
        }
    }

    fn actions_start(&self) -> i32 {
        self.area.right - self.actions_width()
    }

    fn actions_width(&self) -> i32 {
        self.actions.iter().map(|group| self.room_before(group) + self.width_of(group)).sum()
    }

    fn width_of(&self, group: &Group) -> i32 {
        group.actions.iter().map(|action| self.width_in(group, *action)).sum()
    }

    fn labels_end(&self) -> i32 {
        let (title, info) = self.labels();

        info.or(title).map_or(self.icon().right, |label| label.area.right)
    }

    fn labels_limit(&self) -> i32 {
        self.actions_start() - self.tools_width()
    }

    fn tools_width(&self) -> i32 {
        let zoom = Group { actions: self.tools, ..PAGE_ENDINGS };

        [0, self.scale.px(TITLE_GAP)][usize::from(!self.tools.is_empty())] + self.width_of(&zoom)
    }

    fn label(&self, text: &str, left: i32) -> Option<Label> {
        let text_height = self.scale.nearest_px(TEXT_HEIGHT);
        let gap = self.scale.px(TITLE_GAP);
        let width = self.measure.measure(text, text_height).width;
        let fits = left + width + gap <= self.labels_limit();

        fits.then(|| Label {
            text: text.to_string(),
            area: Rect { left, right: left + width, ..self.area },
            text_height,
        })
    }
}
