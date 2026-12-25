use super::*;
use crate::{
    application::{notice::notice_saying, ports::Lines, private_spots::LARGEST_READ},
    domain::texts::PLACEHOLDER,
};

impl CaptureSession {
    pub fn area_to_read(&mut self) -> Option<Rect> {
        self.privacy.area_to_read()
    }

    pub fn area_searched(&self) -> Option<Rect> {
        self.hiding_area().filter(|area| self.privacy.is_about(*area))
    }

    pub fn receive_words(&mut self, readings: &[Lines]) {
        let is_awaited = self.area_searched().is_some();
        self.privacy.receive(readings);

        if is_awaited {
            self.tell_what_was_found();
        }
    }

    pub fn finding(&self) -> Option<&Label> {
        self.notices.finding()
    }

    pub fn takes_finding(&mut self) -> bool {
        self.notices.takes_finding()
    }

    pub(super) fn show_finding(&mut self, finding: Option<Label>) {
        let changed = self.notices.show_finding(finding);
        self.dirty_on_window.extend(changed);
    }

    pub(super) fn hiding_area(&self) -> Option<Rect> {
        self.chosen_area().filter(|_| self.tool == Some(HIDING))
    }

    pub(super) fn data_search(&self) -> Option<DataSearch> {
        self.hiding_area().map(|area| self.privacy.search_in(area, self.layers.shapes()))
    }

    pub(super) fn find_data(&mut self) -> Reaction {
        let Some(area) = self.hiding_area() else {
            return Reaction::Continue;
        };

        if area.pixel_count() > LARGEST_READ {
            self.tell(self.texts.private_data.too_large.into());
            return Reaction::Continue;
        }

        match self.privacy.found_in(area) {
            Some(_) => self.tell_what_was_found(),
            None => self.privacy.ask_about(area),
        }

        Reaction::Continue
    }

    pub(super) fn to_hide(&self) -> Vec<Rect> {
        self.hiding_area().map(|area| self.privacy.still_shown(area, self.layers.shapes())).unwrap_or_default()
    }

    pub(super) fn hide(&mut self, spot: Rect) {
        let [from, _, to, _] = spot.corners();
        let one_block = Ink { width: spot.width().max(spot.height()), ..self.ink() };
        let mut pixelation = Stroke::Pixelate.start(from, one_block);
        pixelation.extend(to);
        self.keep(pixelation);
    }

    pub(super) fn hide_all(&mut self) -> Reaction {
        self.to_hide().into_iter().for_each(|spot| self.hide(spot));

        Reaction::Continue
    }

    fn tell_what_was_found(&mut self) {
        let texts = &self.texts.private_data;
        let found = self.hiding_area().and_then(|area| self.privacy.found_in(area));

        let text = match (found, self.to_hide().len()) {
            (None, _) => texts.failed.into(),
            (Some(0), _) => texts.found_none.into(),
            (Some(_), 0) => texts.all_hidden.into(),
            (Some(_), 1) => texts.found_one.into(),
            (Some(_), shown) => texts.found.replace(PLACEHOLDER, &shown.to_string()),
        };

        self.tell(text);
    }

    fn tell(&mut self, text: String) {
        let finding = self.placed(notice_saying(text, self.chrome_measure.as_ref(), self.scale));
        self.show_notice(None);
        self.hide_report();
        self.show_finding(Some(finding));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{
            ADDRESS, AREA, NO_MODIFIERS, click, drag, pin_being_drawn_on, point, private_lines, selected, words_on,
        },
        *,
    };

    fn searching() -> CaptureSession {
        let mut session = selected();
        session.key(Key::X, NO_MODIFIERS);
        click(&mut session, Button::FindData);
        session.area_to_read();

        session
    }

    fn told(session: &CaptureSession) -> Option<&str> {
        session.finding().map(|finding| finding.text.as_str())
    }

    #[test]
    fn the_area_is_read_only_after_the_button_is_pressed() {
        let mut session = selected();
        session.key(Key::X, NO_MODIFIERS);
        let with_the_tool_in_hand = session.area_to_read();
        let words = words_on(&session, Button::FindData);
        click(&mut session, Button::FindData);

        assert_eq!((with_the_tool_in_hand, words.as_deref()), (None, Some("Procurar dados")));
        assert_eq!([session.area_to_read(), session.area_to_read()], [Some(AREA), None]);
        assert_eq!(session.area_searched(), Some(AREA));
    }

    #[test]
    fn the_button_says_it_is_searching_and_waits_for_the_answer() {
        let mut session = searching();
        let words = words_on(&session, Button::FindData);
        click(&mut session, Button::FindData);

        assert_eq!(words.as_deref(), Some("Procurando…"));
        assert_eq!((session.area_to_read(), told(&session)), (None, None));
    }

    #[test]
    fn what_was_found_is_told_beside_the_bar_until_the_next_press() {
        let mut session = searching();
        session.take_dirty();
        session.receive_words(&[private_lines(), private_lines()]);
        let finding = session.finding().unwrap().clone();
        let starts_the_timer = [session.takes_finding(), session.takes_finding()];

        assert_eq!(finding.text, "2 dados sensíveis encontrados. Confira se falta algum.");
        assert_eq!(starts_the_timer, [true, false]);
        assert!(session.take_dirty().iter().any(|area| area.union(finding.area) == *area));
        assert!(session.chrome().unwrap().toolbar.unwrap().panel.intersection(finding.area).is_none());

        session.press(point(700, 300), NO_MODIFIERS);

        assert_eq!(told(&session), None);
    }

    #[test]
    fn nothing_found_and_nothing_read_are_told_apart() {
        let mut empty = searching();
        empty.receive_words(&[Vec::new()]);
        let mut unread = searching();
        unread.receive_words(&[]);

        assert_eq!(told(&empty), Some("Nenhum dado sensível encontrado. Confira antes de enviar."));
        assert_eq!(told(&unread), Some("Não foi possível procurar dados nesta área"));

        click(&mut empty, Button::FindData);
        click(&mut unread, Button::FindData);

        assert_eq!((empty.area_to_read(), unread.area_to_read()), (None, Some(AREA)));
    }

    #[test]
    fn searching_again_after_hiding_everything_says_so_without_reading() {
        let mut session = searching();
        session.receive_words(&[private_lines()]);
        click(&mut session, Button::HideData);
        let after_hiding = session.finding().is_some();
        click(&mut session, Button::FindData);

        assert!(!after_hiding);
        assert_eq!(told(&session), Some("O que foi encontrado já está escondido. Confira se falta algum."));
        assert_eq!(session.area_to_read(), None);
    }

    #[test]
    fn an_answer_that_comes_after_the_tool_was_put_down_waits_for_it_in_silence() {
        let mut session = searching();
        session.key(Key::P, NO_MODIFIERS);
        let searched = session.area_searched();
        session.receive_words(&[private_lines()]);
        let while_drawing = session.finding().is_some();
        session.key(Key::X, NO_MODIFIERS);

        assert_eq!((searched, while_drawing), (None, false));
        assert_eq!(words_on(&session, Button::HideData).as_deref(), Some("Esconder os 2 dados"));
    }

    #[test]
    fn a_larger_area_asks_for_a_new_search_and_never_lights_what_was_not_read() {
        let mut session = searching();
        drag(&mut session, AREA.corners()[2], point(AREA.right + 60, AREA.bottom + 40));
        let while_reading = (session.area_searched(), words_on(&session, Button::FindData));
        session.receive_words(&[private_lines()]);

        assert_eq!(while_reading, (None, Some("Procurar dados".into())));
        assert_eq!(told(&session), None);
        assert!(session.chrome().unwrap().found_outlines.is_empty());
        assert_eq!(words_on(&session, Button::FindData).as_deref(), Some("Procurar dados"));
    }

    #[test]
    fn a_page_too_large_to_read_says_so_at_once() {
        let mut session = pin_being_drawn_on(Size { width: 1920, height: 9000 });
        session.key(Key::X, NO_MODIFIERS);
        let words = words_on(&session, Button::FindData);
        click(&mut session, Button::FindData);

        assert_eq!(words.as_deref(), Some("Procurar\ndados"));
        assert_eq!(told(&session), Some("Área grande demais para procurar dados. Selecione uma menor."));
        assert_eq!(session.area_to_read(), None);
    }

    #[test]
    fn a_click_on_one_outline_hides_it_and_what_is_left_keeps_its_outline_and_is_counted() {
        let mut session = searching();
        session.receive_words(&[private_lines()]);
        session.press(ADDRESS.translated(AREA.origin()).center(), NO_MODIFIERS);
        session.release();

        assert_eq!(words_on(&session, Button::HideData).as_deref(), Some("Esconder o dado"));
        assert_eq!(session.chrome().unwrap().found_outlines.len(), 1);
        assert_eq!(session.shapes().map(|shape| shape.tool()).collect::<Vec<_>>(), [HIDING]);
    }
}
