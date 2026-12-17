use std::rc::Rc;

use super::{
    caption::{
        CaptionAction, CaptionState, PAGE_ACTIONS, PAGE_TOOLS, PIN_ACTIONS, PIN_TOOLS, StateActions, TitleBar,
        TitleRow, WindowState,
    },
    pin::PinLook,
    ports::TextMeasure,
};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const HEIGHT: i32 = 32;
const ACTUAL_SIZE_PERCENT: i32 = 100;
const DIGIT_GROUP: usize = 3;

pub struct WindowBar {
    width: i32,
    picture: Size,
    look: PinLook,
    percent: i32,
    tools: &'static [CaptionAction],
    actions: StateActions,
    state: WindowState,
    caption: CaptionState,
    is_active: bool,
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
}

impl WindowBar {
    pub fn of_a_page(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> WindowBar {
        WindowBar {
            width: 0,
            picture,
            look,
            percent: ACTUAL_SIZE_PERCENT,
            tools: &PAGE_TOOLS,
            actions: PAGE_ACTIONS,
            state: WindowState::Restored,
            caption: CaptionState::default(),
            is_active: true,
            scale,
            measure,
        }
    }

    pub fn of_a_pin(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> WindowBar {
        WindowBar {
            tools: &PIN_TOOLS,
            actions: PIN_ACTIONS,
            ..WindowBar::of_a_page(picture, look, scale, measure)
        }
    }

    pub fn while_drawing(&self, tools: &'static [CaptionAction]) -> WindowBar {
        WindowBar {
            tools,
            caption: CaptionState { hovered: None, lit: Some(CaptionAction::Draw) },
            measure: Rc::clone(&self.measure),
            ..*self
        }
    }

    pub fn stretch(&mut self, width: i32, state: WindowState) {
        self.width = width;
        self.state = state;
        self.caption.hovered = None;
    }

    pub fn light(&mut self, is_active: bool) {
        self.is_active = is_active;
    }

    pub fn zoom_to(&mut self, percent: i32) {
        self.percent = percent;
    }

    pub fn resize_picture_to(&mut self, size: Size) {
        self.picture = size;
    }

    pub fn area(&self) -> Rect {
        Rect::sized(Point::default(), Size { width: self.width, height: self.scale.px(HEIGHT) })
    }

    pub fn hover(&mut self, at: Option<Point>) -> bool {
        let hovered = at.and_then(|at| self.action_at(at));

        std::mem::replace(&mut self.caption.hovered, hovered) != hovered
    }

    pub fn action_at(&self, at: Point) -> Option<CaptionAction> {
        self.row().action_at(at)
    }

    pub fn is_bare_at(&self, at: Point) -> bool {
        self.area().contains(at) && self.action_at(at).is_none()
    }

    pub fn title_bar(&self) -> TitleBar {
        let row = self.row();
        let (title, info) = row.labels();

        TitleBar {
            area: row.area,
            kind: self.look.kind,
            icon: row.icon(),
            title,
            info,
            divider: row.divider(),
            buttons: row.buttons(self.caption, |action| self.words_on(action)),
            is_active: self.is_active,
        }
    }

    fn words_on(&self, action: CaptionAction) -> Option<String> {
        match action {
            CaptionAction::ActualSize => Some(format!("{}%", self.percent)),
            CaptionAction::Fit => Some(self.look.words.fit.to_string()),
            _ => None,
        }
    }

    fn row(&self) -> TitleRow<'_> {
        let row = TitleRow {
            area: self.area(),
            scale: self.scale,
            measure: &*self.measure,
            title: Some(self.look.title()),
            info: Some(size_text(self.picture, self.look.words.digit_group)),
            tools: self.tools,
            actions: self.actions[self.state as usize],
        };

        row.fitted()
    }
}

fn size_text(picture: Size, digit_group: char) -> String {
    format!("{} × {} px", grouped(picture.width, digit_group), grouped(picture.height, digit_group))
}

fn grouped(number: i32, separator: char) -> String {
    let digits = number.to_string();
    let first = digits.len() % DIGIT_GROUP;
    let first = [first, DIGIT_GROUP][usize::from(first == 0)];
    let (head, tail) = digits.split_at(first.min(digits.len()));
    let groups = tail.as_bytes().chunks(DIGIT_GROUP).map(|chunk| String::from_utf8_lossy(chunk).into_owned());

    std::iter::once(head.to_string()).chain(groups).collect::<Vec<_>>().join(&separator.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::{chrome::Label, pin::PinKind},
        domain::texts::PORTUGUESE,
    };

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 7 * text.chars().count() as i32, height }
        }
    }

    const PICTURE: Size = Size { width: 1584, height: 574 };
    const PAGE: Size = Size { width: 1640, height: 5920 };
    const SCALE: i32 = 96;

    fn look(kind: PinKind) -> PinLook {
        PinLook { kind, words: &PORTUGUESE }
    }

    fn pin_bar(width: i32) -> WindowBar {
        let scale = Scale::from_dpi(SCALE);
        let mut bar = WindowBar::of_a_pin(PICTURE, look(PinKind::Capture), scale, Rc::new(FixedMeasure));
        bar.stretch(width, WindowState::Restored);

        bar
    }

    fn page_bar(width: i32) -> WindowBar {
        let scale = Scale::from_dpi(SCALE);
        let mut bar = WindowBar::of_a_page(PAGE, look(PinKind::Scrolling), scale, Rc::new(FixedMeasure));
        bar.stretch(width, WindowState::Restored);

        bar
    }

    fn area_of(bar: &TitleBar, action: CaptionAction) -> Option<Rect> {
        bar.buttons.iter().find(|button| button.action == action).map(|button| button.area)
    }

    fn hovered_in(bar: &TitleBar) -> Vec<CaptionAction> {
        bar.buttons.iter().filter(|button| button.is_hovered).map(|button| button.action).collect()
    }

    fn text_of(label: &Option<Label>) -> Option<String> {
        label.as_ref().map(|label| label.text.clone())
    }

    fn row(left: i32, right: i32) -> Option<Rect> {
        Some(Rect { left, top: 0, right, bottom: 32 })
    }

    #[test]
    fn the_bar_of_a_long_capture_has_the_zoom_beside_its_name_and_the_window_buttons_at_the_right() {
        let mut bar = page_bar(1920);
        bar.zoom_to(67);
        let title_bar = bar.title_bar();
        let words: Vec<String> = title_bar.buttons.iter().filter_map(|button| text_of(&button.text)).collect();

        assert_eq!(bar.area(), Rect { left: 0, top: 0, right: 1920, bottom: 32 });
        assert_eq!(text_of(&title_bar.title).as_deref(), Some("Captura com rolagem"));
        assert_eq!(text_of(&title_bar.info).as_deref(), Some("1.640 × 5.920 px"));
        assert_eq!(words, ["67%", "Ajustar"]);
        assert_eq!(title_bar.info.as_ref().map(|info| info.area.right), Some(293));
        assert_eq!(title_bar.divider, Some(Rect { left: 305, top: 7, right: 306, bottom: 25 }));
        assert_eq!(area_of(&title_bar, CaptionAction::ZoomOut), row(312, 348));
        assert_eq!(area_of(&title_bar, CaptionAction::ActualSize), row(348, 400));
        assert_eq!(area_of(&title_bar, CaptionAction::ZoomIn), row(400, 436));
        assert_eq!(area_of(&title_bar, CaptionAction::Fit), row(436, 488));
        assert_eq!(area_of(&title_bar, CaptionAction::Minimize), row(1782, 1828));
        assert_eq!(area_of(&title_bar, CaptionAction::Maximize), row(1828, 1874));
        assert_eq!(area_of(&title_bar, CaptionAction::Close), row(1874, 1920));
        assert_eq!(bar.action_at(Point { x: 900, y: 10 }), None);
    }

    #[test]
    fn the_bar_of_a_pin_has_the_zoom_the_pencil_and_the_window_buttons_and_nothing_else() {
        let title_bar = pin_bar(792).title_bar();
        let actions: Vec<CaptionAction> = title_bar.buttons.iter().map(|button| button.action).collect();

        assert_eq!(text_of(&title_bar.title).as_deref(), Some("Captura fixada"));
        assert_eq!(text_of(&title_bar.info).as_deref(), Some("1.584 × 574 px"));
        assert_eq!(actions, [PIN_TOOLS.as_slice(), PIN_ACTIONS[0]].concat());
        assert_eq!(area_of(&title_bar, CaptionAction::Draw), row(618, 654));
        assert!(title_bar.buttons.iter().all(|button| !button.is_lit));
    }

    #[test]
    fn the_pencil_is_lit_while_drawing_and_every_button_stays_in_its_place() {
        let still = pin_bar(792).title_bar();
        let drawing = pin_bar(792).while_drawing(&PIN_TOOLS).title_bar();
        let places = |bar: &TitleBar| bar.buttons.iter().map(|button| (button.action, button.area)).collect::<Vec<_>>();
        let lit: Vec<CaptionAction> =
            drawing.buttons.iter().filter(|button| button.is_lit).map(|button| button.action).collect();

        assert_eq!(lit, [CaptionAction::Draw]);
        assert_eq!(places(&still), places(&drawing));
    }

    #[test]
    fn a_narrow_pin_drops_its_name_then_its_zoom_then_its_size_and_keeps_its_buttons() {
        let parts = |width: i32| {
            let bar = pin_bar(width).title_bar();

            (bar.title.is_some(), bar.divider.is_some(), bar.info.is_some(), bar.buttons.len())
        };

        assert_eq!(parts(792), (true, true, true, 7));
        assert_eq!(parts(488), (false, true, true, 7));
        assert_eq!(parts(350), (false, false, true, 4));
        assert_eq!(parts(240), (false, false, false, 4));
    }

    #[test]
    fn a_maximized_window_offers_to_restore_it_and_forgets_the_button_that_was_lit() {
        let mut bar = page_bar(956);
        bar.hover(Some(Point { x: 880, y: 10 }));

        assert_eq!(hovered_in(&bar.title_bar()), [CaptionAction::Maximize]);

        bar.stretch(1536, WindowState::Maximized);

        assert_eq!(area_of(&bar.title_bar(), CaptionAction::Restore).map(|area| area.right), Some(1490));
        assert!(area_of(&bar.title_bar(), CaptionAction::Maximize).is_none());
        assert!(hovered_in(&bar.title_bar()).is_empty());
    }

    #[test]
    fn a_button_lights_up_only_while_the_pointer_is_on_it() {
        let mut bar = page_bar(1920);

        assert!(!bar.hover(Some(Point { x: 900, y: 10 })));
        assert!(bar.hover(Some(Point { x: 1900, y: 10 })));
        assert_eq!(hovered_in(&bar.title_bar()), [CaptionAction::Close]);
        assert!(!bar.hover(Some(Point { x: 1890, y: 20 })));
        assert!(bar.hover(None));
        assert!(hovered_in(&bar.title_bar()).is_empty());
    }

    #[test]
    fn the_window_is_held_by_the_part_of_the_bar_with_no_button() {
        let bar = pin_bar(792);

        assert!(bar.is_bare_at(Point { x: 500, y: 10 }));
        assert!(!bar.is_bare_at(Point { x: 630, y: 10 }));
        assert!(!bar.is_bare_at(Point { x: 500, y: 40 }));
    }

    #[test]
    fn the_title_text_sits_one_pixel_below_the_middle_of_the_bar() {
        let info = pin_bar(792).title_bar().info;

        assert_eq!(info.map(|label| (label.area.top, label.area.bottom)), Some((1, 33)));
    }

    #[test]
    fn long_sizes_group_their_digits_by_thousands() {
        assert_eq!(size_text(Size { width: 760, height: 17680 }, '.'), "760 × 17.680 px");
        assert_eq!(grouped(1000, ','), "1,000");
        assert_eq!(grouped(999, ','), "999");
        assert_eq!(grouped(0, '.'), "0");
    }
}
