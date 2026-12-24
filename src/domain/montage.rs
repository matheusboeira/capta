use std::sync::Arc;

use super::shapes::Shape;

pub type Millis = i64;
pub type Drawing = Arc<dyn Shape>;

pub const SHORTEST_CUT: Millis = 1_000;
pub const SHORTEST_STAY: Millis = 400;
pub const USUAL_STAY: Millis = 3_000;
pub const INK_REACH: i32 = 2;

const SHORTEST_NEW_STAY: Millis = 500;
const SECOND: Millis = 1_000;
const TENTH: Millis = 100;
const SECONDS_PER_MINUTE: Millis = 60;
const TICK_STEPS: [Millis; 13] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1_800, 3_600];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stay {
    pub from: Millis,
    pub to: Millis,
}

impl Stay {
    pub fn starting_at(at: Millis, cut: Stay, length: Millis) -> Stay {
        let is_at_the_end_of_the_cut = (0..SHORTEST_NEW_STAY).contains(&(cut.to - at));
        let from = if is_at_the_end_of_the_cut { (cut.to - USUAL_STAY).max(cut.from) } else { at };

        Stay {
            from: from.min(length - SHORTEST_STAY).max(0),
            to: (at + USUAL_STAY).min(length),
        }
    }

    pub fn length(self) -> Millis {
        self.to - self.from
    }

    pub fn holds(self, at: Millis) -> bool {
        at >= self.from && at < self.to
    }

    pub fn moved(self, by: Millis, length: Millis) -> Stay {
        let by = by.min(length - self.to).max(-self.from);

        Stay { from: self.from + by, to: self.to + by }
    }

    pub fn with_start(self, at: Millis, shortest: Millis) -> Stay {
        Stay { from: at.min(self.to - shortest).max(0), ..self }
    }

    pub fn with_end(self, at: Millis, shortest: Millis, length: Millis) -> Stay {
        Stay { to: at.max(self.from + shortest).min(length), ..self }
    }

    pub fn fitted(self, shortest: Millis, length: Millis) -> Stay {
        Stay { to: self.to.min(length), ..self }.with_start(self.from, shortest)
    }
}

#[derive(Clone)]
pub struct Clip {
    pub shape: Drawing,
    pub size: usize,
    pub stay: Stay,
}

#[derive(Clone, Default)]
pub struct Montage {
    pub cut: Stay,
    pub clips: Vec<Clip>,
}

impl Montage {
    pub fn whole(length: Millis) -> Montage {
        Montage { cut: Stay { from: 0, to: length }, clips: Vec::new() }
    }

    pub fn fitted(&self, length: Millis) -> Montage {
        let fitted = |clip: &Clip| Clip {
            stay: clip.stay.fitted(SHORTEST_STAY, length),
            ..clip.clone()
        };

        Montage {
            cut: self.cut.fitted(SHORTEST_CUT.min(length), length),
            clips: self.clips.iter().map(fitted).collect(),
        }
    }

    pub fn shown_at(&self, at: Millis) -> impl DoubleEndedIterator<Item = (usize, &Clip)> {
        self.clips.iter().enumerate().filter(move |(_, clip)| clip.stay.holds(at))
    }

    pub fn is_same_as(&self, other: &Montage) -> bool {
        let is_alike = |one: &Drawing, other: &Drawing| Arc::ptr_eq(one, other) || one.noted() == other.noted();

        let is_same = |(one, other): (&Clip, &Clip)| {
            one.stay == other.stay && one.size == other.size && is_alike(&one.shape, &other.shape)
        };

        self.cut == other.cut
            && self.clips.len() == other.clips.len()
            && self.clips.iter().zip(&other.clips).all(is_same)
    }

    pub fn adding(&self, clip: Clip) -> Montage {
        let clips = [self.clips.as_slice(), &[clip]].concat();

        Montage { clips, ..*self }
    }

    pub fn changing(&self, index: usize, change: impl FnOnce(&Clip) -> Clip) -> Montage {
        let mut clips = self.clips.clone();
        clips[index] = change(&clips[index]);

        Montage { clips, ..*self }
    }

    pub fn without(&self, index: usize) -> Montage {
        let mut clips = self.clips.clone();
        clips.remove(index);

        Montage { clips, ..*self }
    }

    pub fn next_number(&self) -> usize {
        self.clips.iter().filter(|clip| clip.shape.number().is_some()).count() + 1
    }
}

pub fn lanes(stays: &[Stay]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..stays.len()).collect();
    order.sort_by_key(|index| stays[*index].from);
    let mut ends: Vec<Millis> = Vec::new();
    let mut lanes = vec![0; stays.len()];

    for index in order {
        let free = ends.iter().position(|end| *end <= stays[index].from);
        let lane = free.unwrap_or(ends.len());
        ends.resize(ends.len().max(lane + 1), 0);
        ends[lane] = stays[index].to;
        lanes[index] = lane;
    }

    lanes
}

pub fn tick_step(milliseconds_in_the_least_gap: Millis) -> Millis {
    let steps = TICK_STEPS.map(|seconds| seconds * SECOND);

    steps.into_iter().find(|step| *step >= milliseconds_in_the_least_gap).unwrap_or(steps[steps.len() - 1])
}

pub fn clock_of(at: Millis) -> String {
    let seconds = at.max(0) / SECOND;

    format!("{}:{:02}", seconds / SECONDS_PER_MINUTE, seconds % SECONDS_PER_MINUTE)
}

pub fn fine_clock_of(at: Millis, decimal_mark: &str) -> String {
    format!("{}{decimal_mark}{}", clock_of(at), at.max(0) % SECOND / TENTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Point,
        shapes::{Badge, PALETTE},
    };

    const LENGTH: Millis = 24_000;

    fn stay(from: Millis, to: Millis) -> Stay {
        Stay { from, to }
    }

    fn badge(number: usize, stay: Stay) -> Clip {
        Clip {
            shape: Arc::new(Badge::new(Point::default(), number, PALETTE[0], 20)),
            size: 1,
            stay,
        }
    }

    #[test]
    fn a_new_drawing_stays_three_seconds_and_never_past_the_end_of_the_video() {
        let whole = stay(0, LENGTH);

        assert_eq!(Stay::starting_at(16_400, whole, LENGTH), stay(16_400, 19_400));
        assert_eq!(Stay::starting_at(22_000, whole, LENGTH), stay(22_000, LENGTH));
    }

    #[test]
    fn a_drawing_made_at_the_end_of_the_cut_shows_before_it() {
        let cut = stay(2_000, 9_000);

        assert_eq!(Stay::starting_at(9_000, cut, LENGTH), stay(6_000, 12_000));
        assert_eq!(Stay::starting_at(8_700, cut, LENGTH), stay(6_000, 11_700));
        assert_eq!(Stay::starting_at(8_000, cut, LENGTH), stay(8_000, 11_000));
        assert_eq!(Stay::starting_at(3_000, stay(2_000, 3_000), LENGTH), stay(2_000, 6_000));
        assert_eq!(Stay::starting_at(LENGTH, stay(0, LENGTH), LENGTH), stay(LENGTH - USUAL_STAY, LENGTH));
    }

    #[test]
    fn a_drawing_moved_in_time_keeps_its_length_and_stops_at_the_ends() {
        assert_eq!(stay(1_500, 6_000).moved(2_500, LENGTH), stay(4_000, 8_500));
        assert_eq!(stay(1_500, 6_000).moved(-9_000, LENGTH), stay(0, 4_500));
        assert_eq!(stay(1_500, 6_000).moved(90_000, LENGTH), stay(19_500, LENGTH));
    }

    #[test]
    fn an_end_pulled_past_the_other_leaves_the_shortest_stay() {
        assert_eq!(stay(1_000, 5_000).with_start(9_000, SHORTEST_STAY), stay(4_600, 5_000));
        assert_eq!(stay(1_000, 5_000).with_start(-50, SHORTEST_STAY), stay(0, 5_000));
        assert_eq!(stay(1_000, 5_000).with_end(0, SHORTEST_CUT, LENGTH), stay(1_000, 2_000));
        assert_eq!(stay(1_000, 5_000).with_end(99_000, SHORTEST_CUT, LENGTH), stay(1_000, LENGTH));
    }

    #[test]
    fn drawings_that_overlap_in_time_go_to_different_lanes_and_a_free_lane_is_used_again() {
        let stays = [
            stay(1_500, 6_000),
            stay(11_000, 23_000),
            stay(14_500, 18_200),
            stay(14_500, 18_200),
            stay(18_600, 22_000),
        ];

        assert_eq!(lanes(&stays), [0, 0, 1, 2, 1]);
        assert!(lanes(&[]).is_empty());
    }

    #[test]
    fn a_drawing_shows_from_its_start_until_just_before_its_end() {
        let montage = Montage::whole(LENGTH).adding(badge(1, stay(1_000, 2_000)));
        let shown = |at| montage.shown_at(at).count();

        assert_eq!([shown(999), shown(1_000), shown(1_999), shown(2_000)], [0, 1, 1, 0]);
    }

    #[test]
    fn a_montage_is_the_same_until_something_in_it_changes() {
        let montage = Montage::whole(LENGTH).adding(badge(1, stay(0, 1_000)));
        let later = montage.changing(0, |clip| Clip { stay: stay(1_000, 2_000), ..clip.clone() });
        let shorter = Montage { cut: stay(0, 5_000), ..montage.clone() };

        assert!(montage.is_same_as(&montage.clone()));
        assert!(![&later, &shorter, &montage.without(0)].into_iter().any(|other| montage.is_same_as(other)));
        assert_eq!(montage.next_number(), 2);
    }

    #[test]
    fn a_montage_fitted_to_its_own_length_is_the_same_and_to_a_shorter_one_ends_with_it() {
        let montage =
            Montage::whole(LENGTH).adding(badge(1, stay(2_000, 9_000))).adding(badge(2, stay(20_000, 23_000)));
        let shorter = montage.fitted(5_000);

        assert!(montage.fitted(LENGTH).is_same_as(&montage));
        assert_eq!(shorter.cut, stay(0, 5_000));
        assert_eq!([shorter.clips[0].stay, shorter.clips[1].stay], [stay(2_000, 5_000), stay(4_600, 5_000)]);
    }

    #[test]
    fn the_ruler_picks_round_steps_that_leave_room_for_the_numbers() {
        assert_eq!([tick_step(1_600), tick_step(2_000), tick_step(40_000)], [2_000, 2_000, 60_000]);
        assert_eq!(tick_step(Millis::MAX), 3_600_000);
    }

    #[test]
    fn times_are_written_in_minutes_and_seconds_and_with_a_tenth_when_fine() {
        assert_eq!([clock_of(24_999), clock_of(83_000), clock_of(-5)], ["0:24", "1:23", "0:00"]);
        assert_eq!(fine_clock_of(16_499, ","), "0:16,4");
    }
}
