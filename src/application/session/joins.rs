use super::*;
use crate::{
    application::{
        carrying::{Carry, JoinedChrome, LIFT_SLOP, RemoveButton, landing_line},
        join_panel::{JoinChrome, JoinLook, JoinPart},
    },
    domain::{backdrop::MOST_PIXELS, joint::Laid},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WantedCapture {
    Tile(usize),
    Copied,
}

impl CaptureSession {
    pub fn is_joining(&self) -> bool {
        self.join_panel.is_open()
    }

    pub fn is_pulling_the_gap(&self) -> bool {
        self.join_panel.grip().is_some()
    }

    pub fn can_paste(&self) -> bool {
        self.join_panel.can_paste()
    }

    pub fn allow_pasting(&mut self, can_paste: bool) {
        self.join_panel.allow_pasting(can_paste);
    }

    pub fn offer_captures(&mut self, sources: Vec<Option<usize>>) {
        self.join_panel.offer(sources);
        self.refresh_joins();
    }

    pub fn thumbnail_of_a_capture(&self) -> Size {
        self.join_look().thumbnail()
    }

    pub fn wants_a_flat_picture(&self) -> bool {
        self.is_joining() && self.assembly().has_cuts() && self.flat_source.is_none()
    }

    pub fn receive_flat_picture(&mut self, source: usize) {
        self.flat_source = Some(source);
    }

    pub fn take_wanted_capture(&mut self) -> Option<WantedCapture> {
        self.wanted_capture.take()
    }

    pub fn paste_a_capture(&mut self) {
        if !self.is_joining() {
            self.push(Button::Join);
        }

        self.wanted_capture = self.is_joining().then_some(WantedCapture::Copied);
    }

    pub fn join(&mut self, piece: Piece) -> bool {
        self.layers.end_step();

        self.change_joint(|joint| joint.with(piece), Layers::rearrange)
    }

    pub fn cards(&self) -> Vec<Rect> {
        let away = self.carry.as_ref().filter(|carry| carry.is_lifted()).map(|carry| carry.spot);
        let cards = self.assembly().cards().into_iter().filter(|card| Some(*card) != away).collect();

        match self.chosen_area() {
            Some(area) if area != self.bounds => vec![area],
            _ => cards,
        }
    }

    pub fn carried(&self) -> Option<&Carry> {
        self.carry.as_ref().filter(|carry| carry.is_lifted())
    }

    pub(super) fn toggle_joining(&mut self) -> Reaction {
        if self.close_joining() {
            return Reaction::Continue;
        }

        self.close_backdrops();
        self.clear_picking();
        self.cutting.put_away();
        self.put_tool_down();
        self.join_panel.open();
        self.refresh_toolbar();

        Reaction::Continue
    }

    pub(super) fn close_joining(&mut self) -> bool {
        let was_open = self.join_panel.close();
        self.carry = None;
        self.refresh_toolbar();

        was_open
    }

    fn loose(&self) -> Option<Assembly> {
        match (self.assembly().has_cuts(), self.flat_source) {
            (false, _) => Some(self.assembly().clone()),
            (true, source) => source.map(|source| self.assembly().taken_from(source)),
        }
    }

    fn loose_joint(&self) -> Joint {
        self.loose().map(|assembly| assembly.joint().clone()).unwrap_or(self.assembly().joint().clone())
    }

    fn change_joint(&mut self, change: impl FnOnce(&Joint) -> Joint, keep: KeptStep) -> bool {
        let Some(assembly) = self.loose() else {
            return false;
        };

        let joint = change(assembly.joint());
        let size = joint.laid().size;

        if i64::from(size.width) * i64::from(size.height) > MOST_PIXELS {
            return false;
        }

        if joint != *assembly.joint() {
            let text_measure = Rc::clone(&self.text_measure);
            let measure = |text: &str, height: i32| text_measure.measure(text, height);
            let next = assembly.joined_as(joint, self.layers.shapes(), &measure);
            self.rearrange(next, keep);
        }

        true
    }

    pub(super) fn join_look(&self) -> JoinLook<'_> {
        JoinLook { colors: self.color_look() }
    }

    fn join_area(&self) -> Option<Rect> {
        self.side_area().filter(|_| self.is_joining())
    }

    pub(super) fn hovered_join_button(&self) -> Option<(&'static str, Rect)> {
        self.join_look().hovered_button(self.join_area()?, &self.join_panel, &self.loose_joint())
    }

    pub fn join_chrome(&self) -> Option<JoinChrome> {
        let area = self.join_area()?;

        Some(self.join_look().chrome(area, &self.join_panel, &self.loose_joint()))
    }

    pub(super) fn press_on_the_join_panel(&mut self, at: Point) -> bool {
        let Some(area) = self.join_area().filter(|area| area.contains(at)) else {
            return false;
        };

        self.show_notice(None);
        self.layers.end_step();

        match self.join_look().part_at(area, (&self.join_panel, &self.loose_joint()), at) {
            Some(JoinPart::Way(way)) => {
                self.change_joint(|joint| joint.arranged(way), Layers::rearrange);
            }
            Some(JoinPart::Even) => {
                self.change_joint(|joint| joint.evened(!joint.is_even()), Layers::rearrange);
            }
            Some(JoinPart::Reset) => {
                self.change_joint(Joint::reset, Layers::rearrange);
            }
            Some(JoinPart::Tile(tile)) => self.press_a_tile(tile),
            Some(JoinPart::Paste) if self.can_paste() => self.paste_a_capture(),
            Some(JoinPart::Gap) => {
                let grip = self.join_look().grip_at(area, (&self.join_panel, &self.loose_joint()), at);
                self.join_panel.grab(grip);
                self.pull_the_gap(at);
            }
            Some(JoinPart::Paste) | None => {}
        }

        true
    }

    fn press_a_tile(&mut self, tile: usize) {
        let (source, pieces) = (self.join_panel.source_of(tile), self.loose_joint().pieces());
        let is_from_it = |piece: &Piece| Some(piece.tile) == source;
        let (here, others): (Vec<Piece>, Vec<Piece>) = pieces.into_iter().partition(is_from_it);

        if here.is_empty() {
            self.wanted_capture = Some(WantedCapture::Tile(tile));
            return;
        }

        if !others.is_empty() {
            self.take_away(&here);
        }
    }

    fn take_away(&mut self, pieces: &[Piece]) {
        let without = |joint: &Joint| pieces.iter().fold(joint.clone(), |joint, piece| joint.without(*piece));
        self.change_joint(without, Layers::rearrange);
    }

    pub(super) fn pull_the_gap(&mut self, at: Point) -> bool {
        let Some((area, grip)) = self.join_area().zip(self.join_panel.grip()) else {
            return false;
        };

        let share =
            self.join_look().share_at(area, (&self.join_panel, &self.loose_joint()), Point { x: at.x + grip, ..at });
        let gap = self.join_panel.pull(share);
        self.change_joint(|joint| joint.spaced(gap), Layers::space);

        true
    }

    pub(super) fn wheel_on_the_gap(&mut self, steps: i32) -> bool {
        let is_over = self.is_over_the_gap();

        if is_over {
            self.change_joint(|joint| joint.spaced(joint.gap() + steps), Layers::space);
        }

        is_over
    }

    pub(super) fn is_over_the_gap(&self) -> bool {
        self.is_joining() && self.join_panel.hovered() == Some(JoinPart::Gap)
    }

    pub(super) fn press_on_a_capture(&mut self, at: Point) {
        let Some((piece, spot)) = self.capture_under(at) else {
            return;
        };

        self.layers.end_step();

        if self.remove_button(spot, at).is_some_and(|button| button.is_hovered) {
            self.take_away(&[piece]);
            return;
        }

        let laid = self.laid();
        let is_on_it = |shape: &&Layer| laid.nearest(shape.frame().center()).is_some_and(|(one, _)| one == piece);
        let shapes = self.layers.shapes().iter().filter(is_on_it).cloned().collect();
        self.carry = Some(Carry::of((piece, spot), shapes, at));
    }

    pub(super) fn carry_to(&mut self, at: Point) -> bool {
        let slop = self.scale.px(LIFT_SLOP);
        let pixel = self.on_picture(at);
        let joint = self.loose_joint();

        let Some(carry) = &mut self.carry else {
            return false;
        };

        carry.pull(at, slop);
        carry.landing = joint.landing_at(carry.piece, pixel).filter(|_| carry.is_lifted());

        true
    }

    pub(super) fn drop_the_capture(&mut self) -> bool {
        let Some(carry) = self.carry.take() else {
            return false;
        };

        if let Some(landing) = carry.landing {
            self.change_joint(|joint| joint.moved(carry.piece, landing), Layers::rearrange);
        }

        true
    }

    fn laid(&self) -> Laid {
        self.loose_joint().laid()
    }

    fn capture_under(&self, at: Point) -> Option<(Piece, Rect)> {
        let is_free = self.is_joining() && self.stage().contains(at) && !self.is_off_the_picture(at);
        let joint = Some(self.loose_joint()).filter(|joint| is_free && !joint.is_alone())?;

        joint.laid().piece_at(self.on_picture(at))
    }

    fn remove_button(&self, spot: Rect, at: Point) -> Option<RemoveButton> {
        RemoveButton::on(self.shown(spot), self.scale, at)
    }

    pub(super) fn cursor_on_joins(&self, at: Point) -> Option<Cursor> {
        if self.carry.is_some() {
            return Some(Cursor::Move);
        }

        if !self.is_joining() {
            return None;
        }

        let is_on_the_x = |spot: Rect| self.remove_button(spot, at).is_some_and(|button| button.is_hovered);
        let under = self.capture_under(at).filter(|(_, spot)| !is_on_the_x(*spot));

        Some(under.map_or(Cursor::Arrow, |_| Cursor::Move))
    }

    pub(super) fn hover_joins(&mut self, at: Point) {
        let area = self.join_area().filter(|_| !self.is_pulling_the_gap());
        let part = area.and_then(|area| self.join_look().part_at(area, (&self.join_panel, &self.loose_joint()), at));

        if part != self.join_panel.hovered() && !self.is_pulling_the_gap() {
            self.layers.end_step();
        }

        self.join_panel.hover(part);
    }

    pub fn joined_chrome(&self) -> Option<JoinedChrome> {
        if let Some(carry) = self.carried() {
            let shown = self.shown(carry.spot);

            return Some(JoinedChrome {
                hole: Some(shown),
                line: carry.landing.map(|landing| self.shown_landing(landing.line)),
                carried: Some(carry.place(shown)),
                ..JoinedChrome::default()
            });
        }

        let at = self.pointer?;
        let (_, spot) = self.capture_under(at)?;

        Some(JoinedChrome {
            outlined: Some(self.shown(spot)),
            remove: self.remove_button(spot, at),
            ..JoinedChrome::default()
        })
    }

    fn shown_landing(&self, line: Rect) -> Rect {
        landing_line(self.shown(line), self.scale, self.shown(self.bounds))
    }

    pub(super) fn refresh_joins(&mut self) {
        let (panel, joined) = (self.join_chrome(), self.joined_chrome());
        let is_carrying = |chrome: &Option<JoinedChrome>| chrome.as_ref().is_some_and(|chrome| chrome.hole.is_some());

        if is_carrying(&joined) != is_carrying(&self.shown_joined) {
            self.dirty_on_window.push(self.stage());
        }

        if panel != self.shown_join {
            let changed = match (&self.shown_join, &panel) {
                (Some(before), Some(now)) => now.changed_since(before),
                (before, now) => before.iter().chain(now).map(|chrome| chrome.panel).collect(),
            };
            self.dirty_on_window.extend(changed);
        }

        if joined != self.shown_joined {
            let (before, now) = (self.shown_joined.clone().unwrap_or_default(), joined.clone().unwrap_or_default());
            self.dirty_on_window.extend(now.changed_since(&before, self.scale.px(FORM_SHADOW)));
        }

        (self.shown_join, self.shown_joined) = (panel, joined);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{CONTROL, NO_MODIFIERS, drag, pin_being_drawn_on, point},
        *,
    };
    use crate::domain::joint::Arrangement;

    const PICTURE: Size = Size { width: 300, height: 200 };

    fn joining() -> CaptureSession {
        let mut session = pin_being_drawn_on(PICTURE);
        session.key(Key::J, NO_MODIFIERS);
        session.offer_captures(vec![Some(0), None, None]);

        session
    }

    fn added(source: usize, width: i32, height: i32) -> Piece {
        Piece {
            source,
            tile: source,
            from: Rect::sized(Point::default(), Size { width, height }),
        }
    }

    fn with_two() -> CaptureSession {
        let mut session = joining();
        session.join(added(1, 100, 200));

        session
    }

    fn sources(session: &CaptureSession) -> Vec<usize> {
        session.assembly().joint().pieces().iter().map(|piece| piece.source).collect()
    }

    fn middle_of(session: &CaptureSession, piece: usize) -> Point {
        session.shown(session.laid().spots[piece].1).center()
    }

    fn press(session: &mut CaptureSession, at: Point) {
        drag(session, at, at);
    }

    #[test]
    fn a_capture_of_the_panel_is_asked_for_joined_beside_and_taken_out_by_a_second_click() {
        let mut session = joining();
        let tile = session.join_chrome().unwrap().tiles[1].area.center();
        press(&mut session, tile);
        let wanted = session.take_wanted_capture();
        session.join(added(1, 100, 200));
        session.offer_captures(vec![Some(0), Some(1), None]);
        let joined = (sources(&session), session.bounds.size());
        press(&mut session, tile);

        assert_eq!(wanted, Some(WantedCapture::Tile(1)));
        assert_eq!(joined, (vec![0, 1], Size { width: 300 + 16 + 100, height: 200 }));
        assert_eq!((sources(&session), session.bounds.size()), (vec![0], PICTURE));
        assert_eq!(session.take_wanted_capture(), None);
    }

    #[test]
    fn the_only_capture_left_stays() {
        let mut session = joining();
        let tile = session.join_chrome().unwrap().tiles[0].area.center();
        press(&mut session, tile);
        let at = middle_of(&session, 0);
        session.move_to(at, NO_MODIFIERS);

        assert_eq!(sources(&session), [0]);
        assert_eq!(session.joined_chrome(), None);
    }

    #[test]
    fn a_capture_dragged_past_another_changes_places_and_undo_brings_it_back() {
        let mut session = with_two();
        let (from, to) = (middle_of(&session, 0), middle_of(&session, 1));
        session.press(from, NO_MODIFIERS);
        session.move_to(point(to.x + 40, to.y), NO_MODIFIERS);
        let chrome = session.joined_chrome().unwrap();
        session.release();
        let moved = sources(&session);
        session.key(Key::Z, CONTROL);

        assert!(chrome.hole.is_some() && chrome.carried.is_some() && chrome.line.is_some());
        assert_eq!((moved, sources(&session)), (vec![1, 0], vec![0, 1]));
    }

    #[test]
    fn a_click_or_escape_in_the_middle_of_a_drag_moves_nothing() {
        let mut session = with_two();
        let (from, to) = (middle_of(&session, 0), middle_of(&session, 1));
        press(&mut session, from);
        session.press(from, NO_MODIFIERS);
        session.move_to(point(to.x + 40, to.y), NO_MODIFIERS);
        session.key(Key::Escape, NO_MODIFIERS);
        session.release();

        assert_eq!(sources(&session), [0, 1]);
        assert!(session.is_joining() && session.carried().is_none());
    }

    #[test]
    fn the_x_takes_a_capture_out_with_its_drawings_and_the_others_keep_theirs() {
        let mut session = with_two();
        session.key(Key::R, NO_MODIFIERS);

        for piece in 0..2 {
            let at = middle_of(&session, piece);
            drag(&mut session, point(at.x - 20, at.y - 10), point(at.x + 20, at.y + 30));
        }

        session.key(Key::J, NO_MODIFIERS);
        let at = middle_of(&session, 0);
        session.move_to(at, NO_MODIFIERS);
        let remove = session.joined_chrome().and_then(|chrome| chrome.remove).unwrap();
        press(&mut session, remove.area.center());
        let left: Vec<i32> = session.shapes().map(|shape| shape.frame().center().x).collect();

        assert_eq!((sources(&session), session.bounds.size()), (vec![1], Size { width: 100, height: 200 }));
        assert_eq!(left, [50]);
    }

    #[test]
    fn pulling_the_space_is_one_undo_step_and_the_ways_stack_the_captures() {
        let mut session = with_two();
        let track = session.join_chrome().unwrap().gap.track;
        let (start, end) = (point(track.center().x, track.top), point(track.right, track.top));
        drag(&mut session, start, end);
        let widest = session.bounds.width();
        session.key(Key::Z, CONTROL);
        let undone = session.bounds.width();
        let below = session.join_chrome().unwrap().ways.items[Arrangement::Column as usize].area.center();
        press(&mut session, below);

        assert_eq!((widest, undone), (300 + 80 + 100, 300 + 16 + 100));
        assert_eq!(session.bounds.size(), Size { width: 300, height: 200 + 16 + 200 });
    }

    #[test]
    fn the_reset_brings_the_way_the_space_and_the_sizes_back_in_one_undo_step() {
        let mut session = with_two();
        let chrome = |session: &CaptureSession| session.join_chrome().unwrap();
        let looks = |session: &CaptureSession| {
            let joint = session.assembly().joint();
            (joint.arrangement(), joint.gap(), joint.is_even())
        };
        let first = looks(&session);
        let below = chrome(&session).ways.items[Arrangement::Column as usize].area.center();
        press(&mut session, below);
        let widest = chrome(&session).gap.track;
        press(&mut session, point(widest.right - 1, widest.center().y));
        let even = chrome(&session).even.area.center();
        press(&mut session, even);
        let changed = looks(&session);
        let reset = chrome(&session).reset.unwrap().word.area.center();
        press(&mut session, reset);

        assert_eq!(changed, (Arrangement::Column, 80, true));
        assert_eq!((looks(&session), chrome(&session).reset), (first, None));
        assert_eq!(sources(&session), [0, 1]);
        press(&mut session, reset);
        session.key(Key::Z, CONTROL);
        assert_eq!(looks(&session), changed);
    }

    #[test]
    fn the_reset_of_the_panel_has_a_tip() {
        let mut session = joining();
        let below = session.join_chrome().unwrap().ways.items[Arrangement::Column as usize].area.center();
        press(&mut session, below);
        let reset = session.join_chrome().unwrap().reset.unwrap().word.area.center();
        session.move_to(reset, NO_MODIFIERS);
        session.show_tip();

        assert_eq!(session.chrome().unwrap().tip.map(|tip| tip.text), Some(session.texts.join.resets.to_owned()));
    }

    #[test]
    fn the_panel_closes_for_a_tool_for_the_background_and_with_escape() {
        for key in [Key::R, Key::K, Key::D, Key::J, Key::Escape] {
            let mut session = with_two();
            session.key(key, NO_MODIFIERS);

            assert!(!session.is_joining(), "{key:?}");
            assert_eq!(sources(&session), [0, 1]);
        }
    }

    #[test]
    fn a_picture_with_a_strip_out_waits_for_its_flat_copy_before_it_is_joined() {
        let mut session = pin_being_drawn_on(PICTURE);
        session.key(Key::K, NO_MODIFIERS);
        let on_window = |session: &CaptureSession, y: i32| session.viewport().point_on_window(point(150, y));
        let (from, to) = (on_window(&session, 50), on_window(&session, 100));
        drag(&mut session, from, to);
        session.key(Key::Enter, NO_MODIFIERS);
        session.key(Key::J, NO_MODIFIERS);
        let waits = session.wants_a_flat_picture();
        let refused = !session.join(added(1, 100, 200));
        session.receive_flat_picture(2);
        let is_joined = session.join(added(1, 100, 200));

        assert!(waits && refused && is_joined && !session.wants_a_flat_picture());
        assert_eq!((sources(&session), session.assembly().has_cuts()), (vec![2, 1], false));
        assert_eq!(session.bounds.size(), Size { width: 300 + 16 + 100, height: 200 });
        session.key(Key::Z, CONTROL);
        assert!(session.assembly().has_cuts() && session.bounds.height() == 150);
    }

    #[test]
    fn a_capture_that_would_make_the_picture_too_large_is_refused() {
        let mut session = joining();

        assert!(!session.join(added(1, 9_000, 9_000)));
        assert_eq!(sources(&session), [0]);
    }
}
