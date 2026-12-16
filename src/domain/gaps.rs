use super::geometry::{Point, Rect};

const SAME_EDGE: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub from: Point,
    pub to: Point,
}

struct Side {
    edge: fn(Rect) -> i32,
    facing_edge: fn(Rect) -> i32,
    span: fn(Rect) -> (i32, i32),
    point: fn(i32, i32) -> Point,
    span_share: i32,
}

const SIDES: [Side; 4] = [
    Side {
        edge: |area| -area.left,
        facing_edge: |area| -area.right,
        span: rows_of,
        point: |along, across| Point { x: -along, y: across },
        span_share: 4,
    },
    Side {
        edge: |area| area.right,
        facing_edge: |area| area.left,
        span: rows_of,
        point: |along, across| Point { x: along, y: across },
        span_share: 4,
    },
    Side {
        edge: |area| -area.top,
        facing_edge: |area| -area.bottom,
        span: columns_of,
        point: |along, across| Point { x: across, y: -along },
        span_share: 2,
    },
    Side {
        edge: |area| area.bottom,
        facing_edge: |area| area.top,
        span: columns_of,
        point: |along, across| Point { x: across, y: along },
        span_share: 2,
    },
];

impl Gap {
    pub fn length(self) -> i32 {
        (self.to.x - self.from.x).abs() + (self.to.y - self.from.y).abs()
    }

    pub fn is_level(self) -> bool {
        self.from.y == self.to.y
    }

    fn ends_in(self, area: Rect) -> bool {
        area.inflated(1).contains(self.to)
    }
}

impl Side {
    fn gap(&self, element: Rect, others: &[Rect]) -> Option<Gap> {
        let start = (self.edge)(element);
        let edges = others.iter().filter_map(|other| self.next_edge(element, *other));
        let (end, (first, last)) = edges.min_by_key(|(end, _)| *end).filter(|(end, _)| *end > start)?;
        let across = first + (last - first) / self.span_share;

        Some(Gap {
            from: (self.point)(start, across),
            to: (self.point)(end, across),
        })
    }

    fn next_edge(&self, element: Rect, other: Rect) -> Option<(i32, (i32, i32))> {
        let start = (self.edge)(element);
        let (first, last) = (self.span)(element);

        if other.union(element) == other {
            let end = (self.edge)(other);

            return (end > start + SAME_EDGE).then_some((end, (first, last)));
        }

        let end = (self.facing_edge)(other);
        let (other_first, other_last) = (self.span)(other);
        let shared = (first.max(other_first), last.min(other_last));

        (end >= start && shared.0 < shared.1).then_some((end, shared))
    }
}

pub fn gaps(element: Rect, others: &[Rect], within: Rect) -> Vec<Gap> {
    let found = SIDES.iter().filter_map(|side| side.gap(element, others));

    found.filter(|gap| gap.ends_in(within)).collect()
}

fn rows_of(area: Rect) -> (i32, i32) {
    (area.top, area.bottom)
}

fn columns_of(area: Rect) -> (i32, i32) {
    (area.left, area.right)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect { left: 40, top: 40, right: 1160, bottom: 660 };
    const HEADER: Rect = Rect { left: 90, top: 90, right: 1110, bottom: 200 };
    const CARD: Rect = Rect { left: 450, top: 250, right: 750, bottom: 580 };
    const LEFT_CARD: Rect = Rect { left: 90, top: 250, right: 390, bottom: 580 };
    const RIGHT_CARD: Rect = Rect { left: 810, top: 250, right: 1110, bottom: 580 };

    fn lengths(others: &[Rect]) -> Vec<i32> {
        gaps(CARD, others, WINDOW).into_iter().map(Gap::length).collect()
    }

    #[test]
    fn each_side_reaches_the_nearest_neighbor_or_the_edge_of_what_is_around() {
        let picture = Rect { left: 474, top: 274, right: 726, bottom: 404 };
        let line_in_the_left_card = Rect { left: 114, top: 428, right: 294, bottom: 444 };
        let others = [WINDOW, HEADER, CARD, picture, LEFT_CARD, line_in_the_left_card, RIGHT_CARD];

        assert_eq!(lengths(&others), [60, 60, 50, 80]);
    }

    #[test]
    fn a_gap_runs_straight_across_where_both_face_each_other() {
        let low_card = Rect { top: 400, ..RIGHT_CARD };
        let found = gaps(CARD, &[low_card], WINDOW);

        assert_eq!(found, [Gap { from: Point { x: 750, y: 445 }, to: Point { x: 810, y: 445 } }]);
        assert!(found[0].is_level());
    }

    #[test]
    fn a_neighbor_that_touches_leaves_its_side_with_no_gap() {
        let touching = Rect { left: 750, right: 800, ..CARD };

        assert_eq!(lengths(&[touching, RIGHT_CARD]), Vec::<i32>::new());
    }

    #[test]
    fn a_box_with_almost_the_same_edges_is_the_element_itself() {
        assert_eq!(lengths(&[CARD.inflated(1), RIGHT_CARD]), [60]);
    }

    #[test]
    fn an_element_diagonal_or_past_the_area_is_not_a_neighbor() {
        let diagonal = Rect { left: 800, top: 600, right: 900, bottom: 640 };
        let outside = Rect { left: 1300, right: 1400, ..CARD };

        assert_eq!(lengths(&[diagonal, outside]), Vec::<i32>::new());
    }
}
