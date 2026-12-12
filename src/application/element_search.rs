use std::rc::Rc;

use super::ports::ElementFinder;
use crate::domain::geometry::{Point, Rect};

pub struct ElementSearch {
    finder: Rc<dyn ElementFinder>,
    to_screen: Point,
    known: Vec<(Rect, Rect)>,
    asked: Option<Point>,
}

impl ElementSearch {
    pub fn new(finder: Rc<dyn ElementFinder>, to_screen: Point) -> ElementSearch {
        ElementSearch { finder, to_screen, known: Vec::new(), asked: None }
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
        self.asked = self.asked.filter(|asked| *asked != at);

        if let Some(element) = element.filter(|element| !self.known.contains(&(window, *element))) {
            self.known.push((window, element));
        }
    }

    pub fn is_waiting(&self) -> bool {
        self.asked.is_some()
    }

    pub fn element_at(&self, at: Point, window: Rect) -> Option<Rect> {
        let in_window = self.known.iter().filter(|(known_window, _)| *known_window == window);
        let under_pointer = in_window.map(|(_, element)| *element).filter(|element| element.contains(at));

        under_pointer.min_by_key(|element| element.pixel_count())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::application::ports::FoundElement;

    const WINDOW: Rect = Rect { left: 0, top: 0, right: 800, bottom: 600 };
    const CARD: Rect = Rect { left: 100, top: 100, right: 300, bottom: 250 };
    const BUTTON: Rect = Rect { left: 120, top: 130, right: 180, bottom: 160 };

    struct Answers(RefCell<Vec<FoundElement>>);

    impl ElementFinder for Answers {
        fn forget_windows(&self) {}

        fn look_for(&self, _at: Point, _window: Rect) {}

        fn found(&self) -> Option<FoundElement> {
            self.0.borrow_mut().pop()
        }
    }

    fn answer(at: Point, element: Rect) -> FoundElement {
        FoundElement { at, window: WINDOW, element: Some(element) }
    }

    #[test]
    fn every_element_found_stays_known_and_the_smallest_under_the_pointer_wins() {
        let card_spot = Point { x: 250, y: 200 };
        let button_spot = Point { x: 150, y: 145 };
        let answers = Answers(RefCell::new(vec![answer(button_spot, BUTTON), answer(card_spot, CARD)]));
        let mut search = ElementSearch::new(Rc::new(answers), Point::default());
        search.receive();
        search.receive();

        assert_eq!(search.element_at(Point { x: 130, y: 140 }, WINDOW), Some(BUTTON));
        assert_eq!(search.element_at(Point { x: 290, y: 110 }, WINDOW), Some(CARD));
        assert_eq!(search.element_at(Point { x: 500, y: 500 }, WINDOW), None);
        assert_eq!(search.element_at(Point { x: 130, y: 140 }, CARD), None);
    }
}
