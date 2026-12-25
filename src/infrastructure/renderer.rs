use tiny_skia::{BlendMode, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Shader, Stroke, Transform};

use super::{
    blurring::{Blurring, Source, blurred},
    emoji::LayerInk,
    fonts::{Fonts, Placed},
    frame::Frame,
    magnifying::Magnifying,
    rim::rim_of,
};
use crate::{
    application::ports::TextMeasure,
    domain::{
        geometry::{Point, Rect, Vector},
        shapes::{Canvas, Color, FULL_OPACITY, Font, Ink, Lens, Shape, runs_touching},
    },
};

const CIRCLE_CONTROL: f32 = 0.552_284_7;
const HALF: f32 = 2.0;
const HALVES: i32 = 2;
const MASK: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };

const ROUNDED: Nib = Nib {
    line_cap: LineCap::Round,
    line_join: LineJoin::Round,
    blend_mode: BlendMode::SourceOver,
};

const MITERED: Nib = Nib { line_join: LineJoin::Miter, ..ROUNDED };

const ON_LIGHT: Nib = Nib {
    line_cap: LineCap::Square,
    line_join: LineJoin::Round,
    blend_mode: BlendMode::Multiply,
};

const ON_DARK: Nib = Nib { blend_mode: BlendMode::Screen, ..ON_LIGHT };
const HIGHLIGHTERS: [Nib; 2] = [ON_DARK, ON_LIGHT];
const LIGHT_GROUND: u32 = 128;
const LUMINANCE_WEIGHTS: [u32; 3] = [722, 7152, 2126];
const LUMINANCE_SCALE: u32 = 10_000;

#[derive(Clone, Copy)]
struct Nib {
    line_cap: LineCap,
    line_join: LineJoin,
    blend_mode: BlendMode,
}

pub struct FrameCanvas<'a> {
    frame: &'a mut Frame,
    origin: Point,
    screen: &'a Frame,
    fonts: &'a Fonts,
    hiding: &'a [&'a (dyn Shape + 'static)],
}

impl<'a> FrameCanvas<'a> {
    pub fn new(frame: &'a mut Frame, origin: Point, screen: &'a Frame, fonts: &'a Fonts) -> FrameCanvas<'a> {
        FrameCanvas { frame, origin, screen, fonts, hiding: &[] }
    }

    pub fn hiding(self, hiding: &'a [&'a (dyn Shape + 'static)]) -> FrameCanvas<'a> {
        FrameCanvas { hiding, ..self }
    }

    fn screen_without_what_is_hidden(&self, area: Rect) -> Option<Frame> {
        let mut part = Frame::blank(area.size()).ok()?;
        part.copy_area(self.screen, area, area.origin(), std::convert::identity);
        let mut canvas = FrameCanvas::new(&mut part, area.origin(), self.screen, self.fonts);

        for shape in self.hiding.iter().filter(|shape| shape.bounds().intersection(area).is_some()) {
            shape.draw(&mut canvas);
        }

        Some(part)
    }

    fn transform(&self) -> Transform {
        Transform::from_translate(-self.origin.x as f32, -self.origin.y as f32)
    }

    fn stroke_path(&mut self, path: &Path, ink: Ink, nib: Nib) {
        let transform = self.transform();

        let stroke = Stroke {
            width: ink.width as f32,
            line_cap: nib.line_cap,
            line_join: nib.line_join,
            ..Default::default()
        };

        let paint = Paint {
            blend_mode: nib.blend_mode,
            ..paint_of(ink.color, ink.opacity)
        };

        let Some(mut pixmap) = self.frame.pixmap() else {
            return;
        };

        pixmap.stroke_path(path, &paint, &stroke, transform, None);
    }

    fn mark(&mut self, points: &[Point], ink: Ink, line_cap: LineCap) {
        let Some(path) = polylines(runs_touching(points, ink, self.painted().inflated(ink.width))) else {
            return;
        };

        let ground = Rect::around(points).inflated(ink.width);
        let nib = HIGHLIGHTERS[usize::from(is_light(self.screen.average(ground)))];
        self.frame.make_opaque(ground.translated(self.origin.opposite()));
        self.stroke_path(&path, ink, Nib { line_cap, ..nib });
    }

    fn lay_emoji(&mut self, at: Point, inks: Vec<LayerInk>, words: Color) {
        for LayerInk { path, color, opacity } in inks {
            let placed = path.transform(Transform::from_translate(at.x as f32, at.y as f32));

            if let Some(path) = placed {
                self.fill_path(&path, color.unwrap_or(words), opacity);
            }
        }
    }

    fn painted(&self) -> Rect {
        Rect::sized(self.origin, self.frame.size())
    }

    fn fill_path(&mut self, path: &Path, color: Color, opacity: u8) {
        let transform = self.transform();

        let Some(mut pixmap) = self.frame.pixmap() else {
            return;
        };

        pixmap.fill_path(path, &paint_of(color, opacity), FillRule::Winding, transform, None);
    }
}

impl Canvas for FrameCanvas<'_> {
    fn stroke(&mut self, points: &[Point], ink: Ink) {
        let Some(path) = polylines(runs_touching(points, ink, self.painted())) else {
            return;
        };

        self.stroke_path(&path, ink, ROUNDED);
    }

    fn highlight(&mut self, points: &[Point], ink: Ink) {
        self.mark(points, ink, LineCap::Round);
    }

    fn highlight_square(&mut self, points: &[Point], ink: Ink) {
        self.mark(points, ink, LineCap::Square);
    }

    fn stroke_rectangle(&mut self, area: Rect, ink: Ink) {
        let Some(path) = polygon(area.corners().map(Vector::from)) else {
            return;
        };

        self.stroke_path(&path, ink, MITERED);
    }

    fn stroke_rounded(&mut self, area: Rect, radius: i32, ink: Ink) {
        let Some(path) = rounded(area, radius) else {
            return;
        };

        self.stroke_path(&path, ink, ROUNDED);
    }

    fn stroke_ellipse(&mut self, area: Rect, ink: Ink) {
        let Some(path) = oval(area).and_then(PathBuilder::from_oval) else {
            return;
        };

        self.stroke_path(&path, ink, ROUNDED);
    }

    fn fill_triangle(&mut self, corners: [Vector; 3], color: Color) {
        let Some(path) = polygon(corners) else {
            return;
        };

        self.fill_path(&path, color, FULL_OPACITY);
    }

    fn fill_circle(&mut self, area: Rect, color: Color, opacity: u8) {
        let center_x = (area.left + area.right) as f32 / HALF;
        let center_y = (area.top + area.bottom) as f32 / HALF;
        let radius = area.width().min(area.height()) as f32 / HALF;

        let Some(path) = PathBuilder::from_circle(center_x, center_y, radius) else {
            return;
        };

        self.fill_path(&path, color, opacity);
    }

    fn fill_rounded(&mut self, area: Rect, radius: i32, color: Color) {
        self.tint_box(area, radius, color, FULL_OPACITY);
    }

    fn tint_box(&mut self, area: Rect, radius: i32, color: Color, opacity: u8) {
        let Some(path) = rounded(area, radius) else {
            return;
        };

        self.fill_path(&path, color, opacity);
    }

    fn tint_oval(&mut self, area: Rect, color: Color, opacity: u8) {
        let Some(path) = oval(area).and_then(PathBuilder::from_oval) else {
            return;
        };

        self.fill_path(&path, color, opacity);
    }

    fn write(&mut self, at: Point, text: &str, font: Font) {
        let corner = at.translated(self.origin.opposite());

        for piece in self.fonts.placed(text, font.height) {
            match piece {
                Placed::Words(by, words) => self.fonts.write(self.frame.dc(), corner.translated(by), words, font),
                Placed::Emoji(by, inks) => self.lay_emoji(at.translated(by), inks, font.color),
            }
        }
    }

    fn write_rim(&mut self, at: Point, text: &str, font: Font, reach: i32) {
        let whole = Rect::sized(at, self.fonts.measure(text, font.height)).inflated(reach);

        let Some(visible) = whole.intersection(self.painted()) else {
            return;
        };

        let around = visible.inflated(reach);

        let Ok(mut letters) = Frame::blank(around.size()) else {
            return;
        };

        let font_of_the_mask = Font { color: MASK, ..font };
        FrameCanvas::new(&mut letters, around.origin(), self.screen, self.fonts).write(at, text, font_of_the_mask);
        self.frame.blend(&rim_of(letters, reach, font.color), around.origin(), self.origin);
    }

    fn write_centered(&mut self, area: Rect, text: &str, font: Font) {
        let cell = || Rect::sized(Point::default(), self.fonts.measure(text, font.height));
        let ink = self.fonts.ink(text, font.height).unwrap_or_else(cell);

        let corner = Point {
            x: (area.left + area.right - ink.left - ink.right).div_euclid(HALVES),
            y: (area.top + area.bottom - ink.top - ink.bottom).div_euclid(HALVES),
        };

        self.write(corner, text, font);
    }

    fn pixelate(&mut self, area: Rect, block: i32) {
        let painted = Rect::sized(self.origin, self.frame.size());

        let Some(visible) = painted.intersection(self.screen.bounds()) else {
            return;
        };

        let tiles = area.blocks(block, visible);
        let colored = tiles.iter().zip(self.screen.averages(&tiles));
        let shown = colored.filter_map(|(tile, color)| Some((tile.intersection(visible)?, color)));

        self.frame.tile(&shown.collect::<Vec<_>>(), self.origin);
    }

    fn blur(&mut self, area: Rect, radius: i32) {
        let painted = Rect::sized(self.origin, self.frame.size());

        let Some(sampled) = area.intersection(self.screen.bounds()) else {
            return;
        };

        let Some(shown) = painted.intersection(sampled) else {
            return;
        };

        let source = Source {
            pixels: self.screen.pixels(),
            width: self.screen.size().width,
        };
        let pixels = blurred(source, Blurring { area: sampled, radius }, shown);
        self.frame.paste(shown, self.origin, &pixels);
    }

    fn magnify(&mut self, lens: &Lens) {
        let around = lens.detail.area().union(lens.glass.area());
        let magnifying = Magnifying::new(lens, is_light(self.screen.average(around)));

        let Some(source) = magnifying.source_in(self.screen.bounds()) else {
            return;
        };

        let Some(detail) = self.screen_without_what_is_hidden(source) else {
            return;
        };

        magnifying.paint(self.frame, self.origin, (&detail, source.origin()));
    }
}

fn is_light(pixel: u32) -> bool {
    let channels =
        LUMINANCE_WEIGHTS.iter().enumerate().map(|(channel, weight)| (pixel >> (8 * channel) & 0xFF) * weight);

    channels.sum::<u32>() / LUMINANCE_SCALE >= LIGHT_GROUND
}

pub(super) fn paint_of(color: Color, opacity: u8) -> Paint<'static> {
    Paint {
        shader: Shader::SolidColor(in_bgra_order(color, opacity)),
        anti_alias: true,
        ..Paint::default()
    }
}

pub(super) fn in_bgra_order(color: Color, opacity: u8) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(color.blue, color.green, color.red, opacity)
}

pub(super) fn traced(points: impl IntoIterator<Item = Vector>) -> Option<PathBuilder> {
    let mut builder = PathBuilder::new();
    trace_onto(&mut builder, points)?;

    Some(builder)
}

fn trace_onto(builder: &mut PathBuilder, points: impl IntoIterator<Item = Vector>) -> Option<()> {
    let mut points = points.into_iter();
    let first = points.next()?;
    builder.move_to(first.x, first.y);

    for point in points {
        builder.line_to(point.x, point.y);
    }

    Some(())
}

fn rounded(area: Rect, radius: i32) -> Option<Path> {
    let [from, _, to, _] = area.corners().map(Vector::from);
    let mut builder = PathBuilder::new();
    push_rounded(&mut builder, from, to, radius as f32);

    builder.finish()
}

fn oval(area: Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_ltrb(area.left as f32, area.top as f32, area.right as f32, area.bottom as f32)
}

fn polylines(runs: Vec<&[Point]>) -> Option<Path> {
    let mut builder = PathBuilder::new();

    for run in runs {
        trace_onto(&mut builder, run.iter().map(|point| Vector::from(*point)));
    }

    builder.finish()
}

fn polygon<const CORNERS: usize>(corners: [Vector; CORNERS]) -> Option<Path> {
    let mut builder = traced(corners)?;
    builder.close();

    builder.finish()
}

pub(super) fn push_rounded(path: &mut PathBuilder, from: Vector, to: Vector, radius: f32) {
    let radius = radius.min((to.x - from.x) / 2.0).min((to.y - from.y) / 2.0).max(0.0);
    let pull = radius * (1.0 - CIRCLE_CONTROL);
    path.move_to(from.x + radius, from.y);
    path.line_to(to.x - radius, from.y);
    path.cubic_to(to.x - pull, from.y, to.x, from.y + pull, to.x, from.y + radius);
    path.line_to(to.x, to.y - radius);
    path.cubic_to(to.x, to.y - pull, to.x - pull, to.y, to.x - radius, to.y);
    path.line_to(from.x + radius, to.y);
    path.cubic_to(from.x + pull, to.y, from.x, to.y - pull, from.x, to.y - radius);
    path.line_to(from.x, from.y + radius);
    path.cubic_to(from.x, from.y + pull, from.x + pull, from.y, from.x + radius, from.y);
    path.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            geometry::Size,
            shapes::{Badge, PALETTE, Shape, Stroke},
        },
        infrastructure::{
            fonts::TEXT_FACE,
            frame::tests::{frame_of, pixel_at},
        },
    };

    const RED: Color = PALETTE[0];
    const WHITE: u32 = 0x00FF_FFFF;
    const BGRA_RED: u32 = 0xFFE5_3935;
    const ORIGIN: Point = Point { x: 100, y: 200 };

    fn white_frame() -> Frame {
        frame_of(20, &[WHITE; 400])
    }

    fn screen_under(frame: &Frame) -> Frame {
        let size = frame.size();
        let mut screen = Frame::blank(Size { width: 2 * ORIGIN.x, height: 2 * ORIGIN.y }).unwrap();
        screen.fill(screen.bounds(), Point::default(), frame.pixels()[0]);
        screen.paste(Rect::sized(ORIGIN, size), Point::default(), frame.pixels());

        screen
    }

    fn draw(frame: &mut Frame, stroke: Stroke, from: Point, to: Point) {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let screen = screen_under(frame);
        let mut shape = stroke.start(from, Ink { color: RED, width: 4, opacity: FULL_OPACITY });
        shape.extend(to);
        shape.draw(&mut FrameCanvas::new(frame, ORIGIN, &screen, &fonts));
    }

    #[test]
    fn a_badge_fills_its_disc_and_writes_its_number_in_the_middle() {
        let (mut frame, screen) = (white_frame(), white_frame());
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let badge = Badge::new(Point { x: 110, y: 210 }, 1, RED, 20);
        badge.draw(&mut FrameCanvas::new(&mut frame, ORIGIN, &screen, &fonts));
        let mut middle = (8..13).flat_map(|x| (6..14).map(move |y| Point { x, y }));

        assert_eq!(pixel_at(&frame, Point { x: 4, y: 10 }), BGRA_RED);
        assert_eq!(pixel_at(&frame, Point { x: 0, y: 0 }), WHITE);
        assert!(middle.any(|point| pixel_at(&frame, point) != BGRA_RED));
    }

    const COLOR_BITS: u32 = 0x00FF_FFFF;
    const CENTERED_SIZES: [(i32, i32); 6] = [(16, 10), (19, 12), (20, 13), (25, 16), (30, 19), (43, 28)];

    fn doubled_offset_of(fonts: &Fonts, text: &str, (side, height): (i32, i32)) -> Point {
        let (mut frame, screen) = (frame_of(side, &vec![BGRA_RED; (side * side) as usize]), white_frame());
        let area = Rect::sized(Point::default(), Size { width: side, height: side });
        let font = Font { color: PALETTE[5], height };
        FrameCanvas::new(&mut frame, Point::default(), &screen, fonts).write_centered(area, text, font);
        let points = (0..side).flat_map(|y| (0..side).map(move |x| Point { x, y }));
        let inked: Vec<Point> = points.filter(|at| (pixel_at(&frame, *at) ^ BGRA_RED) & COLOR_BITS != 0).collect();
        let span = Rect::around(&inked);

        Point {
            x: span.left + span.right + 1 - side,
            y: span.top + span.bottom + 1 - side,
        }
    }

    #[test]
    fn centered_text_puts_its_ink_in_the_middle_of_the_area() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let cases = (1..=12).flat_map(|number: usize| CENTERED_SIZES.map(|size| (number.to_string(), size)));
        let offsets = cases.map(|(text, size)| (doubled_offset_of(&fonts, &text, size), text, size));
        let off_center: Vec<_> = offsets.filter(|(offset, _, _)| offset.x.abs() > 1 || offset.y.abs() > 1).collect();

        assert!(off_center.is_empty(), "{off_center:?}");
    }

    fn inked_area(stroke: Stroke, from: Point, to: Point) -> Rect {
        let mut frame = white_frame();
        draw(&mut frame, stroke, from, to);
        let points = (0..20).flat_map(|y| (0..20).map(move |x| Point { x, y }));
        let inked: Vec<Point> = points.filter(|at| pixel_at(&frame, *at) != WHITE).collect();

        Rect::around(&inked)
    }

    #[test]
    fn an_ellipse_touches_the_same_edges_as_the_rectangle_of_its_drag() {
        let drags = [
            (Point { x: 104, y: 204 }, Point { x: 116, y: 214 }),
            (Point { x: 115, y: 213 }, Point { x: 103, y: 205 }),
        ];

        for (from, to) in drags {
            assert_eq!(inked_area(Stroke::Ellipse, from, to), inked_area(Stroke::Rectangle, from, to));
        }
    }

    #[test]
    fn a_pen_click_leaves_a_dot_where_it_was_clicked() {
        let mut frame = white_frame();
        let click = Point { x: 110, y: 210 };
        draw(&mut frame, Stroke::Pen, click, click);

        assert_eq!(pixel_at(&frame, Point { x: 10, y: 10 }), BGRA_RED);
        assert_eq!(pixel_at(&frame, Point { x: 2, y: 2 }), WHITE);
    }

    #[test]
    fn a_long_marker_painted_in_one_small_piece_matches_that_piece_of_the_whole_stroke() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let screen = white_frame();
        let zigzag = (0..60).map(|step| Point { x: step * 5, y: 40 + (step % 2) * 30 + step / 3 });
        let mut marker =
            Stroke::Marker.start(Point { x: 0, y: 40 }, Ink { color: RED, width: 3, opacity: FULL_OPACITY });

        for at in zigzag {
            marker.extend(at);
        }

        let piece = Rect { left: 140, top: 50, right: 160, bottom: 70 };
        let mut whole = frame_of(300, &[WHITE; 300 * 120]);
        let mut part = white_frame();
        marker.draw(&mut FrameCanvas::new(&mut whole, Point::default(), &screen, &fonts));
        marker.draw(&mut FrameCanvas::new(&mut part, piece.origin(), &screen, &fonts));
        let inside = (0..20).flat_map(|y| (0..20).map(move |x| Point { x, y }));
        let differing: Vec<Point> =
            inside.filter(|at| pixel_at(&part, *at) != pixel_at(&whole, at.translated(piece.origin()))).collect();

        assert!(differing.is_empty(), "{differing:?}");
        assert_ne!(pixel_at(&part, Point { x: 10, y: 10 }), WHITE);
    }

    #[test]
    fn a_marker_lets_the_screen_show_through() {
        let mut frame = white_frame();
        draw(&mut frame, Stroke::Marker, Point { x: 102, y: 210 }, Point { x: 118, y: 210 });
        let marked = pixel_at(&frame, Point { x: 10, y: 10 });

        assert_ne!(marked, WHITE);
        assert_ne!(marked & 0x00FF_FFFF, BGRA_RED & 0x00FF_FFFF);
    }

    #[test]
    fn a_marker_leaves_dark_text_under_it_dark() {
        let mut page = [WHITE; 400];
        page[210] = 0xFF00_0000;
        let mut frame = frame_of(20, &page);
        draw(&mut frame, Stroke::Marker, Point { x: 102, y: 210 }, Point { x: 118, y: 210 });

        assert_eq!(pixel_at(&frame, Point { x: 10, y: 10 }) & COLOR_BITS, 0);
    }

    #[test]
    fn a_marker_on_a_dark_ground_lightens_it_and_keeps_light_text_light() {
        let dark = 0xFF1E_1F22;
        let mut page = [dark; 400];
        page[215] = WHITE;
        let mut frame = frame_of(20, &page);
        draw(&mut frame, Stroke::Marker, Point { x: 102, y: 210 }, Point { x: 118, y: 210 });

        assert!(pixel_at(&frame, Point { x: 10, y: 10 }) & COLOR_BITS > dark & COLOR_BITS);
        assert_eq!(pixel_at(&frame, Point { x: 15, y: 10 }) & COLOR_BITS, WHITE);
    }

    fn mark(paint: fn(&mut FrameCanvas, &[Point], Ink)) -> Frame {
        let mut frame = white_frame();
        let screen = screen_under(&frame);
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let points = [Point { x: 104, y: 210 }, Point { x: 112, y: 210 }];
        paint(
            &mut FrameCanvas::new(&mut frame, ORIGIN, &screen, &fonts),
            &points,
            Ink { color: RED, width: 16, opacity: FULL_OPACITY },
        );

        frame
    }

    #[test]
    fn a_square_marker_ends_past_the_reach_of_a_round_one() {
        let corner = Point { x: 19, y: 3 };
        let square = mark(|canvas, points, ink| canvas.highlight_square(points, ink));
        let round = mark(|canvas, points, ink| canvas.highlight(points, ink));

        assert_ne!(pixel_at(&square, corner) & COLOR_BITS, WHITE);
        assert_eq!(pixel_at(&round, corner) & COLOR_BITS, WHITE);
    }

    #[test]
    fn pixelating_paints_each_block_with_the_screen_average_where_this_frame_sits() {
        let screen = frame_of(4, &[0x10, 0x30, 0x50, 0x50, 0x10, 0x30, 0x50, 0x50]);
        let mut scene = Frame::blank(Size { width: 2, height: 2 }).unwrap();
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let area = Rect { left: 0, top: 0, right: 4, bottom: 2 };
        FrameCanvas::new(&mut scene, Point { x: 1, y: 0 }, &screen, &fonts).pixelate(area, 2);
        let (first_block, second_block) = (0xFF00_0020, 0xFF00_0050);

        assert_eq!(scene.pixels(), &[first_block, second_block, first_block, second_block]);
    }

    #[test]
    fn blurring_softens_the_screen_under_the_area_and_leaves_the_rest() {
        let stripes: Vec<u32> = (0..400).map(|index| [0xFF00_0000, 0xFFFF_FFFF][index % 2]).collect();
        let screen = frame_of(20, &stripes);
        let mut scene = frame_of(20, &stripes);
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let area = Rect { left: 0, top: 0, right: 10, bottom: 20 };
        FrameCanvas::new(&mut scene, Point::default(), &screen, &fonts).blur(area, 2);
        let is_gray = |pixel: u32| (0x60..0xA0).contains(&(pixel & 0xFF));

        assert!((2..8).all(|x| is_gray(pixel_at(&scene, Point { x, y: 10 }))));
        assert_eq!(pixel_at(&scene, Point { x: 14, y: 10 }), 0xFF00_0000);
        assert_eq!(pixel_at(&scene, Point { x: 15, y: 10 }), 0xFFFF_FFFF);
    }

    #[test]
    fn blurring_in_a_small_piece_matches_that_piece_of_the_whole_blur() {
        let gradient: Vec<u32> = (0..400u32).map(|index| 0xFF00_0000 | (index * 37 % 256) << 8).collect();
        let screen = frame_of(20, &gradient);
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let area = Rect { left: 1, top: 1, right: 19, bottom: 19 };
        let piece = Rect { left: 8, top: 6, right: 12, bottom: 10 };
        let mut whole = frame_of(20, &gradient);
        let mut part = Frame::blank(piece.size()).unwrap();
        FrameCanvas::new(&mut whole, Point::default(), &screen, &fonts).blur(area, 3);
        FrameCanvas::new(&mut part, piece.origin(), &screen, &fonts).blur(area, 3);
        let inside = (0..4).flat_map(|y| (0..4).map(move |x| Point { x, y }));
        let differing: Vec<Point> =
            inside.filter(|at| pixel_at(&part, *at) != pixel_at(&whole, at.translated(piece.origin()))).collect();

        assert!(differing.is_empty(), "{differing:?}");
    }

    #[test]
    fn written_text_changes_pixels_near_its_corner_only() {
        let mut frame = Frame::blank(Size { width: 60, height: 30 }).unwrap();
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let font = Font { color: PALETTE[5], height: 20 };
        let screen = white_frame();
        FrameCanvas::new(&mut frame, ORIGIN, &screen, &fonts).write(Point { x: 100, y: 200 }, "W", font);
        let lit = frame.image().bgra_pixels.iter().filter(|pixel| **pixel & 0x00FF_FFFF != 0).count();

        assert!(lit > 0);
        assert_eq!(pixel_at(&frame, Point { x: 59, y: 29 }), 0);
    }
}
