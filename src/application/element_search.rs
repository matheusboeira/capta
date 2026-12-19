use std::rc::Rc;

use super::ports::ElementFinder;
use crate::domain::{
    elements::Element,
    geometry::{Point, Rect},
};

pub struct ElementSearch {
    finder: Rc<dyn ElementFinder>,
    to_screen: Point,
    known: Vec<(Rect, Element)>,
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
        self.receive();
    }

    pub fn receive(&mut self) {
        let Some(found) = self.finder.found() else {
            return;
        };

        let to_overlay = self.to_screen.opposite();
        let window = found.window.translated(to_overlay);
        let at = found.at.translated(to_overlay);
        let elements = found.elements.iter().filter_map(|element| on_overlay(*element, to_overlay, window));
        let mut fresh: Vec<(Rect, Element)> = elements.map(|element| (window, element)).collect();
        fresh.retain(|known| !self.known.contains(known));
        self.known.extend(fresh);
        self.asked = self.asked.filter(|asked| *asked != at);
    }

    pub fn is_waiting(&self) -> bool {
        self.asked.is_some()
    }

    pub fn elements_touching(&self, area: Rect) -> Vec<Rect> {
        let to_overlay = self.to_screen.opposite();
        let touching = self.finder.touching(area.translated(self.to_screen));

        touching.into_iter().map(|element| element.translated(to_overlay)).collect()
    }

    pub fn elements_at(&self, at: Point, window: Rect) -> Vec<Element> {
        let in_window = self.known.iter().filter(|(known_window, _)| *known_window == window);
        let is_inside = |element: &Element| element.area.contains(at) && element.area != window;
        let under_pointer = in_window.map(|(_, element)| *element).filter(is_inside);
        let mut innermost_first: Vec<Element> = under_pointer.collect();
        innermost_first.sort_unstable_by_key(|element| element.area.pixel_count());

        innermost_first
    }
}

fn on_overlay(element: Element, to_overlay: Point, window: Rect) -> Option<Element> {
    let area = element.area.translated(to_overlay).intersection(window)?;

    Some(Element { area, ..element })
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
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, _at: Point, _window: Rect) {}

        fn found(&self) -> Option<FoundElement> {
            self.0.borrow_mut().pop()
        }

        fn touching(&self, _area: Rect) -> Vec<Rect> {
            Vec::new()
        }
    }

    fn answer(at: Point, element: Rect) -> FoundElement {
        FoundElement { at, window: WINDOW, elements: vec![Element::plain(element)] }
    }

    #[test]
    fn every_element_found_stays_known_and_the_ones_under_the_pointer_come_innermost_first() {
        let card_spot = Point { x: 250, y: 200 };
        let button_spot = Point { x: 150, y: 145 };
        let answers = Answers(RefCell::new(vec![answer(button_spot, BUTTON), answer(card_spot, CARD)]));
        let mut search = ElementSearch::new(Rc::new(answers), Point::default());
        search.receive();
        search.receive();

        let areas_at = |at: Point, window: Rect| -> Vec<Rect> {
            search.elements_at(at, window).iter().map(|element| element.area).collect()
        };

        assert_eq!(areas_at(Point { x: 130, y: 140 }, WINDOW), vec![BUTTON, CARD]);
        assert_eq!(areas_at(Point { x: 290, y: 110 }, WINDOW), vec![CARD]);
        assert_eq!(areas_at(Point { x: 500, y: 500 }, WINDOW), Vec::<Rect>::new());
        assert_eq!(areas_at(Point { x: 130, y: 140 }, CARD), Vec::<Rect>::new());
    }
}
