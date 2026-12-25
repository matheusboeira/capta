mod arrow;
mod badge;
mod blur;
mod ellipse;
mod extras;
mod freehand;
mod line;
mod magnifier;
mod measures;
mod notation;
mod pixelation;
mod rectangle;
mod span;
mod spotlight;
mod text;
pub mod wrapping;

pub use badge::Badge;
pub use extras::{EXTRAS, Extra, Extras};
pub use magnifier::{LEAST_ZOOM, Lens, MOST_ZOOM, ONCE, Stage};
pub use measures::Measures;
pub use notation::shape_from;
pub use span::Span;
pub use spotlight::unlit;
pub use text::{Backing, Text};

use self::{
    arrow::Arrow, blur::Blur, ellipse::Ellipse, freehand::Freehand, line::Line, magnifier::Magnifier,
    pixelation::Pixelation, rectangle::Rectangle, spotlight::Spotlight,
};
use super::geometry::{Point, Rect, Size, Vector};

pub const FULL_OPACITY: u8 = u8::MAX;
pub const FILL_OPACITY: u8 = 0x24;

const ANTIALIAS_MARGIN: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Color {
    pub fn from_bgra(pixel: u32) -> Color {
        let [blue, green, red, _] = pixel.to_le_bytes();

        Color { red, green, blue }
    }

    pub const fn opaque(self) -> u32 {
        u32::from_be_bytes([0xFF, self.red, self.green, self.blue])
    }

    pub fn number(self) -> u32 {
        u32::from_be_bytes([0, self.red, self.green, self.blue])
    }

    pub fn contrasting(self) -> Color {
        let channels = [self.red, self.green, self.blue].map(u32::from);
        let luma: u32 = channels.into_iter().zip(LUMA_WEIGHTS).map(|(channel, weight)| channel * weight).sum();

        CONTRASTS[usize::from(luma > BRIGHT_LUMA)]
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn rgb(self) -> String {
        format!("rgb({}, {}, {})", self.red, self.green, self.blue)
    }

    pub fn hsl(self) -> String {
        let [red, green, blue] = [self.red, self.green, self.blue].map(|channel| f32::from(channel) / CHANNEL_MAX);
        let (max, min) = (red.max(green).max(blue), red.min(green).min(blue));
        let lightness = (max + min) / 2.0;
        let hue = hue_of([red, green, blue], max, max - min).round() as u32 % FULL_TURN;
        let saturation = percent(saturation_of(max - min, lightness));

        format!("hsl({hue}, {saturation}%, {}%)", percent(lightness))
    }
}

pub fn hue_of([red, green, blue]: [f32; 3], max: f32, chroma: f32) -> f32 {
    if chroma == 0.0 {
        return 0.0;
    }

    if max == red {
        return SIXTH_OF_A_TURN * ((green - blue) / chroma).rem_euclid(6.0);
    }

    if max == green {
        return SIXTH_OF_A_TURN * ((blue - red) / chroma + 2.0);
    }

    SIXTH_OF_A_TURN * ((red - green) / chroma + 4.0)
}

fn saturation_of(chroma: f32, lightness: f32) -> f32 {
    if chroma == 0.0 {
        return 0.0;
    }

    chroma / (1.0 - (2.0 * lightness - 1.0).abs())
}

fn percent(fraction: f32) -> u32 {
    (fraction * 100.0).round() as u32
}

const CONTRASTS: [Color; 2] =
    [Color { red: 0xFF, green: 0xFF, blue: 0xFF }, Color { red: 0x11, green: 0x11, blue: 0x11 }];
const LUMA_WEIGHTS: [u32; 3] = [299, 587, 114];
const BRIGHT_LUMA: u32 = 160_000;
const CHANNEL_MAX: f32 = 255.0;
const SIXTH_OF_A_TURN: f32 = 60.0;
const FULL_TURN: u32 = 360;

pub const PALETTE: [Color; 7] = [
    Color { red: 0xE5, green: 0x39, blue: 0x35 },
    Color { red: 0xFD, green: 0xD8, blue: 0x35 },
    Color { red: 0x43, green: 0xA0, blue: 0x47 },
    Color { red: 0x1E, green: 0x88, blue: 0xE5 },
    Color { red: 0x9C, green: 0x4D, blue: 0xE0 },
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    pub step: i32,
    pub least: i32,
    pub most: i32,
}

impl Sizes {
    pub fn stepped(self, size: i32, steps: i32) -> i32 {
        (size + steps * self.step).clamp(self.least.min(size), self.most.max(size))
    }

    pub fn times(self, factor: i32) -> Sizes {
        Sizes {
            step: self.step * factor,
            least: self.least * factor,
            most: self.most * factor,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thickening {
    pub steps: i32,
    pub stroke: Sizes,
    pub text: Sizes,
    pub badge: Sizes,
    pub zoom: Sizes,
}

pub trait Canvas {
    fn stroke(&mut self, points: &[Point], ink: Ink);
    fn highlight(&mut self, points: &[Point], ink: Ink);
    fn highlight_square(&mut self, points: &[Point], ink: Ink);
    fn stroke_rectangle(&mut self, area: Rect, ink: Ink);
    fn stroke_rounded(&mut self, area: Rect, radius: i32, ink: Ink);
    fn stroke_ellipse(&mut self, area: Rect, ink: Ink);
    fn fill_triangle(&mut self, corners: [Vector; 3], color: Color);
    fn fill_circle(&mut self, area: Rect, color: Color, opacity: u8);
    fn fill_rounded(&mut self, area: Rect, radius: i32, color: Color);
    fn tint_box(&mut self, area: Rect, radius: i32, color: Color, opacity: u8);
    fn tint_oval(&mut self, area: Rect, color: Color, opacity: u8);
    fn write(&mut self, at: Point, text: &str, font: Font);
    fn write_rim(&mut self, at: Point, text: &str, font: Font, reach: i32);
    fn write_centered(&mut self, area: Rect, text: &str, font: Font);
    fn pixelate(&mut self, area: Rect, block: i32);
    fn blur(&mut self, area: Rect, radius: i32);
    fn magnify(&mut self, lens: &Lens);
}

pub type Measure<'a> = &'a dyn Fn(&str, i32) -> Size;

pub trait Shape: Send + Sync {
    fn extend(&mut self, to: Point) -> Rect;
    fn bounds(&self) -> Rect;
    fn is_visible(&self) -> bool;
    fn draw(&self, canvas: &mut dyn Canvas);
    fn is_hit(&self, at: Point, slop: i32) -> bool;
    fn reshaped(&self, to: Rect, measure: Measure<'_>) -> Box<dyn Shape>;
    fn recolored(&self, color: Color) -> Box<dyn Shape>;
    fn color(&self) -> Option<Color>;
    fn tool(&self) -> Tool;
    fn thickened(&self, by: Thickening, measure: Measure<'_>) -> Box<dyn Shape>;

    fn thickness(&self) -> Option<i32> {
        None
    }

    fn constrained(&self, to: Point) -> Point {
        to
    }

    fn staged(&self, _stage: Stage) -> Option<Box<dyn Shape>> {
        None
    }

    fn outlined(&self) -> Rect {
        self.bounds()
    }

    fn detail(&self) -> Option<Rect> {
        None
    }

    fn hides(&self) -> bool {
        false
    }

    fn pulled(&self, _grab: Point, _to: Point, _room: Rect) -> Option<Box<dyn Shape>> {
        None
    }

    fn frame(&self) -> Rect {
        self.bounds()
    }

    fn framed(&self, to: Rect, measure: Measure<'_>) -> Box<dyn Shape> {
        self.reshaped(to, measure)
    }

    fn extend_straight(&mut self, to: Point) -> Rect {
        let end = self.constrained(to);

        self.extend(end)
    }

    fn guide(&self) -> Option<Span> {
        let ends = self.ends()?;
        let [from, to, ..] = ends[..] else {
            return None;
        };

        Some(Span { from, to })
    }

    fn ends(&self) -> Option<Vec<Point>> {
        None
    }

    fn with_end(&self, _end: usize, _at: Point) -> Option<Box<dyn Shape>> {
        None
    }

    fn constrained_end(&self, _end: usize, to: Point) -> Point {
        to
    }

    fn pointer(&self) -> Option<Point> {
        None
    }

    fn rim_toward(&self, _at: Point, _reach: i32) -> Option<Point> {
        None
    }

    fn with_pointer(&self, _at: Point) -> Option<Box<dyn Shape>> {
        None
    }

    fn editable_text(&self) -> Option<Text> {
        None
    }

    fn noted(&self) -> Option<String> {
        None
    }

    fn number(&self) -> Option<usize> {
        None
    }

    fn with_number(&self, _number: usize) -> Option<Box<dyn Shape>> {
        None
    }

    fn spotlit(&self) -> Option<Rect> {
        None
    }

    fn extras(&self) -> Option<Extras> {
        None
    }

    fn with_extras(&self, _extras: Extras) -> Option<Box<dyn Shape>> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Stroke(Stroke),
    Text,
    Badge,
    Measure,
    Select,
    Strip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Pen,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Marker,
    Pixelate,
    Spotlight,
    Blur,
    Magnifier,
}

impl Stroke {
    pub fn start(self, at: Point, ink: Ink) -> Box<dyn Shape> {
        match self {
            Stroke::Pen => Box::new(Freehand::pen(at, ink)),
            Stroke::Marker => Box::new(Freehand::marker(at, ink)),
            Stroke::Line => Box::new(Line::new(at, ink)),
            Stroke::Arrow => Box::new(Arrow::new(at, ink)),
            Stroke::Rectangle => Box::new(Rectangle::new(at, ink)),
            Stroke::Ellipse => Box::new(Ellipse::new(at, ink)),
            Stroke::Pixelate => Box::new(Pixelation::new(at, ink)),
            Stroke::Spotlight => Box::new(Spotlight::new(at)),
            Stroke::Blur => Box::new(Blur::new(at, ink)),
            Stroke::Magnifier => Box::new(Magnifier::new(at)),
        }
    }
}

fn thicker(ink: Ink, by: Thickening) -> Ink {
    Ink { width: by.stroke.stepped(ink.width, by.steps), ..ink }
}

fn reach(ink: Ink) -> i32 {
    ink.width / 2 + ANTIALIAS_MARGIN
}

pub fn runs_touching(points: &[Point], ink: Ink, area: Rect) -> Vec<&[Point]> {
    let touches = |pair: &[Point]| Rect::spanning(pair[0], pair[1]).inflated(reach(ink)).intersection(area).is_some();
    let segments: Vec<(usize, bool)> = points.windows(2).map(touches).enumerate().collect();

    segments
        .chunk_by(|before, after| before.1 == after.1)
        .filter(|run| run[0].1)
        .map(|run| &points[run[0].0..run[run.len() - 1].0 + 2])
        .collect()
}

fn is_near_path(points: &[Point], at: Point, distance: i32) -> bool {
    let single = points.iter().take(1).map(|point| (*point, *point));
    let segments = points.windows(2).map(|pair| (pair[0], pair[1]));

    single.chain(segments).any(|(from, to)| at.is_near_segment(from, to, distance))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const RED: Color = PALETTE[0];

    #[test]
    fn a_screen_pixel_reads_as_an_uppercase_hex_color() {
        assert_eq!(Color::from_bgra(0xFF12_34AB).hex(), "#1234AB");
    }

    #[test]
    fn words_over_a_color_are_dark_only_on_the_bright_ones() {
        let [white, dark] = CONTRASTS;

        assert_eq!(PALETTE.map(Color::contrasting), [white, dark, white, white, white, dark, white]);
    }

    #[test]
    fn a_color_is_written_as_css_rgb_and_hsl() {
        let orange = Color::from_bgra(0xFFF9_7316);

        assert_eq!(orange.rgb(), "rgb(249, 115, 22)");
        assert_eq!(orange.hsl(), "hsl(25, 95%, 53%)");
        assert_eq!(Color::from_bgra(0xFF00_0000).hsl(), "hsl(0, 0%, 0%)");
        assert_eq!(Color::from_bgra(0xFFFF_FFFF).hsl(), "hsl(0, 0%, 100%)");
        assert_eq!(Color::from_bgra(0xFF80_8080).hsl(), "hsl(0, 0%, 50%)");
        assert_eq!(Color::from_bgra(0xFF00_00FF).hsl(), "hsl(240, 100%, 50%)");
        assert_eq!(Color::from_bgra(0xFF00_FF00).hsl(), "hsl(120, 100%, 50%)");
        assert_eq!(Color::from_bgra(0xFFFF_0080).hsl(), "hsl(330, 100%, 50%)");
        assert_eq!(Color::from_bgra(0xFFFF_00FF).hsl(), "hsl(300, 100%, 50%)");
    }

    #[test]
    fn only_the_runs_of_a_stroke_near_the_painted_area_are_drawn() {
        let points = [(0, 0), (100, 0), (100, 100), (0, 100), (0, 10)].map(|(x, y)| Point { x, y });
        let ink = Ink { color: RED, width: 4, opacity: FULL_OPACITY };
        let near_the_left = Rect { left: -5, top: 40, right: 5, bottom: 60 };
        let near_the_top_left = Rect { left: -5, top: -5, right: 5, bottom: 15 };

        assert_eq!(runs_touching(&points, ink, near_the_left), vec![&points[3..5]]);
        assert_eq!(runs_touching(&points, ink, near_the_top_left), vec![&points[0..2], &points[3..5]]);
        assert!(runs_touching(&points, ink, Rect { left: 40, top: 40, right: 60, bottom: 60 }).is_empty());
    }

    #[derive(Debug, PartialEq)]
    pub enum Drawn {
        Stroke(Vec<Point>, Ink),
        Highlight(Vec<Point>, Ink),
        SquareHighlight(Vec<Point>, Ink),
        Rectangle(Rect, Ink),
        RoundedRectangle(Rect, i32, Ink),
        Ellipse(Rect, Ink),
        TintedBox(Rect, i32, Color, u8),
        TintedOval(Rect, Color, u8),
        Triangle([Vector; 3], Color),
        Circle(Rect, Color, u8),
        Rounded(Rect, i32, Color),
        Text(Point, String, Font),
        Rim(Point, String, Font, i32),
        CenteredText(Rect, String, Font),
        Pixelated(Rect, i32),
        Blurred(Rect, i32),
        Magnified(Lens),
    }

    #[derive(Default)]
    pub struct RecordingCanvas {
        pub drawn: Vec<Drawn>,
    }

    impl Canvas for RecordingCanvas {
        fn stroke(&mut self, points: &[Point], ink: Ink) {
            self.drawn.push(Drawn::Stroke(points.to_vec(), ink));
        }

        fn highlight(&mut self, points: &[Point], ink: Ink) {
            self.drawn.push(Drawn::Highlight(points.to_vec(), ink));
        }

        fn highlight_square(&mut self, points: &[Point], ink: Ink) {
            self.drawn.push(Drawn::SquareHighlight(points.to_vec(), ink));
        }

        fn stroke_rectangle(&mut self, area: Rect, ink: Ink) {
            self.drawn.push(Drawn::Rectangle(area, ink));
        }

        fn stroke_rounded(&mut self, area: Rect, radius: i32, ink: Ink) {
            self.drawn.push(Drawn::RoundedRectangle(area, radius, ink));
        }

        fn stroke_ellipse(&mut self, area: Rect, ink: Ink) {
            self.drawn.push(Drawn::Ellipse(area, ink));
        }

        fn fill_triangle(&mut self, corners: [Vector; 3], color: Color) {
            self.drawn.push(Drawn::Triangle(corners, color));
        }

        fn fill_circle(&mut self, area: Rect, color: Color, opacity: u8) {
            self.drawn.push(Drawn::Circle(area, color, opacity));
        }

        fn fill_rounded(&mut self, area: Rect, radius: i32, color: Color) {
            self.drawn.push(Drawn::Rounded(area, radius, color));
        }

        fn tint_box(&mut self, area: Rect, radius: i32, color: Color, opacity: u8) {
            self.drawn.push(Drawn::TintedBox(area, radius, color, opacity));
        }

        fn tint_oval(&mut self, area: Rect, color: Color, opacity: u8) {
            self.drawn.push(Drawn::TintedOval(area, color, opacity));
        }

        fn write(&mut self, at: Point, text: &str, font: Font) {
            self.drawn.push(Drawn::Text(at, text.to_owned(), font));
        }

        fn write_rim(&mut self, at: Point, text: &str, font: Font, reach: i32) {
            self.drawn.push(Drawn::Rim(at, text.to_owned(), font, reach));
        }

        fn write_centered(&mut self, area: Rect, text: &str, font: Font) {
            self.drawn.push(Drawn::CenteredText(area, text.to_owned(), font));
        }

        fn pixelate(&mut self, area: Rect, block: i32) {
            self.drawn.push(Drawn::Pixelated(area, block));
        }

        fn blur(&mut self, area: Rect, radius: i32) {
            self.drawn.push(Drawn::Blurred(area, radius));
        }

        fn magnify(&mut self, lens: &Lens) {
            self.drawn.push(Drawn::Magnified(*lens));
        }
    }

    pub fn ink(width: i32) -> Ink {
        Ink { color: RED, width, opacity: FULL_OPACITY }
    }

    pub fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    pub fn colors_of(shape: &(dyn Shape + 'static)) -> Vec<Color> {
        let colors = drawing_of(shape).into_iter().filter_map(|drawn| match drawn {
            Drawn::Stroke(_, ink)
            | Drawn::Highlight(_, ink)
            | Drawn::SquareHighlight(_, ink)
            | Drawn::Rectangle(_, ink)
            | Drawn::RoundedRectangle(_, _, ink)
            | Drawn::Ellipse(_, ink) => Some(ink.color),
            Drawn::Triangle(_, color)
            | Drawn::Circle(_, color, _)
            | Drawn::Rounded(_, _, color)
            | Drawn::TintedBox(_, _, color, _)
            | Drawn::TintedOval(_, color, _) => Some(color),
            Drawn::Text(_, _, font) | Drawn::CenteredText(_, _, font) => Some(font.color),
            Drawn::Pixelated(..) | Drawn::Blurred(..) | Drawn::Magnified(_) | Drawn::Rim(..) => None,
        });

        colors.collect()
    }

    pub fn drawing_of(shape: &dyn Shape) -> Vec<Drawn> {
        let mut canvas = RecordingCanvas::default();
        shape.draw(&mut canvas);

        canvas.drawn
    }

    #[test]
    fn stepping_stays_within_the_limits_but_lets_a_size_beyond_them_come_back() {
        let sizes = Sizes { step: 2, least: 2, most: 10 };

        assert_eq!(sizes.stepped(4, 1), 6);
        assert_eq!(sizes.stepped(10, 1), 10);
        assert_eq!(sizes.stepped(2, -1), 2);
        assert_eq!(sizes.stepped(30, 1), 30);
        assert_eq!(sizes.stepped(30, -1), 28);
        assert_eq!(sizes.times(4), Sizes { step: 8, least: 8, most: 40 });
    }

    pub fn no_measure(_text: &str, _height: i32) -> Size {
        Size::default()
    }

    #[test]
    fn every_stroke_tool_is_hit_on_its_line_and_fills_the_box_it_is_reshaped_to() {
        let (end, side) = (point(60, 41), point(60, 25));

        let tools = [
            (Stroke::Pen, end),
            (Stroke::Line, end),
            (Stroke::Arrow, end),
            (Stroke::Rectangle, end),
            (Stroke::Ellipse, side),
            (Stroke::Marker, end),
            (Stroke::Pixelate, end),
            (Stroke::Spotlight, end),
            (Stroke::Blur, end),
        ];

        for (tool, on_line) in tools {
            let mut shape = tool.start(point(10, 10), ink(2));
            shape.extend(point(60, 40));
            let moved = shape.reshaped(shape.bounds().translated(point(100, 5)), &no_measure);
            let grown = Rect { right: shape.bounds().right + 50, ..shape.bounds() };

            assert!(shape.is_hit(on_line, 2));
            assert!(!shape.is_hit(point(300, 300), 2));
            assert!(moved.is_hit(point(on_line.x + 100, on_line.y + 5), 2));
            assert_eq!(moved.bounds(), shape.bounds().translated(point(100, 5)));
            assert_eq!(shape.reshaped(grown, &no_measure).bounds(), grown);
            assert!(colors_of(shape.recolored(PALETTE[3]).as_ref()).iter().all(|color| *color == PALETTE[3]));
        }
    }

    #[test]
    fn every_stroke_tool_starts_a_shape_that_draws_itself() {
        let tools = [
            Stroke::Pen,
            Stroke::Line,
            Stroke::Arrow,
            Stroke::Rectangle,
            Stroke::Ellipse,
            Stroke::Marker,
            Stroke::Pixelate,
            Stroke::Blur,
            Stroke::Magnifier,
        ];

        for tool in tools {
            let mut shape = tool.start(point(10, 10), ink(2));
            shape.extend(point(60, 40));

            assert!(shape.is_visible());
            assert!(!drawing_of(shape.as_ref()).is_empty());
        }
    }
}
