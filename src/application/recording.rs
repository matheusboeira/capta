use std::{path::PathBuf, rc::Rc, time::Duration};

use super::{
    ports::{FilmCamera, Readiness, VideoRecorder, VideoTake},
    scrolling::Tick,
};
use crate::domain::{
    geometry::{Point, Rect, Size},
    image::Image,
    selection::{Drag, handle_at},
    voice::{Voice, VoiceMeter},
};

pub const COUNTDOWN: Duration = Duration::from_secs(3);

const MILLISECONDS_PER_SECOND: u64 = 1_000;
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const SECONDS_PER_HOUR: u64 = SECONDS_PER_MINUTE * MINUTES_PER_HOUR;
const EVEN: i32 = !1;
const PHASES: [[RecordPhase; 2]; 2] =
    [[RecordPhase::Ready, RecordPhase::Ready], [RecordPhase::Starting, RecordPhase::Recording]];
const SMALLEST_SIDE: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordPhase {
    Ready,
    Starting,
    Recording,
}

pub struct ScreenRecording {
    area: Rect,
    camera: Rc<dyn FilmCamera>,
    recorder: Rc<dyn VideoRecorder>,
    take: Option<Box<dyn VideoTake>>,
    next_slot: u64,
    frames_per_second: u64,
    is_locked: bool,
    is_rolling: bool,
    first_frame: Option<Image>,
    voice: VoiceMeter,
}

impl ScreenRecording {
    pub fn new(area: Rect, camera: Rc<dyn FilmCamera>, recorder: Rc<dyn VideoRecorder>) -> ScreenRecording {
        ScreenRecording {
            area: with_even_sides(area),
            camera,
            recorder,
            take: None,
            next_slot: 0,
            frames_per_second: 0,
            is_locked: false,
            is_rolling: false,
            first_frame: None,
            voice: VoiceMeter::default(),
        }
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    pub fn phase(&self) -> RecordPhase {
        PHASES[usize::from(self.take.is_some())][usize::from(self.is_rolling)]
    }

    pub fn is_locked(&self) -> bool {
        self.is_locked
    }

    pub fn toggle_lock(&mut self) {
        self.is_locked = !self.is_locked;
    }

    pub fn grab(&self, at: Point, reach: i32) -> Option<Drag> {
        let handle = handle_at(self.area, at, reach).filter(|_| !self.is_locked)?;
        let start = self.area;

        match (self.phase(), handle.is_corner()) {
            (RecordPhase::Ready, true) => Some(Drag::Resize { handle, start }),
            _ => Some(Drag::Move { grab: at, start }),
        }
    }

    pub fn drag(&mut self, drag: Drag, to: Point, bounds: Rect, elapsed: Duration) -> Tick {
        let wanted = drag.selection(to, bounds);
        let size = [wanted.size(), self.area.size()][usize::from(self.take.is_some())];
        let kept = Size {
            width: size.width.max(SMALLEST_SIDE),
            height: size.height.max(SMALLEST_SIDE),
        };

        self.area = with_even_sides(Rect::sized(wanted.origin(), kept).moved_inside(bounds));

        self.tick(elapsed)
    }

    pub fn start(&mut self, sounds: [bool; 2]) -> bool {
        let fastest = self.camera.get_ready(self.area);
        self.take = self.recorder.start(self.area.size(), sounds, fastest);
        self.is_locked = true;

        self.take.is_some()
    }

    pub fn settle(&mut self) -> Readiness {
        let Some(take) = self.take.as_mut().filter(|_| !self.is_rolling) else {
            return [Readiness::Failed, Readiness::Ready][usize::from(self.is_rolling)];
        };

        let readiness = take.readiness();

        if readiness != Readiness::Ready {
            return readiness;
        }

        self.frames_per_second = take.frames_per_second();
        self.next_slot = 0;
        self.is_rolling = true;

        [Readiness::Failed, Readiness::Ready][usize::from(self.tick(Duration::ZERO) == Tick::Continue)]
    }

    pub fn tick(&mut self, elapsed: Duration) -> Tick {
        let slot = slot_at(elapsed, self.frames_per_second);

        let Some(take) = self.take.as_mut().filter(|_| self.is_rolling && slot >= self.next_slot) else {
            return Tick::Continue;
        };

        let Some(frame) = self.camera.shoot(self.area, take.film()) else {
            return Tick::Finish;
        };

        self.next_slot = slot + 1;

        if self.voice.is_due(elapsed) {
            self.voice.hear(take.take_the_loudest_voice(), elapsed);
        }

        if self.first_frame.is_none() {
            self.first_frame = Some(copy_of(&frame));
        }

        [Tick::Finish, Tick::Continue][usize::from(take.add(frame, elapsed))]
    }

    pub fn next_frame_in(&self, elapsed: Duration) -> Option<Duration> {
        self.is_rolling.then(|| start_of(self.next_slot, self.frames_per_second).saturating_sub(elapsed))
    }

    pub fn pause(&mut self) {
        self.take.iter_mut().for_each(|take| take.pause());
    }

    pub fn resume(&mut self) {
        self.take.iter_mut().for_each(|take| take.resume());
    }

    pub fn misses_microphone(&self) -> bool {
        self.take.as_ref().is_some_and(|take| take.misses_microphone())
    }

    pub fn voice(&self) -> Voice {
        self.voice.voice()
    }

    pub fn video_size(&self) -> Size {
        self.take.as_ref().map_or(self.area.size(), |take| take.size())
    }

    pub fn first_frame(&mut self) -> Option<Image> {
        self.first_frame.take()
    }

    pub fn finish(&mut self) -> Option<PathBuf> {
        self.camera.rest();
        self.is_rolling = false;

        self.take.take()?.finish()
    }

    pub fn discard(&mut self) {
        self.camera.rest();
        self.is_rolling = false;
        self.take.take().into_iter().for_each(|take| take.discard());
        self.first_frame = None;
    }
}

fn copy_of(frame: &Image) -> Image {
    Image {
        width: frame.width,
        height: frame.height,
        bgra_pixels: frame.bgra_pixels.clone(),
    }
}

pub fn clock(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    let hours = seconds / SECONDS_PER_HOUR;
    let (minutes, rest) = (seconds / SECONDS_PER_MINUTE % MINUTES_PER_HOUR, seconds % SECONDS_PER_MINUTE);

    match hours {
        0 => format!("{minutes:02}:{rest:02}"),
        _ => format!("{hours}:{minutes:02}:{rest:02}"),
    }
}

pub fn count_left(waited: Duration) -> u64 {
    (COUNTDOWN.saturating_sub(waited).as_millis() as u64).div_ceil(MILLISECONDS_PER_SECOND)
}

pub fn share_left(waited: Duration) -> f32 {
    COUNTDOWN.saturating_sub(waited).div_duration_f32(COUNTDOWN)
}

fn slot_at(elapsed: Duration, frames_per_second: u64) -> u64 {
    elapsed.as_nanos() as u64 * frames_per_second / NANOSECONDS_PER_SECOND
}

fn start_of(slot: u64, frames_per_second: u64) -> Duration {
    Duration::from_nanos((slot * NANOSECONDS_PER_SECOND).div_ceil(frames_per_second))
}

fn with_even_sides(area: Rect) -> Rect {
    Rect {
        right: area.left + (area.width() & EVEN),
        bottom: area.top + (area.height() & EVEN),
        ..area
    }
}

#[cfg(test)]
pub mod tests {
    use std::{
        cell::{Cell, RefCell},
        path::Path,
    };

    use super::*;
    use crate::{
        application::ports::{AreaCamera, ShrinkJob, Shrinking},
        domain::{geometry::Size, settings::FrameRate},
    };

    const SOUNDS: [bool; 2] = [true, false];
    const AREA: Rect = Rect { left: 100, top: 50, right: 421, bottom: 291 };

    #[derive(Default)]
    pub struct CountingCamera {
        shots: Cell<usize>,
        rests: Cell<usize>,
        is_broken: bool,
        places: RefCell<Vec<Point>>,
    }

    impl AreaCamera for CountingCamera {
        fn shoot(&self, area: Rect, _film: Vec<u32>) -> Option<Image> {
            self.shots.set(self.shots.get() + 1);
            self.places.borrow_mut().push(area.origin());
            let (width, height) = (area.width(), area.height());

            (!self.is_broken).then(|| Image {
                width,
                height,
                bgra_pixels: vec![0; (width * height) as usize],
            })
        }

        fn rest(&self) {
            self.rests.set(self.rests.get() + 1);
        }
    }

    impl FilmCamera for CountingCamera {
        fn get_ready(&self, _area: Rect) -> FrameRate {
            FrameRate::Thirty
        }
    }

    #[derive(Default)]
    pub struct Reel {
        sizes: RefCell<Vec<Size>>,
        fastest: Cell<Option<FrameRate>>,
        times: RefCell<Vec<Duration>>,
        pub ended: RefCell<Vec<&'static str>>,
        refuses: bool,
        stops_taking: bool,
        is_light: bool,
        polls_while_opening: Cell<usize>,
        fails_to_open: bool,
        pub loudest_voice: Cell<u16>,
    }

    struct Take(Rc<Reel>);

    impl VideoRecorder for Rc<Reel> {
        fn start(&self, size: Size, _sounds: [bool; 2], fastest: FrameRate) -> Option<Box<dyn VideoTake>> {
            self.sizes.borrow_mut().push(size);
            self.fastest.set(Some(fastest));

            (!self.refuses).then(|| Box::new(Take(Rc::clone(self))) as Box<dyn VideoTake>)
        }

        fn shrink(&self, _video: &Path, _size: Size, _length: Duration) -> Box<dyn ShrinkJob> {
            Box::new(Refused)
        }
    }

    struct Refused;

    impl ShrinkJob for Refused {
        fn state(&mut self) -> Shrinking {
            Shrinking::Failed
        }
    }

    impl VideoTake for Take {
        fn readiness(&mut self) -> Readiness {
            let polls = self.0.polls_while_opening.get();
            self.0.polls_while_opening.set(polls.saturating_sub(1));

            match (polls, self.0.fails_to_open) {
                (1.., _) => Readiness::Opening,
                (0, true) => Readiness::Failed,
                (0, false) => Readiness::Ready,
            }
        }

        fn size(&self) -> Size {
            Size { width: 640, height: 480 }
        }

        fn frames_per_second(&self) -> u64 {
            [30, 15][usize::from(self.0.is_light)]
        }

        fn film(&mut self) -> Vec<u32> {
            Vec::new()
        }

        fn add(&mut self, frame: Image, at: Duration) -> bool {
            assert_eq!((frame.width, frame.height), (320, 240));
            self.0.times.borrow_mut().push(at);

            !self.0.stops_taking
        }

        fn pause(&mut self) {
            self.0.ended.borrow_mut().push("paused");
        }

        fn resume(&mut self) {
            self.0.ended.borrow_mut().push("resumed");
        }

        fn misses_microphone(&self) -> bool {
            true
        }

        fn take_the_loudest_voice(&self) -> u16 {
            self.0.loudest_voice.get()
        }

        fn finish(self: Box<Self>) -> Option<PathBuf> {
            self.0.ended.borrow_mut().push("finished");

            Some(PathBuf::from("C:\\Videos\\Gravação.mp4"))
        }

        fn discard(self: Box<Self>) {
            self.0.ended.borrow_mut().push("discarded");
        }
    }

    fn recording(camera: &Rc<CountingCamera>, reel: &Rc<Reel>) -> ScreenRecording {
        ScreenRecording::new(AREA, camera.clone(), Rc::new(Rc::clone(reel)))
    }

    fn rolling(camera: &Rc<CountingCamera>, reel: &Rc<Reel>) -> ScreenRecording {
        let mut recording = recording(camera, reel);
        recording.start(SOUNDS);
        recording.settle();

        recording
    }

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_area_loses_one_pixel_on_an_odd_side_since_video_needs_even_sides() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);

        assert_eq!(recording.area(), Rect { left: 100, top: 50, right: 420, bottom: 290 });
        assert_eq!(recording.phase(), RecordPhase::Ready);
        assert!(recording.start(SOUNDS));
        assert_eq!(*reel.sizes.borrow(), [Size { width: 320, height: 240 }]);
    }

    #[test]
    fn the_video_has_the_size_the_take_writes_which_can_be_larger_than_the_area() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);

        assert_eq!(recording.video_size(), Size { width: 320, height: 240 });
        recording.start(SOUNDS);
        assert_eq!(recording.video_size(), Size { width: 640, height: 480 });
    }

    #[test]
    fn starting_locks_the_area_and_the_clock_waits_until_the_file_is_open() {
        let camera = Rc::new(CountingCamera::default());
        let reel = Rc::new(Reel { polls_while_opening: Cell::new(2), ..Reel::default() });
        let mut recording = recording(&camera, &reel);
        recording.start(SOUNDS);

        assert_eq!(recording.phase(), RecordPhase::Starting);
        assert!(recording.is_locked());
        assert_eq!([recording.settle(), recording.settle()], [Readiness::Opening; 2]);
        assert_eq!(recording.tick(ms(500)), Tick::Continue);
        assert_eq!(camera.shots.get(), 0);

        assert_eq!(recording.settle(), Readiness::Ready);
        assert_eq!(recording.phase(), RecordPhase::Recording);
        assert_eq!(*reel.times.borrow(), [ms(0)]);
        assert_eq!(recording.settle(), Readiness::Ready);
        assert_eq!(camera.shots.get(), 1);
    }

    #[test]
    fn a_file_that_cannot_be_opened_fails_the_start() {
        let camera = Rc::new(CountingCamera::default());
        let reel = Rc::new(Reel { fails_to_open: true, ..Reel::default() });
        let mut recording = recording(&camera, &reel);
        recording.start(SOUNDS);

        assert_eq!(recording.settle(), Readiness::Failed);
        assert_eq!(recording.phase(), RecordPhase::Starting);
    }

    #[test]
    fn frames_are_taken_thirty_times_a_second_and_late_ticks_skip_the_missed_ones() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = rolling(&camera, &reel);

        for at in [16, 33, 34, 50, 67, 200, 210] {
            assert_eq!(recording.tick(ms(at)), Tick::Continue);
        }

        assert_eq!(*reel.times.borrow(), [ms(0), ms(34), ms(67), ms(200)]);
        assert_eq!(camera.shots.get(), 4);
    }

    #[test]
    fn a_light_take_is_filled_fifteen_times_a_second() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel { is_light: true, ..Reel::default() }));
        let mut recording = rolling(&camera, &reel);

        for at in [33, 66, 67, 100, 134, 200] {
            recording.tick(ms(at));
        }

        assert_eq!(*reel.times.borrow(), [ms(0), ms(67), ms(134), ms(200)]);
    }

    #[test]
    fn the_wait_for_the_next_frame_ends_exactly_when_it_is_due() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);
        assert_eq!(recording.next_frame_in(ms(0)), None);
        recording.start(SOUNDS);
        recording.settle();

        for shot in 1..=300 {
            let late = ms(shot % 5);
            let taken_at = reel.times.borrow().last().copied().unwrap();
            let due = taken_at + late + recording.next_frame_in(taken_at + late).unwrap();

            recording.tick(due - Duration::from_nanos(1));
            assert_eq!(camera.shots.get() as u64, shot);
            recording.tick(due);
            assert_eq!(camera.shots.get() as u64, shot + 1);
        }

        assert_eq!(recording.next_frame_in(Duration::from_secs(60)), Some(Duration::ZERO));
        recording.finish();
        assert_eq!(recording.next_frame_in(Duration::from_secs(60)), None);
    }

    #[test]
    fn the_recorder_is_told_how_fast_the_camera_can_go() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        recording(&camera, &reel).start(SOUNDS);

        assert_eq!(reel.fastest.get(), Some(FrameRate::Thirty));
    }

    #[test]
    fn nothing_is_taken_before_the_start() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);

        assert_eq!(recording.tick(ms(500)), Tick::Continue);
        assert_eq!(camera.shots.get(), 0);
        assert_eq!(recording.finish(), None);
    }

    #[test]
    fn a_recorder_that_cannot_start_leaves_the_recording_ready() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel { refuses: true, ..Reel::default() }));
        let mut recording = recording(&camera, &reel);

        assert!(!recording.start(SOUNDS));
        assert_eq!(recording.phase(), RecordPhase::Ready);
    }

    #[test]
    fn a_failed_first_shot_or_a_take_that_stops_fails_the_start() {
        let broken = Rc::new(CountingCamera { is_broken: true, ..CountingCamera::default() });
        let reel = Rc::new(Reel::default());
        let mut shooting_nothing = recording(&broken, &reel);
        shooting_nothing.start(SOUNDS);

        let camera = Rc::new(CountingCamera::default());
        let stopping = Rc::new(Reel { stops_taking: true, ..Reel::default() });
        let mut refusing_frames = recording(&camera, &stopping);
        refusing_frames.start(SOUNDS);

        assert_eq!(shooting_nothing.settle(), Readiness::Failed);
        assert_eq!(refusing_frames.settle(), Readiness::Failed);
    }

    #[test]
    fn finishing_hands_back_the_file_and_discarding_drops_it() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut kept = rolling(&camera, &reel);
        let mut dropped = rolling(&camera, &reel);

        assert_eq!(kept.finish(), Some(PathBuf::from("C:\\Videos\\Gravação.mp4")));
        dropped.discard();

        assert_eq!(*reel.ended.borrow(), ["finished", "discarded"]);
        assert_eq!(camera.rests.get(), 2);
        assert_eq!(kept.phase(), RecordPhase::Ready);
    }

    #[test]
    fn a_pause_reaches_the_take_so_its_sound_stops_too() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);
        recording.pause();
        assert!(!recording.misses_microphone());

        recording.start(SOUNDS);
        recording.pause();
        recording.resume();

        assert_eq!(*reel.ended.borrow(), ["paused", "resumed"]);
        assert!(recording.misses_microphone());
    }

    #[test]
    fn the_voice_is_asked_while_the_pictures_roll_and_goes_mute_after_five_silent_seconds() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = rolling(&camera, &reel);
        let mut voice_at = |seconds, loudest| {
            reel.loudest_voice.set(loudest);
            recording.tick(Duration::from_secs(seconds));

            recording.voice()
        };

        assert!(voice_at(1, 6_000).steps[0] > 0);
        assert!(!voice_at(5, 2).is_mute);
        assert!(voice_at(6, 2).is_mute);
        assert!(!voice_at(7, 6_000).is_mute);
    }

    #[test]
    fn the_first_frame_is_kept_once_for_the_card_shown_after_stopping() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = rolling(&camera, &reel);
        recording.tick(ms(500));
        recording.finish();

        let first = recording.first_frame().map(|frame| (frame.width, frame.height));

        assert_eq!(first, Some((320, 240)));
        assert!(recording.first_frame().is_none());
    }

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn before_recording_a_corner_resizes_and_a_side_moves_the_area() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);

        let stretch = recording.grab(Point { x: 422, y: 292 }, 6).unwrap();
        recording.drag(stretch, Point { x: 601, y: 351 }, SCREEN, ms(0));
        assert_eq!(recording.area(), Rect { left: 100, top: 50, right: 600, bottom: 350 });

        let slide = recording.grab(Point { x: 300, y: 352 }, 6).unwrap();
        recording.drag(slide, Point { x: 350, y: 332 }, SCREEN, ms(0));
        assert_eq!(recording.area(), Rect { left: 150, top: 30, right: 650, bottom: 330 });
    }

    #[test]
    fn unlocked_while_recording_even_a_corner_only_moves_the_area_and_keeps_its_size() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = rolling(&camera, &reel);
        recording.toggle_lock();

        let corner = recording.grab(Point { x: 422, y: 292 }, 6).unwrap();
        recording.drag(corner, Point { x: 2_000, y: 302 }, SCREEN, ms(0));

        assert_eq!(recording.area(), Rect { left: 1598, top: 60, right: 1918, bottom: 300 });
    }

    #[test]
    fn moving_the_area_while_recording_takes_the_frame_that_is_due_where_the_area_now_is() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = rolling(&camera, &reel);
        recording.toggle_lock();
        let slide = recording.grab(Point { x: 300, y: 292 }, 6).unwrap();

        assert_eq!(recording.drag(slide, Point { x: 310, y: 292 }, SCREEN, ms(10)), Tick::Continue);
        assert_eq!(recording.drag(slide, Point { x: 350, y: 292 }, SCREEN, ms(40)), Tick::Continue);
        assert_eq!(*reel.times.borrow(), [ms(0), ms(40)]);
        assert_eq!(camera.places.borrow().last(), Some(&Point { x: 150, y: 50 }));
    }

    #[test]
    fn a_locked_area_cannot_be_grabbed_and_a_tiny_one_keeps_a_usable_size() {
        let (camera, reel) = (Rc::new(CountingCamera::default()), Rc::new(Reel::default()));
        let mut recording = recording(&camera, &reel);
        let corner = Point { x: 99, y: 49 };

        let squeeze = recording.grab(corner, 6).unwrap();
        recording.drag(squeeze, Point { x: 419, y: 100 }, SCREEN, ms(0));
        assert_eq!(recording.area().size(), Size { width: 16, height: 190 });

        recording.toggle_lock();
        assert!(recording.is_locked());
        assert_eq!(recording.grab(Point { x: 1, y: 1 }.translated(recording.area().origin()), 6), None);
    }

    #[test]
    fn the_count_goes_from_three_to_one_a_second_each_and_then_stays_at_zero() {
        let counts = [0, 999, 1_000, 2_000, 2_999, 3_000, 9_000].map(|waited| count_left(ms(waited)));

        assert_eq!(counts, [3, 3, 2, 1, 1, 0, 0]);
        assert_eq!([0, 1_500, 3_000, 9_000].map(|waited| share_left(ms(waited))), [1.0, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn the_clock_shows_minutes_and_seconds_and_hours_only_when_needed() {
        assert_eq!(clock(ms(0)), "00:00");
        assert_eq!(clock(ms(12_900)), "00:12");
        assert_eq!(clock(Duration::from_secs(3_599)), "59:59");
        assert_eq!(clock(Duration::from_secs(3_725)), "1:02:05");
    }
}
