use super::{Canvas, Color, Font, Measure, Shape, Thickening, Tool};
use crate::domain::{
    gaps::Gap,
    geometry::{Point, Rect, Scale, Size},
};

const PINK: Color = Color { red: 0xFF, green: 0x5F, blue: 0xA2 };
const WORDS_ON_PINK: Color = Color { red: 0x1A, green: 0x0A, blue: 0x12 };
const PANEL: Color = Color { red: 0x1F, green: 0x1F, blue: 0x1F };
const PANEL_EDGE: Color = Color { red: 0x45, green: 0x45, blue: 0x45 };
const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const LINE: i32 = 2;
const CAP: i32 = 16;
const TAG_GAP: i32 = 11;
const TAG_TEXT: i32 = 14;
const TAG_HEIGHT: i32 = 24;
const TAG_PADDING: i32 = 7;
const NARROWEST_TAG: i32 = 35;
const TAG_RADIUS: i32 = 5;
const SIZE_PADDING: i32 = 9;
const EDGE: i32 = 1;
const ROOM_AROUND_SIZE: i32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measures {
    element: Rect,
    lines: Vec<Rect>,
    tags: Vec<Tag>,
    radius: i32,
    edge: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tag {
    area: Rect,
    text: String,
    font: Font,
    fill: Color,
    edge: Color,
}

impl Measures {
    pub fn new(element: Rect, gaps: &[Gap], within: Rect, scale: Scale, measure: Measure<'_>) -> Measures {
        let pen = Pen { within, scale, measure };
        let size = pen.size_tag(element);
        let distances = gaps.iter().map(|gap| pen.distance_tag(*gap));

        Measures {
            element,
            lines: gaps.iter().flat_map(|gap| pen.lines(*gap)).collect(),
            tags: distances.chain([size]).collect(),
            radius: scale.px(TAG_RADIUS),
            edge: scale.px(EDGE).max(EDGE),
        }
    }

    pub fn element(&self) -> Rect {
        self.element
    }

    fn translated(&self, by: Point) -> Measures {
        Measures {
            element: self.element.translated(by),
            lines: self.lines.iter().map(|line| line.translated(by)).collect(),
            tags: self.tags.iter().map(|tag| Tag { area: tag.area.translated(by), ..tag.clone() }).collect(),
            ..*self
        }
    }
}

impl Shape for Measures {
    fn extend(&mut self, _to: Point) -> Rect {
        self.bounds()
    }

    fn bounds(&self) -> Rect {
        let pieces = self.lines.iter().copied().chain(self.tags.iter().map(|tag| tag.area));

        pieces.reduce(Rect::union).unwrap_or(self.element)
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        for line in &self.lines {
            canvas.fill_rounded(*line, 0, PINK);
        }

        for tag in &self.tags {
            canvas.fill_rounded(tag.area, self.radius, tag.edge);
            canvas.fill_rounded(tag.area.deflated(self.edge), self.radius - self.edge, tag.fill);
            canvas.write_centered(tag.area, &tag.text, tag.font);
        }
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        let mut pieces = self.lines.iter().copied().chain(self.tags.iter().map(|tag| tag.area));

        pieces.any(|piece| piece.inflated(slop).contains(at))
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        let from = self.bounds();

        if from.size() != to.size() {
            return Box::new(self.clone());
        }

        Box::new(self.translated(Point { x: to.left - from.left, y: to.top - from.top }))
    }

    fn recolored(&self, _color: Color) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn color(&self) -> Option<Color> {
        Some(PINK)
    }

    fn tool(&self) -> Tool {
        Tool::Measure
    }

    fn thickened(&self, _by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
}

struct Pen<'a> {
    within: Rect,
    scale: Scale,
    measure: Measure<'a>,
}

impl Pen<'_> {
    fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }

    fn lines(&self, gap: Gap) -> [Rect; 3] {
        let run = Rect::spanning(gap.from, gap.to);
        let (thin, cap) = (self.px(LINE), self.px(CAP));

        if gap.is_level() {
            let line = Rect {
                top: run.top - thin / 2,
                bottom: run.top - thin / 2 + thin,
                ..run
            };
            let end = Rect { top: run.top - cap / 2, bottom: run.top + cap / 2, ..run };

            return [line, Rect { right: run.left + thin, ..end }, Rect { left: run.right - thin, ..end }];
        }

        let line = Rect {
            left: run.left - thin / 2,
            right: run.left - thin / 2 + thin,
            ..run
        };
        let end = Rect { left: run.left - cap / 2, right: run.left + cap / 2, ..run };

        [line, Rect { bottom: run.top + thin, ..end }, Rect { top: run.bottom - thin, ..end }]
    }

    fn distance_tag(&self, gap: Gap) -> Tag {
        let text = gap.length().to_string();
        let size = self.tag_size(&text, TAG_PADDING);
        let middle = Rect::spanning(gap.from, gap.to).center();

        let origin = match gap.is_level() {
            true => Point { x: middle.x - size.width / 2, y: middle.y + self.px(TAG_GAP) },
            false => Point {
                x: middle.x + self.px(TAG_GAP),
                y: middle.y - size.height / 2,
            },
        };

        Tag {
            area: Rect::sized(origin, size).moved_inside(self.within),
            text,
            font: self.font(WORDS_ON_PINK),
            fill: PINK,
            edge: PINK,
        }
    }

    fn size_tag(&self, element: Rect) -> Tag {
        let text = format!("{} × {}", element.width(), element.height());
        let size = self.tag_size(&text, SIZE_PADDING);

        Tag {
            area: Rect::sized(self.size_corner(element, size), size).moved_inside(self.within),
            text,
            font: self.font(WHITE),
            fill: PANEL,
            edge: PANEL_EDGE,
        }
    }

    fn size_corner(&self, element: Rect, size: Size) -> Point {
        let x = element.center().x - size.width / 2;
        let room = element.deflated(self.px(ROOM_AROUND_SIZE));

        if size.width > room.width() || 2 * size.height > room.height() {
            return Point {
                x: element.right + self.px(ROOM_AROUND_SIZE),
                y: element.bottom + self.px(ROOM_AROUND_SIZE),
            };
        }

        Point {
            x,
            y: element.top + element.height() * 3 / 4 - size.height / 2,
        }
    }

    fn tag_size(&self, text: &str, padding: i32) -> Size {
        let words = (self.measure)(text, self.px(TAG_TEXT));

        Size {
            width: (words.width + 2 * self.px(padding)).max(self.px(NARROWEST_TAG)),
            height: self.px(TAG_HEIGHT),
        }
    }

    fn font(&self, color: Color) -> Font {
        Font { color, height: self.px(TAG_TEXT) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        gaps::gaps,
        shapes::tests::{Drawn, drawing_of},
    };

    const WINDOW: Rect = Rect { left: 40, top: 40, right: 1160, bottom: 660 };
    const CARD: Rect = Rect { left: 450, top: 250, right: 750, bottom: 580 };
    const NEIGHBOR: Rect = Rect { left: 810, top: 250, right: 1110, bottom: 580 };

    fn of(element: Rect, others: &[Rect]) -> Measures {
        let eight_per_character = |text: &str, height: i32| Size { width: 8 * text.chars().count() as i32, height };

        let found = gaps(element, others, WINDOW);

        Measures::new(element, &found, WINDOW, Scale::from_dpi(96), &eight_per_character)
    }

    fn words(measures: &Measures) -> Vec<String> {
        let words = drawing_of(measures).into_iter().filter_map(|drawn| match drawn {
            Drawn::CenteredText(_, text, _) => Some(text),
            _ => None,
        });

        words.collect()
    }

    #[test]
    fn every_distance_and_the_size_of_the_element_are_written() {
        assert_eq!(words(&of(CARD, &[WINDOW, NEIGHBOR])), ["410", "60", "210", "80", "300 × 330"]);
    }

    #[test]
    fn a_line_reaches_from_the_element_to_its_neighbor_with_its_number_below() {
        let measures = of(CARD, &[NEIGHBOR]);
        let [line, start, end] = measures.lines[..] else {
            panic!("{:?}", measures.lines);
        };

        assert_eq!((line.left, line.right, line.height()), (CARD.right, NEIGHBOR.left, LINE));
        assert!(start.left == CARD.right && end.right == NEIGHBOR.left && start.height() == CAP);
        assert!(measures.tags[0].area.top > line.bottom && measures.tags[0].area.center().x == line.center().x);
    }

    #[test]
    fn the_size_sits_inside_the_element_and_moves_out_of_a_small_one() {
        let small = Rect { left: 500, top: 300, right: 560, bottom: 320 };
        let size_of = |measures: &Measures| measures.tags.last().unwrap().area;

        assert_eq!(size_of(&of(CARD, &[])).union(CARD), CARD);
        assert_eq!(size_of(&of(small, &[])).intersection(small), None);
    }

    #[test]
    fn kept_measures_move_as_one_piece_and_do_not_stretch() {
        let no_words = |_: &str, _: i32| Size::default();
        let measures = of(CARD, &[NEIGHBOR]);
        let bounds = measures.bounds();
        let by = Point { x: 12, y: -7 };

        assert_eq!(measures.reshaped(bounds.translated(by), &no_words).bounds(), bounds.translated(by));
        assert_eq!(measures.reshaped(bounds.inflated(40), &no_words).bounds(), bounds);
        assert!(measures.is_hit(measures.lines[0].center(), 0) && !measures.is_hit(CARD.origin(), 0));
    }
}
