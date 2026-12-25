use crate::domain::{geometry::Rect, toolbar::Button};

pub type Hovered = (Button, Rect);

#[derive(Default)]
pub struct BarHover {
    hovered: Option<Hovered>,
    is_tip_shown: bool,
}

impl BarHover {
    pub fn hovered(&self) -> Option<Hovered> {
        self.hovered
    }

    pub fn point_at(&mut self, hovered: Option<Hovered>) -> Vec<Rect> {
        let changed = [self.hovered, hovered].into_iter().flatten().map(|(_, area)| area).collect();
        self.is_tip_shown = self.is_tip_shown && hovered.is_some();
        self.hovered = hovered;

        changed
    }

    pub fn show_tip(&mut self, may_show: bool) {
        self.is_tip_shown = self.hovered.is_some() && may_show;
    }

    pub fn hide_tip(&mut self) {
        self.is_tip_shown = false;
    }

    pub fn tip_on(&self) -> Option<Hovered> {
        let tells_what_it_does = |button: Button| matches!(button, Button::FindData | Button::HideData);

        self.hovered.filter(|(button, _)| self.is_tip_shown && !tells_what_it_does(*button))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNDO: Hovered = (Button::Undo, Rect { left: 0, top: 0, right: 20, bottom: 20 });
    const REDO: Hovered = (Button::Redo, Rect { left: 20, top: 0, right: 40, bottom: 20 });
    const HIDE_DATA: Hovered = (Button::HideData, Rect { left: 40, top: 0, right: 90, bottom: 20 });

    #[test]
    fn a_shown_tip_follows_the_pointer_across_buttons_and_goes_when_it_leaves_the_bar() {
        let mut hover = BarHover::default();
        hover.point_at(Some(UNDO));
        let before_asked = hover.tip_on();
        hover.show_tip(true);
        let changed = hover.point_at(Some(REDO));
        let moved = hover.tip_on();
        hover.point_at(None);
        let left = hover.tip_on();
        hover.point_at(Some(UNDO));

        assert_eq!(before_asked, None);
        assert_eq!(changed, vec![UNDO.1, REDO.1]);
        assert_eq!((moved, left, hover.tip_on()), (Some(REDO), None, None));
    }

    #[test]
    fn no_tip_shows_while_a_notice_is_up_or_over_a_button_that_tells_what_it_does() {
        let mut hover = BarHover::default();
        hover.point_at(Some(UNDO));
        hover.show_tip(false);
        let under_a_notice = hover.tip_on();
        hover.point_at(Some(HIDE_DATA));
        hover.show_tip(true);

        assert_eq!((under_a_notice, hover.tip_on()), (None, None));
    }
}
