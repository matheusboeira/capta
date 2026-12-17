use std::rc::Rc;

use super::{
    bar::TIP_GAP,
    caption::{
        BarParts, CaptionAction, CaptionState, DRAWING_PARTS, PAGE_PARTS, PIN_PARTS, TitleBar, TitleRow, WindowState,
        Words,
    },
    chrome::{Label, label_around},
    pin::PinLook,
    ports::TextMeasure,
};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const HEIGHT: i32 = 36;
const ACTUAL_SIZE_PERCENT: i32 = 100;
const DIGIT_GROUP: usize = 3;

pub struct WindowBar {
    width: i32,
    top: i32,
    picture: Size,
    look: PinLook,
    title_measure: Option<Rc<dyn TextMeasure>>,
    percent: i32,
    parts: &'static BarParts,
    state: WindowState,
    caption: CaptionState,
    is_active: bool,
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
}

pub fn bar_height(scale: Scale) -> i32 {
    scale.px(HEIGHT)
}

impl WindowBar {
    pub fn of_a_page(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> WindowBar {
        WindowBar {
            width: 0,
            top: 0,
            picture,
            look,
            title_measure: None,
            percent: ACTUAL_SIZE_PERCENT,
            parts: &PAGE_PARTS,
            state: WindowState::Restored,
            caption: CaptionState::default(),
            is_active: true,
            scale,
            measure,
        }
    }

    pub fn of_a_pin(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> WindowBar {
        WindowBar {
            parts: &PIN_PARTS,
            ..WindowBar::of_a_page(picture, look, scale, measure)
        }
    }

    pub fn with_its_name(self, title_measure: Rc<dyn TextMeasure>) -> WindowBar {
        WindowBar { title_measure: Some(title_measure), ..self }
    }

    pub fn while_drawing(&self) -> WindowBar {
        WindowBar {
            parts: &DRAWING_PARTS,
            top: 0,
            title_measure: self.title_measure.clone(),
            caption: CaptionState { lit: Some(CaptionAction::Draw), ..CaptionState::default() },
            measure: Rc::clone(&self.measure),
            ..*self
        }
    }

    pub fn narrowest(&self) -> i32 {
        self.whole_row().narrowest()
    }

    pub fn stretch(&mut self, width: i32, state: WindowState) {
        self.lie_in(Rect { right: width, ..self.area() }, state);
    }

    pub fn lie_in(&mut self, area: Rect, state: WindowState) {
        self.width = area.width();
        self.top = area.top;
        self.state = state;
        self.caption = CaptionState { lit: self.caption.lit, ..CaptionState::default() };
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
        Rect::sized(Point { x: 0, y: self.top }, Size { width: self.width, height: bar_height(self.scale) })
    }

    pub fn hover(&mut self, at: Option<Point>) -> Option<Rect> {
        let hovered = at.and_then(|at| self.action_at(at));

        if hovered == self.caption.hovered {
            return None;
        }

        let painted = self.painted_area();
        self.caption = CaptionState { hovered, is_tip_shown: false, ..self.caption };

        Some(painted)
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
            icon: row.icon(),
            title,
            info,
            dividers: row.dividers(),
            buttons: row.buttons(self.caption, |action| self.words_on(action)),
            tip: self.tip(),
            is_active: self.is_active,
        }
    }

    fn painted_area(&self) -> Rect {
        self.tip().map_or(self.area(), |tip| self.area().union(tip.area))
    }

    fn tip(&self) -> Option<Label> {
        let hovered = self.caption.hovered.filter(|_| self.caption.is_tip_shown)?;
        let words = self.tip_of(hovered)?;
        let buttons = self.row().buttons(self.caption, |_| None);
        let button = buttons.into_iter().find(|button| button.action == hovered)?.area;
        let label = label_around(words.into(), self.measure.as_ref(), self.scale);
        let size = label.area.size();
        let gap = self.scale.px(TIP_GAP);
        let places = [button.bottom + gap, button.top - gap - size.height];

        let corner = Point {
            x: (button.center().x - size.width / 2).min(self.width - gap - size.width).max(gap),
            y: places[usize::from(self.top > 0)],
        };

        Some(Label { area: Rect::sized(corner, size), ..label })
    }

    fn tip_of(&self, action: CaptionAction) -> Option<&'static str> {
        let words = self.look.words;
        let is_drawing = self.caption.lit == Some(CaptionAction::Draw);

        match action {
            CaptionAction::ZoomOut => Some(words.zoom_out),
            CaptionAction::ZoomIn => Some(words.zoom_in),
            CaptionAction::ActualSize if self.percent != ACTUAL_SIZE_PERCENT => Some(words.actual_size),
            CaptionAction::ActualSize => self.parts.beside_the_size.is_empty().then_some(words.fit),
            CaptionAction::Draw => Some(words.pencil[usize::from(is_drawing)]),
            CaptionAction::CopyText => Some(words.copy_text),
            CaptionAction::Pin => Some(words.pin),
            CaptionAction::Save => Some(words.save),
            CaptionAction::Copy => Some(words.copy),
            CaptionAction::Minimize | CaptionAction::Maximize | CaptionAction::Restore | CaptionAction::Close => None,
        }
    }

    fn words_on(&self, action: CaptionAction) -> Option<String> {
        (action == CaptionAction::ActualSize).then(|| format!("{}%", self.percent))
    }

    fn row(&self) -> TitleRow<'_> {
        self.whole_row().fitted()
    }

    fn whole_row(&self) -> TitleRow<'_> {
        let title = self.title_measure.as_deref().map(|measure| Words { text: self.look.title().into(), measure });

        let info = Words {
            text: size_text(self.picture, self.look.words.digit_group),
            measure: self.measure.as_ref(),
        };

        TitleRow {
            area: self.area(),
            scale: self.scale,
            mark: &self.parts.mark,
            title,
            info: Some(info),
            beside_the_size: self.parts.beside_the_size,
            groups: self.parts.groups[self.state as usize],
        }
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
    use crate::{application::pin::PinKind, domain::texts::PORTUGUESE};

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 7 * text.chars().count() as i32, height }
        }
    }

    const PICTURE: Size = Size { width: 1584, height: 574 };
    const PAGE: Size = Size { width: 1640, height: 5920 };

    fn look(kind: PinKind) -> PinLook {
        PinLook { kind, words: &PORTUGUESE }
    }

    fn stretched(mut bar: WindowBar, width: i32) -> WindowBar {
        bar.stretch(width, WindowState::Restored);

        bar
    }

    fn pin_bar(width: i32) -> WindowBar {
        let scale = Scale::from_dpi(96);

        stretched(WindowBar::of_a_pin(PICTURE, look(PinKind::Capture), scale, Rc::new(FixedMeasure)), width)
    }

    fn page_bar(width: i32) -> WindowBar {
        let scale = Scale::from_dpi(96);
        let bar = WindowBar::of_a_page(PAGE, look(PinKind::Scrolling), scale, Rc::new(FixedMeasure));

        stretched(bar.with_its_name(Rc::new(FixedMeasure)), width)
    }

    fn area_of(bar: &TitleBar, action: CaptionAction) -> Option<Rect> {
        bar.buttons.iter().find(|button| button.action == action).map(|button| button.area)
    }

    fn hovered_in(bar: &TitleBar) -> Vec<CaptionAction> {
        bar.buttons.iter().filter(|button| button.is_hovered).map(|button| button.action).collect()
    }

    fn actions_in(bar: &TitleBar) -> Vec<CaptionAction> {
        bar.buttons.iter().map(|button| button.action).collect()
    }

    fn text_of(label: &Option<Label>) -> Option<String> {
        label.as_ref().map(|label| label.text.clone())
    }

    fn row(left: i32, right: i32) -> Option<Rect> {
        Some(Rect { left, top: 0, right, bottom: 36 })
    }

    #[test]
    fn the_bar_of_a_long_capture_has_its_actions_between_the_zoom_and_the_window_buttons() {
        let mut bar = page_bar(1920);
        bar.zoom_to(67);
        let title_bar = bar.title_bar();

        assert_eq!(bar.area(), Rect { left: 0, top: 0, right: 1920, bottom: 36 });
        assert_eq!(text_of(&title_bar.title).as_deref(), Some("Captura com rolagem"));
        assert_eq!(text_of(&title_bar.info).as_deref(), Some("1.640 × 5.920 px"));
        assert_eq!(area_of(&title_bar, CaptionAction::ZoomOut), row(1536, 1560));
        assert_eq!(area_of(&title_bar, CaptionAction::ActualSize), row(1560, 1598));
        assert_eq!(area_of(&title_bar, CaptionAction::ZoomIn), row(1598, 1622));
        assert_eq!(area_of(&title_bar, CaptionAction::CopyText), row(1639, 1675));
        assert_eq!(area_of(&title_bar, CaptionAction::Pin), row(1675, 1711));
        assert_eq!(area_of(&title_bar, CaptionAction::Save), row(1711, 1747));
        assert_eq!(area_of(&title_bar, CaptionAction::Copy), row(1747, 1783));
        assert_eq!(area_of(&title_bar, CaptionAction::Minimize), row(1800, 1840));
        assert_eq!(area_of(&title_bar, CaptionAction::Close), row(1880, 1920));
        assert_eq!(title_bar.dividers.iter().map(|divider| divider.left).collect::<Vec<_>>(), [1630, 1791]);
        assert_eq!(bar.action_at(Point { x: 900, y: 10 }), None);
    }

    #[test]
    fn the_bar_of_a_pin_has_only_its_size_the_zoom_the_pencil_copy_and_the_window_buttons() {
        let title_bar = pin_bar(792).title_bar();
        let [zoom, ends] = [PIN_PARTS.beside_the_size.to_vec(), PIN_PARTS.groups[0].concat()];

        assert_eq!(title_bar.title, None);
        assert_eq!(text_of(&title_bar.info).as_deref(), Some("1.584 × 574 px"));
        assert_eq!(actions_in(&title_bar), [zoom, ends].concat());
        assert_eq!(title_bar.info.map(|info| (info.area.left, info.area.right)), Some((38, 136)));
        assert_eq!(pin_bar(792).title_bar().buttons[0].area.left, 146);
        assert!(title_bar.buttons.iter().all(|button| !button.is_lit));
    }

    #[test]
    fn the_pencil_is_lit_while_drawing_and_a_pin_is_not_pinned_again() {
        let drawing = pin_bar(792).while_drawing().title_bar();
        let lit: Vec<CaptionAction> =
            drawing.buttons.iter().filter(|button| button.is_lit).map(|button| button.action).collect();

        assert_eq!(lit, [CaptionAction::Draw]);
        assert!(!actions_in(&drawing).contains(&CaptionAction::Pin));
        assert!(actions_in(&drawing).contains(&CaptionAction::CopyText));
    }

    #[test]
    fn a_narrow_bar_drops_its_zoom_then_its_size_and_keeps_its_buttons_down_to_the_narrowest() {
        let parts = |bar: WindowBar| {
            let bar = bar.title_bar();

            (bar.title.is_some(), bar.info.is_some(), area_of(&bar, CaptionAction::ZoomIn).is_some(), bar.buttons.len())
        };
        let drawing = pin_bar(0).while_drawing();

        assert_eq!(parts(pin_bar(792)), (false, true, true, 8));
        assert_eq!(parts(pin_bar(430)), (false, true, false, 5));
        assert_eq!(parts(pin_bar(pin_bar(0).narrowest())), (false, false, false, 5));
        assert_eq!(parts(page_bar(700)), (false, true, true, 10));
        assert_eq!(parts(page_bar(page_bar(0).narrowest())), (false, false, true, 10));
        assert_eq!(parts(stretched(drawing.while_drawing(), drawing.narrowest())), (false, false, true, 10));
    }

    #[test]
    fn a_maximized_window_offers_to_restore_it_and_forgets_the_button_that_was_lit() {
        let mut bar = page_bar(956);
        bar.hover(Some(Point { x: 890, y: 10 }));

        assert_eq!(hovered_in(&bar.title_bar()), [CaptionAction::Maximize]);

        bar.stretch(1536, WindowState::Maximized);

        assert_eq!(area_of(&bar.title_bar(), CaptionAction::Restore).map(|area| area.right), Some(1496));
        assert!(area_of(&bar.title_bar(), CaptionAction::Maximize).is_none());
        assert!(hovered_in(&bar.title_bar()).is_empty());
    }

    #[test]
    fn a_button_lights_up_only_while_the_pointer_is_on_it() {
        let mut bar = page_bar(1920);

        assert_eq!(bar.hover(Some(Point { x: 900, y: 10 })), None);
        assert_eq!(bar.hover(Some(Point { x: 1900, y: 10 })), Some(bar.area()));
        assert_eq!(hovered_in(&bar.title_bar()), [CaptionAction::Close]);
        assert_eq!(bar.hover(Some(Point { x: 1890, y: 20 })), None);
        assert_eq!(bar.hover(None), Some(bar.area()));
        assert!(hovered_in(&bar.title_bar()).is_empty());
    }

    #[test]
    fn a_tip_names_the_action_under_the_pointer_inside_the_window_and_goes_with_the_pointer() {
        let mut bar = page_bar(1920);
        bar.hover(Some(Point { x: 1760, y: 10 }));

        assert_eq!(bar.title_bar().tip, None);

        let shown = bar.show_tip().unwrap();

        assert_eq!(text_of(&bar.title_bar().tip).as_deref(), Some("Copiar (Ctrl+C)"));
        assert!(shown.top > 36 && shown.right <= 1920, "{shown:?}");
        assert_eq!(bar.hover(None), Some(bar.area().union(shown)));
        assert_eq!(bar.title_bar().tip, None);

        bar.hover(Some(Point { x: 1890, y: 10 }));

        assert_eq!(bar.show_tip(), None);
    }

    #[test]
    fn the_percentage_says_what_its_click_does_next() {
        let tip = |mut bar: WindowBar, percent: i32| {
            bar.zoom_to(percent);
            let place = area_of(&bar.title_bar(), CaptionAction::ActualSize).unwrap();
            bar.hover(Some(place.center()));
            bar.show_tip();

            text_of(&bar.title_bar().tip)
        };

        assert_eq!(tip(page_bar(1920), 100).as_deref(), Some("Ajustar à janela"));
        assert_eq!(tip(page_bar(1920), 50).as_deref(), Some("Voltar a 100%"));
        assert_eq!(tip(pin_bar(792), 100), None);
    }

    #[test]
    fn a_bar_hung_below_the_picture_answers_there_and_tells_its_tips_above() {
        let mut bar = pin_bar(792);
        bar.lie_in(bar.area().translated(Point { x: 0, y: 400 }), WindowState::Restored);
        let copy = area_of(&bar.title_bar(), CaptionAction::Copy).unwrap();
        bar.hover(Some(copy.center()));

        assert_eq!((bar.area().top, copy.top, copy.bottom), (400, 400, 436));
        assert!(bar.show_tip().is_some_and(|tip| tip.bottom < 400));
        assert_eq!(bar.action_at(Point { x: copy.left + 5, y: 10 }), None);
    }

    #[test]
    fn the_window_is_held_by_the_part_of_the_bar_with_no_button() {
        let bar = pin_bar(792);

        assert!(bar.is_bare_at(Point { x: 450, y: 10 }));
        assert!(!bar.is_bare_at(Point { x: 600, y: 10 }));
        assert!(!bar.is_bare_at(Point { x: 450, y: 40 }));
    }

    #[test]
    fn long_sizes_group_their_digits_by_thousands() {
        assert_eq!(size_text(Size { width: 760, height: 17680 }, '.'), "760 × 17.680 px");
        assert_eq!(grouped(1000, ','), "1,000");
        assert_eq!(grouped(999, ','), "999");
        assert_eq!(grouped(0, '.'), "0");
    }
}
