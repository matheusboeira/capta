use std::rc::Rc;

use super::ports::{AreaCamera, Wheel};
use crate::domain::{
    geometry::{Rect, Size},
    image::Image,
    stitching::{Progress, Strip, Way},
};

pub const LONGEST_CAPTURE: i32 = 20_000;

const WHEEL_STEP_DOWN: i32 = -20;
const SLOWEST_STEP_DOWN: i32 = -2;
const WHEEL_SIGNS: [i32; 2] = [1, -1];
const STARTING_PHASES: [Phase; 2] = [Phase::Rolling, Phase::ByHand];
const FULL_SPEED_HEIGHT: i32 = 300;
const TICKS_TO_SETTLE: u32 = 30;
const TICKS_TO_GIVE_UP: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Rolling,
    Still,
    ByHand,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Down,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Continue,
    Finish,
}

pub struct Preview {
    pub picture: Image,
    pub current: Rect,
}

pub struct ScrollingCapture {
    area: Rect,
    camera: Rc<dyn AreaCamera>,
    wheel: Rc<dyn Wheel>,
    phase: Phase,
    direction: Direction,
    strip: Option<Strip>,
    idle_ticks: u32,
    has_moved: bool,
    is_lost: bool,
}

impl ScrollingCapture {
    pub fn new(area: Rect, camera: Rc<dyn AreaCamera>, wheel: Rc<dyn Wheel>) -> ScrollingCapture {
        ScrollingCapture {
            area,
            camera,
            wheel,
            phase: Phase::Ready,
            direction: Direction::Down,
            strip: None,
            idle_ticks: 0,
            has_moved: false,
            is_lost: false,
        }
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_lost(&self) -> bool {
        self.is_lost
    }

    pub fn captured(&self) -> Size {
        let height = self.strip.as_ref().map_or(self.area.height(), Strip::height);

        Size { width: self.area.width(), height }
    }

    pub fn start(&mut self, direction: Direction, mode: Mode) -> bool {
        self.direction = direction;

        let Some(first) = self.camera.shoot(self.area, Vec::new()) else {
            return false;
        };

        let way = [[Way::Down, Way::Up][direction as usize], Way::Both][mode as usize];
        self.strip = Some(Strip::new(first, LONGEST_CAPTURE, way));
        self.phase = STARTING_PHASES[mode as usize];

        true
    }

    pub fn tick(&mut self) -> Tick {
        if matches!(self.phase, Phase::Rolling | Phase::Still) {
            self.wheel.turn(self.area.center(), wheel_step_for(self.area) * WHEEL_SIGNS[self.direction as usize]);
        }

        let Some(progress) = self.shoot() else {
            return Tick::Continue;
        };

        self.follow(progress)
    }

    pub fn finish(&mut self) -> Option<Image> {
        self.phase = Phase::Ready;

        self.camera.rest();

        self.strip.take().map(Strip::into_image)
    }

    pub fn preview(&self, room: Size) -> Option<Preview> {
        let strip = self.strip.as_ref()?;
        let whole = Size { width: self.area.width(), height: strip.height() };
        let size = fitted(whole, room);
        let newest = strip.newest_top();
        let scaled = |row: i32| row * size.height / whole.height.max(1);
        let current = Rect {
            left: 0,
            top: scaled(newest),
            right: size.width,
            bottom: scaled(newest + strip.frame_height()).max(scaled(newest) + 1),
        };

        Some(Preview { picture: strip.shrunk(size), current })
    }

    fn shoot(&mut self) -> Option<Progress> {
        let strip = self.strip.as_mut()?;
        let frame = self.camera.shoot(self.area, strip.spare())?;

        Some(strip.add(frame))
    }

    fn follow(&mut self, progress: Progress) -> Tick {
        self.is_lost = progress == Progress::Lost;

        match progress {
            Progress::Full => Tick::Finish,
            Progress::Moved => self.move_on(),
            Progress::Still | Progress::Lost => self.idle(),
        }
    }

    fn move_on(&mut self) -> Tick {
        self.has_moved = true;
        self.idle_ticks = 0;

        if self.phase == Phase::Still {
            self.phase = Phase::Rolling;
        }

        Tick::Continue
    }

    fn idle(&mut self) -> Tick {
        self.idle_ticks += 1;
        let is_rolling = self.phase == Phase::Rolling;

        if is_rolling && self.has_moved && self.idle_ticks >= TICKS_TO_SETTLE {
            self.phase = Phase::Still;
        }

        if is_rolling && !self.has_moved && self.idle_ticks >= TICKS_TO_GIVE_UP {
            self.phase = Phase::ByHand;
        }

        Tick::Continue
    }
}

impl Drop for ScrollingCapture {
    fn drop(&mut self) {
        self.camera.rest();
    }
}

fn fitted(whole: Size, room: Size) -> Size {
    let (width, height) = (whole.width.max(1), whole.height.max(1));
    let is_tall = width * room.height <= height * room.width;

    match is_tall {
        true => {
            let rows = room.height.min(height).max(1);
            Size { width: (width * rows / height).max(1), height: rows }
        }
        false => {
            let columns = room.width.min(width).max(1);
            Size { width: columns, height: (height * columns / width).max(1) }
        }
    }
}

fn wheel_step_for(area: Rect) -> i32 {
    (WHEEL_STEP_DOWN * area.height() / FULL_SPEED_HEIGHT).clamp(WHEEL_STEP_DOWN, SLOWEST_STEP_DOWN)
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        ops::Range,
    };

    use super::*;
    use crate::domain::geometry::Point;

    const WIDTH: i32 = 4;
    const VIEW: i32 = 120;
    const LOW_VIEW: i32 = 60;
    const ROW_SEED: u32 = 7919;
    const COLOR_BITS: u32 = 0x00FF_FFFF;
    struct Page {
        rows: i32,
        view: i32,
        is_frozen: bool,
        repeated: Range<i32>,
        period: i32,
        top: Cell<i32>,
        turns: RefCell<Vec<Point>>,
        rests: Cell<u32>,
    }

    impl Page {
        fn shade(&self, row: i32) -> u32 {
            let row = match self.repeated.contains(&row) {
                true => self.repeated.start + (row - self.repeated.start) % self.period,
                false => row,
            };

            shade_of(row)
        }
    }

    impl AreaCamera for Page {
        fn shoot(&self, area: Rect, _film: Vec<u32>) -> Option<Image> {
            let top = self.top.get();
            let row = |index: i32| (0..WIDTH).map(move |column| self.shade(top + index) ^ column as u32);

            Some(Image {
                width: area.width(),
                height: area.height(),
                bgra_pixels: (0..area.height()).flat_map(row).collect(),
            })
        }

        fn rest(&self) {
            self.rests.set(self.rests.get() + 1);
        }
    }

    impl Wheel for Page {
        fn turn(&self, at: Point, delta: i32) {
            self.turns.borrow_mut().push(at);
            let moved = if self.is_frozen { 0 } else { -delta };
            self.top.set((self.top.get() + moved).clamp(0, self.rows - self.view));
        }
    }

    fn shade_of(row: i32) -> u32 {
        (row as u32 * ROW_SEED) & COLOR_BITS
    }

    struct Blind;

    impl AreaCamera for Blind {
        fn shoot(&self, _area: Rect, _film: Vec<u32>) -> Option<Image> {
            None
        }

        fn rest(&self) {}
    }

    fn page(rows: i32, is_frozen: bool) -> Rc<Page> {
        page_seen_through(rows, VIEW, is_frozen)
    }

    fn page_seen_through(rows: i32, view: i32, is_frozen: bool) -> Rc<Page> {
        Rc::new(Page {
            rows,
            view,
            is_frozen,
            repeated: 0..0,
            period: 1,
            top: Cell::new(0),
            turns: RefCell::new(Vec::new()),
            rests: Cell::new(0),
        })
    }

    fn area_of(view: i32) -> Rect {
        Rect { left: 100, top: 200, right: 100 + WIDTH, bottom: 200 + view }
    }

    fn area() -> Rect {
        area_of(VIEW)
    }

    fn capture_of(page: &Rc<Page>, limit_ticks: usize) -> (ScrollingCapture, Vec<Tick>) {
        capture_going(page, Direction::Down, Mode::Automatic, limit_ticks)
    }

    fn capture_going(
        page: &Rc<Page>,
        direction: Direction,
        mode: Mode,
        limit_ticks: usize,
    ) -> (ScrollingCapture, Vec<Tick>) {
        let mut capture = ScrollingCapture::new(area_of(page.view), page.clone(), page.clone());
        assert!(capture.start(direction, mode));
        let ticks = (0..limit_ticks).map(|_| capture.tick()).take_while(|tick| *tick == Tick::Continue).collect();

        (capture, ticks)
    }

    fn whole_page(rows: i32) -> Vec<u32> {
        (0..rows).flat_map(|row| (0..WIDTH).map(move |column| shade_of(row) ^ column as u32)).collect()
    }

    #[test]
    fn rolling_turns_the_wheel_over_the_area_to_the_end_then_waits_for_stop() {
        let page = page(400, false);
        let (mut capture, ticks) = capture_of(&page, 1000);

        assert_eq!(ticks.len(), 1000);
        assert!(page.turns.borrow().iter().all(|at| *at == Point { x: 102, y: 260 }));
        assert_eq!(capture.phase(), Phase::Still);
        assert_eq!(capture.captured(), Size { width: WIDTH, height: 400 });
        assert_eq!(capture.finish().map(|image| image.height), Some(400));
        assert_eq!(capture.phase(), Phase::Ready);
    }

    #[test]
    fn rolling_up_from_the_end_stitches_the_page_in_its_own_order() {
        let page = page(400, false);
        page.top.set(400 - VIEW);
        let (mut capture, _) = capture_going(&page, Direction::Up, Mode::Automatic, 1000);

        assert_eq!(capture.phase(), Phase::Still);
        assert_eq!(capture.finish().map(|image| image.bgra_pixels), Some(whole_page(400)));
    }

    #[test]
    fn a_manual_capture_leaves_the_wheel_to_the_mouse_from_the_start() {
        let page = page(400, false);
        let (capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 10);

        assert_eq!(capture.phase(), Phase::ByHand);
        assert!(page.turns.borrow().is_empty());
    }

    #[test]
    fn by_hand_a_turn_past_half_the_area_is_still_stitched() {
        let page = page(400, false);
        let (mut capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 1);
        page.top.set(VIEW * 3 / 4);
        capture.tick();

        assert!(!capture.is_lost());
        assert_eq!(capture.captured().height, VIEW + VIEW * 3 / 4);
    }

    #[test]
    fn by_hand_a_turn_too_far_says_so_until_the_page_comes_back() {
        let page = page(400, false);
        let (mut capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 1);
        page.top.set(VIEW + 10);
        capture.tick();
        let lost = capture.is_lost();
        page.top.set(VIEW / 2);
        capture.tick();

        assert!(lost);
        assert!(!capture.is_lost());
        assert_eq!(capture.captured().height, VIEW + VIEW / 2);
    }

    #[test]
    fn by_hand_the_page_can_go_up_and_down_freely() {
        let page = page(400, false);
        page.top.set(150);
        let (mut capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 1);

        for top in [200, 250, 180, 110, 60, 0, 60, 140, 220, 280] {
            page.top.set(top);
            capture.tick();
            assert!(!capture.is_lost(), "at {top}");
        }

        assert_eq!(capture.finish().map(|image| image.bgra_pixels), Some(whole_page(400)));
    }

    #[test]
    fn the_preview_shrinks_the_capture_and_marks_the_newest_frame() {
        let page = page(400, false);
        let (capture, _) = capture_of(&page, 1000);
        let preview = capture.preview(Size { width: 100, height: 100 }).unwrap();

        assert_eq!((preview.picture.width, preview.picture.height), (1, 100));
        assert_eq!(preview.current, Rect { left: 0, top: 70, right: 1, bottom: 100 });
    }

    #[test]
    fn going_up_the_preview_marks_the_newest_frame_at_the_top() {
        let page = page(400, false);
        page.top.set(400 - VIEW);
        let (capture, _) = capture_going(&page, Direction::Up, Mode::Automatic, 1000);
        let preview = capture.preview(Size { width: 100, height: 100 }).unwrap();

        assert_eq!(preview.current, Rect { left: 0, top: 0, right: 1, bottom: 30 });
    }

    #[test]
    fn a_low_area_rolls_slowly_enough_to_follow_the_page_to_its_end() {
        let page = page_seen_through(400, LOW_VIEW, false);
        let (capture, _) = capture_of(&page, 5000);

        assert_eq!(capture.captured(), Size { width: WIDTH, height: 400 });
    }

    #[test]
    fn a_page_that_does_not_move_hands_the_scrolling_to_the_mouse_wheel() {
        let page = page(400, true);
        let (capture, ticks) = capture_of(&page, 200);
        let turns = page.turns.borrow().len();

        assert_eq!(ticks.len(), 200);
        assert_eq!(capture.phase(), Phase::ByHand);
        assert_eq!(turns, TICKS_TO_GIVE_UP as usize);
    }

    #[test]
    fn the_capture_finishes_just_below_the_longest_height() {
        let page = page(LONGEST_CAPTURE + 5_000, false);
        let (capture, ticks) = capture_of(&page, 100_000);

        assert!(ticks.len() < 100_000);
        assert!((LONGEST_CAPTURE - 100..=LONGEST_CAPTURE).contains(&capture.captured().height));
    }

    #[test]
    fn a_capture_that_cannot_shoot_does_not_start() {
        let mut capture = ScrollingCapture::new(area(), Rc::new(Blind), page(400, false));

        assert!(!capture.start(Direction::Down, Mode::Automatic));
        assert_eq!(capture.phase(), Phase::Ready);
        assert_eq!(capture.finish().map(|image| image.height), None);
    }

    #[test]
    fn lines_that_repeat_do_not_end_the_capture_while_the_page_still_moves() {
        let page = Rc::new(Page {
            repeated: 300..2_300,
            period: 18,
            ..Rc::into_inner(page(2_400, false)).unwrap()
        });
        let (capture, _) = capture_of(&page, 5000);

        assert_eq!(capture.captured().height, 2_400);
    }

    #[test]
    fn the_camera_lets_go_of_what_it_kept_when_the_capture_ends_or_is_dropped() {
        let page = page(400, false);
        let (mut capture, _) = capture_of(&page, 1000);
        capture.finish();
        let rests_after_finishing = page.rests.get();
        drop(capture);

        assert_eq!(rests_after_finishing, 1);
        assert_eq!(page.rests.get(), 2);
    }
}
