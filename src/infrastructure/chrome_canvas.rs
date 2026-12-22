use std::{f32::consts::TAU, slice};

use tiny_skia::{
    FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pattern, PixmapMut, PixmapRef, SpreadMode,
    Stroke, StrokeDash, Transform,
};

use super::{
    frame::Frame,
    icons::{self, Icon},
    renderer::{paint_of, push_rounded},
};
use crate::domain::{
    geometry::{Point, Rect, Size, Vector},
    image::Image,
    shapes::{Color, FULL_OPACITY},
};

pub const CIRCLE: f32 = f32::MAX;

const UNSCALED: f32 = 1.0;
const QUARTER_TURN_BACK: f32 = -90.0;

#[derive(Clone, Copy)]
pub struct Tint {
    pub color: Color,
    pub opacity: u8,
}

impl Tint {
    pub const fn opaque(color: Color) -> Tint {
        Tint { color, opacity: FULL_OPACITY }
    }
}

pub struct ChromeCanvas<'a> {
    frame: &'a mut Frame,
    origin: Point,
}

#[derive(Clone, Copy)]
pub struct Dashes {
    pub width: f32,
    pub length: f32,
}

impl<'a> ChromeCanvas<'a> {
    pub fn new(frame: &'a mut Frame, origin: Point) -> ChromeCanvas<'a> {
        ChromeCanvas { frame, origin }
    }

    pub fn touches(&self, area: Rect) -> bool {
        Rect::sized(self.origin, self.frame.size()).intersection(area).is_some()
    }

    pub fn fill_rounded(&mut self, area: Rect, radius: f32, tint: Tint) {
        let Some(path) = self.rounded(area, radius, 0.0) else {
            return;
        };

        self.fill(&path, tint);
    }

    pub fn outline_dashed(&mut self, area: Rect, radius: f32, tint: Tint, dashes: Dashes) {
        let Some(path) = self.rounded(area, radius, dashes.width / 2.0) else {
            return;
        };

        let stroke = Stroke {
            width: dashes.width,
            dash: StrokeDash::new(vec![dashes.length, dashes.length], 0.0),
            ..Default::default()
        };

        self.stroke(&path, &stroke, tint, Transform::identity());
    }

    pub fn line_dashed(&mut self, from: Point, to: Point, tint: Tint, dashes: Dashes) {
        let [start, end] = [from, to].map(|point| self.local(point));
        let mut builder = PathBuilder::new();
        builder.move_to(start.x, start.y);
        builder.line_to(end.x, end.y);

        let Some(path) = builder.finish() else {
            return;
        };

        let stroke = Stroke {
            width: dashes.width,
            line_cap: LineCap::Round,
            dash: StrokeDash::new(vec![dashes.length, dashes.length], 0.0),
            ..Default::default()
        };

        self.stroke(&path, &stroke, tint, Transform::identity());
    }

    pub fn fill_circle(&mut self, area: Rect, diameter: f32, tint: Tint) {
        let Some(path) = self.circle(area, diameter / 2.0) else {
            return;
        };

        self.fill(&path, tint);
    }

    pub fn outline_circle(&mut self, area: Rect, diameter: f32, tint: Tint, width: f32) {
        let Some(path) = self.circle(area, (diameter - width) / 2.0) else {
            return;
        };

        let stroke = Stroke { width, ..Default::default() };
        self.stroke(&path, &stroke, tint, Transform::identity());
    }

    pub fn outline_arc(&mut self, area: Rect, diameter: f32, share: f32, tint: Tint, width: f32) {
        let radius = (diameter - width) / 2.0;
        let around = TAU * radius;

        let (Some(path), Some(dash)) = (self.circle(area, radius), StrokeDash::new(vec![share * around, around], 0.0))
        else {
            return;
        };

        let center = self.local(area.center());
        let from_the_top = Transform::from_rotate_at(QUARTER_TURN_BACK, center.x, center.y);
        let stroke = Stroke { width, dash: Some(dash), ..Default::default() };
        self.stroke(&path, &stroke, tint, from_the_top);
    }

    pub fn outline_rounded(&mut self, area: Rect, radius: f32, tint: Tint, width: f32) {
        let Some(path) = self.rounded(area, radius, width / 2.0) else {
            return;
        };

        let stroke = Stroke { width, ..Default::default() };
        self.stroke(&path, &stroke, tint, Transform::identity());
    }

    pub fn icon(&mut self, icon: Icon, area: Rect, tint: Tint) {
        let line_width = icons::STROKE_WIDTH * area.width() as f32 / icons::GRID;
        self.icon_lined(icon, area, tint, line_width);
    }

    pub fn icon_lined(&mut self, icon: Icon, area: Rect, tint: Tint, line_width: f32) {
        let (Some(path), transform) = (icon.path(), self.icon_transform(area)) else {
            return;
        };

        let stroke = Stroke {
            width: line_width / transform.sx,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };

        self.stroke(&path, &stroke, tint, transform);
    }

    pub fn icon_solid(&mut self, icon: Icon, area: Rect, tint: Tint, line_width: f32) {
        if let Some(path) = icon.path().and_then(|path| path.transform(self.icon_transform(area))) {
            self.fill(&path, tint);
        }

        self.icon_lined(icon, area, tint, line_width);
    }

    fn icon_transform(&self, area: Rect) -> Transform {
        let size = area.width() as f32 / icons::GRID;
        let corner = self.local(area.origin());

        Transform::from_row(size, 0.0, 0.0, size, corner.x, corner.y)
    }

    pub fn fill_rounded_on_top(&mut self, area: Rect, radius: f32, tint: Tint) {
        if let Some(path) = self.rounded_on_top(area, radius) {
            self.fill(&path, tint);
        }
    }

    pub fn picture_in(&mut self, picture: &Image, at: Point, window: Rect, radius: f32) {
        let area = Rect::sized(at, Size { width: picture.width, height: picture.height });

        match area == window {
            true => self.paint_picture(picture, at, self.rounded_on_top(area, radius)),
            false => self.picture(picture, at, 0.0),
        }
    }

    pub fn picture(&mut self, picture: &Image, at: Point, radius: f32) {
        let area = Rect::sized(at, Size { width: picture.width, height: picture.height });
        self.paint_picture(picture, at, self.rounded(area, radius, 0.0));
    }

    pub fn picture_within(&mut self, picture: &Image, at: Point, (area, radius): (Rect, f32)) {
        self.paint_picture(picture, at, self.rounded(area, radius, 0.0));
    }

    fn paint_picture(&mut self, picture: &Image, at: Point, path: Option<Path>) {
        let pixels = picture.bgra_pixels.as_slice();
        let bytes = unsafe { slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), size_of_val(pixels)) };

        let source = PixmapRef::from_bytes(bytes, picture.width as u32, picture.height as u32);

        let (Some(source), Some(path)) = (source, path) else {
            return;
        };

        let corner = self.local(at);
        let placed = Transform::from_translate(corner.x, corner.y);

        let paint = Paint {
            shader: Pattern::new(source, SpreadMode::Pad, FilterQuality::Nearest, UNSCALED, placed),
            anti_alias: true,
            ..Paint::default()
        };

        let Some(mut pixmap) = self.pixmap_touching(path.bounds(), 0.0) else {
            return;
        };

        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    pub fn blend(&mut self, picture: &Frame, at: Point) {
        self.frame.blend(picture, at, self.origin);
    }

    fn fill(&mut self, path: &Path, tint: Tint) {
        let Some(mut pixmap) = self.pixmap_touching(path.bounds(), 0.0) else {
            return;
        };

        pixmap.fill_path(path, &paint_of(tint.color, tint.opacity), FillRule::Winding, Transform::identity(), None);
    }

    fn stroke(&mut self, path: &Path, stroke: &Stroke, tint: Tint, transform: Transform) {
        let bounds = path.bounds().transform(transform);
        let reach = stroke.width * transform.sx.max(1.0);

        let Some(mut pixmap) = bounds.and_then(|bounds| self.pixmap_touching(bounds, reach)) else {
            return;
        };

        pixmap.stroke_path(path, &paint_of(tint.color, tint.opacity), stroke, transform, None);
    }

    fn pixmap_touching(&mut self, bounds: tiny_skia::Rect, reach: f32) -> Option<PixmapMut<'_>> {
        let size = self.frame.size();
        let whole = tiny_skia::Rect::from_xywh(0.0, 0.0, size.width as f32, size.height as f32)?;
        whole.intersect(&bounds.outset(reach, reach)?)?;

        self.frame.pixmap()
    }

    fn rounded(&self, area: Rect, radius: f32, inset: f32) -> Option<Path> {
        let from = self.local(area.origin());
        let to = self.local(Point { x: area.right, y: area.bottom });
        let mut path = PathBuilder::new();
        let corner = Vector { x: from.x + inset, y: from.y + inset };
        let opposite = Vector { x: to.x - inset, y: to.y - inset };
        push_rounded(&mut path, corner, opposite, radius - inset);

        path.finish()
    }

    fn rounded_on_top(&self, area: Rect, radius: f32) -> Option<Path> {
        let middle = self.local(area.center());
        let [from, to] = [area.origin(), area.corners()[2]].map(|corner| self.local(corner));
        let mut path = PathBuilder::new();
        push_rounded(&mut path, from, to, radius);
        path.push_rect(tiny_skia::Rect::from_ltrb(from.x, middle.y, to.x, to.y)?);

        path.finish()
    }

    fn circle(&self, area: Rect, radius: f32) -> Option<Path> {
        let corner = self.local(area.origin());
        let center = Vector {
            x: corner.x + area.width() as f32 / 2.0,
            y: corner.y + area.height() as f32 / 2.0,
        };

        PathBuilder::from_circle(center.x, center.y, radius)
    }

    fn local(&self, point: Point) -> Vector {
        Vector {
            x: (point.x - self.origin.x) as f32,
            y: (point.y - self.origin.y) as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::shapes::PALETTE, infrastructure::frame::tests::pixel_at};

    const ORIGIN: Point = Point { x: 100, y: 200 };
    const WHITE: Tint = Tint::opaque(PALETTE[5]);
    const SQUARE: Rect = Rect { left: 100, top: 200, right: 124, bottom: 224 };

    fn blank() -> Frame {
        Frame::blank(Size { width: 30, height: 30 }).unwrap()
    }

    #[test]
    fn an_arc_starts_at_the_top_and_turns_clockwise_for_its_share() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).outline_arc(SQUARE, 24.0, 0.5, WHITE, 2.0);

        assert_ne!(pixel_at(&frame, Point { x: 22, y: 12 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 1, y: 12 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0);
    }

    #[test]
    fn a_rounded_fill_leaves_its_corners_untouched() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).fill_rounded(SQUARE, 8.0, WHITE);

        assert_eq!(pixel_at(&frame, Point { x: 0, y: 0 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 0 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0xFFFF_FFFF);
    }

    #[test]
    fn a_fill_rounded_on_top_keeps_its_bottom_corners_square() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).fill_rounded_on_top(SQUARE, 8.0, WHITE);

        assert_eq!([0, 23].map(|x| pixel_at(&frame, Point { x, y: 0 })), [0, 0]);
        assert_eq!([0, 23].map(|x| pixel_at(&frame, Point { x, y: 23 })), [0xFFFF_FFFF; 2]);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0xFFFF_FFFF);
    }

    #[test]
    fn an_outline_stays_inside_its_area() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).outline_rounded(SQUARE, 0.0, WHITE, 1.0);

        assert_eq!(pixel_at(&frame, Point { x: 0, y: 12 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 23, y: 12 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 24, y: 12 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0);
    }

    #[test]
    fn shapes_that_only_reach_into_the_frame_still_draw_their_visible_part() {
        let mut frame = blank();
        let mut canvas = ChromeCanvas::new(&mut frame, ORIGIN);
        canvas.outline_rounded(SQUARE.translated(Point { x: -20, y: 0 }), 0.0, WHITE, 1.0);
        canvas.fill_rounded(SQUARE.translated(Point { x: 0, y: 26 }), 0.0, WHITE);
        canvas.fill_rounded(SQUARE.translated(Point { x: 40, y: 0 }), 0.0, WHITE);

        assert_eq!(pixel_at(&frame, Point { x: 3, y: 12 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 27 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 29, y: 12 }), 0);
    }

    #[test]
    fn a_picture_keeps_its_pixels_and_rounds_off_its_corners() {
        const INK: u32 = 0xFF12_3456;
        let mut frame = blank();
        let side = SQUARE.width();
        let picture = Image {
            width: side,
            height: side,
            bgra_pixels: vec![INK; (side * side) as usize],
        };
        ChromeCanvas::new(&mut frame, ORIGIN).picture(&picture, SQUARE.origin(), 8.0);

        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), INK);
        assert_eq!(pixel_at(&frame, Point { x: 0, y: 0 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 25, y: 12 }), 0);
    }

    #[test]
    fn an_icon_is_drawn_inside_its_square() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).icon(icons::CLOSE, SQUARE, WHITE);
        let lit = frame.image().bgra_pixels.iter().filter(|pixel| **pixel != 0).count();

        assert!(lit > 0);
        assert_eq!(pixel_at(&frame, Point { x: 26, y: 26 }), 0);
    }
}
