use crate::domain::geometry::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: Point,
    pub to: Point,
}

impl Span {
    pub fn starting_at(at: Point) -> Span {
        Span { from: at, to: at }
    }

    pub fn has_length(self) -> bool {
        self.from != self.to
    }

    pub fn area(self) -> Rect {
        Rect::spanning(self.from, self.to)
    }

    pub fn ends(self) -> [Point; 2] {
        [self.from, self.to]
    }

    pub fn with_end(self, end: usize, at: Point) -> Span {
        let mut ends = self.ends();

        if let Some(point) = ends.get_mut(end) {
            *point = at;
        }

        Span { from: ends[0], to: ends[1] }
    }

    pub fn carried(self, onto: Rect) -> Span {
        let area = self.area();

        Span {
            from: area.carry(self.from, onto),
            to: area.carry(self.to, onto),
        }
    }
}
