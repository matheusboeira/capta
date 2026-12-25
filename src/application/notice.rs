use std::mem;

use super::{chrome::Label, ports::TextMeasure};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    texts::PLACEHOLDER,
};

const PADDING_X: i32 = 14;
const PADDING_Y: i32 = 7;
const TEXT_HEIGHT: i32 = 13;
const MARK: i32 = 16;
const MARK_LEFT: i32 = 10;
const MARK_GAP: i32 = 8;

#[derive(Default)]
pub struct Notices {
    notice: Option<Label>,
    report: Option<Label>,
    finding: Option<Label>,
    is_finding_new: bool,
}

impl Notices {
    pub fn notice(&self) -> Option<&Label> {
        self.notice.as_ref()
    }

    pub fn report(&self) -> Option<&Label> {
        self.report.as_ref()
    }

    pub fn finding(&self) -> Option<&Label> {
        self.finding.as_ref()
    }

    pub fn takes_finding(&mut self) -> bool {
        mem::take(&mut self.is_finding_new)
    }

    pub fn show_finding(&mut self, finding: Option<Label>) -> Vec<Rect> {
        let changed = areas_of([&self.finding, &finding]);
        self.is_finding_new = finding.is_some();
        self.finding = finding;

        changed
    }

    pub fn show_notice(&mut self, notice: Option<Label>) -> Vec<Rect> {
        let changed = areas_of([&self.notice, &notice]);
        self.notice = notice;

        changed
    }

    pub fn show_report(&mut self, report: Option<Label>) -> Vec<Rect> {
        let changed = areas_of([&self.report, &report]);
        self.report = report;

        changed
    }
}

fn areas_of(shown: [&Option<Label>; 2]) -> Vec<Rect> {
    shown.into_iter().flatten().map(|label| label.area).collect()
}

pub fn discard_notice(drawings: usize, words: [&str; 3], measure: &dyn TextMeasure, scale: Scale) -> Label {
    let text = words[drawings.min(words.len() - 1)].replace(PLACEHOLDER, &drawings.to_string());

    notice_saying(text, measure, scale)
}

pub fn notice_saying(text: String, measure: &dyn TextMeasure, scale: Scale) -> Label {
    let text_height = scale.px(TEXT_HEIGHT);
    let measured = measure.measure(&text, text_height);

    let size = Size {
        width: measured.width + 2 * scale.px(PADDING_X),
        height: measured.height + 2 * scale.px(PADDING_Y),
    };

    Label { text, area: Rect::sized(Point::default(), size), text_height }
}

pub fn report_saying(text: String, measure: &dyn TextMeasure, scale: Scale) -> Label {
    let notice = notice_saying(text, measure, scale);
    let mark_room = scale.px(MARK_LEFT + MARK + MARK_GAP) - scale.px(PADDING_X);

    Label {
        area: Rect { right: notice.area.right + mark_room, ..notice.area },
        ..notice
    }
}

pub fn report_parts(area: Rect, scale: Scale) -> (Rect, Rect) {
    let side = scale.px(MARK);
    let corner = Point {
        x: area.left + scale.px(MARK_LEFT),
        y: area.top + (area.height() - side) / 2,
    };
    let mark = Rect::sized(corner, Size { width: side, height: side });
    let words = Rect {
        left: mark.right + scale.px(MARK_GAP),
        right: area.right - scale.px(PADDING_X),
        ..area
    };

    (mark, words)
}
