use super::geometry::{Point, Rect, Size};

pub const GAPS: std::ops::RangeInclusive<i32> = 0..=80;

const FIRST_GAP: i32 = 16;
const PER_ROW_OF_A_GRID: usize = 2;
const SMALLEST_SHARE: f64 = 0.05;
const NUMBERS_OF_A_PIECE: usize = 4;
const BETWEEN_NUMBERS: &str = ",";
const BETWEEN_ROWS: &str = ";";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub source: usize,
    pub tile: usize,
    pub from: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrangement {
    #[default]
    Row,
    Column,
    Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Left,
    Right,
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    pub over: Piece,
    pub beside: Beside,
    pub line: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    rows: Vec<Vec<Piece>>,
    last: Arrangement,
    gap: i32,
    is_even: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub size: Size,
    pub spots: Vec<(Piece, Rect)>,
    lines: Vec<Rect>,
}

type SizedRow = Vec<(Piece, Size)>;

impl Default for Joint {
    fn default() -> Joint {
        Joint::of(Piece::default())
    }
}

impl Joint {
    pub fn of(piece: Piece) -> Joint {
        Joint {
            rows: vec![vec![piece]],
            last: Arrangement::default(),
            gap: FIRST_GAP,
            is_even: false,
        }
    }

    pub fn holding(&self, piece: Piece) -> Joint {
        Joint { rows: vec![vec![piece]], last: self.arrangement(), ..*self }
    }

    pub fn pieces(&self) -> Vec<Piece> {
        self.rows.concat()
    }

    pub fn is_alone(&self) -> bool {
        self.rows.iter().map(Vec::len).sum::<usize>() == 1
    }

    pub fn gap(&self) -> i32 {
        self.gap
    }

    pub fn is_even(&self) -> bool {
        self.is_even
    }

    pub fn arrangement(&self) -> Arrangement {
        match self.rows.as_slice() {
            [only] if only.len() == 1 => self.last,
            [only] if self.last == Arrangement::Grid && only.len() <= PER_ROW_OF_A_GRID => Arrangement::Grid,
            [_] => Arrangement::Row,
            rows if rows.iter().all(|row| row.len() == 1) => Arrangement::Column,
            _ => Arrangement::Grid,
        }
    }

    pub fn arranged(&self, arrangement: Arrangement) -> Joint {
        let pieces = self.pieces();
        let per_row = [pieces.len(), 1, PER_ROW_OF_A_GRID][arrangement as usize].max(1);

        Joint {
            rows: pieces.chunks(per_row).map(<[Piece]>::to_vec).collect(),
            last: arrangement,
            ..*self
        }
    }

    pub fn spaced(&self, gap: i32) -> Joint {
        Joint { gap: gap.clamp(*GAPS.start(), *GAPS.end()), ..self.clone() }
    }

    pub fn evened(&self, is_even: bool) -> Joint {
        Joint { is_even, ..self.clone() }
    }

    pub fn reset(&self) -> Joint {
        if (self.arrangement(), self.gap, self.is_even) == (Arrangement::default(), FIRST_GAP, false) {
            return self.clone();
        }

        self.arranged(Arrangement::default()).spaced(FIRST_GAP).evened(false)
    }

    pub fn with(&self, piece: Piece) -> Joint {
        let arrangement = self.arrangement();
        let mut rows = self.rows.clone();
        let room = [usize::MAX, 0, PER_ROW_OF_A_GRID][arrangement as usize];

        match rows.last_mut().filter(|row| row.len() < room) {
            Some(row) => row.push(piece),
            None => rows.push(vec![piece]),
        }

        Joint { rows, last: arrangement, ..*self }
    }

    pub fn without(&self, piece: Piece) -> Joint {
        let kept = |row: &Vec<Piece>| row.iter().copied().filter(|one| *one != piece).collect();
        let rows = self.rows.iter().map(kept).filter(|row: &Vec<Piece>| !row.is_empty()).collect();

        Joint { rows, last: self.arrangement(), ..*self }
    }

    pub fn moved(&self, piece: Piece, landing: Landing) -> Joint {
        let mut moved = self.without(piece);
        let at = moved.rows.iter().position(|row| row.contains(&landing.over));

        let Some(at) = at.filter(|_| landing.over != piece) else {
            return self.clone();
        };

        let place = moved.rows[at].iter().position(|one| *one == landing.over).unwrap_or_default();

        match landing.beside {
            Beside::Left => moved.rows[at].insert(place, piece),
            Beside::Right => moved.rows[at].insert(place + 1, piece),
            Beside::Above => moved.rows.insert(at, vec![piece]),
            Beside::Below => moved.rows.insert(at + 1, vec![piece]),
        }

        moved
    }

    pub fn cut_into(&self, spots: &[Rect]) -> Joint {
        let mut spots = spots.iter();

        let settled = |row: &Vec<Piece>| {
            let kept = row.iter().zip(spots.by_ref().take(row.len())).filter(|(_, spot)| !spot.is_empty());

            kept.map(|(piece, spot)| Piece { from: *spot, ..*piece }).collect()
        };

        let rows: Vec<Vec<Piece>> = self.rows.iter().map(settled).collect();

        Joint {
            rows: rows.into_iter().filter(|row| !row.is_empty()).collect(),
            is_even: false,
            ..*self
        }
    }

    pub fn with_each(&self, change: impl Fn(Piece) -> Piece) -> Joint {
        let changed = |row: &Vec<Piece>| row.iter().copied().map(&change).collect();

        Joint { rows: self.rows.iter().map(changed).collect(), ..*self }
    }

    pub fn laid(&self) -> Laid {
        let rows = self.sized_rows();
        let width = rows.iter().map(|row| self.width_of(row)).max().unwrap_or_default();
        let (mut spots, mut lines, mut top) = (Vec::new(), Vec::new(), 0);

        for row in rows {
            let height = row.iter().map(|(_, size)| size.height).max().unwrap_or_default();
            let mut left = (width - self.width_of(&row)) / 2;
            lines.push(Rect::sized(Point { x: left, y: top }, Size { width: self.width_of(&row), height }));

            for (piece, size) in row {
                let corner = Point { x: left, y: top + (height - size.height) / 2 };
                spots.push((piece, Rect::sized(corner, size)));
                left += size.width + self.gap;
            }

            top += height + self.gap;
        }

        Laid { size: Size { width, height: top - self.gap }, spots, lines }
    }

    fn width_of(&self, row: &[(Piece, Size)]) -> i32 {
        row.iter().map(|(_, size)| size.width).sum::<i32>() + self.gaps_in(row.len())
    }

    fn gaps_in(&self, pieces: usize) -> i32 {
        self.gap * (pieces as i32 - 1)
    }

    fn sized_rows(&self) -> Vec<SizedRow> {
        if self.is_even && !self.is_alone() {
            return self.even_rows();
        }

        let own_size = |piece: &Piece| (*piece, piece.from.size());

        self.rows.iter().map(|row| row.iter().map(own_size).collect()).collect()
    }

    fn even_rows(&self) -> Vec<SizedRow> {
        let level = |row: &Vec<Piece>| {
            let height = row.iter().map(|piece| piece.from.height()).min().unwrap_or_default();

            (f64::from(height), row.iter().map(|piece| width_at(piece, f64::from(height))).sum::<f64>())
        };

        let levels: Vec<(f64, f64)> = self.rows.iter().map(level).collect();
        let whole = |(row, (_, width)): (&Vec<Piece>, &(f64, f64))| width + f64::from(self.gaps_in(row.len()));
        let narrowest = self.rows.iter().zip(&levels).map(whole).fold(f64::INFINITY, f64::min).round();

        let fitted = |(row, (height, width)): (&Vec<Piece>, &(f64, f64))| {
            let room = narrowest - f64::from(self.gaps_in(row.len()));

            fitted_row(row, height * (room / width).clamp(SMALLEST_SHARE, 1.0), room as i32)
        };

        self.rows.iter().zip(&levels).map(fitted).collect()
    }

    pub fn landing_at(&self, piece: Piece, at: Point) -> Option<Landing> {
        let laid = self.laid();
        let others = laid.spots.iter().filter(|(one, _)| *one != piece);
        let (over, spot) = *others.min_by_key(|(_, spot)| distance(*spot, at))?;
        let beside = side_of(spot, at);
        let landing = Landing { over, beside, line: self.line_of(&laid, spot, beside) };

        (self.moved(piece, landing).rows != self.rows).then_some(landing)
    }

    fn line_of(&self, laid: &Laid, spot: Rect, beside: Beside) -> Rect {
        let line = laid.lines.iter().copied().find(|line| line.contains(spot.center())).unwrap_or(spot);
        let half = self.gap / 2;
        let (left, right) = ((spot.left - half).max(0), (spot.right + half).min(laid.size.width));
        let (above, below) = ((line.top - half).max(0), (line.bottom + half).min(laid.size.height));

        match beside {
            Beside::Left => Rect { left, right: left, ..spot },
            Beside::Right => Rect { left: right, right, ..spot },
            Beside::Above => Rect { top: above, bottom: above, ..line },
            Beside::Below => Rect { top: below, bottom: below, ..line },
        }
    }

    pub fn written(&self) -> String {
        let row = |pieces: &[(Piece, Rect)]| {
            let numbers = pieces.iter().flat_map(|(_, spot)| [spot.left, spot.top, spot.width(), spot.height()]);

            numbers.map(|number| number.to_string()).collect::<Vec<_>>().join(BETWEEN_NUMBERS)
        };

        let spots = self.laid().spots;
        let mut rest = spots.as_slice();
        let mut parts = vec![self.gap.to_string()];

        for count in self.rows.iter().map(Vec::len) {
            let (first, others) = rest.split_at(count);
            parts.push(row(first));
            rest = others;
        }

        parts.join(BETWEEN_ROWS)
    }

    pub fn read(text: &str) -> Option<Joint> {
        let mut parts = text.split(BETWEEN_ROWS);
        let gap = parts.next()?.parse().ok().filter(|gap| GAPS.contains(gap))?;
        let rows: Vec<Vec<Piece>> = parts.map(read_row).collect::<Option<_>>()?;

        (!rows.is_empty()).then_some(Joint { rows, last: Arrangement::Row, gap, is_even: false })
    }
}

impl Laid {
    pub fn piece_at(&self, at: Point) -> Option<(Piece, Rect)> {
        self.spots.iter().copied().find(|(_, spot)| spot.contains(at))
    }

    pub fn nearest(&self, at: Point) -> Option<(Piece, Rect)> {
        self.spots.iter().copied().min_by_key(|(_, spot)| distance(*spot, at))
    }

    pub fn spot_of(&self, piece: Piece) -> Option<Rect> {
        self.spots.iter().find(|(one, _)| *one == piece).map(|(_, spot)| *spot)
    }
}

fn read_row(text: &str) -> Option<Vec<Piece>> {
    let numbers: Vec<i32> = text.split(BETWEEN_NUMBERS).map(|number| number.parse().ok()).collect::<Option<_>>()?;
    let (parts, rest) = numbers.as_chunks::<NUMBERS_OF_A_PIECE>();

    let piece = |part: &[i32; NUMBERS_OF_A_PIECE]| {
        let [x, y, width, height] = *part;
        let from = Rect::sized(Point { x, y }, Size { width, height });

        (part.iter().all(|number| *number >= 0) && !from.is_empty()).then_some(Piece { from, ..Piece::default() })
    };

    parts.iter().map(piece).collect::<Option<Vec<_>>>().filter(|_| rest.is_empty())
}

fn width_at(piece: &Piece, height: f64) -> f64 {
    f64::from(piece.from.width()) * height / f64::from(piece.from.height().max(1))
}

fn fitted_row(row: &[Piece], height: f64, room: i32) -> SizedRow {
    let mut left = room;
    let mut sizes = Vec::new();

    for (index, piece) in row.iter().enumerate() {
        let is_the_last = index + 1 == row.len();
        let width = [width_at(piece, height).round() as i32, left][usize::from(is_the_last)].max(1);
        sizes.push((*piece, Size { width, height: (height.round() as i32).max(1) }));
        left -= width;
    }

    sizes
}

fn distance(spot: Rect, at: Point) -> i64 {
    let across = i64::from((spot.left - at.x).max(at.x - spot.right).max(0));
    let down = i64::from((spot.top - at.y).max(at.y - spot.bottom).max(0));

    across * across + down * down
}

fn side_of(spot: Rect, at: Point) -> Beside {
    let share = |place: i32, start: i32, length: i32| f64::from(place - start) / f64::from(length.max(1)) - 0.5;
    let (across, down) = (share(at.x, spot.left, spot.width()), share(at.y, spot.top, spot.height()));

    match (across.abs() >= down.abs(), across < 0.0, down < 0.0) {
        (true, true, _) => Beside::Left,
        (true, false, _) => Beside::Right,
        (false, _, true) => Beside::Above,
        (false, _, false) => Beside::Below,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(source: usize, width: i32, height: i32) -> Piece {
        Piece {
            source,
            tile: source,
            from: Rect::sized(Point::default(), Size { width, height }),
        }
    }

    fn spots(joint: &Joint) -> Vec<(i32, i32, i32, i32)> {
        joint.laid().spots.iter().map(|(_, spot)| (spot.left, spot.top, spot.right, spot.bottom)).collect()
    }

    fn sources(joint: &Joint) -> Vec<Vec<usize>> {
        joint.rows.iter().map(|row| row.iter().map(|piece| piece.source).collect()).collect()
    }

    #[test]
    fn captures_stand_side_by_side_in_the_middle_of_the_tallest_one() {
        let joint = Joint::of(piece(0, 300, 200)).with(piece(1, 100, 100));

        assert_eq!(joint.laid().size, Size { width: 416, height: 200 });
        assert_eq!(spots(&joint), [(0, 0, 300, 200), (316, 50, 416, 150)]);
    }

    #[test]
    fn a_column_and_a_grid_put_the_same_captures_one_under_another() {
        let joint = Joint::of(piece(0, 300, 200)).with(piece(1, 100, 100)).with(piece(2, 300, 50));

        assert_eq!(sources(&joint.arranged(Arrangement::Column)), [[0], [1], [2]]);
        assert_eq!(sources(&joint.arranged(Arrangement::Grid)), [vec![0, 1], vec![2]]);
        assert_eq!(joint.arranged(Arrangement::Grid).arrangement(), Arrangement::Grid);
        assert_eq!(joint.arranged(Arrangement::Column).laid().size, Size { width: 300, height: 382 });
    }

    #[test]
    fn a_reset_keeps_the_captures_in_their_order_and_changes_nothing_the_second_time() {
        let grid = Joint::of(piece(2, 300, 200)).arranged(Arrangement::Grid).with(piece(0, 100, 100));
        let reset = grid.with(piece(1, 50, 50)).spaced(40).evened(true).reset();
        let row_left_by_a_grid = Joint { last: Arrangement::Grid, ..reset.clone() };

        assert_eq!(sources(&reset), [[2, 0, 1]]);
        assert_eq!((reset.arrangement(), reset.gap(), reset.is_even()), (Arrangement::Row, FIRST_GAP, false));
        assert_eq!(row_left_by_a_grid.reset(), row_left_by_a_grid);
    }

    #[test]
    fn a_new_capture_goes_where_the_arrangement_says() {
        let grid = Joint::of(piece(0, 10, 10)).arranged(Arrangement::Grid).with(piece(1, 10, 10));
        let column = Joint::of(piece(0, 10, 10)).arranged(Arrangement::Column).with(piece(1, 10, 10));

        assert_eq!(sources(&grid.with(piece(2, 10, 10))), [vec![0, 1], vec![2]]);
        assert_eq!(sources(&column.with(piece(2, 10, 10))), [[0], [1], [2]]);
    }

    #[test]
    fn the_last_arrangement_is_remembered_while_only_one_capture_is_left() {
        let joint = Joint::of(piece(0, 10, 10)).arranged(Arrangement::Column).with(piece(1, 10, 10));
        let left = joint.without(piece(0, 10, 10));

        assert!(left.is_alone());
        assert_eq!(left.arrangement(), Arrangement::Column);
        assert_eq!(sources(&left.with(piece(2, 10, 10))), [[1], [2]]);
    }

    #[test]
    fn even_captures_only_shrink_and_end_at_the_same_edges() {
        let row = Joint::of(piece(0, 300, 200)).with(piece(1, 333, 100)).evened(true);
        let grid = row.arranged(Arrangement::Column).evened(true).with(piece(2, 100, 77));
        let sizes: Vec<Size> = row.laid().spots.iter().map(|(_, spot)| spot.size()).collect();

        assert_eq!(sizes, [Size { width: 150, height: 100 }, Size { width: 333, height: 100 }]);
        assert!(spots(&grid).iter().all(|spot| (spot.0, spot.2) == (0, 100)));
        assert_eq!(Joint::of(piece(0, 300, 200)).evened(true).laid().size, Size { width: 300, height: 200 });
    }

    #[test]
    fn a_capture_dragged_over_a_side_of_another_lands_there() {
        let row = Joint::of(piece(0, 100, 100)).with(piece(1, 100, 100)).with(piece(2, 100, 100));
        let first = piece(0, 100, 100);
        let after_the_last = row.landing_at(first, Point { x: 330, y: 50 }).unwrap();
        let under_the_last = row.landing_at(first, Point { x: 285, y: 98 }).unwrap();

        assert_eq!(after_the_last.line, Rect { left: 332, top: 0, right: 332, bottom: 100 });
        assert_eq!(sources(&row.moved(first, after_the_last)), [[1, 2, 0]]);
        assert_eq!(under_the_last.line, Rect { left: 0, top: 100, right: 332, bottom: 100 });
        assert_eq!(sources(&row.moved(first, under_the_last)), [vec![1, 2], vec![0]]);
    }

    #[test]
    fn a_place_that_changes_nothing_is_no_landing() {
        let row = Joint::of(piece(0, 100, 100)).with(piece(1, 100, 100));

        assert_eq!(row.landing_at(piece(0, 100, 100), Point { x: 130, y: 50 }), None);
        assert_eq!(Joint::of(piece(0, 100, 100)).landing_at(piece(0, 100, 100), Point { x: 5, y: 5 }), None);
    }

    #[test]
    fn what_is_written_comes_back_laid_the_same_over_the_joined_picture() {
        let joint = Joint::of(piece(0, 300, 200))
            .with(piece(1, 333, 100))
            .arranged(Arrangement::Grid)
            .with(piece(2, 90, 41))
            .evened(true)
            .spaced(9);
        let read = Joint::read(&joint.written()).unwrap();

        assert_eq!(spots(&read), spots(&joint));
        assert!(read.laid().spots.iter().all(|(piece, spot)| piece.from == *spot));
        assert_eq!(read.laid().size, joint.laid().size);
        assert_eq!(["", "16", "16;1,2", "16;0,0,0,5", "900;0,0,5,5"].map(Joint::read), [const { None }; 5]);
    }
}
