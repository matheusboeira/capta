use super::{
    caption::{CaptionAction, CaptionButton},
    chrome::TIP_GAP,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    surroundings::Surroundings,
};

const BUTTON: Size = Size { width: 30, height: 26 };
const PADDING: i32 = 3;
const GAP: i32 = 10;
const SCREEN_MARGIN: i32 = 8;
const TIP_MARGIN: i32 = 4;
const DIVIDER: Size = Size { width: 1, height: 18 };
const DIVIDER_GAP: i32 = 3;

const TOOLS: [CaptionAction; 3] = [CaptionAction::Draw, CaptionAction::Copy, CaptionAction::More];
const WINDOW_ONES: [CaptionAction; 2] = [CaptionAction::Minimize, CaptionAction::Close];

#[derive(Clone)]
pub struct PillButtons {
    pub panel: Rect,
    pub divider: Rect,
    pub buttons: Vec<CaptionButton>,
}

pub struct Pill {
    around: Surroundings,
    panel: Rect,
    hovered: Option<CaptionAction>,
    is_tip_shown: bool,
    done: Option<CaptionAction>,
    scale: Scale,
}

impl Pill {
    pub fn new(scale: Scale) -> Pill {
        Pill {
            around: Surroundings {
                of: Rect::default(),
                room: Rect::default(),
                gap: scale.px(GAP),
            },
            panel: Rect::default(),
            hovered: None,
            is_tip_shown: false,
            done: None,
            scale,
        }
    }

    pub fn settle(&mut self, pin: Rect, screen: Rect) {
        let room = screen.inflated(-self.scale.px(SCREEN_MARGIN));
        let around = Surroundings { of: pin, room, ..self.around };
        let size = self.size();
        let outside = around.above(size).or_else(|| around.below(size));
        self.around = around;
        self.panel = outside.unwrap_or_else(|| around.over_the_top(size));
    }

    pub fn confirm(&mut self, done: Option<CaptionAction>) {
        self.done = done;
    }

    pub fn hover(&mut self, at: Option<Point>) -> bool {
        let hovered = at.and_then(|at| self.action_at(at));
        let has_changed = std::mem::replace(&mut self.hovered, hovered) != hovered;
        self.is_tip_shown &= !has_changed;

        has_changed
    }

    pub fn show_tip(&mut self) -> bool {
        self.is_tip_shown = self.hovered.is_some();

        self.is_tip_shown
    }

    pub fn hide_tip(&mut self) {
        self.is_tip_shown = false;
    }

    pub fn tip_on(&self) -> Option<CaptionAction> {
        self.hovered.filter(|_| self.is_tip_shown)
    }

    pub fn action_at(&self, at: Point) -> Option<CaptionAction> {
        self.places().into_iter().find(|(_, area)| area.contains(at)).map(|(action, _)| action)
    }

    pub fn is_near(&self, at: Point) -> bool {
        self.panel.inflated(self.around.gap).contains(at)
    }

    pub fn buttons(&self) -> PillButtons {
        let button = |(action, area)| CaptionButton {
            action,
            area,
            is_hovered: self.hovered == Some(action),
            is_lit: false,
            is_done: self.done == Some(action),
            text: None,
        };

        PillButtons {
            panel: self.panel,
            divider: self.divider(),
            buttons: self.places().into_iter().map(button).collect(),
        }
    }

    pub fn place_of(&self, action: CaptionAction) -> Option<Rect> {
        self.places().into_iter().find(|(placed, _)| *placed == action).map(|(_, area)| area)
    }

    pub fn menu_anchor(&self) -> Option<Rect> {
        let clear = self.panel.inflated(self.scale.px(TIP_GAP));

        self.place_of(CaptionAction::More).map(|more| Rect { top: clear.top, bottom: clear.bottom, ..more })
    }

    pub fn place_beyond(&self, size: Size, middle: i32) -> Rect {
        let gap = self.scale.px(TIP_GAP);
        let room = self.around.room.inflated(self.scale.px(SCREEN_MARGIN - TIP_MARGIN));
        let heights = [self.panel.bottom + gap, self.panel.top - gap - size.height];
        let is_above_the_pin = self.panel.bottom <= self.around.of.top;
        let [wanted, other] = [heights, [heights[1], heights[0]]][usize::from(is_above_the_pin)];
        let fits = wanted >= room.top && wanted + size.height <= room.bottom;

        let origin = Point {
            x: (middle - size.width / 2).min(room.right - size.width).max(room.left),
            y: [other, wanted][usize::from(fits)],
        };

        Rect::sized(origin, size)
    }

    pub fn place_across_the_pin(&self, size: Size) -> Rect {
        let free = self.around.below(size).filter(|place| place.intersection(self.panel).is_none());

        free.unwrap_or_else(|| self.place_beyond(size, self.panel.center().x))
    }

    fn size(&self) -> Size {
        let padding = self.scale.px(PADDING);
        let button = self.button();
        let width = 2 * padding + (TOOLS.len() + WINDOW_ONES.len()) as i32 * button.width + self.divider_room();

        Size { width, height: 2 * padding + button.height }
    }

    fn places(&self) -> Vec<(CaptionAction, Rect)> {
        let padding = self.scale.px(PADDING);
        let button = self.button();
        let corner = self.panel.origin().translated(Point { x: padding, y: padding });
        let after_the_divider = [0, self.divider_room()];
        let tools = TOOLS.into_iter().map(|action| (action, after_the_divider[0]));
        let window_ones = WINDOW_ONES.into_iter().map(|action| (action, after_the_divider[1]));
        let x_of = |index: i32, shift: i32| corner.x + index * button.width + shift;

        let placed = tools
            .chain(window_ones)
            .zip(0..)
            .map(|((action, shift), index)| (action, Rect::sized(Point { x: x_of(index, shift), ..corner }, button)));

        placed.collect()
    }

    fn divider(&self) -> Rect {
        let size = Size {
            width: self.scale.px(DIVIDER.width),
            height: self.scale.px(DIVIDER.height),
        };

        let tools_width = self.scale.px(PADDING) + TOOLS.len() as i32 * self.button().width;

        let origin = Point {
            x: self.panel.left + tools_width + self.scale.px(DIVIDER_GAP),
            y: self.panel.top + (self.panel.height() - size.height) / 2,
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

    const PIN: Rect = Rect { left: 0, top: 0, right: 600, bottom: 330 };
    const SCREEN: Rect = Rect { left: -500, top: -300, right: 1420, bottom: 732 };
    const TIP: Size = Size { width: 100, height: 24 };

    fn beside(pin: Rect, screen: Rect) -> Pill {
        let mut pill = Pill::new(Scale::from_dpi(96));
        pill.settle(pin, screen);

        pill
    }

    fn actions(pill: &Pill) -> Vec<CaptionAction> {
        pill.buttons().buttons.iter().map(|button| button.action).collect()
    }

    #[test]
    fn it_holds_draw_copy_and_more_then_minimize_and_close_above_the_right_of_the_pin() {
        let pill = beside(PIN, SCREEN);
        let buttons = pill.buttons();
        let [more, minimize, close] = [2, 3, 4].map(|index| buttons.buttons[index].area);

        assert_eq!(
            actions(&pill),
            [
                CaptionAction::Draw,
                CaptionAction::Copy,
                CaptionAction::More,
                CaptionAction::Minimize,
                CaptionAction::Close
            ]
        );
        assert_eq!((buttons.panel.right, buttons.panel.bottom), (600, -10));
        assert_eq!(buttons.panel.size(), Size { width: 6 + 5 * 30 + 7, height: 32 });
        assert_eq!((close.right, close.top, minimize.right), (597, -39, close.left));
        assert_eq!((buttons.divider.left - more.right, minimize.left - buttons.divider.right), (3, 3));
    }

    #[test]
    fn it_goes_below_a_pin_at_the_top_of_the_screen_and_inside_one_that_fills_it() {
        let high = beside(PIN, Rect { top: -49, ..SCREEN }).buttons().panel;
        let highest = beside(PIN, Rect { top: -50, ..SCREEN }).buttons().panel;
        let whole = beside(PIN, PIN).buttons().panel;

        assert_eq!((high.top, highest.bottom), (340, -10));
        assert_eq!((whole.right, whole.top), (592, 18));
    }

    #[test]
    fn it_stays_on_the_screen_beside_a_narrow_pin_or_one_that_goes_past_the_edge() {
        let narrow = beside(Rect { right: 60, ..PIN }, Rect { left: -20, ..SCREEN }).buttons().panel;
        let past = beside(PIN, Rect { right: 400, ..SCREEN }).buttons().panel;

        assert_eq!((narrow.left, past.right), (-12, 392));
    }

    #[test]
    fn a_pointer_on_a_button_lights_it_and_one_off_the_buttons_lights_none() {
        let mut pill = beside(PIN, SCREEN);
        let copy = pill.buttons().buttons[1].area;

        assert!(pill.hover(Some(copy.center())));
        assert_eq!(pill.action_at(copy.center()), Some(CaptionAction::Copy));
        assert!(pill.buttons().buttons[1].is_hovered);
        assert!(pill.hover(Some(Point { x: 300, y: 200 })));
        assert!(!pill.hover(None));
        assert_eq!(pill.action_at(Point { x: 300, y: 200 }), None);
    }

    #[test]
    fn the_strip_between_the_pin_and_the_pill_counts_as_near_it() {
        let pill = beside(PIN, SCREEN);

        assert!(pill.is_near(Point { x: 590, y: -5 }) && pill.is_near(Point { x: 590, y: -50 }));
        assert!(!pill.is_near(Point { x: 300, y: -5 }) && !pill.is_near(Point { x: 590, y: -53 }));
    }

    #[test]
    fn a_copy_that_just_worked_shows_as_done_on_the_copy_button_only() {
        let mut pill = beside(PIN, SCREEN);
        pill.confirm(Some(CaptionAction::Copy));
        let done: Vec<bool> = pill.buttons().buttons.iter().map(|button| button.is_done).collect();

        assert_eq!(done, [false, true, false, false, false]);
    }

    #[test]
    fn a_tip_goes_on_the_side_away_from_the_pin_and_turns_around_at_the_edge_of_the_screen() {
        let above = beside(PIN, SCREEN);
        let below = beside(PIN, Rect { top: -20, ..SCREEN });
        let cramped = beside(PIN, Rect { top: -60, ..SCREEN });
        let of = |pill: &Pill| pill.place_beyond(TIP, 500);

        assert_eq!(of(&above), Rect { left: 450, top: -72, right: 550, bottom: -48 });
        assert_eq!((of(&below).top, of(&cramped).top), (378, -4));
        assert_eq!(above.place_beyond(TIP, 1410).right, 1416);
    }

    #[test]
    fn a_notice_goes_on_the_other_side_of_the_pin_or_beyond_the_pill_when_that_side_is_taken() {
        let above = beside(PIN, SCREEN).place_across_the_pin(TIP);
        let below = beside(PIN, Rect { top: -20, ..SCREEN }).place_across_the_pin(TIP);

        assert_eq!((above.top, above.right), (340, 600));
        assert_eq!(below.top, 378);
    }
}
