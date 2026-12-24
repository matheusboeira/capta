use super::{
    chrome::Label,
    color_panel::{ColorLook, Share, point_in},
};
use crate::domain::geometry::{Point, Rect, Scale, Size};

pub const PANEL_WIDTH: i32 = 211;
pub const PADDING_X: i32 = 13;
pub const PADDING_Y: i32 = 11;
pub const PART_GAP: i32 = 6;
pub const SEGMENTS_HEIGHT: i32 = 29;
pub const SEGMENT_INSET: i32 = 2;
pub const LINE_HEIGHT: i32 = 16;
pub const DIAL_HEIGHT: i32 = LINE_HEIGHT + DIAL_ROW;
pub const TEXT_HEIGHT: i32 = 12;
pub const SMALL_BUTTON: i32 = 22;

const DIAL_ROW: i32 = 18;
const DIAL_TRACK: i32 = 3;
const DIAL_THUMB: i32 = 13;

#[derive(Clone, Debug, PartialEq)]
pub struct Segments {
    pub track: Rect,
    pub items: Vec<Segment>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub area: Rect,
    pub text: Label,
    pub is_chosen: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconButton {
    pub area: Rect,
    pub is_enabled: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialChrome {
    pub name: Label,
    pub value: Label,
    pub track: Rect,
    pub thumb: Rect,
}

pub struct Stack {
    pub column: Rect,
    pub top: i32,
    pub scale: Scale,
}

impl DialChrome {
    pub fn area(&self) -> Rect {
        [self.value.area, self.track, self.thumb].into_iter().fold(self.name.area, Rect::union)
    }
}

impl Stack {
    pub fn take(&mut self, height: i32) -> Rect {
        let top = self.top;
        self.top = top + self.scale.px(height);

        Rect { top, bottom: self.top, ..self.column }
    }

    pub fn skip(&mut self, gap: i32) {
        self.top += self.scale.px(gap);
    }
}

impl ColorLook<'_> {
    pub fn stack_in(&self, panel: Rect) -> Stack {
        Stack {
            column: Rect {
                left: panel.left + self.scale.px(PADDING_X),
                right: panel.right - self.scale.px(PADDING_X),
                ..panel
            },
            top: panel.top + self.scale.px(PADDING_Y),
            scale: self.scale,
        }
    }

    pub fn end_of_the_line(&self, line: Rect) -> Rect {
        let side = self.scale.px(SMALL_BUTTON);

        centered(Size { width: side, height: side }, Rect { left: line.right - side, ..line })
    }

    pub fn split(&self, track: Rect, count: usize) -> Vec<Rect> {
        let inner = track.deflated(self.scale.px(SEGMENT_INSET));
        let edge = |index: usize| inner.left + inner.width() * index as i32 / count as i32;

        (0..count).map(|index| Rect { left: edge(index), right: edge(index + 1), ..inner }).collect()
    }

    pub fn dial(&self, (name, value): (&str, String), row: Rect, share: f32) -> DialChrome {
        let track = self.dial_track(row);
        let line = Rect { bottom: track.top, ..row };
        let width = self.measure.measure(&value, self.scale.px(TEXT_HEIGHT)).width;
        let value_area = Rect { left: row.right - width, ..line };
        let name_area = Rect { right: value_area.left - self.scale.px(PART_GAP), ..line };

        DialChrome {
            name: self.label(name, name_area, TEXT_HEIGHT),
            value: self.label(&value, value_area, TEXT_HEIGHT),
            track: centered(Size { width: track.width(), height: self.scale.px(DIAL_TRACK) }, track),
            thumb: self.thumb(row, share),
        }
    }

    pub fn thumb(&self, row: Rect, share: f32) -> Rect {
        let (track, side) = (self.dial_track(row), self.scale.px(DIAL_THUMB));
        let at = point_in(self.dial_span(row), Share { across: share, down: 0.0 });

        Rect::sized(
            Point {
                x: at.x - side / 2,
                y: track.top + (track.height() - side) / 2,
            },
            Size { width: side, height: side },
        )
    }

    pub fn dial_track(&self, row: Rect) -> Rect {
        Rect { top: row.bottom - self.scale.px(DIAL_ROW), ..row }
    }

    pub fn dial_span(&self, row: Rect) -> Rect {
        let (track, reach) = (self.dial_track(row), self.scale.px(DIAL_THUMB) / 2);

        Rect {
            left: track.left + reach,
            right: track.right - reach,
            ..track
        }
    }
}

pub fn centered(size: Size, area: Rect) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - size.width) / 2,
        y: area.top + (area.height() - size.height) / 2,
    };

    Rect::sized(corner, size)
}
