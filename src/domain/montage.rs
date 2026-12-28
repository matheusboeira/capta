use std::{iter, sync::Arc};

use super::shapes::Shape;

pub type Millis = i64;
pub type Drawing = Arc<dyn Shape>;

pub const SHORTEST_CUT: Millis = 1_000;
pub const SHORTEST_STAY: Millis = 400;
pub const SHORTEST_GAP: Millis = 100;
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

    pub fn within(self, other: Stay) -> Option<Stay> {
        let shared = Stay { from: self.from.max(other.from), to: self.to.min(other.to) };

        (shared.from < shared.to).then_some(shared)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    CutStart,
    CutEnd,
    GapStart(usize),
    GapEnd(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub stay: Stay,
    pub edges: [Edge; 2],
}

#[derive(Clone, Default)]
pub struct Montage {
    pub cut: Stay,
    pub gaps: Vec<Stay>,
    pub clips: Vec<Clip>,
}

impl Montage {
    pub fn whole(length: Millis) -> Montage {
        Montage { cut: Stay { from: 0, to: length }, ..Montage::default() }
    }

    pub fn fitted(&self, length: Millis) -> Montage {
        let fitted = |clip: &Clip| Clip {
            stay: clip.stay.fitted(SHORTEST_STAY, length),
            ..clip.clone()
        };

        let whole = Stay { from: 0, to: length };
        let gaps = self.gaps.iter().filter_map(|gap| gap.within(whole));

        let montage = Montage {
            cut: self.cut.fitted(SHORTEST_CUT.min(length), length),
            gaps: gaps.filter(|gap| gap.length() >= SHORTEST_GAP).collect(),
            clips: self.clips.iter().map(fitted).collect(),
        };

        if montage.kept_length() < SHORTEST_CUT.min(length) {
            return Montage { gaps: Vec::new(), ..montage };
        }

        montage
    }

    pub fn kept(&self) -> Vec<Piece> {
        self.kept_in(self.cut)
    }

    fn kept_in(&self, cut: Stay) -> Vec<Piece> {
        let gaps = || self.gaps.iter().enumerate();
        let starts = iter::once((cut.from, Edge::CutStart)).chain(gaps().map(|(at, gap)| (gap.to, Edge::GapEnd(at))));
        let ends = gaps().map(|(at, gap)| (gap.from, Edge::GapStart(at))).chain([(cut.to, Edge::CutEnd)]);

        let piece = |((from, start), (to, end))| {
            let stay = Stay { from, to }.within(cut)?;
            let start = [Edge::CutStart, start][usize::from(stay.from > cut.from)];
            let end = [Edge::CutEnd, end][usize::from(stay.to < cut.to)];

            Some(Piece { stay, edges: [start, end] })
        };

        starts.zip(ends).filter_map(piece).collect()
    }

    pub fn kept_from(&self, at: Millis) -> Vec<Stay> {
        let rest = Stay { from: at, ..self.cut };

        self.kept().into_iter().filter_map(|piece| piece.stay.within(rest)).collect()
    }

    pub fn kept_length(&self) -> Millis {
        total(&stays_of(&self.kept()))
    }

    fn spare(&self) -> Millis {
        (self.kept_length() - SHORTEST_CUT).max(0)
    }

    pub fn moment_after(&self, played: Millis) -> Millis {
        moment_in(&stays_of(&self.kept()), played).unwrap_or(self.cut.to)
    }

    pub fn gaps_in_sight(&self) -> impl Iterator<Item = (usize, Stay)> {
        self.gaps.iter().enumerate().filter_map(|(index, gap)| Some((index, gap.within(self.cut)?)))
    }

    pub fn gap_at(&self, at: Millis) -> Option<(usize, Stay)> {
        self.gaps_in_sight().find(|(_, gap)| (gap.from..=gap.to).contains(&at))
    }

    pub fn with_a_gap_at(&self, at: Millis, length: Millis) -> Option<Montage> {
        let piece = self.kept().into_iter().find(|piece| piece.stay.holds(at))?;
        let room = (piece.stay.to - at).min(self.spare());
        let gap = Stay { from: at, to: at + length.max(SHORTEST_GAP).min(room) };

        if gap.length() < SHORTEST_GAP {
            return None;
        }

        let mut gaps = self.gaps.clone();
        gaps.insert(gaps.partition_point(|other| other.from < at), gap);

        Some(Montage { gaps, ..self.clone() })
    }

    pub fn without_gap(&self, index: usize) -> Montage {
        let mut gaps = self.gaps.clone();
        gaps.remove(index);

        Montage { gaps, ..self.clone() }
    }

    pub fn time_of(&self, edge: Edge) -> Option<Millis> {
        match edge {
            Edge::CutStart => Some(self.cut.from),
            Edge::CutEnd => Some(self.cut.to),
            Edge::GapStart(index) => self.gaps.get(index).map(|gap| gap.from),
            Edge::GapEnd(index) => self.gaps.get(index).map(|gap| gap.to),
        }
    }

    pub fn pulling(&self, edge: Edge, at: Millis, length: Millis) -> Montage {
        match edge {
            Edge::CutStart => self.with_cut(Stay { from: at.clamp(0, self.latest_start()), ..self.cut }),
            Edge::CutEnd => self.with_cut(Stay { to: at.clamp(self.earliest_end(length), length), ..self.cut }),
            Edge::GapStart(index) => self.with_gap(index, self.gap_starting_at(index, at)),
            Edge::GapEnd(index) => self.with_gap(index, self.gap_ending_at(index, at)),
        }
    }

    fn with_cut(&self, cut: Stay) -> Montage {
        Montage { cut, ..self.clone() }
    }

    fn with_gap(&self, index: usize, gap: Stay) -> Montage {
        let mut gaps = self.gaps.clone();
        gaps[index] = gap;

        Montage { gaps, ..self.clone() }
    }

    fn latest_start(&self) -> Millis {
        let kept = stays_of(&self.kept_in(Stay { from: 0, ..self.cut }));

        moment_in(&kept, (total(&kept) - SHORTEST_CUT).max(0)).unwrap_or(0)
    }

    fn earliest_end(&self, length: Millis) -> Millis {
        let kept = stays_of(&self.kept_in(Stay { to: length, ..self.cut }));

        moment_in(&kept, SHORTEST_CUT).unwrap_or(length)
    }

    fn gap_starting_at(&self, index: usize, at: Millis) -> Stay {
        let gap = self.gaps[index];
        let before = self.gaps[..index].last().map_or(0, |before| before.to).max(self.cut.from);
        let from = at.max(gap.from - self.spare()).max(before).min(gap.to - SHORTEST_GAP);

        Stay { from, ..gap }
    }

    fn gap_ending_at(&self, index: usize, at: Millis) -> Stay {
        let gap = self.gaps[index];
        let after = self.gaps.get(index + 1).map_or(self.cut.to, |after| after.from.min(self.cut.to));
        let to = at.min(gap.to + self.spare()).min(after).max(gap.from + SHORTEST_GAP);

        Stay { to, ..gap }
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
            && self.gaps == other.gaps
            && self.clips.len() == other.clips.len()
            && self.clips.iter().zip(&other.clips).all(is_same)
    }

    pub fn adding(&self, clip: Clip) -> Montage {
        let clips = [self.clips.as_slice(), &[clip]].concat();

        Montage { clips, ..self.clone() }
    }

    pub fn changing(&self, index: usize, change: impl FnOnce(&Clip) -> Clip) -> Montage {
        let mut clips = self.clips.clone();
        clips[index] = change(&clips[index]);

        Montage { clips, ..self.clone() }
    }

    pub fn without(&self, index: usize) -> Montage {
        let mut clips = self.clips.clone();
        clips.remove(index);

        Montage { clips, ..self.clone() }
    }

    pub fn next_number(&self) -> usize {
        self.clips.iter().filter(|clip| clip.shape.number().is_some()).count() + 1
    }
}

fn stays_of(pieces: &[Piece]) -> Vec<Stay> {
    pieces.iter().map(|piece| piece.stay).collect()
}

pub fn total(stays: &[Stay]) -> Millis {
    stays.iter().map(|stay| stay.length()).sum()
}

fn moment_in(stays: &[Stay], played: Millis) -> Option<Millis> {
    let mut left = played;

    for stay in stays {
        if left < stay.length() {
            return Some(stay.from + left);
        }

        left -= stay.length();
    }

    None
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

    fn holed() -> Montage {
        Montage {
            gaps: vec![stay(5_000, 7_000), stay(10_000, 14_000)],
            ..Montage::whole(LENGTH)
        }
    }

    #[test]
    fn a_piece_taken_out_of_the_middle_leaves_the_two_around_it_with_an_end_each() {
        let montage = Montage::whole(LENGTH).with_a_gap_at(5_000, 2_000).unwrap();
        let [before, after] = montage.kept()[..] else {
            panic!("{:?}", montage.kept());
        };

        assert_eq!((before.stay, before.edges), (stay(0, 5_000), [Edge::CutStart, Edge::GapStart(0)]));
        assert_eq!((after.stay, after.edges), (stay(7_000, LENGTH), [Edge::GapEnd(0), Edge::CutEnd]));
        assert_eq!(montage.kept_length(), LENGTH - 2_000);
        assert_eq!(montage.time_of(Edge::GapEnd(0)), Some(7_000));
        assert!(montage.without_gap(0).is_same_as(&Montage::whole(LENGTH)) && !montage.is_same_as(&holed()));
    }

    #[test]
    fn a_new_gap_keeps_the_order_and_stops_at_the_next_one() {
        let montage = holed().with_a_gap_at(8_000, 9_000).unwrap();

        assert_eq!(montage.gaps, [stay(5_000, 7_000), stay(8_000, 10_000), stay(10_000, 14_000)]);
        assert_eq!(montage.kept().len(), 3);
        assert_eq!(montage.gap_at(10_000), Some((1, stay(8_000, 10_000))));
        assert!([5_500, 9_950, LENGTH].into_iter().all(|at| holed().with_a_gap_at(at, 2_000).is_none()));
    }

    #[test]
    fn at_least_a_second_of_the_video_is_always_kept() {
        let whole = Montage::whole(LENGTH);
        let nearly_all = whole.with_a_gap_at(500, LENGTH).unwrap();
        let ending = holed().pulling(Edge::CutEnd, 0, LENGTH);
        let starting = holed().pulling(Edge::CutStart, LENGTH, LENGTH);
        let growing = holed().pulling(Edge::CutEnd, 14_500, LENGTH).pulling(Edge::CutStart, 9_000, LENGTH);

        assert_eq!(nearly_all.gaps, [stay(500, LENGTH - 500)]);
        assert_eq!([ending.cut, starting.cut], [stay(0, 1_000), stay(LENGTH - 1_000, LENGTH)]);
        assert_eq!(growing.kept_from(0), [stay(9_000, 10_000), stay(14_000, 14_500)]);
        assert_eq!(growing.pulling(Edge::GapStart(1), 0, LENGTH).kept_length(), SHORTEST_CUT);
        assert!(Montage::whole(800).with_a_gap_at(100, 300).is_none());
    }

    #[test]
    fn a_cut_shorter_than_a_second_counts_only_what_is_kept() {
        let montage = Montage { gaps: vec![stay(400, 3_000)], ..Montage::whole(LENGTH) };

        assert_eq!(montage.pulling(Edge::CutEnd, 0, LENGTH).cut, stay(0, 3_600));
        assert_eq!(montage.pulling(Edge::CutStart, 200, LENGTH).kept_from(0), [stay(200, 400), stay(3_000, LENGTH)]);
        assert_eq!(montage.pulling(Edge::CutStart, 900, LENGTH).kept()[0].edges[0], Edge::GapEnd(0));
    }

    #[test]
    fn the_ends_of_a_gap_stop_at_the_ones_beside_it_and_never_cross_each_other() {
        let pulled = |edge, at| holed().pulling(edge, at, LENGTH).gaps;

        assert_eq!(pulled(Edge::GapEnd(0), 99_000)[0], stay(5_000, 10_000));
        assert_eq!(pulled(Edge::GapEnd(0), 0)[0], stay(5_000, 5_000 + SHORTEST_GAP));
        assert_eq!(pulled(Edge::GapStart(1), 0)[1], stay(7_000, 14_000));
        assert_eq!(pulled(Edge::GapStart(1), 99_000)[1], stay(14_000 - SHORTEST_GAP, 14_000));
        assert_eq!(pulled(Edge::GapEnd(1), 99_000)[1], stay(10_000, LENGTH));
    }

    #[test]
    fn the_time_played_jumps_over_the_gaps() {
        let moments = [0, 4_999, 5_000, 7_999, 8_000, 99_000].map(|played| holed().moment_after(played));

        assert_eq!(moments, [0, 4_999, 7_000, 9_999, 14_000, LENGTH]);
        assert_eq!(holed().kept_from(6_000), [stay(7_000, 10_000), stay(14_000, LENGTH)]);
    }

    #[test]
    fn a_gap_out_of_the_cut_waits_out_of_sight_for_the_cut_to_open_again() {
        let shorter = holed().pulling(Edge::CutEnd, 12_000, LENGTH);

        assert_eq!(shorter.kept_from(0), [stay(0, 5_000), stay(7_000, 10_000)]);
        assert_eq!(shorter.kept()[1].edges, [Edge::GapEnd(0), Edge::GapStart(1)]);
        assert_eq!(shorter.pulling(Edge::CutEnd, 9_000, LENGTH).gaps_in_sight().count(), 1);
        assert!(shorter.pulling(Edge::CutEnd, LENGTH, LENGTH).is_same_as(&holed()));
    }

    #[test]
    fn a_shorter_video_drops_the_gaps_it_has_no_room_for() {
        assert_eq!(holed().fitted(12_000).gaps, [stay(5_000, 7_000), stay(10_000, 12_000)]);
        assert_eq!(holed().fitted(10_050).gaps, [stay(5_000, 7_000)]);

        let mostly_out = Montage { gaps: vec![stay(200, 9_000)], ..Montage::whole(LENGTH) };
        assert!(mostly_out.fitted(9_300).gaps.is_empty());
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
