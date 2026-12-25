use super::*;
use crate::application::{
    ports::{DeliveryFailure, ReadText},
    text_card::{TextAction, TextCard, TextLook},
    text_preview::TextFaces,
};

impl CaptureSession {
    pub fn show_text_with(&mut self, faces: TextFaces) {
        self.text.show_with(faces);
    }

    pub fn area_with_text(&mut self) -> Option<Rect> {
        let area = self.chosen_area().filter(|_| self.drag.is_none())?;
        let asked = self.text.ask_about(area)?;
        self.put_tool_down();

        Some(asked)
    }

    pub fn area_being_read(&self) -> Option<Rect> {
        self.chosen_area().filter(|_| self.is_reading())
    }

    pub fn say_the_reading_is_slow(&mut self) {
        let card = self.text_look(|look| look.waiting()).filter(|_| self.text.is_waiting());
        card.into_iter().for_each(|card| self.text.show(card));
    }

    pub fn receive_text(&mut self, read: Result<ReadText, DeliveryFailure>) {
        let card = self.text_look(|look| match &read {
            Ok(read) => look.summary(read),
            Err(failure) => look.failed(failure),
        });

        if let Some(card) = card.filter(|_| self.text.is_waiting()) {
            self.text.receive(read, card);
        }
    }

    pub fn taken_text(&self) -> Option<&ReadText> {
        self.chosen_area().and_then(|area| self.text.text_of(area))
    }

    pub fn text_card(&self) -> Option<TextCard> {
        let area = self.chosen_area().filter(|_| !self.size_form.is_open())?;

        Some(self.text.card_of(area)?.placed(self.in_view(area), self.stage(), self.scale))
    }

    pub(super) fn is_reading(&self) -> bool {
        self.text.is_on()
    }

    pub(super) fn read_or_copy_text(&mut self) -> Reaction {
        if self.is_reading() {
            return self.copy_what_is_read();
        }

        if self.text.faces().is_none() || self.chosen_area().is_none() {
            return self.finish(Ending::CopyText);
        }

        self.finish_editing();
        self.clear_picking();
        self.put_tool_down();
        self.color_panel.close();
        self.set_hover(None);
        self.text.start();

        Reaction::Continue
    }

    pub(super) fn press_on_the_text(&mut self, at: Point) -> Option<Reaction> {
        let card = self.text_card().filter(|card| card.panel.contains(at))?;
        self.show_notice(None);

        match card.action_at(at) {
            Some(TextAction::Copy | TextAction::CopyWhenRead) => return Some(self.copy_what_is_read()),
            Some(TextAction::Unfold) => self.unfold_the_text(),
            Some(TextAction::OtherArea) => {
                self.text.forget_the_area();
                self.select(None);
                self.keep_area();
            }
            None => {}
        }

        Some(Reaction::Continue)
    }

    pub(super) fn key_while_reading(&mut self, key: Key, modifiers: Modifiers) -> Option<Reaction> {
        if !self.is_reading() || self.chosen_area().is_none() {
            return None;
        }

        match (key, modifiers.is_control) {
            (Key::Enter, _) | (Key::C, true) => return Some(self.copy_what_is_read()),
            (Key::Escape, _) => self.stop_reading(),
            _ => {}
        }

        Some(Reaction::Continue)
    }

    pub(super) fn is_on_the_text(&self, at: Point) -> bool {
        self.text_card().is_some_and(|card| card.panel.contains(at))
    }

    pub(super) fn covers_the_label_of(&self, area: Rect) -> bool {
        self.text_card().is_some_and(|card| card.panel.intersection(self.area_label(area).area).is_some())
    }

    pub(super) fn hover_text(&mut self, at: Point) {
        self.text.hover(self.text_card().and_then(|card| card.action_at(at)));
    }

    pub(super) fn wheel_on_the_text(&mut self, notches: i32) -> bool {
        let is_over = self.pointer.is_some_and(|at| self.is_on_the_text(at));

        if is_over {
            self.text.scroll(notches);
        }

        is_over
    }

    pub(super) fn refresh_text(&mut self) {
        let card = self.text_card();

        if card == self.shown_text {
            return;
        }

        let scale = self.scale;
        let changed = [&self.shown_text, &card].map(|card| card.as_ref().map(|card| card.reach(scale)));
        let label = self.chosen_area().map(|area| self.area_label(area).area);
        self.dirty_on_window.extend(changed.into_iter().flatten().chain(label));
        self.shown_text = card;
    }

    fn copy_what_is_read(&mut self) -> Reaction {
        let is_waiting = self.chosen_area().is_some_and(|area| self.text.is_waiting_for(area));

        match is_waiting || self.taken_text().is_some() {
            true => self.finish(Ending::CopyText),
            false => Reaction::Continue,
        }
    }

    fn unfold_the_text(&mut self) {
        let card = self.taken_text().and_then(|read| self.text_look(|look| look.full(read)));
        card.into_iter().for_each(|card| self.text.show(card));
    }

    fn stop_reading(&mut self) {
        self.text.stop();
        self.refresh_toolbar();
    }

    fn text_look<T>(&self, use_it: impl FnOnce(&TextLook) -> T) -> Option<T> {
        let faces = self.text.faces()?;

        let look = TextLook {
            scale: self.scale,
            plain: self.chrome_measure.as_ref(),
            strong: faces.strong.as_ref(),
            code: faces.code.as_ref(),
            texts: self.texts,
        };

        Some(use_it(&look))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{AREA, CONTROL_SHIFT, HalfHeightPerCharacter, NO_MODIFIERS, center_of, drag, point, selected},
        *,
    };

    const LONG: usize = 30;

    fn reading() -> CaptureSession {
        let mut session = selected();
        let measure = Rc::new(HalfHeightPerCharacter);
        session.show_text_with(TextFaces { strong: measure.clone(), code: measure });
        session.key(Key::C, CONTROL_SHIFT);

        session
    }

    fn with_text(lines: usize) -> CaptureSession {
        let mut session = reading();
        session.area_with_text();
        let text = (1..=lines).map(|line| format!("linha {line}")).collect::<Vec<_>>().join("\r\n");
        session.receive_text(Ok(ReadText { text, is_code: false }));

        session
    }

    fn click(session: &mut CaptureSession, action: TextAction) -> Reaction {
        let card = session.text_card().unwrap();
        let body = card.body.as_ref().map(|body| body.area.origin()).unwrap_or_default();
        let button = card.buttons.iter().find(|button| button.action == action).map(|button| button.area);
        let more = card.body.as_ref().and_then(|body| body.more.as_ref()).map(|more| more.area().translated(body));
        let reaction = session.press(button.or(more).unwrap().center(), NO_MODIFIERS);
        session.release();

        reaction
    }

    fn has_toolbar(session: &CaptureSession) -> bool {
        session.chrome().is_some_and(|chrome| chrome.toolbar.is_some())
    }

    #[test]
    fn reading_the_text_keeps_the_capture_open_and_puts_the_toolbar_away() {
        let mut session = selected();
        let measure = Rc::new(HalfHeightPerCharacter);
        session.show_text_with(TextFaces { strong: measure.clone(), code: measure });
        let had_toolbar = has_toolbar(&session);
        let reaction = session.key(Key::C, CONTROL_SHIFT);

        assert_eq!((had_toolbar, reaction, has_toolbar(&session)), (true, Reaction::Continue, false));
        assert_eq!([session.area_with_text(), session.area_with_text()], [Some(AREA), None]);
        assert_eq!((session.selection(), session.text_card()), (Some(AREA), None));
    }

    #[test]
    fn a_second_press_does_not_wait_for_the_text() {
        let mut session = reading();
        session.area_with_text();
        session.say_the_reading_is_slow();

        assert_eq!(click(&mut session, TextAction::CopyWhenRead), Reaction::Finish(Ending::CopyText));
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::CopyText));
        assert_eq!(session.key(Key::C, CONTROL_SHIFT), Reaction::Finish(Ending::CopyText));
        assert_eq!(session.taken_text(), None);
    }

    #[test]
    fn the_card_copies_what_it_shows() {
        let mut session = with_text(2);
        let read = session.taken_text().map(|read| read.text.clone());

        assert_eq!(read.as_deref(), Some("linha 1\r\nlinha 2"));
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::CopyText));
        assert_eq!(click(&mut session, TextAction::Copy), Reaction::Finish(Ending::CopyText));
    }

    #[test]
    fn an_area_with_no_text_copies_nothing_and_stays_open() {
        let mut session = reading();
        session.area_with_text();
        session.receive_text(Err(DeliveryFailure::NoText));

        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(
            session.text_card().and_then(|card| card.words).map(|words| words.text).as_deref(),
            Some("Nenhum texto encontrado")
        );
    }

    #[test]
    fn escape_goes_back_to_the_toolbar_and_only_then_closes() {
        let mut session = with_text(2);
        let first = session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!((first, session.text_card(), has_toolbar(&session)), (Reaction::Continue, None, true));
        assert_eq!((session.selection(), session.area_with_text()), (Some(AREA), None));
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn a_changed_area_drops_the_card_and_is_read_when_it_is_let_go() {
        let mut session = with_text(2);
        session.press(point(AREA.right, 300), NO_MODIFIERS);
        session.move_to(point(1200, 300), NO_MODIFIERS);
        let while_pulling = (session.text_card(), session.area_with_text());
        session.release();

        assert_eq!(while_pulling, (None, None));
        assert_eq!(session.area_with_text(), Some(Rect { right: 1200, ..AREA }));
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::CopyText));
    }

    #[test]
    fn an_area_pulled_back_to_its_place_shows_the_same_card() {
        let mut session = with_text(2);
        let card = session.text_card();
        session.press(point(AREA.right, 300), NO_MODIFIERS);
        session.move_to(point(1200, 300), NO_MODIFIERS);
        session.move_to(point(AREA.right, 300), NO_MODIFIERS);
        session.release();

        assert_eq!((session.area_with_text(), session.text_card()), (None, card));
    }

    #[test]
    fn another_area_is_read_by_itself_and_escape_without_one_closes() {
        let mut session = with_text(2);
        let button = click(&mut session, TextAction::OtherArea);
        let without_area = (session.selection(), session.text_card(), session.area_with_text());
        let mut closing = with_text(2);
        click(&mut closing, TextAction::OtherArea);
        drag(&mut session, point(100, 600), point(300, 700));

        assert_eq!((button, without_area), (Reaction::Continue, (None, None, None)));
        assert_eq!(session.area_with_text(), Some(Rect { left: 100, top: 600, right: 300, bottom: 700 }));
        assert_eq!(closing.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn the_same_area_picked_again_is_read_again() {
        let mut session = with_text(2);
        click(&mut session, TextAction::OtherArea);
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));

        assert_eq!((session.text_card(), session.area_with_text()), (None, Some(AREA)));
    }

    #[test]
    fn the_second_click_on_another_area_does_not_pick_the_window_under_it() {
        let mut session = with_text(2);
        session.keep_windows([AREA]);
        let card = session.text_card().unwrap();
        let other = card.buttons.iter().find(|button| button.action == TextAction::OtherArea).unwrap().area.center();
        click(&mut session, TextAction::OtherArea);
        session.double_press(other, NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), None);
    }

    #[test]
    fn a_double_click_on_the_text_button_keeps_the_area() {
        let mut session = selected();
        let measure = Rc::new(HalfHeightPerCharacter);
        session.show_text_with(TextFaces { strong: measure.clone(), code: measure });
        let button = center_of(&session, Button::CopyText);
        session.press(button, NO_MODIFIERS);
        session.release();
        session.double_press(button, NO_MODIFIERS);
        session.release();

        assert_eq!((session.selection(), session.area_being_read()), (Some(AREA), Some(AREA)));
    }

    #[test]
    fn the_right_button_leaves_the_reading_with_the_area() {
        let mut session = with_text(2);
        session.step_back();
        let without_area = session.selection();
        drag(&mut session, point(100, 200), point(300, 300));

        assert_eq!((without_area, session.area_with_text(), has_toolbar(&session)), (None, None, true));
    }

    #[test]
    fn the_card_waits_for_the_exact_size_to_be_closed() {
        let mut session = with_text(2);
        let card = session.text_card();
        session.push(Button::ExactSize);
        let under_the_form = session.text_card();
        session.push(Button::ExactSize);

        assert!(card.is_some());
        assert_eq!((under_the_form, session.text_card()), (None, card));
    }

    #[test]
    fn a_long_text_opens_and_turns_with_the_wheel_over_it() {
        let mut session = with_text(LONG);
        click(&mut session, TextAction::Unfold);
        let scrolled = |session: &CaptureSession| session.text_card().unwrap().body.unwrap().scrolled;
        let over = session.text_card().unwrap().panel.center();
        session.move_to(over, NO_MODIFIERS);
        session.wheel(-1);
        let turned = scrolled(&session);
        session.move_to(AREA.center(), NO_MODIFIERS);
        session.wheel(-1);

        assert!(turned > 0);
        assert_eq!(scrolled(&session), turned);
    }

    #[test]
    fn a_button_lights_under_the_pointer_and_repaints_only_the_card() {
        let mut session = with_text(2);
        session.take_dirty();
        let label = session.chrome().and_then(|chrome| chrome.label).unwrap().area;
        let card = session.text_card().unwrap();
        let copy = card.buttons.iter().find(|button| button.action == TextAction::Copy).unwrap().area.center();
        session.move_to(copy, NO_MODIFIERS);
        let dirty = session.take_dirty();

        assert_eq!(session.text_card().and_then(|card| card.hovered), Some(TextAction::Copy));
        assert_eq!(session.cursor_at(copy, NO_MODIFIERS), Cursor::Arrow);
        assert!(dirty.iter().all(|area| *area == label || *area == card.reach(session.scale())));
    }

    #[test]
    fn the_size_leaves_while_the_card_is_over_it() {
        let low = Rect { left: 400, top: 700, right: 700, bottom: 1060 };
        let mut session = with_text(2);
        let is_told = |session: &CaptureSession| session.chrome().is_some_and(|chrome| chrome.label.is_some());
        let below = is_told(&session);
        click(&mut session, TextAction::OtherArea);
        drag(&mut session, low.origin(), point(low.right, low.bottom));
        session.area_with_text();
        let while_reading = is_told(&session);
        session.receive_text(Ok(ReadText { text: "Olá".into(), is_code: false }));

        assert_eq!([below, while_reading, is_told(&session)], [true, true, false]);
    }

    #[test]
    fn a_press_on_the_card_takes_the_warning_away_and_the_next_closing_asks_again() {
        let mut session = selected();
        let measure = Rc::new(HalfHeightPerCharacter);
        session.show_text_with(TextFaces { strong: measure.clone(), code: measure });
        session.key(Key::P, NO_MODIFIERS);
        drag(&mut session, point(500, 350), point(700, 350));
        session.key(Key::C, CONTROL_SHIFT);
        session.area_with_text();
        session.receive_text(Ok(ReadText { text: "Olá".into(), is_code: false }));
        session.close();
        let is_warned = session.notice().is_some();
        click(&mut session, TextAction::OtherArea);

        assert_eq!((is_warned, session.notice()), (true, None));
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert!(session.notice().is_some());
    }

    #[test]
    fn a_read_that_comes_after_escape_is_left_aside() {
        let mut session = reading();
        session.area_with_text();
        session.key(Key::Escape, NO_MODIFIERS);
        session.receive_text(Ok(ReadText { text: "tarde".into(), is_code: false }));

        assert_eq!((session.text_card(), session.taken_text()), (None, None));
    }
}
