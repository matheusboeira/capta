use super::element_search::ElementSearch;
use crate::domain::{
    elements::{Element, first_lit},
    geometry::{Point, Rect},
};

#[derive(Default)]
pub struct WindowTargets {
    windows: Vec<Rect>,
    elements: Option<ElementSearch>,
    level: usize,
    innermost: Option<Rect>,
    under_pointer: Option<Rect>,
}

impl WindowTargets {
    pub fn keep_windows(&mut self, windows: Vec<Rect>) {
        self.windows = windows;
    }

    pub fn search_with(&mut self, search: ElementSearch) {
        self.elements = Some(search);
    }

    pub fn receive(&mut self) -> bool {
        let Some(search) = self.elements.as_mut() else {
            return false;
        };

        search.receive();

        true
    }

    pub fn is_waiting(&self) -> bool {
        self.elements.as_ref().is_some_and(ElementSearch::is_waiting)
    }

    pub fn target_at(&self, at: Point) -> Option<Rect> {
        self.window_under(at).map(|window| self.element_or(window, at))
    }

    pub fn window_under_pointer(&self) -> Option<Rect> {
        self.under_pointer
    }

    pub fn point_at(&mut self, at: Point, selects_window: bool) {
        let window = selects_window.then(|| self.window_under(at)).flatten();
        self.under_pointer = window;

        let (Some(search), Some(window)) = (self.elements.as_mut(), window) else {
            return;
        };

        search.look_for(at, window);
    }

    pub fn climb(&mut self, steps: i32, at: Point) -> Option<Rect> {
        let window = self.under_pointer?;
        let outermost = self.levels_at(window, at).len() - 1;
        self.level = self.level.saturating_add_signed(steps as isize).min(outermost);

        Some(self.element_or(window, at))
    }

    pub fn lit(&mut self, at: Option<Point>) -> Option<Rect> {
        let under = self.under_pointer.zip(at);
        let levels = under.map(|(window, at)| self.levels_at(window, at));
        let innermost = levels.as_ref().map(|levels| levels[0].area);

        if innermost != self.innermost {
            self.innermost = innermost;
            self.level = levels.as_deref().map_or(0, first_lit);
        }

        under.map(|(window, at)| self.element_or(window, at))
    }

    pub fn elements_touching(&self, area: Rect) -> Option<Vec<Rect>> {
        self.elements.as_ref().map(|search| search.elements_touching(area))
    }

    pub fn magnet_targets(&self, near: Rect) -> Option<Vec<Rect>> {
        let mut targets = self.elements_touching(near)?;
        targets.extend(self.windows.iter().filter(|window| window.intersection(near).is_some()));

        Some(targets)
    }

    pub fn shows(&self, target: Rect, at: Point) -> bool {
        !self.windows.contains(&target) || self.window_under(at) == Some(target)
    }

    fn window_under(&self, at: Point) -> Option<Rect> {
        self.windows.iter().copied().find(|window| window.contains(at))
    }

    fn element_or(&self, window: Rect, at: Point) -> Rect {
        let levels = self.levels_at(window, at);

        levels[self.level.min(levels.len() - 1)].area
    }

    fn levels_at(&self, window: Rect, at: Point) -> Vec<Element> {
        let mut levels = self.elements.as_ref().map(|search| search.elements_at(at, window)).unwrap_or_default();
        levels.push(Element::plain(window));

        levels
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use super::*;
    use crate::application::ports::{ElementFinder, FoundElement};

    const WINDOW: Rect = Rect { left: 0, top: 0, right: 400, bottom: 300 };
    const INSIDE: Point = Point { x: 100, y: 100 };
    const BUTTON: Rect = Rect { left: 60, top: 80, right: 180, bottom: 112 };
    const LABEL: Rect = Rect { left: 80, top: 90, right: 160, bottom: 102 };

    struct ButtonWithLabel(RefCell<Option<FoundElement>>);

    impl ElementFinder for ButtonWithLabel {
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, at: Point, window: Rect) {
            let button = Element { area: BUTTON, is_lit_before_its_inside: true };
            let elements = vec![Element::plain(LABEL), button];
            *self.0.borrow_mut() = Some(FoundElement { at, window, elements });
        }

        fn found(&self) -> Option<FoundElement> {
            self.0.borrow_mut().take()
        }

        fn touching(&self, _area: Rect) -> Vec<Rect> {
            Vec::new()
        }
    }

    #[test]
    fn a_button_lights_before_its_label_and_the_wheel_turned_back_reaches_the_label() {
        let mut targets = WindowTargets::default();
        targets.keep_windows(vec![WINDOW]);
        let finder = Rc::new(ButtonWithLabel(RefCell::new(None)));
        targets.search_with(ElementSearch::new(finder, Point::default()));
        targets.point_at(INSIDE, true);

        assert_eq!(targets.lit(Some(INSIDE)), Some(BUTTON));
        assert_eq!(targets.climb(-1, INSIDE), Some(LABEL));
        assert_eq!(targets.climb(2, INSIDE), Some(WINDOW));
    }

    #[test]
    fn a_window_lights_up_only_while_the_pointer_may_pick_it_and_the_wheel_cannot_climb_past_it() {
        let mut targets = WindowTargets::default();
        targets.keep_windows(vec![WINDOW]);
        targets.point_at(INSIDE, false);
        let unpicked = targets.lit(Some(INSIDE));
        targets.point_at(INSIDE, true);

        assert_eq!(unpicked, None);
        assert_eq!(targets.lit(Some(INSIDE)), Some(WINDOW));
        assert_eq!(targets.climb(5, INSIDE), Some(WINDOW));
        assert_eq!(targets.target_at(Point { x: 500, y: 100 }), None);
    }
}
