use super::*;
use crate::{infrastructure::text_reader::ReadingText, interface::area_text::News};

impl Overlay {
    pub(super) fn look_for_text(&self, window: HWND) {
        let left = self.text.leave_all_but(self.session.borrow().area_being_read());
        left.into_iter().for_each(|area| repaint(window, self.viewport.get().area_on_window(area)));
        let wanted = self.session.borrow_mut().area_with_text();

        let Some(area) = wanted else {
            return;
        };

        let Ok(image) = self.export(Ending::CopyText) else {
            self.change(window, |session| session.receive_text(Err(DeliveryFailure::NotRead)));
            return;
        };

        self.text.start(window, self.kit.text.start_reading(image), area);
        repaint(window, self.viewport.get().area_on_window(area));
    }

    pub(super) fn follow_the_text(&self, window: HWND) -> Outcome {
        let news = self.text.news();
        let shimmering = self.text.repainted_now().map(|area| self.viewport.get().area_on_window(area));
        let card = self.session.borrow().text_card().map(|card| card.reach(self.session.borrow().scale()));
        shimmering.into_iter().chain(card).for_each(|area| repaint(window, area));
        self.text.rest_when_still(window);

        match news {
            Some(News::Read(read)) => self.change(window, |session| session.receive_text(read)),
            Some(News::Slow) => self.change(window, CaptureSession::say_the_reading_is_slow),
            None => Outcome::Handled,
        }
    }

    pub(super) fn paint_the_text(&self, scene: &mut Frame, dirty: Rect, card: Option<&(TextCard, Presence)>) {
        let scale = self.session.borrow().scale();
        let touching = card.filter(|(card, _)| card.reach(scale).intersection(dirty).is_some());

        if let Some((card, presence)) = touching {
            let painter = self.painter.borrow();
            painter.paint_text_card(scene, dirty.origin(), (card, *presence), &self.kit.card_fonts);
        }
    }

    pub(super) fn paint_the_shimmer(&self, scene: &mut Frame, origin: Point) {
        let on_window = |area| self.viewport.get().area_on_window(area);
        self.text.paint(scene, origin, on_window);
        self.search.paint(scene, origin, on_window);
    }

    pub(super) fn shown_text(&self, session: &CaptureSession) -> Option<(TextCard, Presence)> {
        session.text_card().map(|card| (card, self.text.presence(session.scale())))
    }

    pub(super) fn hand_over_the_text(&self, window: HWND, ending: Ending) -> Option<(HWND, ReadingText)> {
        if ending != Ending::CopyText {
            return None;
        }

        let read = self.session.borrow().taken_text().cloned().map(ReadingText::already);
        let reading = read.or_else(|| self.text.take())?;
        self.remember_area(window);

        Some((self.app_window, reading))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        application::{ports::ReadText, text_card::TextAction},
        domain::geometry::Scale,
        infrastructure::frame::tests::frame_of,
        interface::settings_window::tests::kit,
    };

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 900, bottom: 600 };
    const AREA: Rect = Rect { left: 200, top: 120, right: 620, bottom: 260 };
    pub(in super::super) const PLAIN: Modifiers = Modifiers { is_control: false, is_shift: false };
    const COPY_THE_TEXT: Modifiers = Modifiers { is_control: true, is_shift: true };

    pub(in super::super) fn overlay() -> Overlay {
        let shade = |index: i32| 0xFF00_0000 | (index as u32).wrapping_mul(2_654_435_761) >> 8;
        let pixels: Vec<u32> = (0..SCREEN.width() * SCREEN.height()).map(shade).collect();
        let kit = Rc::new(kit());

        let stage = Stage {
            viewport: Viewport::new(SCREEN.size(), SCREEN, Scale::from_dpi(96)),
            started_as: WindowState::Restored,
            exit: Box::new(ScreenExit),
            header: Box::new(NoHeader),
            room: None,
            rail: None,
            pinning: None,
            desk: BLACK,
            paper_color: BLACK,
        };

        let overlay = Overlay::new(HWND::default(), kit.clone(), frame_of(SCREEN.width(), &pixels), stage);
        let faces = TextFaces {
            strong: kit.card_fonts.strong.clone(),
            code: kit.card_fonts.code.clone(),
        };
        overlay.session.borrow_mut().show_text_with(faces);
        overlay.session.borrow_mut().preselect(AREA);

        overlay
    }

    fn picture_of(overlay: &Overlay) -> Frame {
        let (session, composition) = (overlay.session.borrow(), overlay.composition.borrow());

        overlay.compose(SCREEN, &overlay.shown(&session, &composition)).unwrap()
    }

    pub(in super::super) fn repaints_all_that_changes(
        overlay: &Overlay,
        what: &str,
        change: impl FnOnce(&mut CaptureSession),
    ) {
        overlay.session.borrow_mut().take_dirty();
        let before = picture_of(overlay);
        change(&mut overlay.session.borrow_mut());
        let dirty = overlay.session.borrow_mut().take_dirty();
        let after = picture_of(overlay);
        let at = |index: i32| Point { x: index % SCREEN.width(), y: index / SCREEN.width() };
        let pixels = before.pixels().iter().zip(after.pixels()).zip(0..);
        let changed: Vec<Point> = pixels.filter(|((old, new), _)| old != new).map(|(_, index)| at(index)).collect();
        let missed = changed.iter().find(|at| !dirty.iter().any(|area| area.contains(**at)));

        assert!(!changed.is_empty(), "{what} changes nothing");
        assert_eq!(missed, None, "{what}");
    }

    fn button(session: &CaptureSession, action: TextAction) -> Point {
        let card = session.text_card().unwrap();

        card.buttons.iter().find(|button| button.action == action).unwrap().area.center()
    }

    #[test]
    fn reading_the_text_repaints_all_that_changed_from_the_first_key_to_another_area() {
        let overlay = overlay();
        let lines: Vec<String> = (1..=40).map(|line| format!("linha {line} do texto lido")).collect();
        let long = ReadText { text: lines.join("\r\n"), is_code: false };

        repaints_all_that_changes(&overlay, "asking", |session| {
            session.key(Key::C, COPY_THE_TEXT);
            session.area_with_text();
        });

        repaints_all_that_changes(&overlay, "waiting", CaptureSession::say_the_reading_is_slow);
        repaints_all_that_changes(&overlay, "showing", |session| session.receive_text(Ok(long)));

        repaints_all_that_changes(&overlay, "pointing", |session| {
            session.move_to(button(session, TextAction::OtherArea), PLAIN);
        });

        repaints_all_that_changes(&overlay, "opening", |session| {
            let body = session.text_card().and_then(|card| card.body).unwrap();
            let more = body.more.unwrap().area().translated(body.area.origin()).center();
            session.press(more, PLAIN);
            session.release();
        });

        repaints_all_that_changes(&overlay, "scrolling", |session| {
            let body = session.text_card().and_then(|card| card.body).unwrap();
            session.move_to(body.area.center(), PLAIN);
            session.wheel(-2);
        });

        repaints_all_that_changes(&overlay, "leaving", |session| {
            session.press(button(session, TextAction::OtherArea), PLAIN);
            session.release();
        });
    }
}
