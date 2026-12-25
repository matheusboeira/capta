const BASE_DPI: i32 = 96;
const SMALLEST_SIDE: i32 = 1;
const NATURAL_SIZE: f32 = 1.0;
const JOINED_GROWTH_LIMIT: i64 = 2;

#[derive(Clone, Copy)]
struct Patch {
    area: Rect,
    covered: i64,
}

impl Patch {
    fn joined(self, other: Patch) -> Patch {
        Patch {
            area: self.area.union(other.area),
            covered: self.covered + other.covered,
        }
    }

    fn is_compact(self) -> bool {
        self.area.pixel_count() <= JOINED_GROWTH_LIMIT * self.covered
    }
}

fn joined_with(mut patches: Vec<Patch>, patch: Patch) -> Vec<Patch> {
    let Some(index) = patches.iter().position(|other| other.joined(patch).is_compact()) else {
        patches.push(patch);
        return patches;
    };

    let other = patches.remove(index);

    joined_with(patches, other.joined(patch))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn is_near_segment(self, from: Point, to: Point, distance: i32) -> bool {
        let (point, start, end) = (Vector::from(self), Vector::from(from), Vector::from(to));
        let along = Vector { x: end.x - start.x, y: end.y - start.y };
        let length_squared = along.x * along.x + along.y * along.y;
        let projected = ((point.x - start.x) * along.x + (point.y - start.y) * along.y) / length_squared.max(1.0);
        let fraction = projected.clamp(0.0, 1.0);
        let nearest = Vector {
            x: start.x + along.x * fraction,
            y: start.y + along.y * fraction,
        };

        (point.x - nearest.x).hypot(point.y - nearest.y) <= distance as f32
    }

    pub fn translated(self, by: Point) -> Point {
        Point { x: self.x + by.x, y: self.y + by.y }
    }

    pub fn is_dragged_from(self, start: Point, slop: i32) -> bool {
        (self.x - start.x).abs().max((self.y - start.y).abs()) > slop
    }

    pub fn opposite(self) -> Point {
        Point { x: -self.x, y: -self.y }
    }

    pub fn clamped(self, bounds: Rect) -> Point {
        Point {
            x: self.x.clamp(bounds.left, bounds.right),
            y: self.y.clamp(bounds.top, bounds.bottom),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector {
    pub x: f32,
    pub y: f32,
}

impl Vector {
    pub fn rounded(self) -> Point {
        Point { x: self.x.round() as i32, y: self.y.round() as i32 }
    }
}

impl From<Point> for Vector {
    fn from(point: Point) -> Vector {
        Vector { x: point.x as f32, y: point.y as f32 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub fn part_to_fill(self, bounds: Size) -> Option<Rect> {
        if self.width < bounds.width || self.height < bounds.height {
            return None;
        }

        let width = self.width.min(self.height * bounds.width / bounds.height);
        let height = self.height.min(self.width * bounds.height / bounds.width);

        Some(Rect::sized(Point { x: (self.width - width) / 2, y: 0 }, Size { width, height }))
    }

    pub fn shrunk_to_fit(self, bounds: Size) -> Size {
        let across = bounds.width as f32 / self.width.max(SMALLEST_SIDE) as f32;
        let down = bounds.height as f32 / self.height.max(SMALLEST_SIDE) as f32;
        let ratio = across.min(down).min(NATURAL_SIZE);

        Size {
            width: ((self.width as f32 * ratio).round() as i32).max(SMALLEST_SIDE),
            height: ((self.height as f32 * ratio).round() as i32).max(SMALLEST_SIDE),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn spanning(a: Point, b: Point) -> Rect {
        Rect {
            left: a.x.min(b.x),
            top: a.y.min(b.y),
            right: a.x.max(b.x),
            bottom: a.y.max(b.y),
        }
    }

    pub fn sized(origin: Point, size: Size) -> Rect {
        Rect {
            left: origin.x,
            top: origin.y,
            right: origin.x + size.width,
            bottom: origin.y + size.height,
        }
    }

    pub fn around(points: &[Point]) -> Rect {
        let first = points.first().copied().unwrap_or_default();
        let corners = points.iter().map(|point| Rect::spanning(*point, *point));

        corners.fold(Rect::spanning(first, first), Rect::union)
    }

    pub fn origin(self) -> Point {
        Point { x: self.left, y: self.top }
    }

    pub fn corners(self) -> [Point; 4] {
        [
            Point { x: self.left, y: self.top },
            Point { x: self.right, y: self.top },
            Point { x: self.right, y: self.bottom },
            Point { x: self.left, y: self.bottom },
        ]
    }

    pub fn size(self) -> Size {
        Size { width: self.width(), height: self.height() }
    }

    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    pub fn contains(self, point: Point) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }

    pub fn inflated(self, by: i32) -> Rect {
        Rect {
            left: self.left - by,
            top: self.top - by,
            right: self.right + by,
            bottom: self.bottom + by,
        }
    }

    pub fn center(self) -> Point {
        Point {
            x: (self.left + self.right) / 2,
            y: (self.top + self.bottom) / 2,
        }
    }

    pub fn deflated(self, by: i32) -> Rect {
        let center = self.center();

        Rect {
            left: (self.left + by).min(center.x),
            top: (self.top + by).min(center.y),
            right: (self.right - by).max(center.x),
            bottom: (self.bottom - by).max(center.y),
        }
    }

    pub fn carry(self, point: Point, onto: Rect) -> Point {
        Point {
            x: carry_along(point.x - self.left, self.width(), onto.left, onto.width()),
            y: carry_along(point.y - self.top, self.height(), onto.top, onto.height()),
        }
    }

    pub fn blocks(self, side: i32, within: Rect) -> Vec<Rect> {
        let Some(visible) = self.intersection(within) else {
            return Vec::new();
        };

        let columns = (visible.left - self.left) / side..=(visible.right - 1 - self.left) / side;
        let rows = (visible.top - self.top) / side..=(visible.bottom - 1 - self.top) / side;
        let corners = rows.flat_map(|row| columns.clone().map(move |column| (column, row)));
        let blocks = corners.map(|(column, row)| self.block(side, column, row));

        blocks.filter_map(|block| block.intersection(self)).collect()
    }

    fn block(self, side: i32, column: i32, row: i32) -> Rect {
        let corner = Point { x: self.left + column * side, y: self.top + row * side };

        Rect::sized(corner, Size { width: side, height: side })
    }

    pub fn union(self, other: Rect) -> Rect {
        Rect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn joined_when_compact(pieces: &[Rect]) -> Vec<Rect> {
        let patches = pieces.iter().map(|piece| Patch { area: *piece, covered: piece.pixel_count() });

        patches.fold(Vec::new(), joined_with).into_iter().map(|patch| patch.area).collect()
    }

    pub fn pixel_count(self) -> i64 {
        i64::from(self.width()) * i64::from(self.height())
    }

    pub fn intersection(self, other: Rect) -> Option<Rect> {
        let overlap = Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };

        (!overlap.is_empty()).then_some(overlap)
    }

    pub fn around_hole(self, hole: Rect) -> Vec<Rect> {
        let bands = [
            Rect { bottom: hole.top, ..self },
            Rect { top: hole.bottom, ..self },
            Rect { right: hole.left, top: hole.top, bottom: hole.bottom, ..self },
            Rect { left: hole.right, top: hole.top, bottom: hole.bottom, ..self },
        ];

        bands.into_iter().filter(|band| !band.is_empty()).collect()
    }

    pub fn without(self, holes: &[Rect]) -> Vec<Rect> {
        let cut = |piece: Rect, hole: &Rect| {
            piece.intersection(*hole).map_or_else(|| vec![piece], |inside| piece.around_hole(inside))
        };

        holes.iter().fold(vec![self], |pieces, hole| pieces.into_iter().flat_map(|piece| cut(piece, hole)).collect())
    }

    pub fn translated(self, by: Point) -> Rect {
        Rect {
            left: self.left + by.x,
            top: self.top + by.y,
            right: self.right + by.x,
            bottom: self.bottom + by.y,
        }
    }

    pub fn moved_inside(self, bounds: Rect) -> Rect {
        let x = (bounds.left - self.left).max(0) + (bounds.right - self.right).min(0);
        let y = (bounds.top - self.top).max(0) + (bounds.bottom - self.bottom).min(0);

        self.translated(Point { x, y })
    }

    pub fn nudged(self, by: Point, bounds: Rect) -> Rect {
        self.translated(by).moved_inside(bounds)
    }

    pub fn grown(self, by: Point, bounds: Rect) -> Rect {
        Rect {
            right: (self.right + by.x).clamp(self.left + 1, bounds.right),
            bottom: (self.bottom + by.y).clamp(self.top + 1, bounds.bottom),
            ..self
        }
    }
}

fn carry_along(offset: i32, length: i32, onto_start: i32, onto_length: i32) -> i32 {
    let fraction = offset as f32 / length.max(1) as f32;

    onto_start + (fraction * onto_length as f32).round() as i32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    dpi: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub area: Rect,
    pub scale: Scale,
}

impl Scale {
    pub const fn from_dpi(dpi: i32) -> Scale {
        Scale { dpi }
    }

    pub fn dpi(self) -> i32 {
        self.dpi
    }

    pub fn px(self, logical: i32) -> i32 {
        logical * self.dpi / BASE_DPI
    }

    pub fn exact_px(self, logical: f32) -> f32 {
        logical * self.dpi as f32 / BASE_DPI as f32
    }

    pub fn nearest_px(self, logical: f32) -> i32 {
        self.exact_px(logical).round() as i32
    }

    pub fn is_zoomed(self) -> bool {
        self.dpi > BASE_DPI
    }

    pub fn logical_size(self, physical: Size) -> Size {
        let logical = |length: i32| ((length * BASE_DPI + self.dpi / 2) / self.dpi).max(1);

        Size {
            width: logical(physical.width),
            height: logical(physical.height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const AREA: Rect = Rect { left: 100, top: 100, right: 300, bottom: 200 };

    #[test]
    fn a_picture_fills_a_frame_with_its_middle_across_and_its_top_down() {
        let frame = Size { width: 200, height: 100 };
        let part = |width: i32, height: i32| Size { width, height }.part_to_fill(frame);

        assert_eq!(part(800, 400), Some(Rect { left: 0, top: 0, right: 800, bottom: 400 }));
        assert_eq!(part(900, 3200), Some(Rect { left: 0, top: 0, right: 900, bottom: 450 }));
        assert_eq!(part(1000, 100), Some(Rect { left: 400, top: 0, right: 600, bottom: 100 }));
        assert_eq!(part(900, 60), None);
    }

    #[test]
    fn nearby_pieces_are_painted_as_one_and_scattered_ones_apart() {
        let old_loupe = Rect { left: 100, top: 100, right: 250, bottom: 270 };
        let new_loupe = old_loupe.translated(Point { x: 3, y: 2 });
        let bands = [
            Rect { bottom: 102, ..old_loupe },
            Rect { top: 102, right: 253, ..old_loupe },
            Rect { top: 270, bottom: 272, ..new_loupe },
        ];
        let selection_edges =
            [Rect { left: 0, top: 0, right: 1000, bottom: 2 }, Rect { left: 0, top: 798, right: 1000, bottom: 800 }];

        assert_eq!(Rect::joined_when_compact(&bands), [old_loupe.union(new_loupe)]);
        assert_eq!(Rect::joined_when_compact(&selection_edges), selection_edges);
        assert_eq!(Rect::joined_when_compact(&[]), []);
    }

    #[test]
    fn the_bands_of_a_dragged_outline_are_painted_as_one_piece_per_side() {
        let chunks =
            |left: i32| (100..400).step_by(30).map(move |top| Rect { left, top, right: left + 6, bottom: top + 30 });
        let pieces: Vec<Rect> = [100, 102, 600, 602].into_iter().flat_map(chunks).collect();

        assert_eq!(
            Rect::joined_when_compact(&pieces),
            [
                Rect { left: 100, top: 100, right: 108, bottom: 400 },
                Rect { left: 600, top: 100, right: 608, bottom: 400 }
            ]
        );
    }

    #[test]
    fn the_logical_size_undoes_the_screen_zoom() {
        let physical = Size { width: 1500, height: 901 };

        assert_eq!(Scale::from_dpi(144).logical_size(physical), Size { width: 1000, height: 601 });
        assert_eq!(Scale::from_dpi(120).logical_size(Size { width: 1001, height: 1 }), Size { width: 801, height: 1 });
        assert_eq!(Scale::from_dpi(96).logical_size(physical), physical);
        assert!(Scale::from_dpi(120).is_zoomed() && !Scale::from_dpi(96).is_zoomed());
    }

    #[test]
    fn shrinking_to_fit_keeps_the_proportions_and_never_enlarges() {
        let bounds = Size { width: 133, height: 83 };

        assert_eq!(Size { width: 1920, height: 1080 }.shrunk_to_fit(bounds), Size { width: 133, height: 75 });
        assert_eq!(Size { width: 640, height: 480 }.shrunk_to_fit(bounds), Size { width: 111, height: 83 });
        assert_eq!(Size { width: 60, height: 40 }.shrunk_to_fit(bounds), Size { width: 60, height: 40 });
        assert_eq!(Size { width: 4000, height: 2 }.shrunk_to_fit(bounds), Size { width: 133, height: 1 });
    }

    #[test]
    fn cutting_holes_leaves_only_the_parts_outside_all_of_them() {
        let holes = [
            Rect { left: 120, top: 120, right: 180, bottom: 160 },
            Rect { left: 150, top: 140, right: 350, bottom: 180 },
        ];

        let pieces = AREA.without(&holes);
        let covered = |at: Point| pieces.iter().filter(|piece| piece.contains(at)).count();
        let points = (AREA.top..AREA.bottom).flat_map(|y| (AREA.left..AREA.right).map(move |x| Point { x, y }));

        for at in points {
            let is_in_a_hole = holes.iter().any(|hole| hole.contains(at));
            assert_eq!(covered(at), usize::from(!is_in_a_hole), "{at:?}");
        }

        assert_eq!(AREA.without(&[]), vec![AREA]);
    }

    #[test]
    fn rectangles_that_do_not_overlap_have_no_intersection() {
        let apart = Rect { left: 400, top: 100, right: 500, bottom: 200 };

        assert_eq!(AREA.intersection(apart), None);
        assert_eq!(AREA.intersection(SCREEN), Some(AREA));
    }

    #[test]
    fn the_area_around_a_hole_is_four_bands_without_the_empty_ones() {
        let hole = Rect { left: 100, top: 0, right: 300, bottom: 200 };
        let bands = SCREEN.around_hole(hole);

        assert_eq!(bands.len(), 3);
        assert_eq!(bands[0], Rect { left: 0, top: 200, right: 1920, bottom: 1080 });
        assert_eq!(bands.iter().map(|band| band.width() * band.height()).sum::<i32>(), 1920 * 1080 - 200 * 200);
    }

    #[test]
    fn nudging_stays_on_screen_and_growing_keeps_one_pixel() {
        assert_eq!(AREA.nudged(Point { x: -500, y: 0 }, SCREEN).left, 0);
        assert_eq!(AREA.grown(Point { x: -1000, y: 0 }, SCREEN).width(), 1);
        assert_eq!(AREA.grown(Point { x: 5000, y: 0 }, SCREEN).right, SCREEN.right);
    }

    #[test]
    fn the_box_around_points_holds_all_of_them() {
        let points = [Point { x: 5, y: 9 }, Point { x: -2, y: 3 }, Point { x: 7, y: 4 }];

        assert_eq!(Rect::around(&points), Rect { left: -2, top: 3, right: 7, bottom: 9 });
    }

    #[test]
    fn a_point_is_near_a_segment_within_the_distance_of_its_closest_part() {
        let (from, to) = (Point { x: 0, y: 0 }, Point { x: 100, y: 0 });

        assert!(Point { x: 50, y: 4 }.is_near_segment(from, to, 4));
        assert!(!Point { x: 50, y: 5 }.is_near_segment(from, to, 4));
        assert!(!Point { x: 104, y: 4 }.is_near_segment(from, to, 4));
        assert!(Point { x: 2, y: 2 }.is_near_segment(from, from, 3));
    }

    #[test]
    fn carrying_a_point_keeps_its_place_inside_the_box() {
        let onto = Rect { left: 1000, top: 0, right: 1400, bottom: 50 };

        assert_eq!(AREA.carry(Point { x: 150, y: 150 }, onto), Point { x: 1100, y: 25 });
        assert_eq!(AREA.carry(Point { x: 300, y: 100 }, onto), Point { x: 1400, y: 0 });
    }

    #[test]
    fn deflating_past_the_middle_collapses_to_the_center() {
        assert_eq!(AREA.deflated(10), Rect { left: 110, top: 110, right: 290, bottom: 190 });
        assert_eq!(AREA.deflated(80), Rect { left: 180, top: 150, right: 220, bottom: 150 });
    }

    #[test]
    fn blocks_are_laid_from_the_corner_cut_at_the_edges_and_only_where_visible() {
        let area = Rect { left: 10, top: 10, right: 35, bottom: 20 };
        let all = area.blocks(10, SCREEN);
        let seen = area.blocks(10, Rect { left: 22, top: 0, right: 40, bottom: 40 });

        assert_eq!(all.len(), 3);
        assert_eq!(all[2], Rect { left: 30, top: 10, right: 35, bottom: 20 });
        assert_eq!(seen, all[1..].to_vec());
    }

    #[test]
    fn logical_pixels_scale_with_the_dpi() {
        assert_eq!(Scale::from_dpi(144).px(6), 9);
        assert_eq!(Scale::from_dpi(96).px(6), 6);
    }
}
