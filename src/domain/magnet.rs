use super::{
    geometry::{Point, Rect},
    selection::{Drag, Handle, Side},
};

pub type FreeSides = [[bool; 2]; 2];

pub const EVERY_SIDE: FreeSides = [[true; 2]; 2];

struct Axis {
    sides: fn(Rect) -> [i32; 2],
    span: fn(Rect) -> (i32, i32),
    point: fn(i32, i32) -> Point,
    with: fn(Rect, [i32; 2]) -> Rect,
}

const AXES: [Axis; 2] = [
    Axis {
        sides: |area| [area.left, area.right],
        span: |area| (area.top, area.bottom),
        point: |x, y| Point { x, y },
        with: |area, [left, right]| Rect { left, right, ..area },
    },
    Axis {
        sides: |area| [area.top, area.bottom],
        span: |area| (area.left, area.right),
        point: |y, x| Point { x, y },
        with: |area, [top, bottom]| Rect { top, bottom, ..area },
    },
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Pull {
    distance: i32,
    target_size: i64,
    by: i32,
}

pub struct Magnet<'a> {
    targets: &'a [Rect],
    reach: i32,
    sees: &'a dyn Fn(Rect, Point) -> bool,
}

impl<'a> Magnet<'a> {
    pub fn new(targets: &'a [Rect], reach: i32, sees: &'a dyn Fn(Rect, Point) -> bool) -> Magnet<'a> {
        Magnet { targets, reach, sees }
    }

    pub fn pulled(&self, area: Rect, drag: Drag) -> Rect {
        match drag {
            Drag::Draw { .. } => self.pulled_sides(area, EVERY_SIDE),
            Drag::Move { .. } => self.pulled_whole(area),
            Drag::Resize { handle, .. } => self.pulled_sides(area, free_sides(handle)),
        }
    }

    pub fn pulled_sides(&self, area: Rect, free: FreeSides) -> Rect {
        let pulled = AXES.iter().zip(free).fold(area, |pulled, (axis, free)| {
            let sides = (axis.sides)(area);
            let span = (axis.span)(area);
            let moved = |index: usize| {
                let side = sides[index];
                let pull = free[index].then(|| self.strongest(axis, side, span)).flatten();

                side + pull.map_or(0, |pull| pull.by)
            };

            (axis.with)(pulled, [moved(0), moved(1)])
        });

        if pulled.is_empty() { area } else { pulled }
    }

    pub fn pulled_whole(&self, area: Rect) -> Rect {
        AXES.iter().fold(area, |pulled, axis| {
            let span = (axis.span)(area);
            let pulls = (axis.sides)(area).into_iter().filter_map(|side| self.strongest(axis, side, span));
            let by = pulls.min().map_or(0, |pull| pull.by);
            let [start, end] = (axis.sides)(pulled);

            (axis.with)(pulled, [start + by, end + by])
        })
    }

    fn strongest(&self, axis: &Axis, side: i32, span: (i32, i32)) -> Option<Pull> {
        self.targets.iter().flat_map(|target| self.pulls_toward(axis, *target, side, span)).min()
    }

    fn pulls_toward(&self, axis: &Axis, target: Rect, side: i32, span: (i32, i32)) -> Vec<Pull> {
        let [start, end] = (axis.sides)(target);
        let (from, to) = (axis.span)(target);
        let low = span.0.max(from);
        let high = span.1.min(to);

        if low >= high || target.is_empty() {
            return Vec::new();
        }

        let along = low + (high - low) / 2;
        let edges = [(start, start), (end, end - 1)];
        let is_seen = |inside: i32| (self.sees)(target, (axis.point)(inside, along));
        let pull = |edge: i32| Pull {
            distance: (edge - side).abs(),
            target_size: target.pixel_count(),
            by: edge - side,
        };
        let reached = edges.into_iter().filter(|(edge, _)| (edge - side).abs() <= self.reach);

        reached.filter(|(_, inside)| is_seen(*inside)).map(|(edge, _)| pull(edge)).collect()
    }
}

pub fn free_sides(handle: Handle) -> FreeSides {
    let free = |side: Option<Side>| [side == Some(Side::Start), side == Some(Side::End)];

    [free(handle.horizontal), free(handle.vertical)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const REACH: i32 = 6;
    const CARD: Rect = Rect { left: 100, top: 100, right: 300, bottom: 250 };
    const BUTTON: Rect = Rect { left: 120, top: 130, right: 180, bottom: 160 };
    const FAR_AWAY: Rect = Rect { left: 600, top: 600, right: 700, bottom: 700 };

    fn seen(_target: Rect, _at: Point) -> bool {
        true
    }

    fn pulled(targets: &[Rect], area: Rect, free: FreeSides) -> Rect {
        Magnet::new(targets, REACH, &seen).pulled_sides(area, free)
    }

    #[test]
    fn a_side_within_reach_of_an_edge_lands_on_it_and_a_side_out_of_reach_stays() {
        let near = Rect { left: 96, top: 104, right: 310, bottom: 247 };

        assert_eq!(pulled(&[CARD], near, EVERY_SIDE), Rect { left: 100, top: 100, right: 310, bottom: 250 });
    }

    #[test]
    fn only_the_sides_being_dragged_are_pulled() {
        let near = Rect { left: 96, top: 104, right: 297, bottom: 247 };
        let bottom_right = Handle { horizontal: Some(Side::End), vertical: Some(Side::End) };

        let pulled_area = pulled(&[CARD], near, free_sides(bottom_right));

        assert_eq!(pulled_area, Rect { left: 96, top: 104, right: 300, bottom: 250 });
    }

    #[test]
    fn an_edge_pulls_only_where_it_runs_beside_the_side_not_along_its_extension() {
        let below_the_card = Rect { left: 297, top: 400, right: 500, bottom: 500 };

        assert_eq!(pulled(&[CARD], below_the_card, EVERY_SIDE), below_the_card);
    }

    #[test]
    fn the_nearest_edge_wins_and_at_the_same_distance_the_smaller_target() {
        let wide = Rect { left: 117, top: 0, right: 900, bottom: 900 };
        let at_118 = Rect { left: 118, top: 140, right: 400, bottom: 150 };
        let at_119 = Rect { left: 119, top: 140, right: 400, bottom: 150 };
        let left_side = free_sides(Handle { horizontal: Some(Side::Start), vertical: None });

        assert_eq!(pulled(&[wide, BUTTON], at_118, left_side).left, 117);
        assert_eq!(pulled(&[wide, BUTTON], at_119, left_side).left, 120);
        assert_eq!(pulled(&[Rect { left: 116, ..wide }, BUTTON], at_118, left_side).left, 120);
    }

    #[test]
    fn a_pull_that_would_leave_the_area_with_no_width_leaves_it_as_it_was() {
        let thin = Rect { left: 298, top: 120, right: 301, bottom: 200 };

        assert_eq!(pulled(&[CARD], thin, EVERY_SIDE), thin);
    }

    #[test]
    fn a_target_hidden_where_the_sides_meet_does_not_pull() {
        let hidden_above_200 = |target: Rect, at: Point| target != CARD || at.y >= 200;
        let magnet = Magnet::new(&[CARD], REACH, &hidden_above_200);
        let high = Rect { left: 97, top: 110, right: 250, bottom: 180 };
        let low = Rect { left: 97, top: 210, right: 250, bottom: 240 };

        assert_eq!(magnet.pulled_sides(high, EVERY_SIDE).left, 97);
        assert_eq!(magnet.pulled_sides(low, EVERY_SIDE).left, 100);
    }

    #[test]
    fn a_moved_area_keeps_its_size_and_follows_the_nearest_of_its_two_sides() {
        let magnet = Magnet::new(&[CARD, FAR_AWAY], REACH, &seen);
        let moved = Rect { left: 103, top: 120, right: 203, bottom: 220 };
        let leaning_right = Rect { left: 195, top: 120, right: 298, bottom: 200 };

        assert_eq!(magnet.pulled_whole(moved), Rect { left: 100, top: 120, right: 200, bottom: 220 });
        assert_eq!(magnet.pulled_whole(leaning_right), Rect { left: 197, top: 120, right: 300, bottom: 200 });
    }

    #[test]
    fn a_drawn_area_is_pulled_on_every_side_a_resized_one_on_its_handle_and_a_moved_one_whole() {
        let magnet = Magnet::new(&[CARD], REACH, &seen);
        let near = Rect { left: 96, top: 104, right: 297, bottom: 247 };
        let anchor = Point { x: 96, y: 104 };
        let left_side = Handle { horizontal: Some(Side::Start), vertical: None };

        assert_eq!(magnet.pulled(near, Drag::Draw { anchor }), CARD);
        assert_eq!(magnet.pulled(near, Drag::Resize { handle: left_side, start: near }), Rect { left: 100, ..near });
        assert_eq!(magnet.pulled(near, Drag::Move { grab: anchor, start: near }).size(), near.size());
    }

    #[test]
    fn nothing_in_reach_leaves_the_area_untouched() {
        let alone = Rect { left: 400, top: 400, right: 500, bottom: 500 };

        assert_eq!(pulled(&[CARD, FAR_AWAY], alone, EVERY_SIDE), alone);
        assert_eq!(Magnet::new(&[], REACH, &seen).pulled_whole(alone), alone);
    }
}
