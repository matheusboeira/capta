use super::{chrome::Label, ports::TextMeasure};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    texts::PLACEHOLDER,
};

const PADDING_X: i32 = 12;
const PADDING_Y: i32 = 7;
const TEXT_HEIGHT: i32 = 13;

pub fn discard_notice(drawings: usize, words: [&str; 2], measure: &dyn TextMeasure, scale: Scale) -> Label {
    let text = words[usize::from(drawings > 1)].replace(PLACEHOLDER, &drawings.to_string());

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
