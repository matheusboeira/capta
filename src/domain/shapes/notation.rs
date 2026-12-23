use std::str::SplitWhitespace;

use super::{
    Backing, Badge, Color, Extras, Font, Ink, Shape, Span, Stroke, Text, arrow::Arrow, blur::Blur, ellipse::Ellipse,
    freehand::Freehand, line::Line, magnifier::Magnifier, pixelation::Pixelation, rectangle::Rectangle,
    spotlight::Spotlight,
};
use crate::domain::geometry::{Point, Scale, Size};

pub type Words<'a> = SplitWhitespace<'a>;

type Reader = fn(&mut Words<'_>) -> Option<Box<dyn Shape>>;

const READERS: [(&str, Reader); 12] = [
    ("pen", |words| Freehand::read(Stroke::Pen, words)),
    ("marker", |words| Freehand::read(Stroke::Marker, words)),
    ("line", Line::read),
    ("arrow", Arrow::read),
    ("rectangle", Rectangle::read),
    ("ellipse", Ellipse::read),
    ("pixelate", Pixelation::read),
    ("blur", Blur::read),
    ("spotlight", Spotlight::read),
    ("magnifier", Magnifier::read),
    ("text", Text::read),
    ("badge", Badge::read),
];
const NOTHING: &str = "-";
const SOMETHING: &str = "+";
const TEXT_START: char = '"';
const CODE_START: char = '\\';
const CODE_END: char = ';';
const CODE_RADIX: u32 = 16;

pub trait Notation {
    fn write(&self, words: &mut Vec<String>);

    fn read(words: &mut Words<'_>) -> Option<Self>
    where
        Self: Sized;
}

pub fn noted(name: &str, parts: &[&dyn Notation]) -> Option<String> {
    let mut words = vec![name.to_owned()];
    parts.iter().for_each(|part| part.write(&mut words));

    Some(words.join(" "))
}

pub fn shape_from(note: &str) -> Option<Box<dyn Shape>> {
    let mut words = note.split_whitespace();
    let name = words.next()?;
    let (_, read) = READERS.iter().find(|(known, _)| *known == name)?;
    let shape = read(&mut words)?;

    words.next().is_none().then_some(shape)
}

impl Notation for i32 {
    fn write(&self, words: &mut Vec<String>) {
        words.push(self.to_string());
    }

    fn read(words: &mut Words<'_>) -> Option<i32> {
        words.next()?.parse().ok()
    }
}

impl Notation for usize {
    fn write(&self, words: &mut Vec<String>) {
        words.push(self.to_string());
    }

    fn read(words: &mut Words<'_>) -> Option<usize> {
        words.next()?.parse().ok()
    }
}

impl Notation for u8 {
    fn write(&self, words: &mut Vec<String>) {
        words.push(self.to_string());
    }

    fn read(words: &mut Words<'_>) -> Option<u8> {
        words.next()?.parse().ok()
    }
}

impl Notation for String {
    fn write(&self, words: &mut Vec<String>) {
        let coded = self.chars().map(|letter| match letter.is_whitespace() || letter == CODE_START {
            true => format!("{CODE_START}{:x}{CODE_END}", u32::from(letter)),
            false => letter.to_string(),
        });

        words.push(format!("{TEXT_START}{}", coded.collect::<String>()));
    }

    fn read(words: &mut Words<'_>) -> Option<String> {
        let mut pieces = words.next()?.strip_prefix(TEXT_START)?.split(CODE_START);
        let mut text = pieces.next()?.to_owned();

        for piece in pieces {
            let (code, rest) = piece.split_once(CODE_END)?;
            text.push(char::from_u32(u32::from_str_radix(code, CODE_RADIX).ok()?)?);
            text.push_str(rest);
        }

        Some(text)
    }
}

impl Notation for Vec<Point> {
    fn write(&self, words: &mut Vec<String>) {
        self.len().write(words);
        self.iter().for_each(|point| point.write(words));
    }

    fn read(words: &mut Words<'_>) -> Option<Vec<Point>> {
        let count = usize::read(words)?;

        (0..count).map(|_| Point::read(words)).collect()
    }
}

impl Notation for Option<Point> {
    fn write(&self, words: &mut Vec<String>) {
        words.push([NOTHING, SOMETHING][usize::from(self.is_some())].to_owned());
        self.iter().for_each(|point| point.write(words));
    }

    fn read(words: &mut Words<'_>) -> Option<Option<Point>> {
        match words.next()? {
            NOTHING => Some(None),
            SOMETHING => Point::read(words).map(Some),
            _ => None,
        }
    }
}

impl Notation for Point {
    fn write(&self, words: &mut Vec<String>) {
        [self.x, self.y].iter().for_each(|side| side.write(words));
    }

    fn read(words: &mut Words<'_>) -> Option<Point> {
        Some(Point { x: i32::read(words)?, y: i32::read(words)? })
    }
}

impl Notation for Size {
    fn write(&self, words: &mut Vec<String>) {
        [self.width, self.height].iter().for_each(|side| side.write(words));
    }

    fn read(words: &mut Words<'_>) -> Option<Size> {
        Some(Size { width: i32::read(words)?, height: i32::read(words)? })
    }
}

impl Notation for Scale {
    fn write(&self, words: &mut Vec<String>) {
        self.dpi().write(words);
    }

    fn read(words: &mut Words<'_>) -> Option<Scale> {
        i32::read(words).map(Scale::from_dpi)
    }
}

impl Notation for Span {
    fn write(&self, words: &mut Vec<String>) {
        self.ends().iter().for_each(|end| end.write(words));
    }

    fn read(words: &mut Words<'_>) -> Option<Span> {
        Some(Span { from: Point::read(words)?, to: Point::read(words)? })
    }
}

impl Notation for Color {
    fn write(&self, words: &mut Vec<String>) {
        [self.red, self.green, self.blue].iter().for_each(|channel| channel.write(words));
    }

    fn read(words: &mut Words<'_>) -> Option<Color> {
        Some(Color {
            red: u8::read(words)?,
            green: u8::read(words)?,
            blue: u8::read(words)?,
        })
    }
}

impl Notation for Ink {
    fn write(&self, words: &mut Vec<String>) {
        self.color.write(words);
        self.width.write(words);
        self.opacity.write(words);
    }

    fn read(words: &mut Words<'_>) -> Option<Ink> {
        Some(Ink {
            color: Color::read(words)?,
            width: i32::read(words)?,
            opacity: u8::read(words)?,
        })
    }
}

impl Notation for Font {
    fn write(&self, words: &mut Vec<String>) {
        self.color.write(words);
        self.height.write(words);
    }

    fn read(words: &mut Words<'_>) -> Option<Font> {
        Some(Font { color: Color::read(words)?, height: i32::read(words)? })
    }
}

impl Notation for Extras {
    fn write(&self, words: &mut Vec<String>) {
        self.bits().write(words);
    }

    fn read(words: &mut Words<'_>) -> Option<Extras> {
        u8::read(words).map(Extras::from_bits)
    }
}

impl Notation for Backing {
    fn write(&self, words: &mut Vec<String>) {
        (*self as u8).write(words);
    }

    fn read(words: &mut Words<'_>) -> Option<Backing> {
        match u8::read(words)? {
            0 => Some(Backing::Bare),
            1 => Some(Backing::Plate),
            2 => Some(Backing::Outline),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{EXTRAS, PALETTE, tests::drawing_of};

    const AT: Point = Point { x: -12, y: 40 };
    const STROKES: [Stroke; 10] = [
        Stroke::Pen,
        Stroke::Line,
        Stroke::Arrow,
        Stroke::Rectangle,
        Stroke::Ellipse,
        Stroke::Marker,
        Stroke::Pixelate,
        Stroke::Spotlight,
        Stroke::Blur,
        Stroke::Magnifier,
    ];

    fn strokes() -> Vec<Box<dyn Shape>> {
        let ink = Ink { color: PALETTE[3], width: 6, opacity: 200 };
        let every_extra = EXTRAS.into_iter().fold(Extras::NONE, Extras::toggled);

        let drawn = |stroke: Stroke| {
            let mut shape = stroke.start(AT, ink);
            shape.extend(Point { x: 90, y: 75 });
            shape.extend(Point { x: 160, y: 130 });
            let styled = shape.with_extras(every_extra);

            styled.into_iter().chain([shape])
        };

        STROKES.into_iter().flat_map(drawn).collect()
    }

    fn every_drawing() -> Vec<Box<dyn Shape>> {
        let mut text = Text::new(AT, Font { color: PALETTE[1], height: 22 }).on(Backing::Plate);
        text.write("Olá, \\mundo;\n\"ção\"  -");
        text.lay_out(&|_, _| Size { width: 120, height: 44 });
        let badge = Badge::new(AT, 7, PALETTE[2], 30);
        let pulled = badge.with_pointer(Point { x: 200, y: 90 }).unwrap();
        let arrow = Stroke::Arrow.start(AT, Ink { color: PALETTE[0], width: 4, opacity: 255 });
        let bent = arrow.with_end(1, Point { x: 100, y: 10 }).and_then(|arrow| arrow.with_end(2, AT)).unwrap();

        strokes().into_iter().chain([Box::new(text) as Box<dyn Shape>, Box::new(badge), pulled, bent]).collect()
    }

    #[test]
    fn every_drawing_comes_back_from_its_note_as_it_was() {
        for shape in every_drawing() {
            let note = shape.noted().unwrap();
            let read = shape_from(&note).unwrap();

            assert_eq!(read.noted().unwrap(), note);
            assert_eq!((read.tool(), read.bounds()), (shape.tool(), shape.bounds()), "{note}");
            assert_eq!(drawing_of(read.as_ref()), drawing_of(shape.as_ref()), "{note}");
            assert_eq!((read.extras(), read.number()), (shape.extras(), shape.number()), "{note}");
        }
    }

    #[test]
    fn a_drawing_moved_to_another_place_keeps_its_size() {
        let by = Point { x: -37, y: 211 };

        for shape in every_drawing() {
            let measured = shape.editable_text().map(|_| Size { width: 120, height: 44 }).unwrap_or_default();
            let moved = shape.reshaped(shape.bounds().translated(by), &|_, _| measured);
            let back = moved.reshaped(shape.bounds(), &|_, _| measured);

            assert_eq!(moved.bounds(), shape.bounds().translated(by));
            assert_eq!(back.noted(), shape.noted());
        }
    }

    #[test]
    fn a_note_cut_short_unknown_or_with_leftovers_gives_no_drawing() {
        for note in ["", "star 1 2", "line 1 2 3", "pen 0 1 2 3 4 5 0", "pen 1 5 5 1 2 3 4 5 0", "spotlight 1 2 3 4 5"]
        {
            assert!(shape_from(note).is_none(), "{note}");
        }

        assert!(shape_from("spotlight 1 2 3 4").is_some());
    }
}
