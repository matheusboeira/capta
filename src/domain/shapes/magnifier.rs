use std::f32::consts::FRAC_1_SQRT_2;

use super::notation::{Notation, Words, noted};
use super::{Canvas, Color, Extra, Extras, Measure, Shape, Stroke, Thickening, Tool, span::Span};
use crate::domain::{
    backdrop::Card,
    geometry::{Point, Rect, Scale, Size},
};

pub const ONCE: i32 = 100;
pub const LEAST_ZOOM: i32 = 150;
pub const MOST_ZOOM: i32 = 600;

const FIRST_ZOOM: i32 = 3 * ONCE;
const LEAST_SHOWN_ZOOM: i32 = 120;
const MOST_OF_THE_ROOM: Size = Size { width: 62, height: 64 };
const PERCENT: i32 = 100;
const LEAST_DETAIL: Size = Size { width: 18, height: 13 };
const GLASS_CORNER: i32 = 14;
const DETAIL_CORNER: i32 = 2;
const FROM_THE_EDGE: i32 = 6;
const APART: i32 = 32;
const CLEARANCE: i32 = 11;
const COST_OF_A_COVERED_PIXEL: f32 = 10.0;
const SHADOW_REACH: i32 = 46;
const CORNERS: usize = 4;
const TOWARD_THE_CORNERS: [(i32, i32); CORNERS] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
const SIDES: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
const ANYWHERE: Rect = Rect {
    left: -(1 << 16),
    top: -(1 << 16),
    right: 1 << 16,
    bottom: 1 << 16,
};
const USUAL_DPI: i32 = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub detail: Card,
    pub glass: Card,
    pub scale: Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    pub room: Rect,
    pub scale: Scale,
    pub zoom: i32,
}

#[derive(Clone)]
pub struct Magnifier {
    span: Span,
    corner: Point,
    zoom: i32,
    extras: Extras,
    room: Rect,
    scale: Scale,
}

impl Magnifier {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Magnifier {
            span: Span::read(words)?,
            corner: Point::read(words)?,
            zoom: i32::read(words)?,
            extras: Extras::read(words)?,
            room: Span::read(words)?.area(),
            scale: Scale::read(words)?,
        }))
    }

    pub fn new(at: Point) -> Magnifier {
        Magnifier {
            span: Span::starting_at(at),
            corner: at,
            zoom: FIRST_ZOOM,
            extras: Extras::NONE,
            room: ANYWHERE,
            scale: Scale::from_dpi(USUAL_DPI),
        }
    }

    fn is_round(&self) -> bool {
        self.extras.has(Extra::Round)
    }

    fn marked(&self) -> Rect {
        let area = [self.box_marked(), self.square_marked()][usize::from(self.is_round())];

        area.moved_inside(self.room)
    }

    fn box_marked(&self) -> Rect {
        let Span { from, to } = self.span;
        let far = |from: i32, to: i32, least: i32| {
            let length = (to - from).abs().max(self.scale.px(least));

            [from + length, from - length][usize::from(to < from)]
        };

        Rect::spanning(
            from,
            Point {
                x: far(from.x, to.x, LEAST_DETAIL.width),
                y: far(from.y, to.y, LEAST_DETAIL.height),
            },
        )
    }

    fn square_marked(&self) -> Rect {
        let area = self.span.area();
        let most = self.most_of_the_glass();
        let least_side = self.scale.px(LEAST_DETAIL.width);
        let most_side = most.width.min(most.height) * ONCE / LEAST_ZOOM;
        let side = area.width().max(area.height()).min(most_side).max(least_side);

        resized(area, Size { width: side, height: side })
    }

    fn most_of_the_glass(&self) -> Size {
        Size {
            width: self.room.width() * MOST_OF_THE_ROOM.width / PERCENT,
            height: self.room.height() * MOST_OF_THE_ROOM.height / PERCENT,
        }
    }

    fn shown_zoom(&self) -> i32 {
        let (marked, most) = (self.marked(), self.most_of_the_glass());
        let fitting = (most.width * ONCE / marked.width()).min(most.height * ONCE / marked.height());

        self.zoom.min(fitting).max(LEAST_SHOWN_ZOOM)
    }

    fn glass(&self) -> Rect {
        let (marked, zoom) = (self.marked(), self.shown_zoom());
        let size = Size {
            width: marked.width() * zoom / ONCE,
            height: marked.height() * zoom / ONCE,
        };

        Rect::sized(self.corner, size)
    }

    fn lens(&self) -> Lens {
        let (marked, glass) = (self.marked(), self.glass());
        let corner = self.scale.px(GLASS_CORNER);
        let small = corner * ONCE / self.shown_zoom() + self.scale.px(DETAIL_CORNER);
        let radius = |own: i32, area: Rect| [own, area.width()][usize::from(self.is_round())];

        Lens {
            detail: Card::new(marked, radius(small, marked)),
            glass: Card::new(glass, radius(corner, glass)),
            scale: self.scale,
        }
    }

    fn kept_in_the_room(self) -> Magnifier {
        let inner = self.room.deflated(self.scale.px(FROM_THE_EDGE));

        Magnifier { corner: self.glass().moved_inside(inner).origin(), ..self }
    }

    fn with_the_glass_where_it_was(self, before: Rect) -> Magnifier {
        let corner = resized(before, self.glass().size()).origin();

        Magnifier { corner, ..self }.kept_in_the_room()
    }

    fn placed_beside_the_detail(self) -> Magnifier {
        let (marked, size) = (self.marked(), self.glass().size());
        let (apart, clearance) = (self.scale.px(APART), self.scale.px(CLEARANCE));
        let over = resized(marked, size);
        let away = Point {
            x: (marked.width() + size.width) / 2 + apart,
            y: (marked.height() + size.height) / 2 + apart,
        };

        let places = SIDES.map(|(across, down)| {
            let wanted = over.translated(Point { x: across * away.x, y: down * away.y });
            let kept = Magnifier { corner: wanted.origin(), ..self.clone() }.kept_in_the_room();
            let glass = kept.glass();
            let covered = glass.inflated(clearance).intersection(marked).map_or(0, Rect::pixel_count);
            let moved = ((glass.left - wanted.left) as f32).hypot((glass.top - wanted.top) as f32);

            (moved + covered as f32 * COST_OF_A_COVERED_PIXEL, kept)
        });

        let best = places.into_iter().min_by(|(one, _), (other, _)| one.total_cmp(other));

        best.map_or(self, |(_, kept)| kept)
    }

    fn grips(&self, area: Rect) -> [Point; CORNERS] {
        let share = self.share_of_a_grip();
        let half = |length: i32| length as f32 / 2.0;

        TOWARD_THE_CORNERS.map(|(across, down)| Point {
            x: (area.left as f32 + half(area.width()) * (1.0 + across as f32 * share)).round() as i32,
            y: (area.top as f32 + half(area.height()) * (1.0 + down as f32 * share)).round() as i32,
        })
    }

    fn share_of_a_grip(&self) -> f32 {
        [1.0, FRAC_1_SQRT_2][usize::from(self.is_round())]
    }

    fn with_detail_pulled(&self, grip: usize, at: Point) -> Magnifier {
        let marked = self.marked();
        let center = marked.center();
        let reach = ((at.x - center.x) as f32).hypot((at.y - center.y) as f32).round() as i32;
        let around_the_center = Rect::spanning(center, center).inflated(reach);
        let from_the_other_corner = Span { from: marked.corners()[(grip + 2) % CORNERS], to: at };
        let span = [from_the_other_corner, spanning(around_the_center)][usize::from(self.is_round())];

        Magnifier { span, ..self.clone() }.with_the_glass_where_it_was(self.glass())
    }

    fn with_glass_pulled(&self, grip: usize, at: Point) -> Magnifier {
        let fixed = self.grips(self.glass())[(grip + 2) % CORNERS];
        let toward = TOWARD_THE_CORNERS[grip];
        let zoom = self.zoom_that_reaches(at, fixed, toward).clamp(LEAST_ZOOM, MOST_ZOOM);
        let pulled = Magnifier { zoom, ..self.clone() };
        let corner = pulled.corner_held_by(fixed, toward);

        Magnifier { corner, ..pulled }.kept_in_the_room()
    }

    fn zoom_that_reaches(&self, at: Point, fixed: Point, (across, down): (i32, i32)) -> i32 {
        let marked = self.marked();
        let wider = (across * (at.x - fixed.x)) as f32 / marked.width() as f32;
        let taller = (down * (at.y - fixed.y)) as f32 / marked.height() as f32;

        (wider.max(taller) / self.share_of_a_grip() * ONCE as f32).round() as i32
    }

    fn corner_held_by(&self, fixed: Point, (across, down): (i32, i32)) -> Point {
        let (size, share) = (self.glass().size(), self.share_of_a_grip());
        let start = |fixed: i32, toward: i32, length: i32| {
            fixed + ((toward as f32 * share - 1.0) * length as f32 / 2.0).round() as i32
        };

        Point {
            x: start(fixed.x, across, size.width),
            y: start(fixed.y, down, size.height),
        }
    }
}

impl Shape for Magnifier {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to.clamped(self.room);
        *self = self.clone().placed_beside_the_detail();

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        self.span.squared(to)
    }

    fn staged(&self, stage: Stage) -> Option<Box<dyn Shape>> {
        let Stage { room, scale, zoom } = stage;
        let staged = Magnifier { room, scale, zoom, ..self.clone() };

        Some(Box::new(staged.placed_beside_the_detail()))
    }

    fn bounds(&self) -> Rect {
        self.outlined().inflated(self.scale.px(SHADOW_REACH))
    }

    fn outlined(&self) -> Rect {
        self.marked().union(self.glass())
    }

    fn detail(&self) -> Option<Rect> {
        Some(self.marked())
    }

    fn is_visible(&self) -> bool {
        !self.span.area().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        if self.is_visible() {
            canvas.magnify(&self.lens());
        }
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        let Lens { detail, glass, .. } = self.lens();

        [detail, glass].iter().any(|part| part.gap(at) <= slop as f32)
    }

    fn pulled(&self, grab: Point, to: Point, room: Rect) -> Option<Box<dyn Shape>> {
        let Lens { detail, glass, .. } = self.lens();
        let by = to.translated(grab.opposite());
        let moved = Magnifier { room, ..self.clone() };

        if glass.gap(grab) <= detail.gap(grab) {
            let corner = self.corner.translated(by);
            return Some(Box::new(Magnifier { corner, ..moved }.kept_in_the_room()));
        }

        let span = spanning(self.marked().translated(by).moved_inside(room));

        Some(Box::new(Magnifier { span, ..moved }))
    }

    fn guide(&self) -> Option<Span> {
        None
    }

    fn ends(&self) -> Option<Vec<Point>> {
        Some([self.grips(self.marked()), self.grips(self.glass())].concat())
    }

    fn with_end(&self, end: usize, at: Point) -> Option<Box<dyn Shape>> {
        let pulled = match end.checked_sub(CORNERS) {
            Some(grip) => self.with_glass_pulled(grip, at),
            None => self.with_detail_pulled(end, at),
        };

        Some(Box::new(pulled))
    }

    fn recolored(&self, _color: Color) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn color(&self) -> Option<Color> {
        None
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Magnifier)
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.zoom)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        let zoomed = Magnifier { zoom: by.zoom.stepped(self.zoom, by.steps), ..self.clone() };

        Box::new(zoomed.with_the_glass_where_it_was(self.glass()))
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        let by = to.origin().translated(self.bounds().origin().opposite());

        Box::new(Magnifier {
            span: self.span.translated(by),
            corner: self.corner.translated(by),
            room: self.room.translated(by),
            ..self.clone()
        })
    }

    fn extras(&self) -> Option<Extras> {
        Some(self.extras)
    }

    fn with_extras(&self, extras: Extras) -> Option<Box<dyn Shape>> {
        let changed = Magnifier { extras, ..self.clone() };

        Some(Box::new(changed.with_the_glass_where_it_was(self.glass())))
    }

    fn noted(&self) -> Option<String> {
        noted("magnifier", &[&self.span, &self.corner, &self.zoom, &self.extras, &spanning(self.room), &self.scale])
    }
}

fn resized(area: Rect, size: Size) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - size.width).div_euclid(2),
        y: area.top + (area.height() - size.height).div_euclid(2),
    };

    Rect::sized(corner, size)
}

fn spanning(area: Rect) -> Span {
    let [from, _, to, _] = area.corners();

    Span { from, to }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{
        Sizes,
        tests::{Drawn, drawing_of, no_measure, point},
    };

    const ROOM: Rect = Rect { left: 0, top: 0, right: 700, bottom: 440 };

    fn lens_over(from: Point, to: Point, zoom: i32) -> Box<dyn Shape> {
        let stage = Stage { room: ROOM, scale: Scale::from_dpi(96), zoom };
        let mut lens = Magnifier::new(from).staged(stage).unwrap();
        lens.extend(to);

        lens
    }

    fn round(lens: Box<dyn Shape>) -> Box<dyn Shape> {
        lens.with_extras(Extras::NONE.toggled(Extra::Round)).unwrap()
    }

    fn parts(lens: &dyn Shape) -> [Rect; 2] {
        let drawn = drawing_of(lens);
        let [Drawn::Magnified(lens)] = drawn[..] else {
            panic!("{drawn:?}");
        };

        [lens.detail.area(), lens.glass.area()]
    }

    #[test]
    fn the_glass_shows_the_marked_detail_three_times_larger_beside_it() {
        let [detail, glass] = parts(lens_over(point(100, 100), point(180, 130), 300).as_ref());

        assert_eq!(detail, Rect { left: 100, top: 100, right: 180, bottom: 130 });
        assert_eq!(glass.size(), Size { width: 240, height: 90 });
        assert_eq!((glass.left - detail.right, glass.center().y), (APART, detail.center().y));
    }

    #[test]
    fn the_glass_goes_to_the_side_with_room_and_never_over_the_detail() {
        for x in (0..620).step_by(20) {
            for y in (0..410).step_by(10) {
                let [detail, glass] = parts(lens_over(point(x, y), point(x + 80, y + 30), 300).as_ref());

                assert_eq!(glass.intersection(detail), None, "{x} {y}");
                assert_eq!(glass.intersection(ROOM.deflated(FROM_THE_EDGE)), Some(glass), "{x} {y}");
            }
        }
    }

    #[test]
    fn a_detail_too_large_for_the_zoom_is_shown_smaller_so_the_glass_leaves_room() {
        let [_, glass] = parts(lens_over(point(20, 20), point(270, 100), 400).as_ref());

        assert!(glass.width() <= ROOM.width() * MOST_OF_THE_ROOM.width / PERCENT);
        assert!(glass.width() > 420);
    }

    #[test]
    fn a_tiny_detail_grows_to_the_least_one_away_from_where_the_drag_started() {
        let [detail, _] = parts(lens_over(point(100, 100), point(97, 98), 300).as_ref());

        assert_eq!(detail, Rect { left: 82, top: 87, right: 100, bottom: 100 });
        assert!(drawing_of(lens_over(point(100, 100), point(100, 100), 300).as_ref()).is_empty());
    }

    #[test]
    fn a_round_glass_marks_a_square_around_the_middle_of_the_drag() {
        let lens = round(lens_over(point(100, 100), point(180, 130), 300));
        let [detail, glass] = parts(lens.as_ref());

        assert_eq!(detail, Rect { left: 100, top: 75, right: 180, bottom: 155 });
        assert_eq!(glass.size(), Size { width: 240, height: 240 });
        assert!(!lens.is_hit(detail.origin(), 2) && lens.is_hit(detail.center(), 2));
    }

    #[test]
    fn dragging_moves_only_the_part_under_the_pointer_and_keeps_it_in_the_room() {
        let lens = lens_over(point(100, 100), point(180, 130), 300);
        let [detail, glass] = parts(lens.as_ref());
        let by = point(30, 12);
        let glass_moved = lens.pulled(glass.center(), glass.center().translated(by), ROOM).unwrap();
        let detail_moved = lens.pulled(detail.center(), detail.center().translated(by), ROOM).unwrap();
        let far = lens.pulled(glass.center(), point(5000, 5000), ROOM).unwrap();

        assert_eq!(parts(glass_moved.as_ref()), [detail, glass.translated(by)]);
        assert_eq!(parts(detail_moved.as_ref()), [detail.translated(by), glass]);
        assert_eq!(parts(far.as_ref())[1].corners()[2], point(700 - FROM_THE_EDGE, 440 - FROM_THE_EDGE));
    }

    #[test]
    fn pulling_a_corner_of_the_glass_changes_the_zoom_and_keeps_the_other_corner() {
        let square = lens_over(point(100, 100), point(180, 130), 300);

        for lens in [square.with_extras(Extras::NONE).unwrap(), round(square)] {
            let grips = lens.ends().unwrap();
            let pulled = lens.with_end(6, grips[6].translated(point(-60, -20))).unwrap();
            let [detail, glass] = parts(pulled.as_ref());
            let held = pulled.ends().unwrap()[4];

            assert!((held.x - grips[4].x).abs() <= 1 && (held.y - grips[4].y).abs() <= 1, "{held:?} {:?}", grips[4]);
            assert_eq!(detail, parts(lens.as_ref())[0]);
            assert!(glass.width() < parts(lens.as_ref())[1].width());
        }
    }

    #[test]
    fn pulling_a_corner_of_the_detail_keeps_the_zoom_and_the_middle_of_the_glass() {
        let lens = lens_over(point(100, 200), point(180, 230), 300);
        let before = parts(lens.as_ref())[1];
        let [detail, glass] = parts(lens.with_end(2, point(160, 220)).unwrap().as_ref());

        assert_eq!(detail, Rect { left: 100, top: 200, right: 160, bottom: 220 });
        assert_eq!((glass.size(), glass.center()), (Size { width: 180, height: 60 }, before.center()));
    }

    #[test]
    fn another_zoom_keeps_the_middle_of_the_glass() {
        let lens = lens_over(point(100, 200), point(160, 220), 300);
        let whole = Sizes { step: 1, least: 1, most: 1 };
        let zoom = Sizes { step: ONCE, least: 200, most: 400 };
        let by = Thickening { steps: -1, stroke: whole, text: whole, badge: whole, zoom };
        let smaller = lens.thickened(by, &no_measure);
        let [before, after] = [&lens, &smaller].map(|lens| parts(lens.as_ref())[1]);

        assert_eq!((after.size(), after.center()), (Size { width: 120, height: 40 }, before.center()));
        assert_eq!(smaller.thickness(), Some(200));
    }

    #[test]
    fn its_outline_leaves_the_shadow_out_and_its_bounds_do_not() {
        let lens = lens_over(point(100, 100), point(180, 130), 300);
        let [detail, glass] = parts(lens.as_ref());

        assert_eq!(lens.outlined(), detail.union(glass));
        assert_eq!(lens.bounds(), lens.outlined().inflated(SHADOW_REACH));
        assert_eq!(lens.detail(), Some(detail));
    }
}
