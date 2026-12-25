use std::rc::Rc;

use super::{
    caption::{
        CaptionAction, CaptionState, DRAWING_PIN_ACTIONS, PAGE_ACTIONS, PIN_ACTIONS, StateActions, TitleBar, TitleRow,
        WindowState, ZOOM,
    },
    chrome::{LABEL_TEXT_HEIGHT, Label, TIP_GAP, label_size},
    pin::PinLook,
    ports::TextMeasure,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    spine::spine_width,
};

const HEIGHT: i32 = 36;
const ACTUAL_SIZE_PERCENT: i32 = 100;
const DIGIT_GROUP: usize = 3;

pub struct WindowBar {
    width: i32,
    lead: i32,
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
            lead: spine_width(scale),
            picture,
            look,
            percent: ACTUAL_SIZE_PERCENT,
            tools: &[],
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
            lead: 0,
            tools: &ZOOM,
            actions: PIN_ACTIONS,
            ..WindowBar::of_a_page(picture, look, scale, measure)
        }
    }

    pub fn while_drawing(&self) -> WindowBar {
        WindowBar {
            lead: spine_width(self.scale),
            actions: DRAWING_PIN_ACTIONS,
            caption: CaptionState { lit: Some(CaptionAction::Draw), ..CaptionState::default() },
            measure: Rc::clone(&self.measure),
            ..*self
        }
    }

    pub fn stretch(&mut self, width: i32, state: WindowState) {
        self.width = width;
        self.state = state;
        self.caption = CaptionState {
            lit: self.caption.lit,
            done: self.caption.done,
            ..CaptionState::default()
        };
    }

    pub fn confirm(&mut self, done: Option<CaptionAction>) {
        self.caption.done = done;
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

    pub fn painted_area(&self) -> Rect {
        self.tip().map_or(self.area(), |tip| self.area().union(tip.area))
    }

    pub fn narrowest(&self) -> i32 {
        self.row().narrowest()
    }

    pub fn summary(&self) -> String {
        format!("{} · {}%", size_text(self.picture, self.look.words.digit_group), self.percent)
    }

    pub fn hover(&mut self, at: Option<Point>) -> bool {
        let hovered = at.and_then(|at| self.action_at(at));
        let has_changed = std::mem::replace(&mut self.caption.hovered, hovered) != hovered;
        self.caption.is_tip_shown &= !has_changed;

        has_changed
    }

    pub fn show_tip(&mut self) -> Option<Rect> {
        self.caption.is_tip_shown = self.caption.hovered.is_some();

        self.tip().map(|tip| tip.area)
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
            dividers: row.dividers(),
            buttons: row.buttons(self.caption, |action| self.words_on(action)),
            tip: self.tip(),
            is_active: self.is_active,
        }
    }

    fn words_on(&self, action: CaptionAction) -> Option<String> {
        (action == CaptionAction::ActualSize).then(|| format!("{}%", self.percent))
    }

    fn tip(&self) -> Option<Label> {
        let hovered = self.caption.hovered.filter(|_| self.caption.is_tip_shown)?;
        let text = self.tip_text(hovered)?;
        let button = self.row().area_of(hovered)?;
        let size = label_size(text, self.measure.as_ref(), self.scale);
        let gap = self.scale.px(TIP_GAP);

        let origin = Point {
            x: (button.center().x - size.width / 2).min(self.width - gap - size.width).max(gap),
            y: button.bottom + gap,
        };

        Some(Label {
            text: text.into(),
            area: Rect::sized(origin, size),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        })
    }

    fn tip_text(&self, action: CaptionAction) -> Option<&'static str> {
        let words = self.look.words;
        let zoom_tips = [words.actual_size, words.fit];

        match action {
            CaptionAction::ActualSize => Some(zoom_tips[usize::from(self.percent == ACTUAL_SIZE_PERCENT)]),
            CaptionAction::CopyText => Some(words.copy_text),
            CaptionAction::Pin => Some(words.pin),
            CaptionAction::Save => Some(words.save),
            CaptionAction::Copy => Some(words.copy),
            CaptionAction::ZoomOut
            | CaptionAction::ZoomIn
            | CaptionAction::Draw
            | CaptionAction::More
            | CaptionAction::Minimize
            | CaptionAction::Maximize
            | CaptionAction::Restore
            | CaptionAction::Close => None,
        }
    }

    fn row(&self) -> TitleRow<'_> {
        let row = TitleRow {
            area: self.area(),
            lead: self.lead,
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

pub(super) fn grouped(number: i32, separator: char) -> String {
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
        Some(Rect { left, top: 0, right, bottom: 36 })
    }

    #[test]
    fn the_bar_of_a_long_capture_has_the_zoom_then_its_endings_then_the_window_buttons_at_the_right() {
        let mut bar = page_bar(1920);
        bar.zoom_to(67);
        let title_bar = bar.title_bar();
        let words: Vec<String> = title_bar.buttons.iter().filter_map(|button| text_of(&button.text)).collect();
        let dividers: Vec<i32> = title_bar.dividers.iter().map(|divider| divider.left).collect();

        assert_eq!(bar.area(), Rect { left: 0, top: 0, right: 1920, bottom: 36 });
        assert_eq!(text_of(&title_bar.title).as_deref(), Some("Captura com rolagem"));
        assert_eq!(text_of(&title_bar.info).as_deref(), Some("1.640 × 5.920 px"));
        assert_eq!(words, ["67%"]);
        assert_eq!(title_bar.info.as_ref().map(|info| info.area.right), Some(325));
        assert_eq!(area_of(&title_bar, CaptionAction::ZoomOut), row(1464, 1500));
        assert_eq!(area_of(&title_bar, CaptionAction::ActualSize), row(1500, 1552));
        assert_eq!(area_of(&title_bar, CaptionAction::ZoomIn), row(1552, 1588));
        assert_eq!(area_of(&title_bar, CaptionAction::CopyText), row(1613, 1649));
        assert_eq!(area_of(&title_bar, CaptionAction::Pin), row(1649, 1685));
        assert_eq!(area_of(&title_bar, CaptionAction::Save), row(1685, 1721));
        assert_eq!(area_of(&title_bar, CaptionAction::Copy), row(1721, 1757));
        assert_eq!(area_of(&title_bar, CaptionAction::Minimize), row(1782, 1828));
        assert_eq!(area_of(&title_bar, CaptionAction::Maximize), row(1828, 1874));
        assert_eq!(area_of(&title_bar, CaptionAction::Close), row(1874, 1920));
        assert_eq!(dividers, [1600, 1769]);
        assert_eq!(title_bar.dividers[0], Rect { left: 1600, top: 9, right: 1601, bottom: 27 });
        assert_eq!(bar.action_at(Point { x: 900, y: 10 }), None);
    }

    #[test]
    fn the_narrowest_long_capture_bar_drops_its_name_and_size_and_keeps_every_button_beside_the_icon() {
        let narrowest = page_bar(0).narrowest();
        let title_bar = page_bar(narrowest).title_bar();

        assert_eq!(narrowest, 36 + 10 + 456);
        assert_eq!((title_bar.title, title_bar.info), (None, None));
        assert_eq!(title_bar.buttons.len(), 10);
        assert!(title_bar.buttons.iter().all(|button| button.area.left >= title_bar.icon.right));
    }

    #[test]
    fn a_tip_names_the_ending_under_the_pointer_below_the_bar_and_goes_with_the_pointer() {
        let mut bar = page_bar(1920);
        bar.hover(Some(Point { x: 1739, y: 10 }));

        assert_eq!(bar.title_bar().tip, None);

        let shown = bar.show_tip().unwrap();

        assert_eq!(text_of(&bar.title_bar().tip).as_deref(), Some("Copiar (Ctrl+C)"));
        assert_eq!(shown.top, 36 + 6);
        assert!(shown.left > 1600 && shown.right <= 1920 - 6, "{shown:?}");
        assert_eq!(bar.painted_area(), bar.area().union(shown));
        assert!(bar.hover(None));
        assert_eq!(bar.title_bar().tip, None);
        assert_eq!(bar.painted_area(), bar.area());

        bar.hover(Some(Point { x: 1900, y: 10 }));

        assert_eq!(bar.show_tip(), None);
    }

    #[test]
    fn the_percentage_tells_what_its_click_does_next() {
        let tip = |percent: i32| {
            let mut bar = page_bar(1920);
            bar.zoom_to(percent);
            bar.hover(Some(Point { x: 1520, y: 10 }));
            bar.show_tip();

            text_of(&bar.title_bar().tip)
        };

        assert_eq!(tip(100).as_deref(), Some("Ajustar à janela"));
        assert_eq!(tip(50).as_deref(), Some("Voltar a 100%"));
    }

    #[test]
    fn the_bar_of_a_pin_has_the_zoom_the_pencil_and_the_window_buttons_and_nothing_else() {
        let title_bar = pin_bar(792).title_bar();
        let actions: Vec<CaptionAction> = title_bar.buttons.iter().map(|button| button.action).collect();

        assert_eq!(text_of(&title_bar.title).as_deref(), Some("Captura fixada"));
        assert_eq!(text_of(&title_bar.info).as_deref(), Some("1.584 × 574 px"));
        assert_eq!(actions, [ZOOM.as_slice(), PIN_ACTIONS[0][0]].concat());
        assert_eq!(area_of(&title_bar, CaptionAction::Draw), row(618, 654));
        assert!(title_bar.buttons.iter().all(|button| !button.is_lit));
    }

    #[test]
    fn an_action_that_just_worked_shows_as_done_on_its_button_until_it_is_cleared() {
        let mut bar = pin_bar(792).while_drawing();
        let done = |bar: &WindowBar| {
            bar.title_bar()
                .buttons
                .iter()
                .filter(|button| button.is_done)
                .map(|button| button.action)
                .collect::<Vec<_>>()
        };

        bar.confirm(Some(CaptionAction::Save));
        bar.stretch(900, WindowState::Restored);

        assert_eq!(done(&bar), [CaptionAction::Save]);

        bar.confirm(None);

        assert!(done(&bar).is_empty());
    }

    #[test]
    fn the_pencil_is_lit_while_drawing_and_keeps_its_place_beside_the_window_buttons() {
        let still = pin_bar(792).title_bar();
        let drawing = pin_bar(792).while_drawing().title_bar();
        let places = |bar: &TitleBar| bar.buttons.iter().map(|button| (button.action, button.area)).collect::<Vec<_>>();
        let lit: Vec<CaptionAction> =
            drawing.buttons.iter().filter(|button| button.is_lit).map(|button| button.action).collect();
        let at_the_right = places(&still).split_off(ZOOM.len());

        assert_eq!(lit, [CaptionAction::Draw]);
        assert!(at_the_right.iter().all(|place| places(&drawing).contains(place)));
    }

    #[test]
    fn beside_a_column_the_icon_stands_over_it_and_the_title_starts_past_it() {
        let page = page_bar(1920).title_bar();
        let pin = pin_bar(792).title_bar();
        let drawing = pin_bar(792).while_drawing().title_bar();

        assert_eq!((page.icon.center().x, page.title.map(|title| title.area.left)), (28, Some(70)));
        assert_eq!(drawing.icon, page.icon);
        assert_eq!((pin.icon.left, pin.title.map(|title| title.area.left)), (12, Some(38)));
    }

    #[test]
    fn while_drawing_a_pin_offers_copy_the_text_save_and_copy_before_the_pencil() {
        let drawing = pin_bar(792).while_drawing().title_bar();
        let actions: Vec<CaptionAction> = drawing.buttons.iter().map(|button| button.action).collect();
        let pencil = area_of(&drawing, CaptionAction::Draw).unwrap();

        assert_eq!(actions, [ZOOM.as_slice(), DRAWING_PIN_ACTIONS[0][0], PIN_ACTIONS[0][0]].concat());
        assert_eq!(area_of(&drawing, CaptionAction::Copy).map(|copy| copy.right + 25), Some(pencil.left));
    }

    #[test]
    fn a_narrow_pin_drops_its_name_then_its_zoom_then_its_size_and_keeps_its_buttons() {
        let parts = |width: i32| {
            let bar = pin_bar(width).title_bar();

            (bar.title.is_some(), !bar.dividers.is_empty(), bar.info.is_some(), bar.buttons.len())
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

        assert_eq!(info.map(|label| (label.area.top, label.area.bottom)), Some((1, 37)));
    }

    #[test]
    fn long_sizes_group_their_digits_by_thousands() {
        assert_eq!(size_text(Size { width: 760, height: 17680 }, '.'), "760 × 17.680 px");
        assert_eq!(grouped(1000, ','), "1,000");
        assert_eq!(grouped(999, ','), "999");
        assert_eq!(grouped(0, '.'), "0");
    }
}
