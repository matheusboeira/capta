use std::ops::Range;

use super::notation::{Notation, Words, noted};
use super::wrapping::{Row, breaks_within, last_stop, rows_of, wrapped};
use super::{Canvas, Color, Font, Measure, Shape, Thickening, Tool};
use crate::domain::{
    geometry::{Point, Rect, Size},
    letters::letter_ends,
};

const EDITING_BOX_MARGIN: i32 = 3;
const MINIMUM_HEIGHT: i32 = 4;
const LEAST_WIDTH_IN_HEIGHTS: i32 = 3;
const ONE_LINE: &str = "x";
const LINE_END_SHARE: i32 = 4;
const RIM_SHARE: i32 = 11;
const LEAST_RIM: i32 = 2;
const PLATE_SIDE_SHARE: i32 = 3;
const PLATE_EDGE_SHARE: i32 = 6;
const PLATE_RADIUS_SHARE: i32 = 4;
const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const MARK: (Color, u8) = (Color { red: 0x3B, green: 0x82, blue: 0xF6 }, 0x61);
const MARK_ON_A_DARK_PLATE: (Color, u8) = (Color { red: 0, green: 0, blue: 0 }, 0x6B);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backing {
    #[default]
    Bare,
    Plate,
    Outline,
}

impl Backing {
    fn margin(self, height: i32) -> Size {
        match self {
            Backing::Bare => Size::default(),
            Backing::Plate => Size {
                width: height / PLATE_SIDE_SHARE,
                height: height / PLATE_EDGE_SHARE,
            },
            Backing::Outline => Size { width: rim(height), height: rim(height) },
        }
    }
}

#[derive(Clone)]
pub struct Text {
    at: Point,
    content: String,
    font: Font,
    backing: Backing,
    extent: Size,
    row_height: i32,
    limit: Option<i32>,
    breaks: Vec<usize>,
    marked: Vec<Rect>,
}

impl Text {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        let mut text = Text::new(Point::read(words)?, Font { color: Color::from_bgra(0), height: 0 });
        text.content = String::read(words)?;
        text.font = Font::read(words)?;
        text.backing = Backing::read(words)?;
        text.extent = Size::read(words)?;

        if let Some(limit) = words.next() {
            text.limit = Some(limit.parse().ok()?);
            text.breaks = words.map(|at| at.parse().ok()).collect::<Option<_>>()?;
        }

        let are_places = text.breaks.iter().all(|at| text.content.is_char_boundary(*at));

        (are_places && text.breaks.is_sorted()).then(|| Box::new(text) as Box<dyn Shape>)
    }

    pub fn new(at: Point, font: Font) -> Text {
        Text {
            at,
            content: String::new(),
            font,
            backing: Backing::default(),
            extent: Size::default(),
            row_height: 0,
            limit: None,
            breaks: Vec::new(),
            marked: Vec::new(),
        }
    }

    pub fn on(self, backing: Backing) -> Text {
        Text { backing, ..self }
    }

    pub fn backing(&self) -> Backing {
        self.backing
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn font(&self) -> Font {
        self.font
    }

    pub fn set_font(&mut self, font: Font) {
        self.font = font;
    }

    pub fn write(&mut self, content: &str) {
        self.content = content.to_owned();
    }

    pub fn lay_out(&mut self, measure: Measure<'_>) {
        let height = self.font.height;
        let width = |words: &str| measure(words, height).width;
        self.breaks = self.limit.map(|limit| breaks_within(&self.content, limit, &width)).unwrap_or_default();
        self.extent = measure(&self.shown(), height);
        self.row_height = measure(ONE_LINE, height).height;
    }

    pub fn fit(&mut self, room: i32) {
        let room = room.max(self.least_width());

        self.limit = match (self.breaks.is_empty(), self.limit) {
            (false, Some(limit)) => Some(limit.min(room)),
            _ => Some(room),
        };
    }

    pub fn widen(&mut self, width: i32) {
        self.limit = Some(width.max(self.least_width()));
    }

    pub fn at(&self) -> Point {
        self.at
    }

    pub fn moved(&self, by: Point) -> Text {
        Text { at: self.at.translated(by), ..self.clone() }
    }

    pub fn is_same(&self, other: &Text) -> bool {
        let placed = |text: &Text| (text.at, text.font, text.backing);

        placed(self) == placed(other) && self.content == other.content && self.breaks == other.breaks
    }

    pub fn words_box(&self) -> Rect {
        self.editing_box().deflated(EDITING_BOX_MARGIN)
    }

    pub fn caret(&self, at: usize, measure: Measure<'_>) -> Rect {
        let (index, row) = self.row_of(at);
        let across = self.width_of(row.start..at, measure);
        let top = self.at.y + index as i32 * self.row_height;
        let x = self.at.x + self.limit.map_or(across, |limit| across.min(limit));

        Rect { left: x, top, right: x, bottom: top + self.row_height }
    }

    pub fn ink(&self) -> Color {
        match self.backing {
            Backing::Plate => self.font.color.contrasting(),
            Backing::Bare | Backing::Outline => self.font.color,
        }
    }

    pub fn mark(&mut self, marked: Range<usize>, measure: Measure<'_>) {
        self.marked = self.marks(marked, measure);
    }

    pub fn has_marks(&self) -> bool {
        !self.marked.is_empty()
    }

    fn draw_marks(&self, canvas: &mut dyn Canvas) {
        let is_a_dark_plate = self.ink() == WHITE && self.backing == Backing::Plate;
        let (color, opacity) = [MARK, MARK_ON_A_DARK_PLATE][usize::from(is_a_dark_plate)];
        self.marked.iter().for_each(|mark| canvas.tint_box(*mark, 0, color, opacity));
    }

    fn marks(&self, marked: Range<usize>, measure: Measure<'_>) -> Vec<Rect> {
        let rows = self.rows().into_iter().enumerate();
        let touched = rows.filter(|(_, row)| !marked.is_empty() && row.start < marked.end && marked.start <= row.end);

        let mark = |(index, row): (usize, Row)| {
            let start = marked.start.max(row.start);
            let end = marked.end.min(self.last_stop(&row)).max(start);
            let line_end = i32::from(marked.end > row.end) * self.font.height / LINE_END_SHARE;
            let left = self.at.x + self.width_of(row.start..start, measure);
            let top = self.at.y + index as i32 * self.row_height;
            let width = self.width_of(row.start..end, measure) - self.width_of(row.start..start, measure);

            Rect::sized(Point { x: left, y: top }, Size { width: width.max(line_end), height: self.row_height })
        };

        touched.map(mark).collect()
    }

    pub fn place_near(&self, at: Point, measure: Measure<'_>) -> usize {
        let around = self.places_around(at, measure);
        let distance = |place: &usize| (self.caret(*place, measure).left - at.x).abs();

        around.into_iter().min_by_key(distance).unwrap_or_default()
    }

    pub fn letter_at(&self, at: Point, measure: Measure<'_>) -> usize {
        self.places_around(at, measure)[0]
    }

    pub fn row_ends(&self, at: usize) -> (usize, usize) {
        let (_, row) = self.row_of(at);

        (row.start, self.last_stop(&row))
    }

    pub fn place_in_the_row(&self, at: usize, rows_down: i32, measure: Measure<'_>) -> usize {
        let (index, _) = self.row_of(at);
        let wanted = index as i32 + rows_down;

        if wanted < 0 {
            return 0;
        }

        if wanted as usize >= self.rows().len() {
            return self.content.len();
        }

        let caret = self.caret(at, measure);

        self.place_near(Point { x: caret.left, y: caret.top + rows_down * self.row_height }, measure)
    }

    fn places_around(&self, at: Point, measure: Measure<'_>) -> [usize; 2] {
        let rows = self.rows();
        let wanted = (at.y - self.at.y).div_euclid(self.row_height.max(1)).max(0) as usize;
        let row = &rows[wanted.min(rows.len() - 1)];
        let words = &self.content[row.start..self.last_stop(row)];
        let stops: Vec<usize> = [0].into_iter().chain(letter_ends(words)).map(|end| row.start + end).collect();
        let across = at.x - self.at.x;
        let passed = stops.partition_point(|stop| self.width_of(row.start..*stop, measure) <= across);

        [passed.saturating_sub(1), passed.min(stops.len() - 1)].map(|index| stops[index])
    }

    fn row_of(&self, at: usize) -> (usize, Row) {
        let mut rows = self.rows().into_iter().enumerate();

        rows.rfind(|(_, row)| row.start <= at).unwrap_or_default()
    }

    fn rows(&self) -> Vec<Row> {
        rows_of(&self.content, &self.breaks)
    }

    fn last_stop(&self, row: &Row) -> usize {
        last_stop(&self.content, &self.breaks, row)
    }

    fn width_of(&self, part: Range<usize>, measure: Measure<'_>) -> i32 {
        measure(&self.content[part], self.font.height).width
    }

    fn shown(&self) -> String {
        wrapped(&self.content, &self.breaks)
    }

    fn least_width(&self) -> i32 {
        self.font.height * LEAST_WIDTH_IN_HEIGHTS
    }

    fn resized(&self, height: i32, measure: Measure<'_>) -> Text {
        let mut text = Text { font: Font { height, ..self.font }, ..self.clone() };
        text.lay_out(measure);

        text
    }

    pub fn editing_box(&self) -> Rect {
        let size = Size {
            width: self.extent.width.max(self.font.height),
            height: self.extent.height.max(self.font.height).max(self.row_height),
        };

        self.backed(size).inflated(EDITING_BOX_MARGIN)
    }

    fn backed(&self, size: Size) -> Rect {
        let margin = self.backing.margin(self.font.height);
        let origin = Point { x: self.at.x - margin.width, y: self.at.y - margin.height };

        Rect::sized(
            origin,
            Size {
                width: size.width + 2 * margin.width,
                height: size.height + 2 * margin.height,
            },
        )
    }
}

impl Shape for Text {
    fn extend(&mut self, _to: Point) -> Rect {
        Rect::sized(self.at, Size::default())
    }

    fn bounds(&self) -> Rect {
        self.backed(self.extent)
    }

    fn is_visible(&self) -> bool {
        !self.content.trim().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        if self.content.is_empty() {
            return;
        }

        let shown = self.shown();
        let height = self.font.height;

        if self.backing == Backing::Plate {
            canvas.fill_rounded(self.bounds(), height / PLATE_RADIUS_SHARE, self.font.color);
        }

        self.draw_marks(canvas);

        if self.backing == Backing::Outline {
            let contrast = Font { color: self.font.color.contrasting(), height };
            canvas.write_rim(self.at, &shown, contrast, rim(height));
        }

        canvas.write(self.at, &shown, Font { color: self.ink(), height });
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        self.bounds().inflated(slop).contains(at)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Text { font: Font { color, ..self.font }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.font.color)
    }

    fn tool(&self) -> Tool {
        Tool::Text
    }

    fn editable_text(&self) -> Option<Text> {
        Some(self.clone())
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.font.height)
    }

    fn thickened(&self, by: Thickening, measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(self.resized(by.text.stepped(self.font.height, by.steps), measure))
    }

    fn reshaped(&self, to: Rect, measure: Measure<'_>) -> Box<dyn Shape> {
        let height = (self.font.height * to.height() / self.bounds().height().max(1)).max(MINIMUM_HEIGHT);
        let margin = self.backing.margin(height);

        Box::new(Text {
            at: Point { x: to.left + margin.width, y: to.top + margin.height },
            font: Font { height, ..self.font },
            extent: measure(&self.shown(), height),
            limit: self.limit.map(|limit| limit * height / self.font.height.max(1)),
            ..self.clone()
        })
    }

    fn noted(&self) -> Option<String> {
        let wrap = self.limit.filter(|_| !self.breaks.is_empty());
        let limit = wrap.iter().map(|limit| limit as &dyn Notation);
        let breaks = self.breaks.iter().map(|at| at as &dyn Notation);
        let parts: [&dyn Notation; 5] = [&self.at, &self.content, &self.font, &self.backing, &self.extent];

        noted("text", &parts.into_iter().chain(limit).chain(breaks).collect::<Vec<_>>())
    }
}

fn rim(height: i32) -> i32 {
    (height / RIM_SHARE).max(LEAST_RIM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, RED, drawing_of, point};

    const FONT: Font = Font { color: RED, height: 20 };

    fn written(content: &str) -> Text {
        let mut text = Text::new(point(10, 10), FONT);
        text.write(content);
        text.lay_out(&half_height_per_character);

        text
    }

    fn folded(content: &str, room: i32) -> Text {
        let mut text = written(content);
        text.fit(room);
        text.lay_out(&half_height_per_character);

        text
    }

    #[test]
    fn blank_text_is_not_kept_and_draws_nothing() {
        let blank = written("  ");

        assert!(!blank.is_visible());
        assert!(drawing_of(&Text::new(point(0, 0), FONT)).is_empty());
    }

    #[test]
    fn text_is_written_at_its_corner_with_its_font() {
        let text = written("hi");

        assert_eq!(drawing_of(&text), vec![Drawn::Text(point(10, 10), "hi".to_owned(), FONT)]);
    }

    fn half_height_per_character(text: &str, height: i32) -> Size {
        let longest = text.split('\n').map(|line| line.chars().count()).max().unwrap_or_default();
        let lines = text.split('\n').count();

        Size {
            width: longest as i32 * height / 2,
            height: lines as i32 * height,
        }
    }

    #[test]
    fn text_is_hit_anywhere_in_its_box_and_moves_by_its_corner() {
        let text = written("hi");
        let moved = text.reshaped(text.bounds().translated(point(5, 0)), &half_height_per_character);

        assert!(text.is_hit(point(31, 15), 2));
        assert!(!text.is_hit(point(33, 15), 2));
        assert_eq!(drawing_of(moved.as_ref()), vec![Drawn::Text(point(15, 10), "hi".to_owned(), FONT)]);
    }

    #[test]
    fn a_taller_box_makes_the_text_taller_and_measures_it_again() {
        let text = written("hi");
        let grown = text.reshaped(Rect { left: 10, top: 10, right: 30, bottom: 50 }, &half_height_per_character);
        let taller = Font { height: 40, ..FONT };

        assert_eq!(drawing_of(grown.as_ref()), vec![Drawn::Text(point(10, 10), "hi".to_owned(), taller)]);
        assert_eq!(grown.bounds(), Rect { left: 10, top: 10, right: 50, bottom: 50 });
    }

    #[test]
    fn a_plate_takes_the_color_and_turns_the_words_readable_over_it() {
        let text = written("hi").on(Backing::Plate);
        let plate = Rect { left: 4, top: 7, right: 36, bottom: 33 };
        let words = Font { color: RED.contrasting(), ..FONT };

        assert_eq!(text.bounds(), plate);
        assert_eq!(
            drawing_of(&text),
            vec![Drawn::Rounded(plate, 5, RED), Drawn::Text(point(10, 10), "hi".to_owned(), words)]
        );
    }

    #[test]
    fn a_text_on_a_plate_moves_without_changing_size_and_is_hit_on_the_plate() {
        let text = written("hi").on(Backing::Plate);
        let moved = text.reshaped(text.bounds().translated(point(5, 7)), &half_height_per_character);

        assert_eq!(moved.bounds(), text.bounds().translated(point(5, 7)));
        assert!(text.is_hit(point(5, 8), 0));
    }

    #[test]
    fn an_empty_editing_box_is_still_one_line_tall() {
        let text = Text::new(point(10, 10), FONT);

        assert_eq!(text.editing_box(), Rect { left: 7, top: 7, right: 33, bottom: 33 });
    }

    #[test]
    fn a_long_line_folds_at_its_room_and_a_note_brings_the_same_rows_back() {
        let text = folded("um dois três quatro", 100);
        let shown = "um dois\ntrês\nquatro";
        let note = text.noted().unwrap();
        let read = super::super::notation::shape_from(&note).unwrap();

        assert_eq!(drawing_of(&text), vec![Drawn::Text(point(10, 10), shown.to_owned(), FONT)]);
        assert_eq!(text.bounds(), Rect { left: 10, top: 10, right: 80, bottom: 70 });
        assert_eq!(drawing_of(read.as_ref()), drawing_of(&text));
        assert_eq!(read.noted().unwrap(), note);
        assert_eq!(written("um dois").noted(), folded("um dois", 100).noted());
        assert!(super::super::notation::shape_from(&note.replace(" 8 14", " 14 8")).is_none());
        assert!(super::super::notation::shape_from(&note.replace(" 8 14", " 8 11")).is_none());
        assert!(super::super::notation::shape_from(&note.replace(" 8 14", " 8 99")).is_none());
    }

    #[test]
    fn a_folded_text_moved_or_made_taller_by_its_box_keeps_its_rows() {
        let text = folded("um dois três quatro", 100);
        let to = Rect { left: 0, top: 0, right: 140, bottom: 120 };
        let grown = text.reshaped(to, &half_height_per_character);
        let shown = "um dois\ntrês\nquatro".to_owned();

        assert_eq!(drawing_of(grown.as_ref()), vec![Drawn::Text(point(0, 0), shown, Font { height: 40, ..FONT })]);
        assert_eq!(grown.bounds(), to);
        assert_eq!(text.moved(point(3, 4)).bounds(), text.bounds().translated(point(3, 4)));
        assert!(!text.is_same(&text.moved(point(3, 4))) && text.is_same(&text.clone()));
    }

    #[test]
    fn a_chosen_width_stays_when_the_room_grows_and_a_free_text_takes_the_room() {
        let mut narrow = folded("um dois três", 1000);
        narrow.widen(70);
        narrow.lay_out(&half_height_per_character);
        narrow.fit(500);
        narrow.lay_out(&half_height_per_character);
        assert_eq!(narrow.shown(), "um dois\ntrês");

        narrow.widen(500);
        narrow.lay_out(&half_height_per_character);
        assert_eq!(narrow.shown(), "um dois três");

        narrow.fit(0);
        narrow.lay_out(&half_height_per_character);
        assert_eq!(narrow.limit, Some(60));
    }

    #[test]
    fn the_caret_stands_between_the_letters_of_its_row() {
        let text = folded("um dois três", 70);
        let caret = |at: usize| text.caret(at, &half_height_per_character);
        let near = |x: i32, y: i32| text.place_near(point(x, y), &half_height_per_character);

        assert_eq!(caret(0), Rect { left: 10, top: 10, right: 10, bottom: 30 });
        assert_eq!(caret(7).left, 80);
        assert_eq!(caret(8), Rect { left: 10, top: 30, right: 10, bottom: 50 });
        assert_eq!([near(0, 0), near(14, 12), near(16, 12), near(400, 12)], [0, 0, 1, 7]);
        assert_eq!([near(26, 35), near(400, 400)], [10, text.content().len()]);
        assert_eq!(text.letter_at(point(19, 12), &half_height_per_character), 0);
        assert_eq!(text.row_ends(3), (0, 7));
        assert_eq!(text.place_in_the_row(1, 1, &half_height_per_character), 9);
        assert_eq!(text.place_in_the_row(9, -1, &half_height_per_character), 1);
        assert_eq!(text.place_in_the_row(9, 1, &half_height_per_character), text.content().len());
        assert_eq!(text.place_in_the_row(3, -1, &half_height_per_character), 0);
    }

    #[test]
    fn what_is_marked_is_lit_row_by_row() {
        let text = folded("um dois três\nfim", 70);
        let marks = |marked: Range<usize>| text.marks(marked, &half_height_per_character);

        assert_eq!(marks(3..7), vec![Rect { left: 40, top: 10, right: 80, bottom: 30 }]);
        assert_eq!(marks(3..10).len(), 2);
        assert_eq!(marks(3..10)[1], Rect { left: 10, top: 30, right: 30, bottom: 50 });
        assert_eq!(marks(13..14), vec![Rect { left: 50, top: 30, right: 55, bottom: 50 }]);
        assert!(marks(4..4).is_empty());
    }

    #[test]
    fn the_marked_part_is_painted_over_the_plate_and_under_the_letters() {
        let marked = |backing: Backing| {
            let mut text = written("um dois").on(backing);
            text.lay_out(&half_height_per_character);
            text.mark(3..7, &half_height_per_character);
            drawing_of(&text)
        };

        let area = Rect { left: 40, top: 10, right: 80, bottom: 30 };
        let [Drawn::Rounded(..), Drawn::TintedBox(place, 0, black, _), Drawn::Text(..)] = &marked(Backing::Plate)[..]
        else {
            panic!("the plate, the mark and the letters, in this order");
        };
        assert_eq!((place, black), (&area, &MARK_ON_A_DARK_PLATE.0));

        assert!(matches!(&marked(Backing::Bare)[..], [Drawn::TintedBox(..), Drawn::Text(..)]));
        assert!(matches!(&marked(Backing::Outline)[..], [Drawn::TintedBox(..), Drawn::Rim(..), Drawn::Text(..)]));
    }

    #[test]
    fn an_outline_puts_a_contrasting_rim_under_the_letters() {
        let text = written("hi").on(Backing::Outline);
        let rim = Font { color: RED.contrasting(), ..FONT };

        assert_eq!(text.bounds(), Rect { left: 8, top: 8, right: 32, bottom: 32 });
        assert_eq!(
            drawing_of(&text),
            vec![Drawn::Rim(point(10, 10), "hi".to_owned(), rim, 2), Drawn::Text(point(10, 10), "hi".to_owned(), FONT)]
        );
    }
}
