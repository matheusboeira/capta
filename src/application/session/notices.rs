use super::*;
use crate::{
    application::notice::{Notice, NoticeWriter, Sign, discarding, replaced},
    domain::toolbar::BarLook,
};

#[derive(Default)]
pub(super) struct Hints {
    shown: Option<Notice>,
    pressed_in_vain: Option<Point>,
    first_drag: FirstDrag,
    has_marked_a_strip: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum FirstDrag {
    #[default]
    ToCome,
    Told,
    Past,
}

impl CaptureSession {
    pub fn close(&mut self) -> Reaction {
        if self.is_on_a_pin {
            return self.finish(Ending::Pin);
        }

        if self.notices.notice().is_some() || !self.warn_before_closing() {
            return Reaction::Finish(Ending::Cancel);
        }

        Reaction::Continue
    }

    pub fn warn_before_closing(&mut self) -> bool {
        self.finish_editing();

        let Some(notice) = self.closing_notice() else {
            return false;
        };

        if self.notices.notice().is_none() {
            self.hide_tip();
            self.hide_report();
            self.show_notice(Some(notice));
        }

        true
    }

    pub fn keep_as_saved(&mut self) {
        self.layers.keep_as_saved();
        self.is_only_here = false;
    }

    pub fn keep_as_copied(&mut self) {
        self.is_only_here = false;
    }

    pub fn takes_leave(&mut self) -> bool {
        std::mem::take(&mut self.leaves_once_kept)
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notices.notice()
    }

    pub fn report(&self) -> Option<&Notice> {
        self.notices.report()
    }

    pub fn hint(&self) -> Option<&Notice> {
        self.hints.shown.as_ref()
    }

    pub fn report_done(&mut self, text: String) {
        let report = self.placed(self.notice_writer().done(text));
        self.show_notice(None);
        self.hide_report();
        self.show_report(Some(report));
    }

    pub fn hide_report(&mut self) {
        self.show_report(None);
        self.show_finding(None);
    }

    pub(super) fn is_in_an_editor(&self) -> bool {
        self.bar.look() == BarLook::Column
    }

    pub(super) fn press_on_the_notice(&mut self, at: Point) -> Option<Reaction> {
        self.leaves_once_kept = false;
        let ending = self.notices.notice()?.ending_at(at)?;
        self.show_notice(None);
        self.leaves_once_kept = true;

        Some(self.finish(ending))
    }

    pub(super) fn hover_the_notice(&mut self, at: Option<Point>) {
        let changed = self.notices.hover(at);
        self.dirty_on_window.extend(changed);
    }

    pub(super) fn is_on_the_notice(&self, at: Point) -> bool {
        self.notices.notice().is_some_and(|notice| notice.ending_at(at).is_some())
    }

    pub(super) fn show_notice(&mut self, notice: Option<Notice>) {
        let changed = self.notices.show_notice(notice);
        self.dirty_on_window.extend(changed);
    }

    pub(super) fn saying(&self, text: String) -> Notice {
        let writer = self.notice_writer();

        self.placed(if self.is_in_an_editor() { writer.floating(text) } else { writer.plain(text) })
    }

    pub(super) fn note_a_press_in_vain(&mut self, at: Point) {
        let is_whole = self.chosen_area() == Some(self.bounds);
        let has_nothing_to_move = self.drag.is_none_or(|drag| matches!(drag, Drag::Move { .. }));

        self.hints.pressed_in_vain = (self.is_in_an_editor() && is_whole && has_nothing_to_move).then_some(at);
    }

    pub(super) fn forget_the_press_in_vain(&mut self) {
        self.hints.pressed_in_vain = None;

        if self.hints.first_drag == FirstDrag::Told {
            self.hints.first_drag = FirstDrag::Past;
        }
    }

    pub(super) fn tell_of_a_drag_in_vain(&mut self, at: Point) {
        let slop = self.picture_px(CLICK_SLOP);
        let is_far = |from: Point| (at.x - from.x).abs().max((at.y - from.y).abs()) > slop;

        if self.hints.first_drag == FirstDrag::ToCome && self.hints.pressed_in_vain.is_some_and(is_far) {
            self.hints.first_drag = FirstDrag::Told;
        }
    }

    pub(super) fn refresh_hint(&mut self) {
        self.hints.has_marked_a_strip |= self.cutting.marked().is_some();
        let next = self.wanted_hint();

        if next != self.hints.shown {
            let changed = replaced(&mut self.hints.shown, next);
            self.dirty_on_window.extend(changed);
        }
    }

    fn wanted_hint(&self) -> Option<Notice> {
        let is_told_something = [self.notice(), self.report(), self.finding()].into_iter().any(|one| one.is_some());

        let (sign, text) = match (self.tool, self.hints.first_drag) {
            _ if is_told_something || !self.is_in_an_editor() => return None,
            (Some(Tool::Strip), _) if !self.hints.has_marked_a_strip => (Sign::Strip, self.texts.strip.hint),
            (None, FirstDrag::Told) => (Sign::Pen, self.texts.pick_a_tool),
            _ => return None,
        };

        Some(self.placed(self.notice_writer().hint(sign, text)))
    }

    fn closing_notice(&self) -> Option<Notice> {
        let [save, copy] = self.texts.keep_and_close;
        let writer = self.notice_writer();

        if self.is_only_here {
            return Some(self.placed(writer.closing(self.texts.page_discards.into(), (copy, Ending::Copy))));
        }

        if self.layers.is_empty() || self.layers.is_saved() {
            return None;
        }

        let text = discarding(self.layers.shapes().len(), self.words_about_discarding());
        let is_plain = !self.is_in_an_editor();
        let notice = if is_plain { writer.plain(text) } else { writer.closing(text, (save, Ending::Save)) };

        Some(self.placed(notice))
    }

    fn words_about_discarding(&self) -> [&'static str; 3] {
        let of_all = [self.texts.discards, self.texts.pin_discards][usize::from(self.is_in_an_editor())];
        let is_only_rearranged = self.layers.backdrop().is_none() && self.is_rearranged();

        [[of_all[0], self.texts.strip.discards][usize::from(is_only_rearranged)], of_all[1], of_all[2]]
    }

    fn notice_writer(&self) -> NoticeWriter<'_> {
        NoticeWriter { measure: self.chrome_measure.as_ref(), scale: self.scale }
    }

    fn placed(&self, notice: Notice) -> Notice {
        let origin = self.bar.notice_origin(self.notice_anchor(), notice.area.size(), self.stage());

        notice.at(origin)
    }

    fn show_report(&mut self, report: Option<Notice>) {
        let changed = self.notices.show_report(report);
        self.dirty_on_window.extend(changed);
    }

    fn notice_anchor(&self) -> Rect {
        let toolbar = self.chosen_area().and_then(|area| self.shown_toolbar(area)).map(|toolbar| toolbar.panel);
        let card = self.text_card().map(|card| card.panel);
        let loupe = self.loupe().map(|loupe| loupe.panel);
        let pointer = self.pointer.unwrap_or_default();

        toolbar.or(card).or(loupe).unwrap_or(Rect::spanning(pointer, pointer))
    }
}
