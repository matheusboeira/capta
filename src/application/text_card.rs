use std::{rc::Rc, time::Duration};

use super::{
    chrome::Label,
    ports::{DeliveryFailure, ReadText, TextMeasure},
    window_bar::grouped,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    shapes::wrapping::{breaks_within, wrapped},
    surroundings::Surroundings,
    texts::{PLACEHOLDER, Texts},
};

const LEAST_WIDTH: i32 = 272;
const MOST_WIDTH: i32 = 460;
const EDGE: i32 = 1;
const CARD_RADIUS: i32 = 14;
const PADDING_TOP: i32 = 12;
const PADDING_SIDE: i32 = 14;
const PADDING_BOTTOM: i32 = 11;
const TALLEST_BODY: i32 = 206;
const TEXT: f32 = 13.0;
const LINE: f32 = 18.85;
const CODE_TEXT: f32 = 12.5;
const CODE_LINE: f32 = 18.75;
const LONGEST_WHOLE: usize = 10;
const FIRST_LINES: usize = 5;
const LAST_LINES: usize = 2;
const MORE_TEXT: f32 = 12.0;
const MORE_HEIGHT: i32 = 20;
const MORE_MARGIN: i32 = 6;
const MORE_GAP: i32 = 10;
const CUT: &str = "…";
const COUNT_TEXT: f32 = 12.0;
const COUNT_INSET: i32 = 8;
const BETWEEN_COUNTS: &str = " · ";
const FOOT_PADDING: i32 = 6;
const BUTTON_HEIGHT: i32 = 30;
const BUTTON_PADDING: i32 = 13;
const BUTTON_TEXT: f32 = 12.5;
const KEY_GAP: i32 = 7;
const KEY_TEXT: f32 = 11.0;
const KEY_PADDING: Size = Size { width: 5, height: 2 };
const NOTHING_PADDING: i32 = 14;
const NOTHING_ICON: i32 = 18;
const NOTHING_GAP: i32 = 10;
const PILL_HEIGHT: i32 = 36;
const PILL_START: i32 = 14;
const PILL_END: i32 = 5;
const PILL_GAP: i32 = 10;
const DISTANCE: i32 = 10;
const SCREEN_MARGIN: i32 = 8;
const LINES_PER_NOTCH: usize = 3;
const THUMB_WIDTH: i32 = 4;
const THUMB_INSET: i32 = 4;
const SHORTEST_THUMB: i32 = 24;
const SHADOW: i32 = 24;
const COMES_IN: Duration = Duration::from_millis(140);
const COMES_FROM: f32 = 4.0;
const TAB: &str = "    ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presence {
    pub opacity: u8,
    pub drop: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAction {
    CopyWhenRead,
    Unfold,
    OtherArea,
    Copy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardButton {
    pub action: TextAction,
    pub area: Rect,
    pub words: Label,
    pub key: Option<Label>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MoreLines {
    pub words: Label,
    pub rules: [Rect; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBody {
    pub area: Rect,
    pub rows: Rc<[Label]>,
    pub more: Option<MoreLines>,
    pub is_code: bool,
    pub scrolled: i32,
    height: i32,
    step: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextCard {
    pub panel: Rect,
    pub radius: i32,
    pub icon: Option<Rect>,
    pub words: Option<Label>,
    pub body: Option<TextBody>,
    pub divider: Option<Rect>,
    pub count: Option<Label>,
    pub buttons: Vec<CardButton>,
    pub hovered: Option<TextAction>,
}

pub struct TextLook<'a> {
    pub scale: Scale,
    pub plain: &'a dyn TextMeasure,
    pub strong: &'a dyn TextMeasure,
    pub code: &'a dyn TextMeasure,
    pub texts: &'static Texts,
}

struct Face<'a> {
    measure: &'a dyn TextMeasure,
    text_height: i32,
    line: f32,
}

struct Top {
    icon: Option<Rect>,
    words: Option<Label>,
    body: Option<TextBody>,
    more: Option<(Label, i32)>,
    size: Size,
}

struct Foot {
    count: Option<Label>,
    buttons: Vec<CardButton>,
    size: Size,
}

impl Presence {
    pub const WHOLE: Presence = Presence { opacity: u8::MAX, drop: 0 };

    pub fn after(shown_for: Duration, scale: Scale) -> Presence {
        let left = (1.0 - shown_for.as_secs_f32() / COMES_IN.as_secs_f32()).max(0.0).powi(2);

        Presence {
            opacity: ((1.0 - left) * f32::from(u8::MAX)).round() as u8,
            drop: (scale.exact_px(COMES_FROM) * left).round() as i32,
        }
    }

    pub fn is_whole_after(shown_for: Duration) -> bool {
        shown_for >= COMES_IN
    }
}

impl TextBody {
    pub fn rows_in_sight(&self) -> impl Iterator<Item = (&Label, Rect)> {
        let corner = self.area.origin().translated(Point { x: 0, y: -self.scrolled });
        let placed = self.rows.iter().map(move |row| (row, row.area.translated(corner)));

        placed.filter(|(_, area)| area.top < self.area.bottom && area.bottom > self.area.top)
    }

    pub fn text_area(&self, scale: Scale) -> Rect {
        let side = scale.px(PADDING_SIDE);

        Rect {
            left: self.area.left + side,
            right: self.area.right - side,
            ..self.area
        }
    }

    pub fn thumb(&self, scale: Scale) -> Option<Rect> {
        let [width, inset] = [THUMB_WIDTH, THUMB_INSET].map(|length| scale.px(length));
        let track = self.area.height() - 2 * inset;
        let length = (track * self.area.height() / self.height.max(1)).max(scale.px(SHORTEST_THUMB));
        let top = self.area.top + inset + (track - length) * self.scrolled / self.most_scrolled().max(1);
        let corner = Point { x: self.area.right - inset - width, y: top };

        (self.most_scrolled() > 0).then(|| Rect::sized(corner, Size { width, height: length }))
    }

    fn most_scrolled(&self) -> i32 {
        (self.height - self.area.height()).max(0)
    }

    fn scroll(&mut self, notches: i32) {
        self.scrolled = (self.scrolled - notches * self.step).clamp(0, self.most_scrolled());
    }
}

impl TextCard {
    pub fn reach(&self, scale: Scale) -> Rect {
        self.panel.inflated(scale.px(SHADOW) + scale.exact_px(COMES_FROM).ceil() as i32)
    }

    pub fn action_at(&self, at: Point) -> Option<TextAction> {
        let more = self.body.as_ref().and_then(|body| {
            let corner = body.area.origin();

            body.more.as_ref().map(|more| more.area().translated(corner))
        });

        let button = self.buttons.iter().find(|button| button.area.contains(at)).map(|button| button.action);

        button.or(more.filter(|more| more.contains(at)).map(|_| TextAction::Unfold))
    }

    pub fn scroll(&mut self, notches: i32) {
        if let Some(body) = &mut self.body {
            body.scroll(notches);
        }
    }

    pub fn placed(self, area: Rect, screen: Rect, scale: Scale) -> TextCard {
        let around = Surroundings {
            of: area,
            room: screen.deflated(scale.px(SCREEN_MARGIN)),
            gap: scale.px(DISTANCE),
        };

        let size = self.panel.size();
        let outside = around.below(size).or_else(|| around.above(size)).or_else(|| around.beside(size));
        let place = outside.unwrap_or_else(|| around.over_the_bottom(size));

        self.moved(place.origin())
    }

    fn moved(self, by: Point) -> TextCard {
        TextCard {
            panel: self.panel.translated(by),
            icon: self.icon.map(|icon| icon.translated(by)),
            words: self.words.map(|words| words.translated(by)),
            body: self.body.map(|body| TextBody { area: body.area.translated(by), ..body }),
            divider: self.divider.map(|divider| divider.translated(by)),
            count: self.count.map(|count| count.translated(by)),
            buttons: self.buttons.into_iter().map(|button| button.moved(by)).collect(),
            ..self
        }
    }
}

impl MoreLines {
    pub fn area(&self) -> Rect {
        self.rules[0].union(self.rules[1]).union(self.words.area)
    }
}

impl CardButton {
    fn moved(self, by: Point) -> CardButton {
        CardButton {
            area: self.area.translated(by),
            words: self.words.translated(by),
            key: self.key.map(|key| key.translated(by)),
            ..self
        }
    }
}

impl TextLook<'_> {
    pub fn waiting(&self) -> TextCard {
        let [height, start, end, gap] = [PILL_HEIGHT, PILL_START, PILL_END, PILL_GAP].map(|length| self.px(length));
        let edge = self.edge();
        let words = self.label(self.texts.read.reading.into(), self.plain, BUTTON_TEXT);
        let words = in_the_middle(words, Point { x: edge + start, y: height / 2 });
        let button = self.button(TextAction::CopyWhenRead);
        let top = (height - button.area.height()) / 2;
        let button = button.moved(Point { x: words.area.right + gap, y: top });
        let size = Size { width: button.area.right + end + edge, height };

        TextCard {
            panel: Rect::sized(Point::default(), size),
            radius: PILL_HEIGHT / 2,
            icon: None,
            words: Some(words),
            body: None,
            divider: None,
            count: None,
            buttons: vec![button],
            hovered: None,
        }
    }

    pub fn failed(&self, failure: &DeliveryFailure) -> TextCard {
        let top = match failure {
            DeliveryFailure::TooWideToRead(most) => {
                let told = self.texts.narrower_area.replace(PLACEHOLDER, &most.to_string());

                self.whole(&ReadText { text: told, is_code: false })
            }
            DeliveryFailure::NoText => self.nothing(self.texts.no_text),
            _ => self.nothing(self.texts.read_failed),
        };

        self.card(top, None, &[TextAction::OtherArea])
    }

    pub fn summary(&self, read: &ReadText) -> TextCard {
        let lines: Vec<&str> = read.text.lines().collect();

        if lines.len() <= LONGEST_WHOLE {
            return self.full(read);
        }

        self.card(
            self.both_ends(&lines, read.is_code),
            Some(self.count(&read.text)),
            &[TextAction::OtherArea, TextAction::Copy],
        )
    }

    pub fn full(&self, read: &ReadText) -> TextCard {
        self.card(self.whole(read), Some(self.count(&read.text)), &[TextAction::OtherArea, TextAction::Copy])
    }

    fn card(&self, top: Top, count: Option<String>, actions: &[TextAction]) -> TextCard {
        let edge = self.edge();
        let foot = self.foot(count, actions);
        let widest = top.size.width.max(foot.size.width) + 2 * edge;
        let width = widest.clamp(self.px(LEAST_WIDTH), self.px(MOST_WIDTH));
        let across = Rect { left: edge, right: width - edge, ..Rect::default() };
        let divider = Rect {
            top: edge + top.size.height,
            bottom: 2 * edge + top.size.height,
            ..across
        };
        let row = Rect {
            top: divider.bottom,
            bottom: divider.bottom + foot.size.height,
            ..across
        };
        let more = top.more.map(|(words, top)| self.more_lines(words, top, width));

        let body = top.body.map(|body| TextBody {
            area: Rect { right: across.right, ..body.area },
            more,
            ..body
        });

        let (count, buttons) = self.laid(foot, row);

        TextCard {
            panel: Rect::sized(Point::default(), Size { width, height: row.bottom + edge }),
            radius: CARD_RADIUS,
            icon: top.icon,
            words: top.words,
            body,
            divider: Some(divider),
            count,
            buttons,
            hovered: None,
        }
    }

    fn foot(&self, count: Option<String>, actions: &[TextAction]) -> Foot {
        let [padding, inset] = [FOOT_PADDING, COUNT_INSET].map(|length| self.px(length));
        let count = count.map(|count| self.label(count, self.plain, COUNT_TEXT));
        let buttons: Vec<CardButton> = actions.iter().map(|action| self.button(*action)).collect();
        let counted = count.as_ref().map_or(0, |count| inset + count.area.width());
        let pressed: i32 = buttons.iter().map(|button| button.area.width() + padding).sum();

        let size = Size {
            width: counted + pressed + 2 * padding,
            height: self.px(BUTTON_HEIGHT) + 2 * padding,
        };

        Foot { count, buttons, size }
    }

    fn laid(&self, foot: Foot, row: Rect) -> (Option<Label>, Vec<CardButton>) {
        let [padding, inset] = [FOOT_PADDING, COUNT_INSET].map(|length| self.px(length));
        let start = Point { x: row.left + padding + inset, y: row.center().y };
        let end = Point { x: row.right - padding, y: row.top + padding };

        (foot.count.map(|count| in_the_middle(count, start)), from_the_right(foot.buttons, end, padding))
    }

    fn nothing(&self, message: &str) -> Top {
        let edge = self.edge();
        let [padding, side, gap] = [NOTHING_PADDING, NOTHING_ICON, NOTHING_GAP].map(|length| self.px(length));
        let height = side.max(self.exact(LINE)) + 2 * padding;
        let middle = edge + height / 2;
        let icon = Rect::sized(Point { x: edge + padding, y: middle - side / 2 }, Size { width: side, height: side });
        let words = self.label(message.into(), self.plain, TEXT);
        let words = in_the_middle(words, Point { x: icon.right + gap, y: middle });

        Top {
            icon: Some(icon),
            size: Size { width: words.area.right + padding - edge, height },
            words: Some(words),
            body: None,
            more: None,
        }
    }

    fn whole(&self, read: &ReadText) -> Top {
        let face = self.face(read.is_code);
        let room = self.room_for_text();
        let content = read.text.lines().collect::<Vec<_>>().join("\n").replace('\t', TAB);
        let breaks = breaks_within(&content, room, &|text| face.width(text));
        let rows = wrapped(&content, &breaks).split('\n').map(str::to_owned).collect::<Vec<_>>();
        let top = self.px(PADDING_TOP);

        let size = Size {
            width: content.split('\n').map(|line| face.width(line)).max().unwrap_or_default().min(room),
            height: top + face.height_of(rows.len()) + self.px(PADDING_BOTTOM),
        };

        self.body(self.rows(rows, &face, top), size, read.is_code)
    }

    fn both_ends(&self, lines: &[&str], is_code: bool) -> Top {
        let (face, room) = (self.face(is_code), self.room_for_text());
        let cut = |lines: &[&str]| lines.iter().map(|line| self.cut(&line.replace('\t', TAB), &face)).collect();
        let top = self.px(PADDING_TOP);
        let first = self.rows(cut(&lines[..FIRST_LINES]), &face, top);
        let more_top = top + face.height_of(FIRST_LINES) + self.px(MORE_MARGIN);
        let last_top = more_top + self.px(MORE_HEIGHT) + self.px(MORE_MARGIN);
        let last = self.rows(cut(&lines[lines.len() - LAST_LINES..]), &face, last_top);
        let rows = [first, last].concat();
        let widest = rows.iter().map(|row| if row.text.ends_with(CUT) { room } else { row.area.width() }).max();

        let size = Size {
            width: widest.unwrap_or_default(),
            height: last_top + face.height_of(LAST_LINES) + self.px(PADDING_BOTTOM),
        };

        let hidden = lines.len() - FIRST_LINES - LAST_LINES;
        let words = self.texts.read.more_lines.replace(PLACEHOLDER, &self.number(hidden));
        let more = self.label(words, self.strong, MORE_TEXT);

        Top {
            more: Some((more, more_top)),
            ..self.body(rows, size, is_code)
        }
    }

    fn body(&self, rows: Vec<Label>, Size { width, height }: Size, is_code: bool) -> Top {
        let corner = Point { x: self.edge(), y: self.edge() };

        let size = Size {
            width: width + 2 * self.px(PADDING_SIDE),
            height: height.min(self.px(TALLEST_BODY)),
        };

        let body = TextBody {
            area: Rect::sized(corner, size),
            rows: rows.into(),
            more: None,
            is_code,
            scrolled: 0,
            height,
            step: self.face(is_code).height_of(LINES_PER_NOTCH),
        };

        Top { icon: None, words: None, body: Some(body), more: None, size }
    }

    fn more_lines(&self, words: Label, top: i32, card: i32) -> MoreLines {
        let [left, height, gap] = [PADDING_SIDE, MORE_HEIGHT, MORE_GAP].map(|length| self.px(length));
        let width = card - 2 * (self.edge() + left);
        let row = Rect::sized(Point { x: left, y: top }, Size { width, height });
        let middle = row.center();
        let start = Point { x: middle.x - words.area.width() / 2, y: middle.y };
        let words = in_the_middle(words, start);
        let rule = Rect { top: middle.y, bottom: middle.y + self.edge(), ..row };

        MoreLines {
            rules: [Rect { right: words.area.left - gap, ..rule }, Rect { left: words.area.right + gap, ..rule }],
            words,
        }
    }

    fn rows(&self, rows: Vec<String>, face: &Face, top: i32) -> Vec<Label> {
        let left = self.px(PADDING_SIDE);

        let placed = |(index, text): (usize, String)| {
            let [above, below] = [index, index + 1].map(|rows| top + face.height_of(rows));

            Label {
                area: Rect {
                    left,
                    top: above,
                    right: left + face.width(&text),
                    bottom: below,
                },
                text,
                text_height: face.text_height,
            }
        };

        rows.into_iter().enumerate().map(placed).collect()
    }

    fn cut(&self, line: &str, face: &Face) -> String {
        let room = self.room_for_text();

        if face.width(line) <= room {
            return line.into();
        }

        let ends: Vec<usize> = line.char_indices().map(|(at, _)| at).collect();
        let kept = ends.partition_point(|end| face.width(&format!("{}{CUT}", &line[..*end])) <= room);

        format!("{}{CUT}", line[..ends[kept.saturating_sub(1)]].trim_end())
    }

    fn button(&self, action: TextAction) -> CardButton {
        let words = match action {
            TextAction::CopyWhenRead => self.texts.read.copy_when_read,
            TextAction::OtherArea => self.texts.read.other_area,
            TextAction::Copy | TextAction::Unfold => self.texts.read.copy,
        };

        let [height, padding, gap] = [BUTTON_HEIGHT, BUTTON_PADDING, KEY_GAP].map(|length| self.px(length));
        let words = self.label(words.into(), self.strong, BUTTON_TEXT);
        let words = in_the_middle(words, Point { x: padding, y: height / 2 });
        let key = (action == TextAction::Copy).then(|| self.key(Point { x: words.area.right + gap, y: height / 2 }));
        let end = key.as_ref().map_or(words.area.right, |key| key.area.right) + padding;

        CardButton {
            action,
            area: Rect::sized(Point::default(), Size { width: end, height }),
            words,
            key,
        }
    }

    fn key(&self, start: Point) -> Label {
        let label = self.label(self.texts.read.key.into(), self.strong, KEY_TEXT);

        let padding = Size {
            width: self.px(KEY_PADDING.width),
            height: self.px(KEY_PADDING.height),
        };

        let size = Size {
            width: label.area.width() + 2 * padding.width,
            height: label.text_height + 2 * padding.height,
        };

        in_the_middle(Label { area: Rect::sized(Point::default(), size), ..label }, start)
    }

    fn count(&self, text: &str) -> String {
        let (lines, letters) = (text.lines().count(), text.lines().map(|line| line.chars().count()).sum());
        let told = |count: usize, words: [&'static str; 2]| {
            words[usize::from(count != 1)].replace(PLACEHOLDER, &self.number(count))
        };

        [told(lines, self.texts.read.lines), told(letters, self.texts.read.letters)].join(BETWEEN_COUNTS)
    }

    fn number(&self, count: usize) -> String {
        grouped(count as i32, self.texts.digit_group)
    }

    fn label(&self, text: String, measure: &dyn TextMeasure, height: f32) -> Label {
        let text_height = self.exact(height);
        let area = Rect::sized(Point::default(), measure.measure(&text, text_height));

        Label { text, area, text_height }
    }

    fn face(&self, is_code: bool) -> Face<'_> {
        let faces = [(self.plain, TEXT, LINE), (self.code, CODE_TEXT, CODE_LINE)];
        let (measure, text_height, line) = faces[usize::from(is_code)];

        Face {
            measure,
            text_height: self.exact(text_height),
            line: self.scale.exact_px(line),
        }
    }

    fn room_for_text(&self) -> i32 {
        self.px(MOST_WIDTH) - 2 * (self.edge() + self.px(PADDING_SIDE))
    }

    fn px(&self, length: i32) -> i32 {
        self.exact(length as f32)
    }

    fn edge(&self) -> i32 {
        self.scale.px(EDGE)
    }

    fn exact(&self, length: f32) -> i32 {
        self.scale.exact_px(length).round() as i32
    }
}

impl Face<'_> {
    fn width(&self, text: &str) -> i32 {
        self.measure.measure(text, self.text_height).width
    }

    fn height_of(&self, rows: usize) -> i32 {
        (self.line * rows as f32).round() as i32
    }
}

fn in_the_middle(label: Label, start: Point) -> Label {
    let size = label.area.size();
    let corner = Point { x: start.x, y: start.y - size.height / 2 };

    Label { area: Rect::sized(corner, size), ..label }
}

fn from_the_right(buttons: Vec<CardButton>, end: Point, gap: i32) -> Vec<CardButton> {
    let mut right = end.x;

    let placed = |button: CardButton| {
        let left = right - button.area.width();
        right = left - gap;

        button.moved(Point { x: left, y: end.y })
    };

    let mut placed: Vec<CardButton> = buttons.into_iter().rev().map(placed).collect();
    placed.reverse();

    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::{ENGLISH, PORTUGUESE};

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const AREA: Rect = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
    const SCALE: Scale = Scale::from_dpi(96);

    struct HalfHeightPerLetter;

    impl TextMeasure for HalfHeightPerLetter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    fn look(texts: &'static Texts) -> TextLook<'static> {
        TextLook {
            scale: SCALE,
            plain: &HalfHeightPerLetter,
            strong: &HalfHeightPerLetter,
            code: &HalfHeightPerLetter,
            texts,
        }
    }

    fn words(text: &str) -> ReadText {
        ReadText { text: text.into(), is_code: false }
    }

    fn numbered(count: usize) -> ReadText {
        words(&(1..=count).map(|line| format!("linha {line}")).collect::<Vec<_>>().join("\r\n"))
    }

    fn rows(card: &TextCard) -> Vec<&str> {
        card.body.iter().flat_map(|body| body.rows.iter()).map(|row| row.text.as_str()).collect()
    }

    fn count(card: &TextCard) -> &str {
        card.count.as_ref().map_or("", |count| count.text.as_str())
    }

    fn whole_of(card: &TextCard) -> Rect {
        let labels = [card.words.as_ref(), card.count.as_ref()].into_iter().flatten().map(|label| label.area);
        let buttons = card.buttons.iter().flat_map(|button| {
            assert_eq!(button.area.union(button.words.area), button.area);
            assert!(button.key.as_ref().is_none_or(|key| button.area.union(key.area) == button.area));

            [button.area]
        });

        labels.chain(buttons).chain(card.icon).chain(card.divider).reduce(Rect::union).unwrap_or_default()
    }

    #[test]
    fn a_short_text_shows_whole_with_its_count_and_two_buttons() {
        let card = look(&PORTUGUESE).summary(&words("Olá,\r\nAna!"));
        let actions: Vec<TextAction> = card.buttons.iter().map(|button| button.action).collect();

        assert_eq!(rows(&card), ["Olá,", "Ana!"]);
        assert_eq!(count(&card), "2 linhas · 8 letras");
        assert_eq!(actions, [TextAction::OtherArea, TextAction::Copy]);
        assert_eq!(card.panel.union(whole_of(&card)), card.panel);
        assert!(card.body.as_ref().is_some_and(|body| body.thumb(SCALE).is_none() && body.more.is_none()));
    }

    #[test]
    fn the_count_speaks_of_one_line_and_of_thousands() {
        let [portuguese, english] = [&PORTUGUESE, &ENGLISH].map(|texts| look(texts).summary(&words("a")));
        let long = look(&PORTUGUESE).summary(&words(&"ab ".repeat(700)));

        assert_eq!([count(&portuguese), count(&english)], ["1 linha · 1 letra", "1 line · 1 letter"]);
        assert_eq!(count(&long), "1 linha · 2.100 letras");
    }

    #[test]
    fn a_long_line_wraps_inside_the_widest_card() {
        let card = look(&PORTUGUESE).summary(&words(&"palavra ".repeat(20)));
        let body = card.body.as_ref().unwrap();
        let widest = body.rows.iter().map(|row| row.area.right).max().unwrap();

        assert_eq!(card.panel.width(), MOST_WIDTH);
        assert!(body.rows.len() > 1 && widest <= body.area.width() - PADDING_SIDE);
    }

    #[test]
    fn a_text_of_more_than_ten_lines_shows_its_two_ends_and_opens_whole() {
        let ten = look(&PORTUGUESE).summary(&numbered(10));
        let ends = look(&PORTUGUESE).summary(&numbered(30));
        let whole = look(&PORTUGUESE).full(&numbered(30));
        let more = ends.body.as_ref().and_then(|body| body.more.as_ref()).unwrap();
        let on_more = more.words.area.translated(ends.body.as_ref().unwrap().area.origin()).center();

        assert_eq!(rows(&ten).len(), 10);
        assert_eq!(rows(&ends), ["linha 1", "linha 2", "linha 3", "linha 4", "linha 5", "linha 29", "linha 30"]);
        assert_eq!(more.words.text, "mais 23 linhas");
        assert_eq!(ends.action_at(on_more), Some(TextAction::Unfold));
        assert_eq!((rows(&whole).len(), whole.body.as_ref().unwrap().area.height()), (30, TALLEST_BODY));
        assert_eq!(count(&ends), count(&whole));
    }

    #[test]
    fn the_opened_text_scrolls_from_one_end_to_the_other() {
        let mut card = look(&PORTUGUESE).full(&numbered(30));
        let first = |card: &TextCard| card.body.as_ref().unwrap().rows_in_sight().next().unwrap().0.text.clone();
        let last = |card: &TextCard| card.body.as_ref().unwrap().rows_in_sight().last().unwrap().0.text.clone();
        let thumb = |card: &TextCard| card.body.as_ref().unwrap().thumb(SCALE).unwrap();
        let (start, high) = ((first(&card), last(&card)), thumb(&card));
        card.scroll(-1);
        let after_a_notch = first(&card);
        card.scroll(-100);
        let (end, low) = ((first(&card), last(&card)), thumb(&card));
        card.scroll(100);

        assert_eq!(start, ("linha 1".into(), "linha 11".into()));
        assert_eq!(after_a_notch, "linha 3");
        assert_eq!(end.1, "linha 30");
        assert!(high.top < low.top && low.bottom <= card.body.as_ref().unwrap().area.bottom);
        assert_eq!(first(&card), "linha 1");
    }

    #[test]
    fn lines_too_long_for_the_ends_are_cut_and_code_keeps_its_levels() {
        let code = (1..=12).map(|line| format!("{line}\tif {}", "x".repeat(90))).collect::<Vec<_>>().join("\r\n");
        let card = look(&PORTUGUESE).summary(&ReadText { text: code, is_code: true });
        let room = card.body.as_ref().unwrap().area.width() - PADDING_SIDE;

        assert!(rows(&card).iter().all(|row| row.ends_with(CUT) && row.contains("    if x")));
        assert!(card.body.as_ref().unwrap().rows.iter().all(|row| row.area.right <= room));
    }

    #[test]
    fn an_area_with_no_text_says_so_and_offers_only_another_area() {
        let card = look(&PORTUGUESE).failed(&DeliveryFailure::NoText);
        let wide = look(&PORTUGUESE).failed(&DeliveryFailure::TooWideToRead(10_000));

        assert_eq!(card.words.as_ref().map(|words| words.text.as_str()), Some(PORTUGUESE.no_text));
        assert_eq!(card.buttons.iter().map(|button| button.action).collect::<Vec<_>>(), [TextAction::OtherArea]);
        assert_eq!(card.panel.width(), LEAST_WIDTH);
        assert_eq!(card.panel.union(whole_of(&card)), card.panel);
        assert!(rows(&wide).concat().contains("10000"));
    }

    #[test]
    fn a_slow_reading_offers_to_copy_without_waiting() {
        let pill = look(&PORTUGUESE).waiting();
        let button = pill.buttons[0].area;

        assert_eq!(pill.action_at(button.center()), Some(TextAction::CopyWhenRead));
        assert_eq!((pill.panel.height(), button.height()), (PILL_HEIGHT, BUTTON_HEIGHT));
        assert_eq!(pill.panel.union(whole_of(&pill)), pill.panel);
    }

    #[test]
    fn the_card_goes_below_then_above_then_beside_then_inside() {
        let card = look(&PORTUGUESE).summary(&words("Olá"));
        let placed = |area: Rect| card.clone().placed(area, SCREEN, SCALE).panel;
        let whole_height = Rect { top: 0, bottom: 1080, ..AREA };

        assert_eq!(
            placed(AREA).origin(),
            Point {
                x: AREA.right - card.panel.width(),
                y: AREA.bottom + DISTANCE
            }
        );
        assert_eq!(placed(Rect { top: 600, bottom: 1070, ..AREA }).bottom, 600 - DISTANCE);
        assert_eq!(placed(whole_height).left, AREA.right + DISTANCE);
        assert_eq!(placed(SCREEN).bottom, SCREEN.bottom - SCREEN_MARGIN - DISTANCE);
    }

    #[test]
    fn the_card_comes_in_from_a_little_below() {
        let after = |millis: u64| Presence::after(Duration::from_millis(millis), SCALE);

        assert_eq!(after(0), Presence { opacity: 0, drop: 4 });
        assert!((after(70).opacity, after(70).drop) > (127, 0));
        assert_eq!((after(140), Presence::is_whole_after(COMES_IN)), (Presence::WHOLE, true));
    }
}
