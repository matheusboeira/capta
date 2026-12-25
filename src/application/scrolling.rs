use std::rc::Rc;

use super::ports::{AreaCamera, Wheel, WheelHold};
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
const TICKS_TO_REST: u32 = 4;
const RELEASE_WAIT: u32 = 24;
const STEADY_SHARE: i32 = 2;
const LEARNING: f32 = 0.5;
const FIRST_PIXELS_PER_TURN: f32 = 1.0;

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

#[derive(Clone, Copy)]
struct Release {
    view: i32,
    turn: i32,
    ticks: u32,
    still_ticks: u32,
}

pub struct ScrollingCapture {
    area: Rect,
    camera: Rc<dyn AreaCamera>,
    wheel: Rc<dyn Wheel>,
    hold: Rc<dyn WheelHold>,
    phase: Phase,
    direction: Direction,
    strip: Option<Strip>,
    idle_ticks: u32,
    has_moved: bool,
    is_lost: bool,
    held: i32,
    release: Option<Release>,
    pixels_per_turn: f32,
}

impl ScrollingCapture {
    pub fn new(
        area: Rect,
        camera: Rc<dyn AreaCamera>,
        wheel: Rc<dyn Wheel>,
        hold: Rc<dyn WheelHold>,
    ) -> ScrollingCapture {
        ScrollingCapture {
            area,
            camera,
            wheel,
            hold,
            phase: Phase::Ready,
            direction: Direction::Down,
            strip: None,
            idle_ticks: 0,
            has_moved: false,
            is_lost: false,
            held: 0,
            release: None,
            pixels_per_turn: FIRST_PIXELS_PER_TURN,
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

    pub fn has_more_than_the_area(&self) -> bool {
        self.phase != Phase::Ready && self.captured().height > self.area.height()
    }

    pub fn newest_top(&self) -> i32 {
        self.strip.as_ref().map_or(0, Strip::newest_top)
    }

    pub fn start(&mut self, direction: Direction, mode: Mode) -> bool {
        self.direction = direction;

        let Some(first) = self.camera.shoot(self.area, Vec::new()) else {
            return false;
        };

        let way = [[Way::Down, Way::Up][direction as usize], Way::Both][mode as usize];
        self.strip = Some(Strip::new(first, LONGEST_CAPTURE, way));
        self.phase = STARTING_PHASES[mode as usize];

        if mode == Mode::Manual {
            self.hold.hold(self.area);
        }

        true
    }

    pub fn tick(&mut self) -> Tick {
        match self.phase {
            Phase::Rolling | Phase::Still => {
                self.wheel.turn(self.area.center(), wheel_step_for(self.area) * WHEEL_SIGNS[self.direction as usize])
            }
            Phase::ByHand => self.pass_on_what_is_held(),
            Phase::Ready => {}
        }

        let Some(progress) = self.shoot() else {
            return Tick::Continue;
        };

        self.learn(progress);

        self.follow(progress)
    }

    pub fn finish(&mut self) -> Option<Image> {
        self.phase = Phase::Ready;

        self.hold.let_go();
        self.camera.rest();

        self.strip.take().map(Strip::into_image)
    }

    pub fn preview(&self, room: Size) -> Option<Preview> {
        let strip = self.strip.as_ref()?;
        let whole = Size { width: self.area.width(), height: strip.height() };
        let size = fitted(whole, room);
        let scaled = |row: i32| row * size.height / whole.height.max(1);

        let framed = |top: i32| Rect {
            left: 0,
            top: scaled(top),
            right: size.width,
            bottom: scaled(top + strip.frame_height()).max(scaled(top) + 1),
        };

        Some(Preview {
            picture: strip.shrunk(size),
            current: framed(strip.newest_top()),
        })
    }

    fn pass_on_what_is_held(&mut self) {
        self.held += self.hold.take();

        let Some(strip) = self.strip.as_ref().filter(|_| self.held != 0) else {
            return;
        };

        let room = (strip.frame_height() / STEADY_SHARE) as f32 - self.in_flight();
        let most = (room / self.pixels_per_turn) as i32;

        if most <= 0 {
            return;
        }

        let turn = self.held.clamp(-most, most);
        self.held -= turn;
        self.release(turn);
    }

    fn in_flight(&self) -> f32 {
        let (Some(release), Some(strip)) = (self.release, self.strip.as_ref()) else {
            return 0.0;
        };

        let moved = (strip.view() - release.view).abs() as f32;

        (release.turn.abs() as f32 * self.pixels_per_turn - moved).max(0.0)
    }

    fn release(&mut self, turn: i32) {
        let view = self.strip.as_ref().map_or(0, Strip::view);
        self.wheel.turn(self.area.center(), turn);

        let started = Release { view, turn: 0, ticks: 0, still_ticks: 0 };
        let window = self.release.filter(|release| release.turn.signum() == turn.signum()).unwrap_or(started);
        self.release = Some(Release { turn: window.turn + turn, ticks: 0, still_ticks: 0, ..window });
    }

    fn learn(&mut self, progress: Progress) {
        let Some(mut release) = self.release.take() else {
            return;
        };

        release.ticks += 1;
        release.still_ticks = [0, release.still_ticks + 1][usize::from(progress == Progress::Still)];
        let rests = release.still_ticks >= TICKS_TO_REST || release.ticks >= RELEASE_WAIT;

        if !rests {
            self.release = Some(release);
            return;
        }

        let moved = self.strip.as_ref().map_or(0, |strip| strip.view() - release.view);

        if moved * -release.turn > 0 {
            let measured = moved.abs() as f32 / release.turn.abs() as f32;
            self.pixels_per_turn += (measured - self.pixels_per_turn) * LEARNING;
        }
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
            self.strip.iter_mut().for_each(Strip::go_both_ways);
            self.hold.hold(self.area);
        }

        Tick::Continue
    }
}

impl Drop for ScrollingCapture {
    fn drop(&mut self) {
        self.hold.let_go();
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
        deltas: RefCell<Vec<i32>>,
        rests: Cell<u32>,
        is_held: Cell<bool>,
        caught: Cell<i32>,
        glide: i32,
        gliding: Cell<i32>,
    }

    impl Page {
        fn slide(&self, rows: i32) {
            self.top.set((self.top.get() + rows).clamp(0, self.rows - self.view));
        }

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
            let step = self.gliding.get().clamp(-self.glide, self.glide);
            self.gliding.set(self.gliding.get() - step);
            self.slide(step);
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
            self.deltas.borrow_mut().push(delta);
            let moved = if self.is_frozen { 0 } else { -delta };

            match self.glide {
                0 => self.slide(moved),
                _ => self.gliding.set(self.gliding.get() + moved),
            }
        }
    }

    impl WheelHold for Page {
        fn hold(&self, area: Rect) {
            assert_eq!(area.height(), self.view);
            self.is_held.set(true);
        }

        fn let_go(&self) {
            self.is_held.set(false);
        }

        fn take(&self) -> i32 {
            self.caught.replace(0)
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
            deltas: RefCell::new(Vec::new()),
            rests: Cell::new(0),
            is_held: Cell::new(false),
            caught: Cell::new(0),
            glide: 0,
            gliding: Cell::new(0),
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
        let mut capture = ScrollingCapture::new(area_of(page.view), page.clone(), page.clone(), page.clone());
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
        assert!(capture.has_more_than_the_area() && !capture_of(&page, 0).0.has_more_than_the_area());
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

    fn ticked(capture: &mut ScrollingCapture, ticks: usize) -> bool {
        (0..ticks).all(|_| {
            capture.tick();
            !capture.is_lost()
        })
    }

    #[test]
    fn by_hand_the_wheel_is_held_until_the_capture_ends() {
        let page = page(400, false);
        let (mut capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 1);
        let held_while_capturing = page.is_held.get();
        capture.finish();

        assert!(held_while_capturing);
        assert!(!page.is_held.get());
    }

    #[test]
    fn a_fast_turn_by_hand_reaches_the_page_in_steps_it_can_follow() {
        let page = page(600, false);
        let (mut capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 1);
        page.caught.set(-300);

        assert!(ticked(&mut capture, 100));
        assert_eq!(page.top.get(), 300);
        assert!(page.deltas.borrow().iter().all(|delta| (-VIEW / 2..0).contains(delta)));
        assert_eq!(capture.captured().height, 300 + VIEW);
    }

    #[test]
    fn a_fast_turn_on_a_page_that_glides_flows_without_losing_it() {
        let page = Rc::new(Page { glide: 25, ..Rc::try_unwrap(page(1000, false)).ok().unwrap() });
        let (mut capture, _) = capture_going(&page, Direction::Down, Mode::Manual, 1);
        page.caught.set(-600);

        assert!(ticked(&mut capture, 40));
        assert_eq!(page.top.get(), 600);
        assert_eq!(capture.captured().height, 600 + VIEW);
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
        let page = page(400, false);
        let mut capture = ScrollingCapture::new(area(), Rc::new(Blind), page.clone(), page);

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
