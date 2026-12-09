mod arrow;
mod freehand;
mod line;
mod rectangle;
mod span;
mod text;

pub use text::Text;

use self::{arrow::Arrow, freehand::Freehand, line::Line, rectangle::Rectangle};
use super::geometry::{Point, Rect, Vector};

pub const FULL_OPACITY: u8 = u8::MAX;
const ANTIALIAS_MARGIN: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

pub const PALETTE: [Color; 6] = [
    Color { red: 0xE5, green: 0x39, blue: 0x35 },
    Color { red: 0xFD, green: 0xD8, blue: 0x35 },
    Color { red: 0x43, green: 0xA0, blue: 0x47 },
    Color { red: 0x1E, green: 0x88, blue: 0xE5 },
    Color { red: 0xFF, green: 0xFF, blue: 0xFF },
    Color { red: 0x00, green: 0x00, blue: 0x00 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub color: Color,
    pub width: i32,
    pub opacity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    pub color: Color,
    pub height: i32,
}

pub trait Canvas {
    fn stroke(&mut self, points: &[Point], ink: Ink);
    fn stroke_rectangle(&mut self, area: Rect, ink: Ink);
    fn fill_triangle(&mut self, corners: [Vector; 3], color: Color);
    fn write(&mut self, at: Point, text: &str, font: Font);
}

pub trait Shape {
    fn extend(&mut self, to: Point) -> Rect;
    fn bounds(&self) -> Rect;
    fn is_visible(&self) -> bool;
    fn draw(&self, canvas: &mut dyn Canvas);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Stroke(Stroke),
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Pen,
    Line,
    Arrow,
    Rectangle,
    Marker,
}

impl Stroke {
    pub fn start(self, at: Point, ink: Ink) -> Box<dyn Shape> {
        match self {
            Stroke::Pen => Box::new(Freehand::pen(at, ink)),
            Stroke::Marker => Box::new(Freehand::marker(at, ink)),
            Stroke::Line => Box::new(Line::new(at, ink)),
            Stroke::Arrow => Box::new(Arrow::new(at, ink)),
            Stroke::Rectangle => Box::new(Rectangle::new(at, ink)),
        }
    }
}

fn reach(ink: Ink) -> i32 {
    ink.width / 2 + ANTIALIAS_MARGIN
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const RED: Color = PALETTE[0];

    #[derive(Debug, PartialEq)]
    pub enum Drawn {
        Stroke(Vec<Point>, Ink),
        Rectangle(Rect, Ink),
        Triangle([Vector; 3], Color),
        Text(Point, String, Font),
    }

    #[derive(Default)]
    pub struct RecordingCanvas {
        pub drawn: Vec<Drawn>,
    }

    impl Canvas for RecordingCanvas {
        fn stroke(&mut self, points: &[Point], ink: Ink) {
            self.drawn.push(Drawn::Stroke(points.to_vec(), ink));
        }

        fn stroke_rectangle(&mut self, area: Rect, ink: Ink) {
            self.drawn.push(Drawn::Rectangle(area, ink));
        }

        fn fill_triangle(&mut self, corners: [Vector; 3], color: Color) {
            self.drawn.push(Drawn::Triangle(corners, color));
        }

        fn write(&mut self, at: Point, text: &str, font: Font) {
            self.drawn.push(Drawn::Text(at, text.to_owned(), font));
        }
    }

    pub fn ink(width: i32) -> Ink {
        Ink { color: RED, width, opacity: FULL_OPACITY }
    }

    pub fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    pub fn drawing_of(shape: &dyn Shape) -> Vec<Drawn> {
        let mut canvas = RecordingCanvas::default();
        shape.draw(&mut canvas);

        canvas.drawn
    }

    #[test]
    fn every_stroke_tool_starts_a_shape_that_draws_itself() {
        let tools = [Stroke::Pen, Stroke::Line, Stroke::Arrow, Stroke::Rectangle, Stroke::Marker];

        for tool in tools {
            let mut shape = tool.start(point(10, 10), ink(2));
            shape.extend(point(60, 40));

            assert!(shape.is_visible());
            assert!(!drawing_of(shape.as_ref()).is_empty());
        }
    }
}
