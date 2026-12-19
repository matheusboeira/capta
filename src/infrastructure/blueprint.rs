use std::{
    cell::RefCell,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use crate::{
    application::ports::{ElementFinder, FoundElement},
    domain::{
        elements::Element,
        geometry::{Point, Rect},
        regions::regions,
    },
};

#[derive(Default)]
pub struct Blueprint {
    seen: RefCell<Seen>,
}

#[derive(Default)]
struct Seen {
    coming: Option<Receiver<Vec<Element>>>,
    elements: Vec<Element>,
    question: Option<(Point, Rect)>,
}

impl ElementFinder for Blueprint {
    fn start(&self, screen: &[u32], area: Rect) {
        let pixels = screen.to_vec();
        let (found, coming) = mpsc::channel();

        thread::spawn(move || {
            let elements = regions(&pixels, area.width()).elements();
            drop(pixels);
            let on_screen = |element: Element| Element { area: element.area.translated(area.origin()), ..element };
            let _ = found.send(elements.into_iter().map(on_screen).collect());
        });

        *self.seen.borrow_mut() = Seen { coming: Some(coming), ..Seen::default() };
    }

    fn look_for(&self, at: Point, window: Rect) {
        self.seen.borrow_mut().question = Some((at, window));
    }

    fn found(&self) -> Option<FoundElement> {
        let mut seen = self.seen.borrow_mut();
        seen.receive();

        if seen.coming.is_some() {
            return None;
        }

        let (at, window) = seen.question.take()?;

        Some(FoundElement { at, window, elements: seen.under(at, window) })
    }

    fn touching(&self, area: Rect) -> Vec<Rect> {
        let mut seen = self.seen.borrow_mut();
        seen.receive();

        let areas = seen.elements.iter().map(|element| element.area);

        areas.filter(|element| element.intersection(area).is_some()).collect()
    }
}

impl Seen {
    fn receive(&mut self) {
        let Some(coming) = self.coming.as_ref() else {
            return;
        };

        match coming.try_recv() {
            Ok(elements) => self.elements = elements,
            Err(TryRecvError::Disconnected) => self.elements.clear(),
            Err(TryRecvError::Empty) => return,
        }

        self.coming = None;
    }

    fn under(&self, at: Point, window: Rect) -> Vec<Element> {
        let under = self.elements.iter().filter(|element| element.area.contains(at));
        let inside = |element: &Element| Some(Element { area: element.area.intersection(window)?, ..*element });

        under.filter_map(inside).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    const WHITE: u32 = 0xFFFF_FFFF;
    const BLUE: u32 = 0xFF3B_82F6;
    const SCREEN: Rect = Rect { left: -100, top: 50, right: 60, bottom: 170 };
    const BUTTON_IN_FRAME: Rect = Rect { left: 20, top: 30, right: 90, bottom: 60 };
    const PATIENCE: Duration = Duration::from_secs(5);

    fn screen_with_a_button() -> Vec<u32> {
        let width = SCREEN.width();

        let is_on_button = |index: i32| BUTTON_IN_FRAME.contains(Point { x: index % width, y: index / width });

        (0..SCREEN.height() * width).map(|index| [WHITE, BLUE][usize::from(is_on_button(index))]).collect()
    }

    fn answer(blueprint: &Blueprint) -> FoundElement {
        let started = Instant::now();

        loop {
            if let Some(found) = blueprint.found() {
                return found;
            }

            assert!(started.elapsed() < PATIENCE);
            thread::yield_now();
        }
    }

    #[test]
    fn a_question_asked_while_the_screen_is_read_is_answered_on_screen_once_it_is_read() {
        let blueprint = Blueprint::default();
        blueprint.start(&screen_with_a_button(), SCREEN);
        let button = BUTTON_IN_FRAME.translated(SCREEN.origin());
        let at = button.center();
        blueprint.look_for(at, SCREEN);

        assert!(answer(&blueprint).elements.iter().any(|element| element.area == button));
    }

    #[test]
    fn once_the_screen_is_read_every_element_touching_an_area_is_handed_over_whole() {
        let blueprint = Blueprint::default();
        blueprint.start(&screen_with_a_button(), SCREEN);
        let button = BUTTON_IN_FRAME.translated(SCREEN.origin());
        blueprint.look_for(button.center(), SCREEN);
        answer(&blueprint);
        let corner = Rect { right: button.left + 5, bottom: button.top + 5, ..SCREEN };
        let away = Rect { right: button.left - 5, ..SCREEN };

        assert!(blueprint.touching(corner).contains(&button));
        assert!(!blueprint.touching(away).contains(&button));
    }

    #[test]
    fn an_element_is_cut_to_the_window_asked_about() {
        let blueprint = Blueprint::default();
        blueprint.start(&screen_with_a_button(), SCREEN);
        let button = BUTTON_IN_FRAME.translated(SCREEN.origin());
        let window = Rect { left: button.left + 10, ..SCREEN };
        let at = button.center();
        blueprint.look_for(at, window);

        let cut = Rect { left: button.left + 10, ..button };

        assert!(answer(&blueprint).elements.iter().any(|element| element.area == cut));
    }
}
