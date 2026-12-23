use super::notation::{Notation, Words, noted};
use super::{Canvas, Color, Font, Measure, Shape, Thickening, Tool};
use crate::domain::geometry::{Point, Rect, Size};

const BACKSPACE: u16 = 0x08;
const CARRIAGE_RETURN: u16 = 0x0D;
const EDITING_BOX_MARGIN: i32 = 3;
const MINIMUM_HEIGHT: i32 = 4;
const PLATE_SIDE_SHARE: i32 = 3;
const PLATE_EDGE_SHARE: i32 = 6;
const PLATE_RADIUS_SHARE: i32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backing {
    #[default]
    Bare,
    Plate,
}

impl Backing {
    pub fn other(self) -> Backing {
        match self {
            Backing::Bare => Backing::Plate,
            Backing::Plate => Backing::Bare,
        }
    }

    fn margin(self, height: i32) -> Size {
        match self {
            Backing::Bare => Size::default(),
            Backing::Plate => Size {
                width: height / PLATE_SIDE_SHARE,
                height: height / PLATE_EDGE_SHARE,
            },
        }
    }
}

#[derive(Clone)]
pub struct Text {
    at: Point,
    content: String,
    font: Font,
    backing: Backing,
    extent: Size,
}

impl Text {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Text {
            at: Point::read(words)?,
            content: String::read(words)?,
            font: Font::read(words)?,
            backing: Backing::read(words)?,
            extent: Size::read(words)?,
        }))
    }

    pub fn new(at: Point, font: Font) -> Text {
        Text {
            at,
            content: String::new(),
            font,
            backing: Backing::default(),
            extent: Size::default(),
        }
    }

    pub fn on(self, backing: Backing) -> Text {
        Text { backing, ..self }
    }

    pub fn backing(&self) -> Backing {
        self.backing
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

        self.backed(size).inflated(EDITING_BOX_MARGIN)
    }

    fn backed(&self, size: Size) -> Rect {
        let margin = self.backing.margin(self.font.height);
        let origin = Point { x: self.at.x - margin.width, y: self.at.y - margin.height };

        Rect::sized(
            origin,
            Size {
                width: size.width + 2 * margin.width,
                height: size.height + 2 * margin.height,
            },
        )
    }
}

impl Shape for Text {
    fn extend(&mut self, _to: Point) -> Rect {
        Rect::sized(self.at, Size::default())
    }

    fn bounds(&self) -> Rect {
        self.backed(self.extent)
    }

    fn is_visible(&self) -> bool {
        !self.content.trim().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        if self.content.is_empty() {
            return;
        }

        match self.backing {
            Backing::Bare => canvas.write(self.at, &self.content, self.font),
            Backing::Plate => {
                let words = Font { color: self.font.color.contrasting(), ..self.font };
                canvas.fill_rounded(self.bounds(), self.font.height / PLATE_RADIUS_SHARE, self.font.color);
                canvas.write(self.at, &self.content, words);
            }
        }
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        self.bounds().inflated(slop).contains(at)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Text { font: Font { color, ..self.font }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.font.color)
    }

    fn tool(&self) -> Tool {
        Tool::Text
    }

    fn editable_text(&self) -> Option<Text> {
        Some(self.clone())
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.font.height)
    }

    fn thickened(&self, by: Thickening, measure: Measure<'_>) -> Box<dyn Shape> {
        let height = by.text.stepped(self.font.height, by.steps);
        let extent = measure(&self.content, height);

        Box::new(Text { font: Font { height, ..self.font }, extent, ..self.clone() })
    }

    fn reshaped(&self, to: Rect, measure: Measure<'_>) -> Box<dyn Shape> {
        let height = (self.font.height * to.height() / self.bounds().height().max(1)).max(MINIMUM_HEIGHT);
        let margin = self.backing.margin(height);

        Box::new(Text {
            at: Point { x: to.left + margin.width, y: to.top + margin.height },
            font: Font { height, ..self.font },
            extent: measure(&self.content, height),
            ..self.clone()
        })
    }

    fn noted(&self) -> Option<String> {
        noted("text", &[&self.at, &self.content, &self.font, &self.backing, &self.extent])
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

    fn half_height_per_character(text: &str, height: i32) -> Size {
        Size { width: text.chars().count() as i32 * height / 2, height }
    }

    #[test]
    fn text_is_hit_anywhere_in_its_box_and_moves_by_its_corner() {
        let mut text = typed("hi".encode_utf16());
        text.set_extent(Size { width: 20, height: 20 });
        let moved = text.reshaped(text.bounds().translated(point(5, 0)), &half_height_per_character);

        assert!(text.is_hit(point(31, 15), 2));
        assert!(!text.is_hit(point(33, 15), 2));
        assert_eq!(drawing_of(moved.as_ref()), vec![Drawn::Text(point(15, 10), "hi".to_owned(), FONT)]);
    }

    #[test]
    fn a_taller_box_makes_the_text_taller_and_measures_it_again() {
        let mut text = typed("hi".encode_utf16());
        text.set_extent(Size { width: 20, height: 20 });
        let grown = text.reshaped(Rect { left: 10, top: 10, right: 30, bottom: 50 }, &half_height_per_character);
        let taller = Font { height: 40, ..FONT };

        assert_eq!(drawing_of(grown.as_ref()), vec![Drawn::Text(point(10, 10), "hi".to_owned(), taller)]);
        assert_eq!(grown.bounds(), Rect { left: 10, top: 10, right: 50, bottom: 50 });
    }

    #[test]
    fn a_plate_takes_the_color_and_turns_the_words_readable_over_it() {
        let mut text = typed("hi".encode_utf16()).on(Backing::Plate);
        text.set_extent(Size { width: 20, height: 20 });
        let plate = Rect { left: 4, top: 7, right: 36, bottom: 33 };
        let words = Font { color: RED.contrasting(), ..FONT };

        assert_eq!(text.bounds(), plate);
        assert_eq!(
            drawing_of(&text),
            vec![Drawn::Rounded(plate, 5, RED), Drawn::Text(point(10, 10), "hi".to_owned(), words)]
        );
    }

    #[test]
    fn a_text_on_a_plate_moves_without_changing_size_and_is_hit_on_the_plate() {
        let mut text = typed("hi".encode_utf16()).on(Backing::Plate);
        text.set_extent(half_height_per_character("hi", 20));
        let moved = text.reshaped(text.bounds().translated(point(5, 7)), &half_height_per_character);

        assert_eq!(moved.bounds(), text.bounds().translated(point(5, 7)));
        assert!(text.is_hit(point(5, 8), 0));
    }

    #[test]
    fn an_empty_editing_box_is_still_one_line_tall() {
        let text = Text::new(point(10, 10), FONT);

        assert_eq!(text.editing_box(), Rect { left: 7, top: 7, right: 33, bottom: 33 });
    }
}
