use std::rc::Rc;

use super::ports::TextMeasure;
use crate::domain::{
    geometry::{Rect, Size},
    layers::{Layer, is_same},
    shapes::Text,
};

pub struct TextEditing {
    measure: Rc<dyn TextMeasure>,
    text: Option<Text>,
    reopened: Option<Layer>,
}

impl TextEditing {
    pub fn new(measure: Rc<dyn TextMeasure>) -> TextEditing {
        TextEditing { measure, text: None, reopened: None }
    }

    pub fn text(&self) -> Option<&Text> {
        self.text.as_ref()
    }

    pub fn is_typing(&self) -> bool {
        self.text.is_some()
    }

    pub fn is_reopened(&self, layer: &Layer) -> bool {
        is_same(Some(layer), self.reopened.as_ref())
    }

    pub fn start(&mut self, mut text: Text) -> Rect {
        text.set_extent(self.measured(&text));
        let editing_box = text.editing_box();
        self.text = Some(text);

        editing_box
    }

    pub fn reopen(&mut self, layer: Layer, text: Text) -> [Rect; 2] {
        let changed = [layer.bounds(), text.editing_box()];
        self.text = Some(text);
        self.reopened = Some(layer);

        changed
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut Text)) -> Option<Rect> {
        let text = self.text.as_mut()?;
        let before = text.editing_box();
        change(text);
        text.set_extent(self.measure.measure(text.content(), text.font().height));

        Some(before.union(text.editing_box()))
    }

    pub fn finish(&mut self) -> Option<(Text, Option<Layer>)> {
        let text = self.text.take()?;

        Some((text, self.reopened.take()))
    }

    fn measured(&self, text: &Text) -> Size {
        self.measure.measure(text.content(), text.font().height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Point,
        shapes::{Font, PALETTE},
    };

    struct TenPerCharacter;

    impl TextMeasure for TenPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * 10, height }
        }
    }

    #[test]
    fn typing_grows_the_box_and_finishing_hands_back_the_text_and_the_layer_it_reopened() {
        let mut editing = TextEditing::new(Rc::new(TenPerCharacter));
        let font = Font { color: PALETTE[0], height: 20 };
        editing.start(Text::new(Point::default(), font));
        let grown = editing.edit(|text| "abc".encode_utf16().for_each(|unit| text.type_unit(unit)));
        let (typed, original) = editing.finish().unwrap();
        let layer: Layer = Rc::new(typed.clone());
        editing.reopen(Rc::clone(&layer), typed);

        assert!(grown.unwrap().width() >= 30);
        assert!(original.is_none());
        assert!(editing.is_reopened(&layer) && editing.is_typing());
        assert!(is_same(editing.finish().unwrap().1.as_ref(), Some(&layer)));
        assert!(!editing.is_typing() && editing.edit(|text| text.type_unit(u16::from(b'x'))).is_none());
    }
}
