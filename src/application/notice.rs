use std::mem;

use super::{chrome::Label, ports::TextMeasure, session::Ending};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    texts::PLACEHOLDER,
};

const PLAIN_PADDING: Size = Size { width: 14, height: 7 };
const PLAIN_TEXT: i32 = 13;
const HEIGHT: i32 = 34;
const PADDING: i32 = 16;
const GAP: i32 = 12;
const DONE_SIGN: i32 = 16;
const DONE_TEXT: f32 = 13.5;
const HINT_SIGN: i32 = 15;
const HINT_TEXT: f32 = 12.8;
const CLOSING_HEIGHT: i32 = 44;
const CLOSING_LEFT: i32 = 18;
const CLOSING_RIGHT: i32 = 7;
const CLOSING_TEXT: f32 = 13.2;
const BUTTON_HEIGHT: i32 = 30;
const BUTTON_PADDING: i32 = 15;
const BUTTON_ICON: i32 = 16;
const BUTTON_GAP: i32 = 8;
const BUTTON_TEXT: f32 = 13.0;
const SHADOW_REACH: i32 = 34;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLook {
    Plain,
    Floating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Done,
    Pen,
    Strip,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeepButton {
    pub area: Rect,
    pub icon: Rect,
    pub words: Label,
    pub ending: Ending,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub area: Rect,
    pub reach: i32,
    pub look: NoticeLook,
    pub sign: Option<(Sign, Rect)>,
    pub words: Label,
    pub button: Option<KeepButton>,
}

impl Notice {
    pub fn at(self, origin: Point) -> Notice {
        let by = Point { x: origin.x - self.area.left, y: origin.y - self.area.top };
        let moved = |label: Label| Label { area: label.area.translated(by), ..label };

        Notice {
            area: self.area.translated(by),
            reach: self.reach,
            look: self.look,
            sign: self.sign.map(|(sign, area)| (sign, area.translated(by))),
            words: moved(self.words),
            button: self.button.map(|button| KeepButton {
                area: button.area.translated(by),
                icon: button.icon.translated(by),
                words: moved(button.words),
                ..button
            }),
        }
    }

    pub fn painted_area(&self) -> Rect {
        self.area.inflated(self.reach)
    }

    pub fn ending_at(&self, at: Point) -> Option<Ending> {
        self.button.as_ref().filter(|button| button.area.contains(at)).map(|button| button.ending)
    }

    pub fn hover(&mut self, at: Option<Point>) -> bool {
        let Some(button) = &mut self.button else {
            return false;
        };

        let is_hovered = at.is_some_and(|at| button.area.contains(at));

        mem::replace(&mut button.is_hovered, is_hovered) != is_hovered
    }
}

#[derive(Default)]
pub struct Notices {
    notice: Option<Notice>,
    report: Option<Notice>,
    finding: Option<Notice>,
    is_finding_new: bool,
}

impl Notices {
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn report(&self) -> Option<&Notice> {
        self.report.as_ref()
    }

    pub fn finding(&self) -> Option<&Notice> {
        self.finding.as_ref()
    }

    pub fn takes_finding(&mut self) -> bool {
        mem::take(&mut self.is_finding_new)
    }

    pub fn hover(&mut self, at: Option<Point>) -> Option<Rect> {
        let notice = self.notice.as_mut()?;

        notice.hover(at).then_some(notice.area)
    }

    pub fn show_finding(&mut self, finding: Option<Notice>) -> Vec<Rect> {
        self.is_finding_new = finding.is_some();

        replaced(&mut self.finding, finding)
    }

    pub fn show_notice(&mut self, notice: Option<Notice>) -> Vec<Rect> {
        replaced(&mut self.notice, notice)
    }

    pub fn show_report(&mut self, report: Option<Notice>) -> Vec<Rect> {
        replaced(&mut self.report, report)
    }
}

pub fn replaced(shown: &mut Option<Notice>, next: Option<Notice>) -> Vec<Rect> {
    let before = mem::replace(shown, next);

    [&before, shown].into_iter().flatten().map(Notice::painted_area).collect()
}

pub fn discarding(drawings: usize, words: [&str; 3]) -> String {
    words[drawings.min(words.len() - 1)].replace(PLACEHOLDER, &drawings.to_string())
}

pub struct NoticeWriter<'a> {
    pub measure: &'a dyn TextMeasure,
    pub scale: Scale,
}

impl NoticeWriter<'_> {
    pub fn plain(&self, text: String) -> Notice {
        let text_height = self.scale.px(PLAIN_TEXT);
        let measured = self.measure.measure(&text, text_height);

        let size = Size {
            width: measured.width + 2 * self.scale.px(PLAIN_PADDING.width),
            height: measured.height + 2 * self.scale.px(PLAIN_PADDING.height),
        };

        let area = Rect::sized(Point::default(), size);

        Notice {
            area,
            reach: 0,
            look: NoticeLook::Plain,
            sign: None,
            words: Label { text, area, text_height },
            button: None,
        }
    }

    pub fn floating(&self, text: String) -> Notice {
        let words = self.words(text, HINT_TEXT, (self.scale.px(PADDING), self.scale.px(HEIGHT)));

        self.closed(None, words)
    }

    pub fn done(&self, text: String) -> Notice {
        self.signed((Sign::Done, DONE_SIGN), text, DONE_TEXT)
    }

    pub fn hint(&self, sign: Sign, text: &str) -> Notice {
        self.signed((sign, HINT_SIGN), text.to_owned(), HINT_TEXT)
    }

    pub fn closing(&self, text: String, (label, ending): (&str, Ending)) -> Notice {
        let height = self.scale.px(CLOSING_HEIGHT);
        let words = self.words(text, CLOSING_TEXT, (self.scale.px(CLOSING_LEFT), height));
        let button = self.keep_button(words.area.right + self.scale.px(GAP), (label, ending));
        let right = button.area.right + self.scale.px(CLOSING_RIGHT);

        Notice {
            area: Rect { left: 0, right, ..words.area },
            reach: self.scale.px(SHADOW_REACH),
            look: NoticeLook::Floating,
            sign: None,
            words,
            button: Some(button),
        }
    }

    fn signed(&self, (sign, side): (Sign, i32), text: String, text_height: f32) -> Notice {
        let (height, side) = (self.scale.px(HEIGHT), self.scale.px(side));
        let mark = self.square(self.scale.px(PADDING), side, height);
        let words = self.words(text, text_height, (mark.right + self.scale.px(GAP), height));

        self.closed(Some((sign, mark)), words)
    }

    fn closed(&self, sign: Option<(Sign, Rect)>, words: Label) -> Notice {
        let right = words.area.right + self.scale.px(PADDING);

        Notice {
            area: Rect { left: 0, right, ..words.area },
            reach: self.scale.px(SHADOW_REACH),
            look: NoticeLook::Floating,
            sign,
            words,
            button: None,
        }
    }

    fn keep_button(&self, left: i32, (label, ending): (&str, Ending)) -> KeepButton {
        let height = self.scale.px(BUTTON_HEIGHT);
        let down = Point { x: 0, y: (self.scale.px(CLOSING_HEIGHT) - height) / 2 };
        let icon = self.square(left + self.scale.px(BUTTON_PADDING), self.scale.px(BUTTON_ICON), height);
        let words = self.words(label.to_owned(), BUTTON_TEXT, (icon.right + self.scale.px(BUTTON_GAP), height));

        let area = Rect {
            left,
            right: words.area.right + self.scale.px(BUTTON_PADDING),
            ..words.area
        };

        KeepButton {
            area: area.translated(down),
            icon: icon.translated(down),
            words: Label { area: words.area.translated(down), ..words },
            ending,
            is_hovered: false,
        }
    }

    fn square(&self, left: i32, side: i32, height: i32) -> Rect {
        Rect::sized(Point { x: left, y: (height - side) / 2 }, Size { width: side, height: side })
    }

    fn words(&self, text: String, text_height: f32, (left, height): (i32, i32)) -> Label {
        let text_height = self.scale.nearest_px(text_height);
        let width = self.measure.measure(&text, text_height).width;

        Label {
            text,
            area: Rect::sized(Point { x: left, y: 0 }, Size { width, height }),
            text_height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TenPerLetter;

    impl TextMeasure for TenPerLetter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 10 * text.len() as i32, height }
        }
    }

    const WRITER: NoticeWriter = NoticeWriter { measure: &TenPerLetter, scale: Scale::from_dpi(96) };

    #[test]
    fn the_button_of_the_closing_notice_keeps_and_everything_moves_with_it() {
        let notice = WRITER.closing("Close".into(), ("Save", Ending::Save)).at(Point { x: 100, y: 200 });
        let button = notice.button.clone().unwrap();

        assert_eq!(notice.area, Rect { left: 100, top: 200, right: 281, bottom: 244 });
        assert_eq!(button.area, Rect { left: 180, top: 207, right: 274, bottom: 237 });
        assert_eq!(notice.ending_at(button.area.center()), Some(Ending::Save));
        assert_eq!(notice.ending_at(notice.words.area.center()), None);
    }

    #[test]
    fn the_sign_and_the_words_of_a_notice_stand_the_same_distance_from_its_ends() {
        let notice = WRITER.done("Done".into());
        let (_, sign) = notice.sign.unwrap();

        assert_eq!(sign.left - notice.area.left, notice.area.right - notice.words.area.right);
        assert_eq!(sign.center().y, notice.area.center().y);
    }

    #[test]
    fn the_button_lights_only_under_the_pointer() {
        let mut notice = WRITER.closing("Close".into(), ("Save", Ending::Save));
        let on_the_button = notice.button.as_ref().map(|button| button.area.center());

        assert!(notice.hover(on_the_button));
        assert!(!notice.hover(on_the_button));
        assert!(notice.hover(None));
    }
}
