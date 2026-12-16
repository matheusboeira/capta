use super::page::Control;

const BEFORE_FIRST: [isize; 2] = [-1, 0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointerChange {
    pub asks_for_leave_notice: bool,
    pub repaints: bool,
}

#[derive(Default)]
pub struct Pointer {
    hovered: Option<Control>,
    is_tracking_leave: bool,
}

impl Pointer {
    pub fn hovered(&self) -> Option<Control> {
        self.hovered
    }

    pub fn moved_over(&mut self, control: Option<Control>) -> PointerChange {
        let change = PointerChange {
            asks_for_leave_notice: !self.is_tracking_leave,
            repaints: self.hovered != control,
        };
        self.hovered = control;
        self.is_tracking_leave = true;

        change
    }

    pub fn left(&mut self) -> PointerChange {
        let change = PointerChange {
            asks_for_leave_notice: false,
            repaints: self.hovered.is_some(),
        };
        self.hovered = None;
        self.is_tracking_leave = false;

        change
    }

    pub fn missed_leave_notice(&mut self) {
        self.is_tracking_leave = false;
    }
}

pub fn next_focus(order: &[Control], current: Option<Control>, step: isize) -> Option<Control> {
    let index = current.and_then(|control| order.iter().position(|candidate| *candidate == control));
    let from = index.map_or(BEFORE_FIRST[usize::from(step < 0)], |index| index as isize);
    let next = (from + step).checked_rem_euclid(order.len() as isize)?;

    order.get(next as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{application::page::Tab, domain::settings::Switch};

    const ORDER: [Control; 3] = [Control::Tab(Tab::General), Control::Startup, Control::Switch(Switch::Notifies)];

    #[test]
    fn leaving_never_asks_for_another_leave_notice() {
        let mut pointer = Pointer::default();
        let entering = pointer.moved_over(Some(Control::Startup));
        let leaving = pointer.left();

        assert_eq!(entering, PointerChange { asks_for_leave_notice: true, repaints: true });
        assert_eq!(leaving, PointerChange { asks_for_leave_notice: false, repaints: true });
    }

    #[test]
    fn moving_inside_asks_for_the_leave_notice_once() {
        let mut pointer = Pointer::default();
        pointer.moved_over(None);
        let again = pointer.moved_over(None);
        pointer.left();
        let back = pointer.moved_over(None);

        assert_eq!(again, PointerChange::default());
        assert!(back.asks_for_leave_notice);
    }

    #[test]
    fn a_missed_leave_notice_is_asked_again_on_the_next_move() {
        let mut pointer = Pointer::default();
        pointer.moved_over(None);
        pointer.missed_leave_notice();

        assert!(pointer.moved_over(None).asks_for_leave_notice);
    }

    #[test]
    fn moving_between_spots_of_the_same_control_does_not_repaint() {
        let mut pointer = Pointer::default();
        pointer.moved_over(Some(Control::Startup));

        assert!(!pointer.moved_over(Some(Control::Startup)).repaints);
        assert!(pointer.moved_over(Some(Control::Switch(Switch::Notifies))).repaints);
        assert_eq!(pointer.hovered(), Some(Control::Switch(Switch::Notifies)));
    }

    #[test]
    fn tab_starts_at_the_first_control_and_shift_tab_at_the_last() {
        assert_eq!(next_focus(&ORDER, None, 1), Some(ORDER[0]));
        assert_eq!(next_focus(&ORDER, None, -1), Some(ORDER[2]));
    }

    #[test]
    fn focus_wraps_around_both_ends() {
        assert_eq!(next_focus(&ORDER, Some(ORDER[2]), 1), Some(ORDER[0]));
        assert_eq!(next_focus(&ORDER, Some(ORDER[0]), -1), Some(ORDER[2]));
    }

    #[test]
    fn a_page_without_controls_focuses_nothing() {
        assert_eq!(next_focus(&[], None, 1), None);
    }
}
