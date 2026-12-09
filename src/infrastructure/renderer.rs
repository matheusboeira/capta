use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Shader, Stroke, Transform};
use windows::Win32::Graphics::Gdi::{DT_NOCLIP, DT_NOPREFIX, SetBkMode, SetTextColor, TRANSPARENT};

use super::{
    fonts::Fonts,
    frame::Frame,
    gdi::{colorref, draw_text, win_rect, with_selected},
};
use crate::domain::{
    geometry::{Point, Rect, Size, Vector},
    shapes::{Canvas, Color, FULL_OPACITY, Font, Ink},
};

const CIRCLE_CONTROL: f32 = 0.552_284_7;

pub struct FrameCanvas<'a> {
    frame: &'a mut Frame,
    origin: Point,
    screen: &'a Frame,
    fonts: &'a Fonts,
}

impl<'a> FrameCanvas<'a> {
    pub fn new(frame: &'a mut Frame, origin: Point, screen: &'a Frame, fonts: &'a Fonts) -> FrameCanvas<'a> {
        FrameCanvas { frame, origin, screen, fonts }
    }

    fn transform(&self) -> Transform {
        Transform::from_translate(-self.origin.x as f32, -self.origin.y as f32)
    }

    fn stroke_path(&mut self, path: &Path, ink: Ink, line_join: LineJoin) {
        let transform = self.transform();

        let stroke = Stroke {
            width: ink.width as f32,
            line_cap: LineCap::Round,
            line_join,
            ..Default::default()
        };

        let Some(mut pixmap) = self.frame.pixmap() else {
            return;
        };

        pixmap.stroke_path(path, &paint_of(ink.color, ink.opacity), &stroke, transform, None);
    }
}

impl Canvas for FrameCanvas<'_> {
    fn stroke(&mut self, points: &[Point], ink: Ink) {
        let Some(path) = polyline(points.iter().map(|point| Vector::from(*point))) else {
            return;
        };

        self.stroke_path(&path, ink, LineJoin::Round);
    }

    fn stroke_rectangle(&mut self, area: Rect, ink: Ink) {
        let Some(path) = polygon(area.corners().map(Vector::from)) else {
            return;
        };

        self.stroke_path(&path, ink, LineJoin::Miter);
    }

    fn fill_triangle(&mut self, corners: [Vector; 3], color: Color) {
        let transform = self.transform();

        let Some(path) = polygon(corners) else {
            return;
        };

        let Some(mut pixmap) = self.frame.pixmap() else {
            return;
        };

        pixmap.fill_path(&path, &paint_of(color, FULL_OPACITY), FillRule::Winding, transform, None);
    }

    fn write(&mut self, at: Point, text: &str, font: Font) {
        let corner = Point { x: at.x - self.origin.x, y: at.y - self.origin.y };
        let mut area = win_rect(Rect::sized(corner, Size::default()));
        let dc = self.frame.dc();

        unsafe {
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, colorref(font.color));
        }

        with_selected(dc, self.fonts.font(font.height).into(), || {
            draw_text(dc, text, &mut area, DT_NOCLIP | DT_NOPREFIX)
        });
    }

    fn pixelate(&mut self, area: Rect, block: i32) {
        let visible = Rect::sized(self.origin, self.frame.size());

        for tile in area.blocks(block, visible) {
            let color = self.screen.average(tile);
            let Some(shown) = tile.intersection(visible) else {
                continue;
            };

            self.frame.fill(shown, self.origin, color);
        }
    }
}

pub(super) fn paint_of(color: Color, opacity: u8) -> Paint<'static> {
    let bgra_order = tiny_skia::Color::from_rgba8(color.blue, color.green, color.red, opacity);

    Paint {
        shader: Shader::SolidColor(bgra_order),
        anti_alias: true,
        ..Paint::default()
    }
}

fn traced(points: impl IntoIterator<Item = Vector>) -> Option<PathBuilder> {
    let mut points = points.into_iter();
    let first = points.next()?;
    let mut builder = PathBuilder::new();
    builder.move_to(first.x, first.y);

    for point in points {
        builder.line_to(point.x, point.y);
    }

    Some(builder)
}

fn polyline(points: impl IntoIterator<Item = Vector>) -> Option<Path> {
    traced(points)?.finish()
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
            shapes::{PALETTE, Stroke},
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

    fn draw(frame: &mut Frame, stroke: Stroke, from: Point, to: Point) {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let screen = white_frame();
        let mut shape = stroke.start(from, Ink { color: RED, width: 4, opacity: FULL_OPACITY });
        shape.extend(to);
        shape.draw(&mut FrameCanvas::new(frame, ORIGIN, &screen, &fonts));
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
    fn a_marker_lets_the_screen_show_through() {
        let mut frame = white_frame();
        draw(&mut frame, Stroke::Marker, Point { x: 102, y: 210 }, Point { x: 118, y: 210 });
        let marked = pixel_at(&frame, Point { x: 10, y: 10 });

        assert_ne!(marked, WHITE);
        assert_ne!(marked & 0x00FF_FFFF, BGRA_RED & 0x00FF_FFFF);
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
    fn written_text_changes_pixels_near_its_corner_only() {
        let mut frame = Frame::blank(Size { width: 60, height: 30 }).unwrap();
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let font = Font { color: PALETTE[4], height: 20 };
        let screen = white_frame();
        FrameCanvas::new(&mut frame, ORIGIN, &screen, &fonts).write(Point { x: 100, y: 200 }, "W", font);
        let lit = frame.image().bgra_pixels.iter().filter(|pixel| **pixel & 0x00FF_FFFF != 0).count();

        assert!(lit > 0);
        assert_eq!(pixel_at(&frame, Point { x: 59, y: 29 }), 0);
    }
}
