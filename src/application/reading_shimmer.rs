use std::time::Duration;

use crate::domain::geometry::{Point, Rect};

const SHOWN_AFTER: Duration = Duration::from_millis(100);
const SHOWN_AT_LEAST: Duration = Duration::from_millis(250);
const SWEEP: Duration = Duration::from_millis(1100);
const QUICK_SWEEP: Duration = Duration::from_millis(650);
const VEIL_COMES_IN: Duration = Duration::from_millis(90);
const VEIL_GOES_IN: Duration = Duration::from_millis(140);
const VEIL: f32 = -0.14;
const SHEEN: f32 = 0.16;
const BAND_SHARE: f32 = 0.3;
const SLANT: f32 = 0.5;

#[derive(Debug, PartialEq, Eq)]
pub enum Beat {
    Wait,
    Paint,
    Settle,
}

#[derive(Default)]
pub struct ReadingShimmer {
    shown_since: Option<Duration>,
}

impl ReadingShimmer {
    pub fn beat(&mut self, elapsed: Duration, is_read: bool, moves: bool) -> Beat {
        if is_read && self.may_end(elapsed) {
            return Beat::Settle;
        }

        if elapsed < SHOWN_AFTER {
            return Beat::Wait;
        }

        let is_new = self.shown_since.is_none();
        self.shown_since.get_or_insert(elapsed);

        if is_new || moves {
            return Beat::Paint;
        }

        Beat::Wait
    }

    pub fn is_shown(&self) -> bool {
        self.shown_since.is_some()
    }

    pub fn tone(&self, elapsed: Duration, picture: Rect, moves: bool) -> impl Fn(Point) -> f32 + use<> {
        let swept = elapsed.saturating_sub(self.shown_since.unwrap_or(elapsed));
        let phase = (swept.as_secs_f32() / SWEEP.as_secs_f32()).fract();

        toned(picture, phase, [1.0, f32::from(u8::from(moves))])
    }

    fn may_end(&self, elapsed: Duration) -> bool {
        self.shown_since.is_none_or(|since| elapsed >= since + SHOWN_AT_LEAST)
    }
}

pub struct QuickShimmer {
    pub read_after: Option<Duration>,
    pub moves: bool,
}

impl QuickShimmer {
    pub fn is_over(&self, elapsed: Duration) -> bool {
        self.read_after.is_some_and(|read| !self.moves || elapsed >= sweep_holding(read))
    }

    pub fn tone(&self, elapsed: Duration, area: Rect) -> impl Fn(Point) -> f32 + use<> {
        let phase = (elapsed.as_secs_f32() / QUICK_SWEEP.as_secs_f32()).fract();
        let coming = share_of(elapsed, VEIL_COMES_IN);
        let going = self.read_after.map_or(0.0, |read| share_of(elapsed.saturating_sub(read), VEIL_GOES_IN));

        match self.moves {
            true => toned(area, phase, [coming * (1.0 - going), 1.0]),
            false => toned(area, 0.0, [1.0, 0.0]),
        }
    }
}

fn sweep_holding(read: Duration) -> Duration {
    let sweeps = read.as_nanos().div_ceil(QUICK_SWEEP.as_nanos());

    QUICK_SWEEP * sweeps as u32
}

fn share_of(passed: Duration, whole: Duration) -> f32 {
    (passed.as_secs_f32() / whole.as_secs_f32()).min(1.0)
}

fn toned(picture: Rect, phase: f32, [veil, sheen]: [f32; 2]) -> impl Fn(Point) -> f32 + use<> {
    let half = (picture.width() as f32 * BAND_SHARE).max(1.0);
    let travel = picture.width() as f32 + picture.height() as f32 * SLANT + 2.0 * half;
    let center = phase * travel - half;
    let corner = picture.origin();

    move |at: Point| {
        let along = (at.x - corner.x) as f32 + (at.y - corner.y) as f32 * SLANT;
        let near = (1.0 - (along - center).abs() / half).max(0.0);
        let shine = sheen * near * near * (3.0 - 2.0 * near);

        veil * VEIL * (1.0 - shine) + SHEEN * shine
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOVES: bool = true;
    const STILL: bool = false;
    const PICTURE: Rect = Rect { left: 0, top: 0, right: 400, bottom: 100 };

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn a_quick_reading_settles_without_ever_showing_the_shimmer() {
        let mut shimmer = ReadingShimmer::default();

        assert_eq!(shimmer.beat(ms(40), false, MOVES), Beat::Wait);
        assert_eq!(shimmer.beat(ms(90), true, MOVES), Beat::Settle);
        assert!(!shimmer.is_shown());
    }

    #[test]
    fn a_shown_shimmer_stays_at_least_a_quarter_of_a_second() {
        let mut shimmer = ReadingShimmer::default();

        let beats = [(100, false), (140, true), (349, true), (350, true)]
            .map(|(at, is_read)| shimmer.beat(ms(at), is_read, MOVES));

        assert_eq!(beats, [Beat::Paint, Beat::Paint, Beat::Paint, Beat::Settle]);
    }

    #[test]
    fn a_slow_reading_settles_as_soon_as_it_is_read() {
        let mut shimmer = ReadingShimmer::default();
        shimmer.beat(ms(100), false, MOVES);

        assert_eq!(shimmer.beat(ms(800), true, MOVES), Beat::Settle);
    }

    #[test]
    fn without_animations_the_veil_is_painted_once_and_stays_still() {
        let mut shimmer = ReadingShimmer::default();

        let beats = [100, 140, 180].map(|at| shimmer.beat(ms(at), false, STILL));
        let tone = shimmer.tone(ms(650), PICTURE, STILL);

        assert_eq!(beats, [Beat::Paint, Beat::Wait, Beat::Wait]);
        assert_eq!([tone(Point { x: 225, y: 0 }), tone(Point { x: 0, y: 0 })], [VEIL, VEIL]);
    }

    #[test]
    fn the_band_shines_where_it_passes_over_a_veiled_picture() {
        let mut shimmer = ReadingShimmer::default();
        shimmer.beat(ms(100), false, MOVES);

        let halfway = shimmer.tone(ms(650), PICTURE, MOVES);

        assert_eq!(halfway(Point { x: 225, y: 0 }), SHEEN);
        assert_eq!(halfway(Point { x: 175, y: 100 }), SHEEN);
        assert_eq!(halfway(Point { x: 0, y: 0 }), VEIL);
    }

    #[test]
    fn the_quick_band_ends_its_sweep_after_the_text_is_read_while_the_veil_goes_away() {
        let read = QuickShimmer { read_after: Some(ms(200)), moves: MOVES };
        let slow = QuickShimmer { read_after: Some(ms(700)), moves: MOVES };
        let far = Point { x: 399, y: 100 };

        assert_eq!([ms(200), ms(649), ms(650)].map(|at| read.is_over(at)), [false, false, true]);
        assert_eq!([ms(1299), ms(1300)].map(|at| slow.is_over(at)), [false, true]);
        assert_eq!([ms(0), ms(45), ms(90)].map(|at| read.tone(at, PICTURE)(far)), [0.0, VEIL / 2.0, VEIL]);
        assert_eq!(read.tone(ms(340), PICTURE)(far), 0.0);
        assert_eq!(read.tone(ms(325), PICTURE)(Point { x: 225, y: 0 }), SHEEN);
    }

    #[test]
    fn without_animations_the_quick_veil_leaves_as_soon_as_the_text_is_read() {
        let reading = QuickShimmer { read_after: None, moves: STILL };
        let read = QuickShimmer { read_after: Some(ms(200)), moves: STILL };

        assert_eq!(reading.tone(ms(10), PICTURE)(Point { x: 225, y: 0 }), VEIL);
        assert!(!reading.is_over(ms(5000)) && read.is_over(ms(200)));
    }
}
