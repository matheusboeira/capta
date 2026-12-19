use super::{
    caption::{CaptionAction, CaptionButton},
    chrome::Label,
};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const BUTTON: Size = Size { width: 30, height: 26 };
const PADDING: i32 = 2;
const MARGIN: i32 = 8;
const DIVIDER: Size = Size { width: 1, height: 18 };
const DIVIDER_GAP: i32 = 3;

const TOOLS: [CaptionAction; 3] = [CaptionAction::Draw, CaptionAction::Copy, CaptionAction::More];
const WINDOW_ONES: [CaptionAction; 2] = [CaptionAction::Minimize, CaptionAction::Close];

pub struct CornerButtons {
    pub panel: Rect,
    pub divider: Rect,
    pub buttons: Vec<CaptionButton>,
    pub tip: Option<Label>,
}

pub struct CornerBar {
    hovered: Option<CaptionAction>,
    is_tip_shown: bool,
    done: Option<CaptionAction>,
    scale: Scale,
}

impl CornerBar {
    pub fn new(scale: Scale) -> CornerBar {
        CornerBar { hovered: None, is_tip_shown: false, done: None, scale }
    }

    pub fn confirm(&mut self, done: Option<CaptionAction>) {
        self.done = done;
    }

    pub fn hover(&mut self, room: Rect, at: Option<Point>) -> bool {
        let hovered = at.and_then(|at| self.action_at(room, at));
        let has_changed = std::mem::replace(&mut self.hovered, hovered) != hovered;
        self.is_tip_shown &= !has_changed;

        has_changed
    }

    pub fn show_tip(&mut self) -> bool {
        self.is_tip_shown = self.hovered.is_some();

        self.is_tip_shown
    }

    pub fn tip_on(&self) -> Option<CaptionAction> {
        self.hovered.filter(|_| self.is_tip_shown)
    }

    pub fn action_at(&self, room: Rect, at: Point) -> Option<CaptionAction> {
        self.places(room).into_iter().find(|(_, area)| area.contains(at)).map(|(action, _)| action)
    }

    pub fn buttons(&self, room: Rect) -> CornerButtons {
        let button = |(action, area)| CaptionButton {
            action,
            area,
            is_hovered: self.hovered == Some(action),
            is_lit: false,
            is_done: self.done == Some(action),
            text: None,
        };

        CornerButtons {
            panel: self.panel(room),
            divider: self.divider(room),
            buttons: self.places(room).into_iter().map(button).collect(),
            tip: None,
        }
    }

    pub fn least_room(&self) -> Size {
        let (panel, margin) = (self.panel_size(), self.scale.px(MARGIN));

        Size {
            width: panel.width + 2 * margin,
            height: panel.height + 2 * margin,
        }
    }

    fn panel(&self, room: Rect) -> Rect {
        let size = self.panel_size();
        let margin = self.scale.px(MARGIN);

        let origin = Point {
            x: (room.right - margin - size.width).max(room.left),
            y: room.top + margin,
        };

        Rect::sized(origin, size)
    }

    fn panel_size(&self) -> Size {
        let padding = self.scale.px(PADDING);
        let button = self.button();
        let width = 2 * padding + (TOOLS.len() + WINDOW_ONES.len()) as i32 * button.width + self.divider_room();

        Size { width, height: 2 * padding + button.height }
    }

    fn places(&self, room: Rect) -> Vec<(CaptionAction, Rect)> {
        let panel = self.panel(room);
        let padding = self.scale.px(PADDING);
        let button = self.button();
        let corner = Point { x: panel.left + padding, y: panel.top + padding };
        let at = |index: i32| Rect::sized(Point { x: corner.x + index * button.width, ..corner }, button);
        let tools = TOOLS.iter().enumerate().map(|(index, action)| (*action, at(index as i32)));
        let first_window_one = panel.right - padding - WINDOW_ONES.len() as i32 * button.width;
        let window_at =
            |index: i32| Rect::sized(Point { x: first_window_one + index * button.width, ..corner }, button);
        let window_ones = WINDOW_ONES.iter().enumerate().map(move |(index, action)| (*action, window_at(index as i32)));

        tools.chain(window_ones).collect()
    }

    fn divider(&self, room: Rect) -> Rect {
        let panel = self.panel(room);
        let size = Size {
            width: self.scale.px(DIVIDER.width),
            height: self.scale.px(DIVIDER.height),
        };
        let window_ones_left = panel.right - self.scale.px(PADDING) - WINDOW_ONES.len() as i32 * self.button().width;

        let origin = Point {
            x: window_ones_left - self.scale.px(DIVIDER_GAP) - size.width,
            y: panel.top + (panel.height() - size.height) / 2,
        };

        Rect::sized(origin, size)
    }

    fn divider_room(&self) -> i32 {
        2 * self.scale.px(DIVIDER_GAP) + self.scale.px(DIVIDER.width)
    }

    fn button(&self) -> Size {
        Size {
            width: self.scale.px(BUTTON.width),
            height: self.scale.px(BUTTON.height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = Rect { left: 100, top: 0, right: 700, bottom: 330 };

    fn actions(bar: &CornerBar) -> Vec<CaptionAction> {
        bar.buttons(ROOM).buttons.iter().map(|button| button.action).collect()
    }

    #[test]
    fn the_corner_holds_draw_copy_and_more_then_minimize_and_close_at_the_top_right_of_the_picture() {
        let bar = CornerBar::new(Scale::from_dpi(96));
        let buttons = bar.buttons(ROOM);
        let [more, minimize, close] = [2, 3, 4].map(|index| buttons.buttons[index].area);

        assert_eq!(
            actions(&bar),
            [
                CaptionAction::Draw,
                CaptionAction::Copy,
                CaptionAction::More,
                CaptionAction::Minimize,
                CaptionAction::Close
            ]
        );
        assert_eq!((buttons.panel.right, buttons.panel.top), (692, 8));
        assert_eq!(buttons.panel.size(), Size { width: 4 + 5 * 30 + 7, height: 30 });
        assert_eq!((close.right, close.top, minimize.right), (690, 10, close.left));
        assert!(buttons.divider.left >= more.right && buttons.divider.right <= minimize.left);
    }

    #[test]
    fn a_pointer_on_a_button_lights_it_and_one_off_the_buttons_lights_none() {
        let mut bar = CornerBar::new(Scale::from_dpi(96));
        let copy = bar.buttons(ROOM).buttons[1].area;

        assert!(bar.hover(ROOM, Some(copy.center())));
        assert_eq!(bar.action_at(ROOM, copy.center()), Some(CaptionAction::Copy));
        assert!(bar.buttons(ROOM).buttons[1].is_hovered);
        assert!(bar.hover(ROOM, Some(Point { x: 300, y: 200 })));
        assert!(!bar.hover(ROOM, None));
        assert_eq!(bar.action_at(ROOM, Point { x: 300, y: 200 }), None);
    }

    #[test]
    fn a_copy_that_just_worked_shows_as_done_on_the_copy_button_only() {
        let mut bar = CornerBar::new(Scale::from_dpi(96));
        bar.confirm(Some(CaptionAction::Copy));
        let done: Vec<bool> = bar.buttons(ROOM).buttons.iter().map(|button| button.is_done).collect();

        assert_eq!(done, [false, true, false, false, false]);
    }

    #[test]
    fn a_picture_narrower_than_the_corner_keeps_it_from_its_left_edge() {
        let bar = CornerBar::new(Scale::from_dpi(96));
        let narrow = Rect { right: ROOM.left + 120, ..ROOM };

        assert_eq!(bar.buttons(narrow).panel.left, narrow.left);
    }
}
