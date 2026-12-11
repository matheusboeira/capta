use crate::domain::{
    shapes::{Stroke, Tool},
    texts::Texts,
    toolbar::{Button, Menu},
};

pub fn tip_text(button: Button, texts: &'static Texts) -> &'static str {
    match button {
        Button::Tool(Tool::Stroke(Stroke::Pen)) => texts.pen,
        Button::Tool(Tool::Stroke(Stroke::Line)) => texts.line,
        Button::Tool(Tool::Stroke(Stroke::Arrow)) => texts.arrow,
        Button::Tool(Tool::Stroke(Stroke::Rectangle)) => texts.rectangle,
        Button::Tool(Tool::Stroke(Stroke::Ellipse)) => texts.ellipse,
        Button::Tool(Tool::Stroke(Stroke::Marker)) => texts.marker,
        Button::Tool(Tool::Stroke(Stroke::Pixelate)) => texts.pixelate,
        Button::Tool(Tool::Stroke(Stroke::Spotlight)) => texts.spotlight,
        Button::Tool(Tool::Text) => texts.text,
        Button::Tool(Tool::Badge) => texts.badge,
        Button::Color(index) => texts.colors.get(index).copied().unwrap_or_default(),
        Button::Size(index) => texts.sizes.get(index).copied().unwrap_or_default(),
        Button::Open(Menu::Style) => texts.style,
        Button::Open(Menu::Lines | Menu::Boxes) => texts.more_shapes,
        Button::Open(Menu::Effects) => texts.more_effects,
        Button::Open(Menu::Endings) => texts.more_endings,
        Button::Undo => texts.undo,
        Button::Redo => texts.redo,
        Button::Copy => texts.copy,
        Button::CopyText => texts.copy_text,
        Button::Save => texts.save,
        Button::Pin => texts.pin,
        Button::Scroll => texts.scroll,
        Button::Close => texts.close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::{ENGLISH, PORTUGUESE};

    #[test]
    fn tips_follow_the_language() {
        let pen = Button::Tool(Tool::Stroke(Stroke::Pen));

        assert_eq!(tip_text(pen, &PORTUGUESE), "Caneta (P)");
        assert_eq!(tip_text(pen, &ENGLISH), "Pen (P)");
        assert_eq!(tip_text(Button::Size(2), &PORTUGUESE), "Grande");
        assert_eq!(tip_text(Button::Color(3), &ENGLISH), "Blue");
    }
}
