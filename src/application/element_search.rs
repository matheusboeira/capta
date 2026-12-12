use std::rc::Rc;

use super::ports::{ElementFinder, FoundElement};
use crate::domain::geometry::{Point, Rect};

pub struct ElementSearch {
    finder: Rc<dyn ElementFinder>,
    to_screen: Point,
    found: Option<FoundElement>,
    asked: Option<Point>,
}

impl ElementSearch {
    pub fn new(finder: Rc<dyn ElementFinder>, to_screen: Point) -> ElementSearch {
        ElementSearch { finder, to_screen, found: None, asked: None }
    }

    pub fn look_for(&mut self, at: Point, window: Rect) {
        if self.asked == Some(at) {
            return;
        }

        self.finder.look_for(at.translated(self.to_screen), window.translated(self.to_screen));
        self.asked = Some(at);
    }

    pub fn receive(&mut self) {
        let Some(found) = self.finder.found() else {
            return;
        };

        let to_overlay = self.to_screen.opposite();
        let window = found.window.translated(to_overlay);
        let at = found.at.translated(to_overlay);
        let element = found.element.and_then(|element| element.translated(to_overlay).intersection(window));
        self.found = Some(FoundElement { at, window, element });
        self.asked = self.asked.filter(|asked| *asked != at);
    }

    pub fn is_waiting(&self) -> bool {
        self.asked.is_some()
    }

    pub fn element_at(&self, at: Point, window: Rect) -> Option<Rect> {
        self.found.filter(|found| found.window == window)?.element.filter(|element| element.contains(at))
    }
}
