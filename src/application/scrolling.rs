use std::rc::Rc;

use super::ports::{AreaCamera, Wheel};
use crate::domain::{
    geometry::{Rect, Size},
    image::Image,
    stitching::{Progress, Strip},
};

pub const LONGEST_CAPTURE: i32 = 20_000;
const WHEEL_STEP_DOWN: i32 = -16;
const SLOWEST_STEP_DOWN: i32 = -2;
const FULL_SPEED_HEIGHT: i32 = 300;
const TICKS_PER_SHOT: u32 = 3;
const SHOTS_TO_SETTLE: u32 = 10;
const SHOTS_TO_GIVE_UP: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Rolling,
    ByHand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Continue,
    Finish,
}

pub struct ScrollingCapture {
    area: Rect,
    camera: Rc<dyn AreaCamera>,
    wheel: Rc<dyn Wheel>,
    phase: Phase,
    strip: Option<Strip>,
    ticks: u32,
    idle_shots: u32,
    has_moved: bool,
}

impl ScrollingCapture {
    pub fn new(area: Rect, camera: Rc<dyn AreaCamera>, wheel: Rc<dyn Wheel>) -> ScrollingCapture {
        ScrollingCapture {
            area,
            camera,
            wheel,
            phase: Phase::Ready,
            strip: None,
            ticks: 0,
            idle_shots: 0,
            has_moved: false,
        }
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn captured(&self) -> Size {
        let height = self.strip.as_ref().map_or(self.area.height(), Strip::height);

        Size { width: self.area.width(), height }
    }

    pub fn start(&mut self) -> bool {
        let Some(first) = self.camera.shoot(self.area) else {
            return false;
        };

        self.strip = Some(Strip::new(first, LONGEST_CAPTURE));
        self.phase = Phase::Rolling;

        true
    }

    pub fn tick(&mut self) -> Tick {
        if self.phase == Phase::Rolling {
            self.wheel.turn(self.area.center(), wheel_step_for(self.area));
        }

        self.ticks += 1;

        if !self.ticks.is_multiple_of(TICKS_PER_SHOT) {
            return Tick::Continue;
        }

        let Some(progress) = self.shoot() else {
            return Tick::Continue;
        };

        self.follow(progress)
    }

    pub fn finish(&mut self) -> Option<Image> {
        self.phase = Phase::Ready;

        self.strip.take().map(Strip::into_image)
    }

    fn shoot(&mut self) -> Option<Progress> {
        let frame = self.camera.shoot(self.area)?;

        Some(self.strip.as_mut()?.add(frame))
    }

    fn follow(&mut self, progress: Progress) -> Tick {
        match progress {
            Progress::Full => Tick::Finish,
            Progress::Moved => self.move_on(),
            Progress::Still | Progress::Lost => self.idle(),
        }
    }

    fn move_on(&mut self) -> Tick {
        self.has_moved = true;
        self.idle_shots = 0;

        Tick::Continue
    }

    fn idle(&mut self) -> Tick {
        self.idle_shots += 1;
        let is_rolling = self.phase == Phase::Rolling;

        if is_rolling && self.has_moved && self.idle_shots >= SHOTS_TO_SETTLE {
            return Tick::Finish;
        }

        if is_rolling && self.idle_shots >= SHOTS_TO_GIVE_UP {
            self.phase = Phase::ByHand;
        }

        Tick::Continue
    }
}

fn wheel_step_for(area: Rect) -> i32 {
    (WHEEL_STEP_DOWN * area.height() / FULL_SPEED_HEIGHT).clamp(WHEEL_STEP_DOWN, SLOWEST_STEP_DOWN)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::domain::geometry::Point;

    const WIDTH: i32 = 4;
    const VIEW: i32 = 120;
    const LOW_VIEW: i32 = 60;
    const PIXELS_PER_WHEEL_UNIT: i32 = 1;
    const ROW_SEED: u32 = 7919;
    const COLOR_BITS: u32 = 0x00FF_FFFF;

    struct Page {
        rows: i32,
        view: i32,
        top: Cell<i32>,
        turns: RefCell<Vec<Point>>,
        is_frozen: bool,
    }

    impl AreaCamera for Page {
        fn shoot(&self, area: Rect) -> Option<Image> {
            let top = self.top.get();
            let row = |index: i32| (0..WIDTH).map(move |column| shade(top + index, column));

            Some(Image {
                width: area.width(),
                height: area.height(),
                bgra_pixels: (0..area.height()).flat_map(row).collect(),
            })
        }
    }

    impl Wheel for Page {
        fn turn(&self, at: Point, delta: i32) {
            self.turns.borrow_mut().push(at);
            let moved = if self.is_frozen { 0 } else { -delta * PIXELS_PER_WHEEL_UNIT };
            self.top.set((self.top.get() + moved).min(self.rows - self.view));
        }
    }

    fn shade(row: i32, column: i32) -> u32 {
        (row as u32 * ROW_SEED + column as u32) & COLOR_BITS
    }

    struct Blind;

    impl AreaCamera for Blind {
        fn shoot(&self, _area: Rect) -> Option<Image> {
            None
        }
    }

    fn page(rows: i32, is_frozen: bool) -> Rc<Page> {
        page_seen_through(rows, VIEW, is_frozen)
    }

    fn page_seen_through(rows: i32, view: i32, is_frozen: bool) -> Rc<Page> {
        Rc::new(Page {
            rows,
            view,
            top: Cell::new(0),
            turns: RefCell::new(Vec::new()),
            is_frozen,
        })
    }

    fn area_of(view: i32) -> Rect {
        Rect { left: 100, top: 200, right: 100 + WIDTH, bottom: 200 + view }
    }

    fn area() -> Rect {
        area_of(VIEW)
    }

    fn capture_of(page: &Rc<Page>, limit_ticks: usize) -> (ScrollingCapture, Vec<Tick>) {
        let mut capture = ScrollingCapture::new(area_of(page.view), page.clone(), page.clone());
        assert!(capture.start());
        let ticks = (0..limit_ticks).map(|_| capture.tick()).take_while(|tick| *tick == Tick::Continue).collect();

        (capture, ticks)
    }

    #[test]
    fn rolling_turns_the_wheel_over_the_area_until_the_page_ends_then_finishes() {
        let page = page(400, false);
        let (mut capture, ticks) = capture_of(&page, 1000);

        assert!(ticks.len() < 1000);
        assert!(page.turns.borrow().iter().all(|at| *at == Point { x: 102, y: 260 }));
        assert_eq!(capture.captured(), Size { width: WIDTH, height: 400 });
        assert_eq!(capture.finish().map(|image| image.height), Some(400));
        assert_eq!(capture.phase(), Phase::Ready);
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
        assert_eq!(turns, (SHOTS_TO_GIVE_UP * TICKS_PER_SHOT) as usize);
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

        assert!(!capture.start());
        assert_eq!(capture.phase(), Phase::Ready);
        assert_eq!(capture.finish().map(|image| image.height), None);
    }
}
