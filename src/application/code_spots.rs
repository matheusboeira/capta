use std::rc::Rc;

use super::{
    code_chip::{CodeAction, CodeChip},
    ports::TextMeasure,
    private_spots::LARGEST_READ,
};
use crate::domain::{code_content::CodeContent, geometry::Rect, qr::QrCode};

pub struct FoundCode {
    pub area: Rect,
    pub text: String,
    pub content: CodeContent,
    pub chip: CodeChip,
}

#[derive(Default)]
pub struct CodeSpots {
    strong: Option<Rc<dyn TextMeasure>>,
    asked: Option<Rect>,
    is_reading: bool,
    found: Vec<FoundCode>,
    pointed: Option<Rect>,
    hovered: Option<CodeAction>,
}

impl CodeSpots {
    pub fn show_with(&mut self, strong: Rc<dyn TextMeasure>) {
        self.strong = Some(strong);
    }

    pub fn strong(&self) -> Option<Rc<dyn TextMeasure>> {
        self.strong.clone()
    }

    pub fn ask_about(&mut self, area: Rect) -> Option<Rect> {
        let was_read = self.asked.is_some_and(|asked| asked.union(area) == asked);

        if self.strong.is_none() || self.is_reading || was_read || area.pixel_count() > LARGEST_READ {
            return None;
        }

        self.asked = Some(area);
        self.is_reading = true;

        Some(area)
    }

    pub fn receive(&mut self, codes: Vec<QrCode>, chip_of: impl Fn(&CodeContent) -> CodeChip) {
        let Some(area) = self.asked.filter(|_| self.is_reading) else {
            return;
        };

        let placed = |code: QrCode| {
            let content = CodeContent::of(&code.text);

            FoundCode {
                area: code.area.translated(area.origin()),
                chip: chip_of(&content),
                content,
                text: code.text,
            }
        };

        self.found = codes.into_iter().map(placed).collect();
        self.is_reading = false;
    }

    pub fn inside(&self, area: Rect) -> impl Iterator<Item = &FoundCode> {
        self.found.iter().filter(move |code| code.area.union(area) == area)
    }

    pub fn told_in(&self, area: Rect) -> Option<&FoundCode> {
        let pointed = self.inside(area).find(|code| Some(code.area) == self.pointed);

        pointed.or_else(|| self.inside(area).next())
    }

    pub fn point_at(&mut self, code: Rect) {
        self.pointed = Some(code);
    }

    pub fn hover(&mut self, action: Option<CodeAction>) {
        self.hovered = action;
    }

    pub fn hovered(&self) -> Option<CodeAction> {
        self.hovered
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::{chrome::Label, code_chip::ChipKind},
        domain::geometry::{Point, Size},
    };

    const AREA: Rect = Rect { left: 100, top: 200, right: 700, bottom: 500 };

    struct NoWidth;

    impl TextMeasure for NoWidth {
        fn measure(&self, _text: &str, height: i32) -> Size {
            Size { width: 0, height }
        }
    }

    fn code(text: &str, left: i32) -> QrCode {
        QrCode {
            text: text.into(),
            area: Rect { left, top: 10, right: left + 80, bottom: 90 },
        }
    }

    fn showing() -> CodeSpots {
        let mut spots = CodeSpots::default();
        spots.show_with(Rc::new(NoWidth));

        spots
    }

    fn no_chip(_content: &CodeContent) -> CodeChip {
        let nothing = Label { text: String::new(), area: Rect::default(), text_height: 0 };

        CodeChip {
            kind: ChipKind::Text,
            panel: Rect::default(),
            icon: Rect::default(),
            name: nothing.clone(),
            rest: nothing,
            doubt: None,
            buttons: Vec::new(),
        }
    }

    fn told(spots: &CodeSpots, area: Rect) -> Option<&str> {
        spots.told_in(area).map(|code| code.text.as_str())
    }

    #[test]
    fn an_area_is_read_once_and_again_only_when_it_grows() {
        let mut spots = showing();
        let (smaller, wider) = (Rect { right: 600, ..AREA }, Rect { right: 900, ..AREA });

        assert_eq!(spots.ask_about(AREA), Some(AREA));
        assert_eq!(spots.ask_about(wider), None);

        spots.receive(Vec::new(), no_chip);

        assert_eq!([AREA, smaller].map(|area| spots.ask_about(area)), [None; 2]);
        assert_eq!(spots.ask_about(wider), Some(wider));
    }

    #[test]
    fn nothing_is_read_where_codes_are_not_shown_or_the_area_is_too_large() {
        let page = Rect { left: 0, top: 0, right: 1920, bottom: 20_000 };

        assert_eq!(CodeSpots::default().ask_about(AREA), None);
        assert_eq!(showing().ask_about(page), None);
    }

    #[test]
    fn the_first_code_is_told_until_another_is_pointed_at() {
        let mut spots = showing();
        spots.ask_about(AREA);
        spots.receive(vec![code("a", 20), code("b", 300)], no_chip);

        assert_eq!(spots.found[1].area.origin(), Point { x: 400, y: 210 });
        assert_eq!(told(&spots, AREA), Some("a"));

        spots.point_at(spots.found[1].area);

        assert_eq!(told(&spots, AREA), Some("b"));
        assert_eq!(told(&spots, Rect { right: 300, ..AREA }), Some("a"));
        assert_eq!(told(&spots, Rect { left: 150, right: 300, ..AREA }), None);
    }
}
