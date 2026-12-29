use std::{f32::consts::TAU, slice};

use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pattern,
    PixmapMut, PixmapRef, Shader, SpreadMode, Stroke, StrokeDash, SweepGradient, Transform,
};

use super::{
    frame::Frame,
    icons::{self, Icon},
    renderer::{in_bgra_order, paint_of, push_rounded},
};
use crate::domain::{
    color_mix::ColorMix,
    geometry::{Point, Rect, Size, Vector},
    image::Image,
    shapes::{Color, FULL_OPACITY},
};

pub const CIRCLE: f32 = f32::MAX;

const UNSCALED: f32 = 1.0;
const QUARTER_TURN_BACK: f32 = -90.0;
const FULL_TURN: f32 = 360.0;
const HUE_STOPS: usize = 7;
const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const BLACK: Color = Color { red: 0, green: 0, blue: 0 };
const CLEAR: u8 = 0;

#[derive(Clone, Copy)]
pub struct Tint {
    pub color: Color,
    pub opacity: u8,
}

impl Tint {
    pub const fn opaque(color: Color) -> Tint {
        Tint { color, opacity: FULL_OPACITY }
    }

    pub fn split_over(self, layers: i32) -> Tint {
        let clear = 1.0 - f32::from(self.opacity) / f32::from(FULL_OPACITY);
        let opacity = f32::from(FULL_OPACITY) * (1.0 - clear.powf(1.0 / layers as f32));

        Tint { opacity: opacity.round() as u8, ..self }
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

    pub fn fill_around(&mut self, area: Rect, radius: f32, tint: Tint, hidden: Rect) {
        let hole = self.rounded(hidden, 0.0, 0.0).filter(|_| !hidden.is_empty());

        let (Some(path), Some(hole)) = (self.rounded(area, radius, 0.0), hole) else {
            self.fill_rounded(area, radius, tint);
            return;
        };

        let mut both = PathBuilder::new();
        both.push_path(&path);
        both.push_path(&hole);

        if let Some(path) = both.finish() {
            self.fill_by(&path, tint, FillRule::EvenOdd);
        }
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

    pub fn wave(&mut self, line: Rect, tint: Tint, wave: Dashes) {
        let start = self.local(line.origin());
        let end = start.x + line.width() as f32 + wave.length;
        let (mut from, mut rise) = (start.x - wave.length / 2.0, -wave.length / 2.0);
        let mut builder = PathBuilder::new();
        builder.move_to(from, start.y);

        while from < end {
            builder.quad_to(from + wave.length / 2.0, start.y + rise, from + wave.length, start.y);
            (from, rise) = (from + wave.length, -rise);
        }

        let Some(path) = builder.finish() else {
            return;
        };

        let stroke = Stroke { width: wave.width, ..Default::default() };
        self.stroke(&path, &stroke, tint, Transform::identity());
    }

    pub fn fill_circle(&mut self, area: Rect, diameter: f32, tint: Tint) {
        let Some(path) = self.circle(area, diameter / 2.0) else {
            return;
        };

        self.fill(&path, tint);
    }

    pub fn fill_shades_of(&mut self, area: Rect, radius: f32, pure: Color) {
        let corners = area.corners();
        let washed = [Tint::opaque(WHITE), Tint::opaque(pure)];
        let darkened = [Tint { color: BLACK, opacity: CLEAR }, Tint::opaque(BLACK)];
        self.fill_between(area, radius, [corners[0], corners[1]], &washed);
        self.fill_between(area, radius, [corners[0], corners[3]], &darkened);
    }

    pub fn fill_hues(&mut self, area: Rect, radius: f32) {
        let ends = [area.origin(), Point { x: area.right, y: area.top }];
        self.fill_between(area, radius, ends, &hues());
    }

    pub fn fill_rainbow(&mut self, area: Rect, diameter: f32) {
        let center = area_center(self.local(area.origin()), area);
        let center = tiny_skia::Point { x: center.x, y: center.y };
        let from_the_top = Transform::from_rotate_at(QUARTER_TURN_BACK, center.x, center.y);
        let shader = SweepGradient::new(center, 0.0, FULL_TURN, stops_of(&hues()), SpreadMode::Pad, from_the_top);

        self.fill_with(self.circle(area, diameter / 2.0), shader);
    }

    fn fill_between(&mut self, area: Rect, radius: f32, ends: [Point; 2], tints: &[Tint]) {
        let [start, end] = ends.map(|point| self.local(point)).map(|at| tiny_skia::Point { x: at.x, y: at.y });
        let shader = LinearGradient::new(start, end, stops_of(tints), SpreadMode::Pad, Transform::identity());

        self.fill_with(self.rounded(area, radius, 0.0), shader);
    }

    fn fill_with(&mut self, path: Option<Path>, shader: Option<Shader<'static>>) {
        let (Some(path), Some(shader)) = (path, shader) else {
            return;
        };

        let Some(mut pixmap) = self.pixmap_touching(path.bounds(), 0.0) else {
            return;
        };

        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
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

    pub fn icon_turned(&mut self, icon: Icon, area: Rect, tint: Tint, degrees: f32) {
        let center = area_center(self.local(area.origin()), area);
        let turned = self.icon_transform(area).post_rotate_at(degrees, center.x, center.y);
        self.draw_icon(icon, tint, (icons::STROKE_WIDTH, turned));
    }

    pub fn icon_lined(&mut self, icon: Icon, area: Rect, tint: Tint, line_width: f32) {
        let transform = self.icon_transform(area);
        self.draw_icon(icon, tint, (line_width / transform.sx, transform));
    }

    fn draw_icon(&mut self, icon: Icon, tint: Tint, (width, transform): (f32, Transform)) {
        let Some(path) = icon.path() else {
            return;
        };

        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };

        self.stroke(&path, &stroke, tint, transform);
    }

    pub fn icon_filled(&mut self, icon: Icon, area: Rect, tint: Tint) {
        if let Some(path) = icon.path().and_then(|path| path.transform(self.icon_transform(area))) {
            self.fill(&path, tint);
        }
    }

    pub fn icon_solid(&mut self, icon: Icon, area: Rect, tint: Tint, line_width: f32) {
        self.icon_filled(icon, area, tint);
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
        self.fill_by(path, tint, FillRule::Winding);
    }

    fn fill_by(&mut self, path: &Path, tint: Tint, rule: FillRule) {
        let Some(mut pixmap) = self.pixmap_touching(path.bounds(), 0.0) else {
            return;
        };

        pixmap.fill_path(path, &paint_of(tint.color, tint.opacity), rule, Transform::identity(), None);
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
        let center = area_center(self.local(area.origin()), area);

        PathBuilder::from_circle(center.x, center.y, radius)
    }

    fn local(&self, point: Point) -> Vector {
        Vector {
            x: (point.x - self.origin.x) as f32,
            y: (point.y - self.origin.y) as f32,
        }
    }
}

fn area_center(corner: Vector, area: Rect) -> Vector {
    Vector {
        x: corner.x + area.width() as f32 / 2.0,
        y: corner.y + area.height() as f32 / 2.0,
    }
}

fn hues() -> [Tint; HUE_STOPS] {
    std::array::from_fn(|index| {
        let hue = FULL_TURN * index as f32 / (HUE_STOPS - 1) as f32;

        Tint::opaque(ColorMix { hue, ..ColorMix::default() }.pure())
    })
}

fn stops_of(tints: &[Tint]) -> Vec<GradientStop> {
    let last = (tints.len() - 1).max(1) as f32;
    let stop =
        |(index, tint): (usize, &Tint)| GradientStop::new(index as f32 / last, in_bgra_order(tint.color, tint.opacity));

    tints.iter().enumerate().map(stop).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::shapes::PALETTE, infrastructure::frame::tests::pixel_at};

    const ORIGIN: Point = Point { x: 100, y: 200 };
    const WHITE_TINT: Tint = Tint::opaque(PALETTE[5]);
    const SQUARE: Rect = Rect { left: 100, top: 200, right: 124, bottom: 224 };

    fn blank() -> Frame {
        Frame::blank(Size { width: 30, height: 30 }).unwrap()
    }

    #[test]
    fn an_arc_starts_at_the_top_and_turns_clockwise_for_its_share() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).outline_arc(SQUARE, 24.0, 0.5, WHITE_TINT, 2.0);

        assert_ne!(pixel_at(&frame, Point { x: 22, y: 12 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 1, y: 12 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0);
    }

    #[test]
    fn the_shades_go_from_white_to_the_pure_color_and_down_to_black() {
        let mut frame = blank();
        let pure = Color { red: 0, green: 0xFF, blue: 0x80 };
        ChromeCanvas::new(&mut frame, ORIGIN).fill_shades_of(SQUARE, 0.0, pure);
        let color = |x, y| Color::from_bgra(pixel_at(&frame, Point { x, y }));
        let is_near = |one: Color, other: Color| {
            let channels = [(one.red, other.red), (one.green, other.green), (one.blue, other.blue)];

            channels.into_iter().all(|(one, other)| one.abs_diff(other) <= 14)
        };

        assert!(is_near(color(0, 0), super::WHITE), "{:?}", color(0, 0));
        assert!(is_near(color(23, 0), pure), "{:?}", color(23, 0));
        assert!(is_near(color(0, 23), BLACK) && is_near(color(23, 23), BLACK));
    }

    #[test]
    fn the_hues_start_and_end_in_red_with_green_and_blue_between() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).fill_hues(SQUARE, 0.0);
        let color = |x| Color::from_bgra(pixel_at(&frame, Point { x, y: 12 }));

        assert!([0, 23].into_iter().all(|x| color(x).red > 0xF0 && color(x).green < 0x40 && color(x).blue < 0x40));
        assert!(color(8).green > 0xF0 && color(8).red < 0x40);
        assert!(color(16).blue > 0xF0 && color(16).red < 0x40);
    }

    #[test]
    fn the_rainbow_starts_in_red_at_the_top() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).fill_rainbow(SQUARE, 24.0);
        let color = |x, y| Color::from_bgra(pixel_at(&frame, Point { x, y }));

        assert!(color(12, 1).red > 0xF0, "{:?}", color(12, 1));
        assert!(color(12, 22).green > 0xE0 && color(12, 22).blue > 0xE0, "{:?}", color(12, 22));
    }

    #[test]
    fn a_rounded_fill_leaves_its_corners_untouched() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).fill_rounded(SQUARE, 8.0, WHITE_TINT);

        assert_eq!(pixel_at(&frame, Point { x: 0, y: 0 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 0 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0xFFFF_FFFF);
    }

    #[test]
    fn a_fill_rounded_on_top_keeps_its_bottom_corners_square() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).fill_rounded_on_top(SQUARE, 8.0, WHITE_TINT);

        assert_eq!([0, 23].map(|x| pixel_at(&frame, Point { x, y: 0 })), [0, 0]);
        assert_eq!([0, 23].map(|x| pixel_at(&frame, Point { x, y: 23 })), [0xFFFF_FFFF; 2]);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0xFFFF_FFFF);
    }

    #[test]
    fn an_outline_stays_inside_its_area() {
        let mut frame = blank();
        ChromeCanvas::new(&mut frame, ORIGIN).outline_rounded(SQUARE, 0.0, WHITE_TINT, 1.0);

        assert_eq!(pixel_at(&frame, Point { x: 0, y: 12 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 23, y: 12 }), 0xFFFF_FFFF);
        assert_eq!(pixel_at(&frame, Point { x: 24, y: 12 }), 0);
        assert_eq!(pixel_at(&frame, Point { x: 12, y: 12 }), 0);
    }

    #[test]
    fn shapes_that_only_reach_into_the_frame_still_draw_their_visible_part() {
        let mut frame = blank();
        let mut canvas = ChromeCanvas::new(&mut frame, ORIGIN);
        canvas.outline_rounded(SQUARE.translated(Point { x: -20, y: 0 }), 0.0, WHITE_TINT, 1.0);
        canvas.fill_rounded(SQUARE.translated(Point { x: 0, y: 26 }), 0.0, WHITE_TINT);
        canvas.fill_rounded(SQUARE.translated(Point { x: 40, y: 0 }), 0.0, WHITE_TINT);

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
        ChromeCanvas::new(&mut frame, ORIGIN).icon(icons::CLOSE, SQUARE, WHITE_TINT);
        let lit = frame.image().bgra_pixels.iter().filter(|pixel| **pixel != 0).count();

        assert!(lit > 0);
        assert_eq!(pixel_at(&frame, Point { x: 26, y: 26 }), 0);
    }
}
