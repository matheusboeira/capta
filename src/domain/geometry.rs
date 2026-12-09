const BASE_DPI: i32 = 96;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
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

    pub fn union(self, other: Rect) -> Rect {
        Rect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    dpi: i32,
}

impl Scale {
    pub fn from_dpi(dpi: i32) -> Scale {
        Scale { dpi }
    }

    pub fn px(self, logical: i32) -> i32 {
        logical * self.dpi / BASE_DPI
    }

    pub fn exact_px(self, logical: f32) -> f32 {
        logical * self.dpi as f32 / BASE_DPI as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const AREA: Rect = Rect { left: 100, top: 100, right: 300, bottom: 200 };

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
    fn logical_pixels_scale_with_the_dpi() {
        assert_eq!(Scale::from_dpi(144).px(6), 9);
        assert_eq!(Scale::from_dpi(96).px(6), 6);
    }
}
