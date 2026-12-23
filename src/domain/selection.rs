use super::{
    exact_size::covering,
    geometry::{Point, Rect, Size},
    input::Cursor,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    pub horizontal: Option<Side>,
    pub vertical: Option<Side>,
}

impl Handle {
    pub const BODY: Handle = Handle { horizontal: None, vertical: None };

    pub fn is_corner(self) -> bool {
        self.horizontal.is_some() && self.vertical.is_some()
    }

    pub fn point_on(self, area: Rect) -> Point {
        let middle = area.center();
        let place = |side: Option<Side>, [start, middle, end]: [i32; 3]| match side {
            Some(Side::Start) => start,
            Some(Side::End) => end,
            None => middle,
        };

        Point {
            x: place(self.horizontal, [area.left, middle.x, area.right]),
            y: place(self.vertical, [area.top, middle.y, area.bottom]),
        }
    }

    pub fn cursor(self) -> Cursor {
        match (self.horizontal, self.vertical) {
            (None, None) => Cursor::Move,
            (Some(_), None) => Cursor::ResizeHorizontal,
            (None, Some(_)) => Cursor::ResizeVertical,
            (Some(horizontal), Some(vertical)) if horizontal == vertical => Cursor::ResizeDiagonal,
            (Some(_), Some(_)) => Cursor::ResizeAntiDiagonal,
        }
    }
}

pub fn handle_at(selection: Rect, at: Point, reach: i32) -> Option<Handle> {
    let outer = selection.inflated(reach);
    let is_around = at.x >= outer.left && at.x <= outer.right && at.y >= outer.top && at.y <= outer.bottom;

    is_around.then(|| Handle {
        horizontal: nearest_side(selection.left, selection.right, at.x, reach),
        vertical: nearest_side(selection.top, selection.bottom, at.y, reach),
    })
}

fn nearest_side(start: i32, end: i32, at: i32, reach: i32) -> Option<Side> {
    let to_start = (at - start).abs();
    let to_end = (at - end).abs();

    match (to_start.min(to_end) <= reach, to_start < to_end) {
        (false, _) => None,
        (true, true) => Some(Side::Start),
        (true, false) => Some(Side::End),
    }
}

pub fn handle_squares(selection: Rect, size: i32) -> Vec<Rect> {
    handle_points(selection).into_iter().map(|center| square_around(center, size)).collect()
}

pub fn handle_points(selection: Rect) -> Vec<Point> {
    let middle = Point {
        x: (selection.left + selection.right) / 2,
        y: (selection.top + selection.bottom) / 2,
    };

    let columns = [selection.left, middle.x, selection.right];
    let rows = [selection.top, middle.y, selection.bottom];
    let centers = columns.into_iter().flat_map(|x| rows.into_iter().map(move |y| Point { x, y }));

    centers.filter(|center| *center != middle).collect()
}

pub fn square_around(center: Point, size: i32) -> Rect {
    Rect::sized(Point { x: center.x - size / 2, y: center.y - size / 2 }, Size { width: size, height: size })
}

pub trait Selecting {
    fn handle_at(&self, selection: Rect, at: Point, reach: i32) -> Option<Handle>;
    fn drag_from(&self, selection: Option<Rect>, at: Point, reach: i32) -> Option<Drag>;
    fn kept(&self, current: Option<Rect>, wanted: Option<Rect>) -> Option<Rect>;
    fn handles(&self, selection: Rect) -> Option<Rect>;
}

pub struct Adjustable;

pub struct Croppable;

impl Selecting for Adjustable {
    fn handle_at(&self, selection: Rect, at: Point, reach: i32) -> Option<Handle> {
        handle_at(selection, at, reach)
    }

    fn drag_from(&self, selection: Option<Rect>, at: Point, reach: i32) -> Option<Drag> {
        Some(Drag::begin(selection, at, reach))
    }

    fn kept(&self, _current: Option<Rect>, wanted: Option<Rect>) -> Option<Rect> {
        wanted
    }

    fn handles(&self, selection: Rect) -> Option<Rect> {
        Some(selection)
    }
}

impl Selecting for Croppable {
    fn handle_at(&self, selection: Rect, at: Point, reach: i32) -> Option<Handle> {
        handle_at(selection, at, reach)
    }

    fn drag_from(&self, selection: Option<Rect>, at: Point, reach: i32) -> Option<Drag> {
        let area = selection.filter(|area| handle_at(*area, at, reach).is_some())?;

        Some(Drag::begin(Some(area), at, reach))
    }

    fn kept(&self, current: Option<Rect>, wanted: Option<Rect>) -> Option<Rect> {
        wanted.or(current)
    }

    fn handles(&self, selection: Rect) -> Option<Rect> {
        Some(selection)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Draw { anchor: Point },
    Move { grab: Point, start: Rect },
    Resize { handle: Handle, start: Rect },
}

impl Drag {
    pub fn is_sizing(self) -> bool {
        !matches!(self, Drag::Move { .. })
    }

    pub fn grabbed_at(self) -> Option<Point> {
        match self {
            Drag::Move { grab, .. } => Some(grab),
            Drag::Draw { .. } | Drag::Resize { .. } => None,
        }
    }

    pub fn begin(selection: Option<Rect>, at: Point, reach: i32) -> Drag {
        let target = selection.and_then(|area| Some((area, handle_at(area, at, reach)?)));

        match target {
            None => Drag::Draw { anchor: at },
            Some((start, Handle::BODY)) => Drag::Move { grab: at, start },
            Some((start, handle)) => Drag::Resize { handle, start },
        }
    }

    pub fn cursor(self) -> Cursor {
        match self {
            Drag::Draw { .. } => Cursor::Crosshair,
            Drag::Move { .. } => Cursor::Move,
            Drag::Resize { handle, .. } => handle.cursor(),
        }
    }

    pub fn selection(self, to: Point, bounds: Rect) -> Rect {
        let to = to.clamped(bounds);

        match self {
            Drag::Draw { anchor } => Rect::spanning(anchor.clamped(bounds), to),
            Drag::Move { grab, start } => {
                start.translated(Point { x: to.x - grab.x, y: to.y - grab.y }).moved_inside(bounds)
            }
            Drag::Resize { handle, start } => resized(start, handle, to),
        }
    }

    pub fn proportional(self, to: Point, bounds: Rect) -> Rect {
        match self {
            Drag::Resize { handle, start } if !start.is_empty() => {
                let to = to.clamped(bounds);
                let kept = proportionally_resized(start, handle, to);

                kept.intersection(bounds).unwrap_or_else(|| resized(start, handle, to))
            }
            _ => self.selection(to, bounds),
        }
    }

    pub fn in_ratio(self, sides: Size, to: Point, bounds: Rect) -> Rect {
        let to = to.clamped(bounds);

        match self {
            Drag::Draw { anchor } => ratio_box(anchor.clamped(bounds), to, sides, bounds),
            Drag::Resize { handle, start } => {
                let anchor = fixed_corner(start, handle);
                let reached = Point {
                    x: handle.horizontal.map_or(anchor.x, |_| to.x),
                    y: handle.vertical.map_or(anchor.y, |_| to.y),
                };

                ratio_box(anchor, reached, sides, bounds)
            }
            Drag::Move { .. } => self.selection(to, bounds),
        }
    }
}

fn fixed_corner(start: Rect, handle: Handle) -> Point {
    let fixed = |side: Option<Side>, first: i32, last: i32| match side {
        Some(Side::Start) => last,
        Some(Side::End) | None => first,
    };

    Point {
        x: fixed(handle.horizontal, start.left, start.right),
        y: fixed(handle.vertical, start.top, start.bottom),
    }
}

fn ratio_box(anchor: Point, to: Point, sides: Size, bounds: Rect) -> Rect {
    let toward = |delta: i32| if delta < 0 { -1 } else { 1 };
    let (across, down) = (toward(to.x - anchor.x), toward(to.y - anchor.y));
    let room = Size {
        width: [anchor.x - bounds.left, bounds.right - anchor.x][usize::from(across > 0)],
        height: [anchor.y - bounds.top, bounds.bottom - anchor.y][usize::from(down > 0)],
    };
    let wanted = Size {
        width: (to.x - anchor.x).abs(),
        height: (to.y - anchor.y).abs(),
    };
    let size = covering(wanted, sides, room);

    Rect::spanning(
        anchor,
        Point {
            x: anchor.x + across * size.width,
            y: anchor.y + down * size.height,
        },
    )
}

fn resized(start: Rect, handle: Handle, to: Point) -> Rect {
    let (left, right) = moved_span(start.left, start.right, handle.horizontal, to.x);
    let (top, bottom) = moved_span(start.top, start.bottom, handle.vertical, to.y);

    Rect::spanning(Point { x: left, y: top }, Point { x: right, y: bottom })
}

fn proportionally_resized(start: Rect, handle: Handle, to: Point) -> Rect {
    let free = resized(start, handle, to);
    let ratio = |length: i32, original: i32| length as f32 / original as f32;

    let scale = match (handle.horizontal, handle.vertical) {
        (Some(_), None) => ratio(free.width(), start.width()),
        (None, Some(_)) => ratio(free.height(), start.height()),
        _ => ratio(free.width(), start.width()).max(ratio(free.height(), start.height())),
    };

    let scaled = |length: i32| (length as f32 * scale).round() as i32;
    let (left, right) = proportional_span(start.left, start.right, handle.horizontal, to.x, scaled(start.width()));
    let (top, bottom) = proportional_span(start.top, start.bottom, handle.vertical, to.y, scaled(start.height()));

    Rect { left, top, right, bottom }
}

fn proportional_span(start: i32, end: i32, side: Option<Side>, to: i32, length: i32) -> (i32, i32) {
    let (anchor, away) = match side {
        None => return centered((start + end) / 2, length),
        Some(Side::Start) => (end, -1),
        Some(Side::End) => (start, 1),
    };

    let direction = match (to - anchor).signum() {
        0 => away,
        sign => sign,
    };

    let far = anchor + direction * length;

    (anchor.min(far), anchor.max(far))
}

fn centered(middle: i32, length: i32) -> (i32, i32) {
    let first = middle - length / 2;

    (first, first + length)
}

fn moved_span(start: i32, end: i32, side: Option<Side>, to: i32) -> (i32, i32) {
    match side {
        None => (start, end),
        Some(Side::Start) => (to, end),
        Some(Side::End) => (start, to),
    }
}

pub fn label_origin(selection: Rect, label: Size, gap: i32, bounds: Rect) -> Point {
    let above = selection.top - gap - label.height;
    let y = if above >= bounds.top { above } else { selection.top + gap };
    let x = selection.left.min(bounds.right - label.width).max(bounds.left);

    Point { x, y }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const AREA: Rect = Rect { left: 100, top: 100, right: 300, bottom: 200 };
    const REACH: i32 = 4;
    const LABEL: Size = Size { width: 80, height: 20 };

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn a_croppable_selection_resizes_from_its_edges_moves_from_inside_and_never_lets_go_of_its_area() {
        let edge = point(AREA.right, AREA.top);
        let corner = Handle { horizontal: Some(Side::End), vertical: Some(Side::Start) };
        let smaller = Rect { right: 250, ..AREA };

        assert_eq!(Croppable.drag_from(Some(AREA), edge, REACH), Some(Drag::Resize { handle: corner, start: AREA }));
        assert_eq!(
            Croppable.drag_from(Some(AREA), point(200, 150), REACH),
            Some(Drag::Move { grab: point(200, 150), start: AREA })
        );
        assert_eq!(Croppable.drag_from(Some(AREA), point(500, 500), REACH), None);
        assert_eq!(
            (Croppable.kept(Some(AREA), None), Croppable.kept(Some(AREA), Some(smaller))),
            (Some(AREA), Some(smaller))
        );
        assert_eq!(Croppable.handles(AREA), Some(AREA));
    }

    #[test]
    fn an_adjustable_selection_resizes_from_its_edges_and_takes_any_new_area() {
        let edge = point(AREA.right, AREA.top);
        let corner = Handle { horizontal: Some(Side::End), vertical: Some(Side::Start) };

        assert_eq!(Adjustable.handle_at(AREA, edge, REACH), Some(corner));
        assert_eq!(Adjustable.drag_from(Some(AREA), edge, REACH), Some(Drag::Resize { handle: corner, start: AREA }));
        assert_eq!(Adjustable.kept(Some(AREA), None), None);
        assert_eq!(Adjustable.handles(AREA), Some(AREA));
    }

    #[test]
    fn a_proportional_resize_keeps_the_ratio_from_a_corner_or_an_edge() {
        let corner = Drag::Resize {
            handle: Handle { horizontal: Some(Side::End), vertical: Some(Side::End) },
            start: AREA,
        };
        let edge = Drag::Resize {
            handle: Handle { horizontal: Some(Side::End), vertical: None },
            start: AREA,
        };

        assert_eq!(corner.proportional(point(500, 210), SCREEN), Rect { left: 100, top: 100, right: 500, bottom: 300 });
        assert_eq!(corner.proportional(point(0, 50), SCREEN), Rect { left: 0, top: 50, right: 100, bottom: 100 });
        assert_eq!(edge.proportional(point(500, 0), SCREEN), Rect { left: 100, top: 50, right: 500, bottom: 250 });
    }

    #[test]
    fn a_proportional_resize_stays_on_the_screen() {
        let corner = Drag::Resize {
            handle: Handle { horizontal: Some(Side::End), vertical: Some(Side::End) },
            start: AREA,
        };

        assert_eq!(
            corner.proportional(point(300, 2000), SCREEN),
            Rect { left: 100, top: 100, right: 1920, bottom: 1080 }
        );
    }

    #[test]
    fn drawing_backwards_gives_the_same_rect() {
        let drag = Drag::begin(None, point(300, 200), REACH);

        assert_eq!(drag.selection(point(100, 100), SCREEN), AREA);
    }

    #[test]
    fn drawing_stops_at_the_screen_edge() {
        let drag = Drag::begin(None, point(1900, 1000), REACH);

        assert_eq!(
            drag.selection(point(5000, 5000), SCREEN),
            Rect { left: 1900, top: 1000, right: 1920, bottom: 1080 }
        );
    }

    #[test]
    fn grips_are_found_by_edge_and_corner() {
        let at = |x, y| handle_at(AREA, point(x, y), REACH);

        assert_eq!(at(200, 150), Some(Handle::BODY));
        assert_eq!(at(98, 150), Some(Handle { horizontal: Some(Side::Start), vertical: None }));
        assert_eq!(at(302, 203), Some(Handle { horizontal: Some(Side::End), vertical: Some(Side::End) }));
        assert_eq!(at(50, 150), None);
    }

    #[test]
    fn a_click_outside_starts_a_new_selection() {
        assert_eq!(Drag::begin(Some(AREA), point(500, 500), REACH), Drag::Draw { anchor: point(500, 500) });
    }

    #[test]
    fn resizing_past_the_opposite_edge_flips_the_selection() {
        let drag = Drag::begin(Some(AREA), point(300, 150), REACH);

        assert_eq!(drag.selection(point(50, 150), SCREEN), Rect { left: 50, top: 100, right: 100, bottom: 200 });
    }

    #[test]
    fn an_edge_grip_keeps_the_other_axis() {
        let drag = Drag::begin(Some(AREA), point(200, 100), REACH);

        assert_eq!(drag.selection(point(999, 40), SCREEN), Rect { top: 40, ..AREA });
    }

    #[test]
    fn moving_keeps_the_size_and_stays_on_screen() {
        let drag = Drag::begin(Some(AREA), point(200, 150), REACH);

        assert_eq!(drag.selection(point(150, 120), SCREEN), Rect { left: 50, top: 70, right: 250, bottom: 170 });
        assert_eq!(drag.selection(point(0, 0), SCREEN), Rect { left: 0, top: 0, right: 200, bottom: 100 });
    }

    #[test]
    fn each_grip_shows_its_own_cursor() {
        assert_eq!(Drag::begin(None, point(1, 1), REACH).cursor(), Cursor::Crosshair);
        assert_eq!(Drag::begin(Some(AREA), point(200, 150), REACH).cursor(), Cursor::Move);
        assert_eq!(Drag::begin(Some(AREA), point(300, 100), REACH).cursor(), Cursor::ResizeAntiDiagonal);
        assert_eq!(Drag::begin(Some(AREA), point(300, 200), REACH).cursor(), Cursor::ResizeDiagonal);
    }

    #[test]
    fn there_are_eight_handles_centered_on_the_edges() {
        let squares = handle_squares(AREA, 6);

        assert_eq!(squares.len(), 8);
        assert_eq!(squares[0], Rect { left: 97, top: 97, right: 103, bottom: 103 });
        assert!(!squares.contains(&Rect { left: 197, top: 147, right: 203, bottom: 153 }));
    }

    #[test]
    fn the_label_goes_inside_when_there_is_no_room_above() {
        assert_eq!(label_origin(AREA, LABEL, 6, SCREEN), point(100, 74));
        assert_eq!(label_origin(Rect { top: 0, ..AREA }, LABEL, 6, SCREEN), point(100, 6));
        assert_eq!(label_origin(Rect { left: 1900, right: 1920, ..AREA }, LABEL, 6, SCREEN).x, 1840);
    }
    #[test]
    fn a_ratio_keeps_the_drawn_area_in_shape_from_its_anchor_in_any_direction() {
        let wide = Size { width: 16, height: 9 };
        let draw = |from: Point, to: Point| Drag::begin(None, from, REACH).in_ratio(wide, to, SCREEN);

        assert_eq!(draw(point(100, 100), point(420, 110)), Rect { left: 100, top: 100, right: 420, bottom: 280 });
        assert_eq!(draw(point(500, 500), point(180, 490)), Rect { left: 180, top: 320, right: 500, bottom: 500 });
        assert_eq!(
            draw(point(1800, 1000), point(1920, 1080)),
            Rect { left: 1800, top: 1000, right: 1920, bottom: 1068 }
        );
    }

    #[test]
    fn a_ratio_resizes_from_the_opposite_side_or_corner() {
        let wide = Size { width: 16, height: 9 };
        let edge = Drag::begin(Some(AREA), point(300, 150), REACH);
        let corner = Drag::begin(Some(AREA), point(100, 100), REACH);

        assert_eq!(edge.in_ratio(wide, point(420, 150), SCREEN), Rect { left: 100, top: 100, right: 420, bottom: 280 });
        assert_eq!(corner.in_ratio(wide, point(0, 150), SCREEN), Rect { left: 0, top: 31, right: 300, bottom: 200 });
        assert_eq!(
            Drag::begin(Some(AREA), point(200, 150), REACH).in_ratio(wide, point(210, 160), SCREEN),
            Rect { left: 110, top: 110, right: 310, bottom: 210 }
        );
    }
}
