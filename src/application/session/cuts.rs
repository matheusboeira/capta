use super::*;
use crate::{
    application::cutting::{CutChrome, CutLook, CutPart, CutWords, Reach, ShownStrip},
    domain::{
        assembly::{Seam, Strip},
        bands::Bands,
    },
};

const LEAST_STRIP: i32 = 12;
const SWEEP_SLOP: i32 = 4;
const STICK_REACH: i32 = 7;

impl CaptureSession {
    pub fn assembly(&self) -> &Assembly {
        self.layers.assembly()
    }

    pub fn wants_bands(&self) -> bool {
        self.is_cutting() && self.cutting.has_no_bands()
    }

    pub fn receive_bands(&mut self, bands: Bands) {
        self.cutting.read(bands);
        self.pointer.into_iter().for_each(|at| self.hover_cuts(at));
    }

    pub fn marked_strip(&self) -> Option<Strip> {
        self.cutting.marked()
    }

    pub(super) fn is_cutting(&self) -> bool {
        self.tool == Some(Tool::Strip) && self.chosen_area().is_some()
    }

    pub(super) fn rearrange(&mut self, next: Reassembled, keep: KeptStep) {
        let area = self.chosen_area().map(|area| self.layers.assembly().area_in(&next.assembly, area));
        self.clear_picking();
        keep(&mut self.layers, next, area);
        self.follow_the_assembly();
    }

    pub(super) fn follow_the_assembly(&mut self) {
        if self.shown_assembly == *self.layers.assembly() {
            return;
        }

        self.shown_assembly = self.layers.assembly().clone();
        self.bounds = Rect::sized(Point::default(), self.shown_assembly.size());
        self.viewport = self.viewport.holding(self.bounds.size());
        self.drag = None;
        self.selection = self.layers.area();
        self.privacy = PrivateSpots::default();
        self.cutting.forget_the_page();
        self.flat_source = None;
        self.refresh_paper();
        self.refresh_toolbar();
        self.dirty_on_window.push(self.stage());

        if self.shown_assembly.has_cuts() {
            self.cutting.choose_seam(self.shown_assembly.seam());
        }
    }

    pub(super) fn press_to_cut(&mut self, at: Point) {
        match self.cut_part_at(at) {
            Some(CutPart::Take) => self.take_the_strip_out(),
            Some(CutPart::GiveUp) => {
                self.cutting.unmark();
            }
            Some(CutPart::Return(index)) => self.bring_back(index),
            Some(part @ (CutPart::Top | CutPart::Bottom | CutPart::Whole)) => {
                self.cutting.grab(part, self.on_picture(at).y);
            }
            None => self.press_on_the_page(at),
        }
    }

    fn press_on_the_page(&mut self, at: Point) {
        let pixel = self.on_picture(at);

        if self.bounds.contains(pixel) {
            self.cutting.press_page(pixel.y);
        }
    }

    pub(super) fn pull_the_strip(&mut self, at: Point) -> bool {
        if !self.cutting.is_held() {
            return false;
        }

        let reach = Reach {
            slop: self.picture_px(SWEEP_SLOP),
            stick: self.picture_px(STICK_REACH),
            least: LEAST_STRIP,
            page: self.bounds.height(),
        };
        let row = self.on_picture(at).y.clamp(self.bounds.top, self.bounds.bottom);
        self.cutting.pull(row, reach);

        true
    }

    pub(super) fn key_on_the_strip(&mut self, key: Key) -> bool {
        let takes_out = matches!(key, Key::Enter | Key::Delete) && self.is_cutting() && self.cutting.marked().is_some();

        if takes_out {
            self.take_the_strip_out();
        }

        takes_out
    }

    fn take_the_strip_out(&mut self) {
        let Some(strip) = self.cutting.marked() else {
            return;
        };

        let text_measure = Rc::clone(&self.text_measure);
        let measure = |text: &str, height: i32| text_measure.measure(text, height);
        let taken = self.layers.assembly().without(strip, self.layers.shapes(), &measure);

        let Some(Reassembled { assembly, shapes }) = taken else {
            return;
        };

        let gone_above = self.hidden_above(strip);
        let assembly = assembly.marked_with(self.cutting.seam());
        self.rearrange(Reassembled { assembly, shapes }, Layers::rearrange);
        let scroll = self.viewport.scroll();
        self.viewport = self.viewport.scrolled_to(Point { y: scroll.y - gone_above, ..scroll });
    }

    fn hidden_above(&self, strip: Strip) -> i32 {
        let shown = self.shown(strip.across(self.bounds));

        (self.stage().top - shown.top).clamp(0, shown.height())
    }

    fn bring_back(&mut self, index: usize) {
        let text_measure = Rc::clone(&self.text_measure);
        let measure = |text: &str, height: i32| text_measure.measure(text, height);
        let restored = self.layers.assembly().restoring(index, self.layers.shapes(), &measure);

        if let Some(restored) = restored {
            self.rearrange(restored, Layers::rearrange);
        }
    }

    pub(super) fn choose_seam(&mut self, seam: Seam) -> Reaction {
        self.cutting.choose_seam(seam);
        self.refresh_toolbar();
        let assembly = self.layers.assembly();

        if assembly.has_cuts() && assembly.seam() != seam {
            let marked = Reassembled {
                assembly: assembly.marked_with(seam),
                shapes: self.layers.shapes().to_vec(),
            };
            self.rearrange(marked, Layers::rearrange);
        }

        Reaction::Continue
    }

    pub(super) fn hover_cuts(&mut self, at: Point) {
        if !self.is_cutting() {
            self.cutting.put_away();
            return;
        }

        let is_on_stage = self.stage().contains(at) && !self.is_for_a_panel(at);
        let part = self.cut_part_at(at).filter(|_| is_on_stage);
        let pixel = Some(self.on_picture(at)).filter(|pixel| is_on_stage && self.bounds.contains(*pixel));
        self.cutting.hover(part, pixel.map(|pixel| pixel.y));
    }

    pub(super) fn cursor_on_cuts(&self, at: Point) -> Option<Cursor> {
        if let Some(cursor) = self.cutting.cursor_of_the_hold() {
            return Some(cursor);
        }

        if !self.is_cutting() || !self.stage().contains(at) {
            return None;
        }

        let on_the_page = [Cursor::Arrow, Cursor::Crosshair][usize::from(self.bounds.contains(self.on_picture(at)))];

        Some(self.cut_part_at(at).map_or(on_the_page, CutPart::cursor))
    }

    fn cut_part_at(&self, at: Point) -> Option<CutPart> {
        self.cut_chrome()?.part_at(at, CutLook::reach(self.scale))
    }

    pub(super) fn cut_chrome(&self) -> Option<CutChrome> {
        if !self.is_cutting() {
            return None;
        }

        let look = CutLook {
            scale: self.scale,
            measure: self.chrome_measure.as_ref(),
            words: CutWords {
                take: self.texts.strip.take,
                key: self.texts.strip.key,
                nothing_left: self.texts.strip.nothing_left,
                give_back: self.texts.strip.give_back,
            },
            page: self.shown(self.bounds),
            stage: self.stage(),
        };

        let marked = self.cutting.marked().map(|strip| ShownStrip {
            area: self.shown(strip.across(self.bounds)),
            height: strip.height(),
            is_everything: strip.height() >= self.bounds.height(),
        });

        let row_on_window = |row: i32| self.viewport.point_on_window(Point { x: 0, y: row }).y;
        let seams: Vec<(i32, i32)> =
            self.layers.assembly().seams().into_iter().map(|(row, height)| (row_on_window(row), height)).collect();

        Some(CutChrome {
            lit: self.cutting.lit().and_then(|strip| self.shown(strip.across(self.bounds)).intersection(look.stage)),
            strip: marked.and_then(|marked| look.strip(&marked)),
            chips: look.chips(&seams),
            hovered: self.cutting.hovered(),
        })
    }

    pub(super) fn refresh_cuts(&mut self) {
        let cut = self.cut_chrome();

        if cut == self.shown_cut {
            return;
        }

        let reach = self.scale.px(FORM_SHADOW);
        let changed = [&self.shown_cut, &cut].into_iter().flatten().flat_map(|cut| cut.areas(reach));
        self.dirty_on_window.extend(changed);
        self.shown_cut = cut;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{CONTROL, NO_MODIFIERS, drag, pin_being_drawn_on, point},
        *,
    };

    const PICTURE: Size = Size { width: 600, height: 400 };
    const BESIDE_THE_PILL: i32 = 40;

    fn cutting() -> CaptureSession {
        let mut session = pin_being_drawn_on(PICTURE);
        session.key(Key::K, NO_MODIFIERS);

        session
    }

    fn shown(session: &CaptureSession, x: i32, y: i32) -> Point {
        session.viewport().point_on_window(point(x, y))
    }

    fn mark(session: &mut CaptureSession, top: i32, bottom: i32) {
        let (from, to) = (shown(session, 300, top), shown(session, 300, bottom));
        drag(session, from, to);
    }

    fn heights(session: &CaptureSession) -> (i32, usize) {
        (session.bounds.height(), session.assembly().seams().len())
    }

    #[test]
    fn a_strip_marked_by_a_drag_comes_out_with_enter_and_each_strip_is_one_undo_step() {
        let mut session = cutting();
        mark(&mut session, 100, 160);
        session.key(Key::Enter, NO_MODIFIERS);
        let once = heights(&session);
        mark(&mut session, 200, 240);
        session.key(Key::Delete, NO_MODIFIERS);
        let twice = heights(&session);
        session.key(Key::Z, CONTROL);
        let undone = heights(&session);
        session.key(Key::Z, CONTROL);

        assert_eq!((once, twice, undone), ((340, 1), (300, 2), (340, 1)));
        assert_eq!(heights(&session), (400, 0));
        assert_eq!(session.exported_area(Ending::Copy), Some(Rect::sized(Point::default(), PICTURE)));
        session.key(Key::Y, CONTROL);
        assert_eq!(heights(&session), (340, 1));
    }

    #[test]
    fn the_button_on_the_strip_takes_it_out_and_the_chip_on_the_seam_brings_it_back() {
        let mut session = cutting();
        mark(&mut session, 100, 200);
        let take = session.cut_chrome().unwrap().strip.unwrap().take.unwrap().area.center();
        drag(&mut session, take, take);
        let without = heights(&session);
        let chip = session.cut_chrome().unwrap().chips[0].area.center();
        drag(&mut session, chip, chip);

        assert_eq!((without, heights(&session)), ((300, 1), (400, 0)));
    }

    #[test]
    fn an_edge_held_while_the_page_gets_shorter_is_let_go_and_the_area_stays_on_the_page() {
        let mut session = cutting();
        mark(&mut session, 100, 160);
        session.key(Key::Enter, NO_MODIFIERS);
        session.key(Key::Z, CONTROL);
        session.key(Key::K, NO_MODIFIERS);
        let (top_edge, end) = (shown(&session, 300, 0), shown(&session, 300, 400));
        session.press(top_edge, NO_MODIFIERS);
        session.key(Key::Y, CONTROL);
        session.move_to(end, NO_MODIFIERS);
        session.release();
        session.key(Key::Down, Modifiers { is_shift: true, ..NO_MODIFIERS });

        assert_eq!((heights(&session), session.selection()), ((340, 1), Some(session.bounds)));
    }

    fn marked(session: &CaptureSession) -> Option<(i32, i32)> {
        session.marked_strip().map(|strip| (strip.top, strip.bottom))
    }

    #[test]
    fn a_drag_inside_the_strip_moves_it_whole_and_stops_at_the_ends_of_the_page() {
        let mut session = cutting();
        mark(&mut session, 100, 160);
        let cursor = session.cursor_at(shown(&session, BESIDE_THE_PILL, 130), NO_MODIFIERS);
        let places = [(130, 230), (230, 390), (390, 5)].map(|(from, to)| {
            let (from, to) = (shown(&session, BESIDE_THE_PILL, from), shown(&session, BESIDE_THE_PILL, to));
            drag(&mut session, from, to);
            marked(&session)
        });

        assert_eq!(cursor, Cursor::Move);
        assert_eq!(places, [Some((200, 260)), Some((340, 400)), Some((0, 60))]);
        session.key(Key::Enter, NO_MODIFIERS);
        assert_eq!(heights(&session), (340, 1));
    }

    #[test]
    fn the_words_on_the_strip_also_move_it_and_a_click_inside_leaves_it() {
        let mut session = cutting();
        mark(&mut session, 100, 120);
        let words = session.cut_chrome().unwrap().strip.unwrap().height.area.center();
        drag(&mut session, words, Point { y: words.y + 50, ..words });
        let moved = marked(&session);
        mark(&mut session, 160, 162);

        assert_eq!((moved, marked(&session)), (Some((150, 170)), Some((150, 170))));
    }

    #[test]
    fn either_end_of_a_moved_strip_sticks_to_the_blocks_of_the_page() {
        let mut session = cutting();
        let color = |row: i32| [0xFF_FF_FF_FF_u32, 0xFF_20_40_80][usize::from((100..200).contains(&row))];
        let pixels: Vec<u32> = (0..PICTURE.height).flat_map(|row| vec![color(row); PICTURE.width as usize]).collect();
        session.receive_bands(Bands::of(&pixels, PICTURE, Scale::from_dpi(96)));
        mark(&mut session, 250, 290);
        mark(&mut session, 270, 224);
        let by_the_top = marked(&session);
        mark(&mut session, 220, 175);
        let by_the_bottom = marked(&session);

        assert_eq!((by_the_top, by_the_bottom), (Some((200, 240)), Some((160, 200))));
    }

    #[test]
    fn a_drawing_under_the_strip_goes_up_with_the_page_and_comes_back_when_it_is_undone() {
        let mut session = pin_being_drawn_on(PICTURE);
        session.key(Key::R, NO_MODIFIERS);
        let (from, to) = (shown(&session, 100, 300), shown(&session, 200, 350));
        drag(&mut session, from, to);
        let top = |session: &CaptureSession| session.shapes().next().map(|shape| shape.frame().top);
        let before = top(&session);
        session.key(Key::K, NO_MODIFIERS);
        mark(&mut session, 100, 160);
        session.key(Key::Enter, NO_MODIFIERS);
        let after = top(&session);
        session.key(Key::Z, CONTROL);

        assert_eq!(after, before.map(|top| top - 60));
        assert_eq!(top(&session), before);
    }

    #[test]
    fn the_mark_of_the_seam_changes_what_was_cut_and_the_whole_page_never_comes_out() {
        let mut session = cutting();
        mark(&mut session, 100, 160);
        session.key(Key::Enter, NO_MODIFIERS);
        session.push(Button::Seam(Seam::Dashed));
        let seam = session.assembly().seam();
        mark(&mut session, 0, 340);
        session.key(Key::Enter, NO_MODIFIERS);

        assert_eq!((seam, heights(&session)), (Seam::Dashed, (340, 1)));
        session.key(Key::Escape, NO_MODIFIERS);
        assert!(session.cutting.marked().is_none() && session.is_cutting());
    }
}
