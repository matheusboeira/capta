use super::*;

const FINDING_SHOWN_MS: u32 = 4000;

impl Overlay {
    pub(super) fn look_for_private_data(&self, window: HWND) {
        let left = self.search.leave_all_but(self.session.borrow().area_searched());
        left.into_iter().for_each(|area| repaint(window, self.viewport.get().area_on_window(area)));
        let wanted = self.session.borrow_mut().area_to_read();

        let Some(area) = wanted else {
            return;
        };

        let part = self.composition.borrow().picture().region(area);

        let Ok(part) = part else {
            self.change(window, |session| session.receive_words(&[]));
            return;
        };

        self.search.start(window, self.kit.words.read(part.image()), area);
        repaint(window, self.viewport.get().area_on_window(area));
    }

    pub(super) fn follow_the_search(&self, window: HWND) -> Outcome {
        let answer = self.search.answer();
        let lit = self.search.repainted_now().map(|area| self.viewport.get().area_on_window(area));
        lit.into_iter().for_each(|area| repaint(window, area));
        self.search.rest_when_still(window);

        match answer {
            Some(readings) => self.change(window, |session| session.receive_words(&readings)),
            None => Outcome::Handled,
        }
    }

    pub(super) fn time_the_finding(&self, window: HWND) {
        if self.session.borrow_mut().takes_finding() {
            unsafe { SetTimer(Some(window), REPORT_TIMER, FINDING_SHOWN_MS, None) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::reading::tests::{PLAIN, overlay, repaints_all_that_changes},
        *,
    };
    use crate::domain::{private_data::Word, toolbar::Button};

    const PHONE: Rect = Rect { left: 20, top: 30, right: 160, bottom: 46 };

    fn press_on(session: &mut CaptureSession, button: Button) {
        let items = session.chrome().unwrap().toolbar.unwrap().items;
        let area = items.iter().find(|item| item.button == button).unwrap().area;
        session.press(area.center(), PLAIN);
        session.release();
    }

    #[test]
    fn a_search_no_reader_answers_is_told_as_a_failure_and_never_as_nothing_found() {
        let overlay = overlay();

        {
            let mut session = overlay.session.borrow_mut();
            session.key(Key::X, PLAIN);
            press_on(&mut session, Button::FindData);
        }

        overlay.look_for_private_data(HWND::default());
        let is_lit = overlay.search.leave_all_but(None).is_some();
        overlay.follow_the_search(HWND::default());
        let session = overlay.session.borrow();

        assert!(is_lit);
        assert_eq!(session.finding().unwrap().words.text, "Não foi possível procurar dados nesta área");
    }

    #[test]
    fn searching_repaints_all_that_changed_from_the_button_to_the_hidden_data() {
        let overlay = overlay();
        let phone = vec![vec![Word { text: "51999990000".into(), area: PHONE }]];
        repaints_all_that_changes(&overlay, "taking the tool", |session| {
            session.key(Key::X, PLAIN);
        });

        repaints_all_that_changes(&overlay, "asking", |session| {
            press_on(session, Button::FindData);
            session.area_to_read();
        });

        repaints_all_that_changes(&overlay, "answering", |session| session.receive_words(&[phone]));
        repaints_all_that_changes(&overlay, "hiding", |session| press_on(session, Button::HideData));
    }
}
