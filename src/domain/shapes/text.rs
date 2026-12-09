use super::{Canvas, Font, Shape};
use crate::domain::geometry::{Point, Rect, Size};

const BACKSPACE: u16 = 0x08;
const CARRIAGE_RETURN: u16 = 0x0D;
const EDITING_BOX_MARGIN: i32 = 3;

pub struct Text {
    at: Point,
    content: String,
    font: Font,
    extent: Size,
}

impl Text {
    pub fn new(at: Point, font: Font) -> Text {
        Text { at, content: String::new(), font, extent: Size::default() }
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn font(&self) -> Font {
        self.font
    }

    pub fn set_font(&mut self, font: Font) {
        self.font = font;
    }

    pub fn set_extent(&mut self, extent: Size) {
        self.extent = extent;
    }

    pub fn type_unit(&mut self, unit: u16) {
        match unit {
            BACKSPACE => {
                self.content.pop();
            }
            CARRIAGE_RETURN => self.content.push('\n'),
            _ => self.content.extend(char::from_u32(unit.into()).filter(|character| !character.is_control())),
        }
    }

    pub fn editing_box(&self) -> Rect {
        let size = Size {
            width: self.extent.width.max(self.font.height),
            height: self.extent.height.max(self.font.height),
        };

        Rect::sized(self.at, size).inflated(EDITING_BOX_MARGIN)
    }
}

impl Shape for Text {
    fn extend(&mut self, _to: Point) -> Rect {
        Rect::sized(self.at, Size::default())
    }

    fn bounds(&self) -> Rect {
        Rect::sized(self.at, self.extent)
    }

    fn is_visible(&self) -> bool {
        !self.content.trim().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        if self.content.is_empty() {
            return;
        }

        canvas.write(self.at, &self.content, self.font);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, RED, drawing_of, point};

    const FONT: Font = Font { color: RED, height: 20 };

    fn typed(units: impl IntoIterator<Item = u16>) -> Text {
        let mut text = Text::new(point(10, 10), FONT);

        for unit in units {
            text.type_unit(unit);
        }

        text
    }

    #[test]
    fn typing_handles_enter_backspace_and_control_keys() {
        let units = "ab".encode_utf16().chain([CARRIAGE_RETURN, u16::from(b'c'), BACKSPACE, 0x01, 0xE9]);

        assert_eq!(typed(units).content(), "ab\né");
    }

    #[test]
    fn blank_text_is_not_kept_and_draws_nothing() {
        let blank = typed("  ".encode_utf16());

        assert!(!blank.is_visible());
        assert!(drawing_of(&Text::new(point(0, 0), FONT)).is_empty());
    }

    #[test]
    fn text_is_written_at_its_corner_with_its_font() {
        let text = typed("hi".encode_utf16());

        assert_eq!(drawing_of(&text), vec![Drawn::Text(point(10, 10), "hi".to_owned(), FONT)]);
    }

    #[test]
    fn an_empty_editing_box_is_still_one_line_tall() {
        let text = Text::new(point(10, 10), FONT);

        assert_eq!(text.editing_box(), Rect { left: 7, top: 7, right: 33, bottom: 33 });
    }
}
