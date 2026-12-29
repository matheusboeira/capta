use super::{ports::TextMeasure, video_layout::EditorLayout};
use crate::domain::geometry::{Point, Rect, Size};

pub const TEXT: f32 = 12.0;
pub const HINT_TEXT: f32 = 13.0;
pub const CLOCK_TEXT: f32 = 13.5;
pub const BUTTON_TEXT: f32 = 13.0;
pub const BUTTON_ICON: i32 = 16;
pub const CANCEL_ICON: i32 = 13;

const GAP: i32 = 12;
const PICKED_GAP: i32 = 10;
const LEFT: i32 = 14;
const PLAY: i32 = 32;
const FRAME: Size = Size { width: 26, height: 28 };
const DIVIDER: Size = Size { width: 1, height: 18 };
const FIELD: Size = Size { width: 150, height: 28 };
const NARROW_FIELD: i32 = 110;
const LEAST_FIELD: i32 = 40;
const FIELD_PADDING: i32 = 9;
const WHOLE_HEIGHT: i32 = 28;
const WHOLE_PADDING: i32 = 12;
const BUTTON_HEIGHT: i32 = 32;
const BUTTON_PADDING: i32 = 17;
const SAVE_WIDTH: i32 = 142;
const BUTTON_ICON_GAP: i32 = 8;
const CANCEL_GAP: i32 = 9;

pub type Piece = (String, Rect);

pub struct PickedWords {
    pub name: String,
    pub has_field: bool,
    pub stay: String,
    pub whole: &'static str,
}

pub struct TransportWords {
    pub clock: [String; 2],
    pub kept: Option<String>,
    pub hint: &'static str,
    pub picked: Option<PickedWords>,
    pub copy: &'static str,
    pub shrink: &'static str,
    pub gif: &'static str,
}

#[derive(Default)]
pub struct PickedPieces {
    pub name: Option<Piece>,
    pub field: Option<Rect>,
    pub stay: Option<Piece>,
    pub whole: Piece,
}

#[derive(Default)]
pub struct Transport {
    pub play: Rect,
    pub frames: [Rect; 2],
    pub clock: [Piece; 2],
    pub kept: Option<Piece>,
    pub divider: Rect,
    pub hint: Option<Piece>,
    pub picked: Option<PickedPieces>,
    pub copy: Piece,
    pub shrink: Piece,
    pub gif: Piece,
    pub save: Rect,
}

#[derive(Clone, Copy)]
pub struct Lettering<'a> {
    pub plain: &'a dyn TextMeasure,
    pub strong: &'a dyn TextMeasure,
}

struct Row<'a> {
    layout: &'a EditorLayout,
    lettering: Lettering<'a>,
    next: i32,
}

impl Row<'_> {
    fn px(&self, logical: i32) -> i32 {
        self.layout.scale.px(logical)
    }

    fn take(&mut self, width: i32, height: i32, gap: i32) -> Rect {
        let middle = self.layout.transport().center().y;
        let area = Rect::sized(Point { x: self.next, y: middle - height / 2 }, Size { width, height });
        self.next = area.right + self.px(gap);

        area
    }

    fn text(&self, height: f32) -> i32 {
        self.layout.scale.exact_px(height).round() as i32
    }

    fn wide(&self, text: &str, height: f32) -> i32 {
        self.lettering.plain.measure(text, self.text(height)).width
    }

    fn words(&mut self, text: String, height: f32, gap: i32) -> Piece {
        let area = self.take(self.wide(&text, height), self.px(FIELD.height), gap);

        (text, area)
    }

    fn pill(&mut self, text: String, [padding, height, gap]: [i32; 3]) -> Piece {
        let width = self.wide(&text, TEXT) + 2 * self.px(padding);
        let area = self.take(width, self.px(height), gap);

        (text, area)
    }

    fn whole_width(&self, words: &PickedWords) -> i32 {
        let name = self.lettering.strong.measure(&words.name, self.text(TEXT)).width + self.px(PICKED_GAP);
        let field = [0, self.px(FIELD.width + PICKED_GAP)][usize::from(words.has_field)];
        let stay = self.wide(&words.stay, TEXT) + self.px(PICKED_GAP);

        name + field + stay + self.wide(words.whole, TEXT) + 2 * self.px(WHOLE_PADDING)
    }

    fn picked(&mut self, words: PickedWords, end: i32) -> PickedPieces {
        let end = end - self.wide(words.whole, TEXT) - 2 * self.px(WHOLE_PADDING);
        let field_of = |row: &Row, width: i32| [0, row.px(width + PICKED_GAP)][usize::from(words.has_field)];
        let name_width = self.lettering.strong.measure(&words.name, self.text(TEXT)).width;
        let has_name = self.next + name_width + self.px(PICKED_GAP) + field_of(self, LEAST_FIELD) <= end;
        let name = has_name.then(|| self.take(name_width, self.px(FIELD.height), PICKED_GAP));

        let stay_width = self.wide(&words.stay, TEXT) + self.px(PICKED_GAP);
        let has_stay = self.next + field_of(self, NARROW_FIELD) + stay_width <= end;
        let left_for_the_field = end - self.next - self.px(PICKED_GAP) - [0, stay_width][usize::from(has_stay)];
        let field_width = left_for_the_field.clamp(self.px(LEAST_FIELD), self.px(FIELD.width));
        let field = words.has_field.then(|| self.take(field_width, self.px(FIELD.height), PICKED_GAP));
        let stay = has_stay.then(|| self.words(words.stay, TEXT, PICKED_GAP));

        PickedPieces {
            name: name.map(|area| (words.name, area)),
            field,
            stay,
            whole: self.pill(words.whole.into(), [WHOLE_PADDING, WHOLE_HEIGHT, 0]),
        }
    }
}

impl Transport {
    pub fn new(layout: &EditorLayout, lettering: Lettering, words: TransportWords) -> Transport {
        let mut row = Row {
            layout,
            lettering,
            next: layout.transport().left + layout.scale.px(LEFT),
        };
        let play = row.take(row.px(PLAY), row.px(PLAY), 0);
        let frames = [0, GAP].map(|gap| row.take(row.px(FRAME.width), row.px(FRAME.height), gap));
        let [now, total] = words.clock;
        let clock = [row.words(now, CLOCK_TEXT, 0), row.words(total, CLOCK_TEXT, GAP)];
        let divider = row.take(row.px(DIVIDER.width).max(1), row.px(DIVIDER.height), GAP);
        let [copy, shrink, gif, save] = endings(&row, [words.copy, words.shrink, words.gif]);
        let end = copy.left - row.px(GAP);
        let picked_width = words.picked.as_ref().map_or(0, |picked| row.whole_width(picked));
        let fits_with = |kept: &String| row.next + row.wide(kept, HINT_TEXT) + row.px(GAP) + picked_width <= end;
        let kept = words.kept.filter(fits_with).map(|kept| row.words(kept, HINT_TEXT, GAP));
        let fits = row.next + row.wide(words.hint, HINT_TEXT) <= end;
        let has_hint = fits && words.picked.is_none();

        Transport {
            play,
            frames,
            clock,
            kept,
            divider,
            hint: has_hint.then(|| row.words(words.hint.into(), HINT_TEXT, 0)),
            picked: words.picked.map(|picked| row.picked(picked, end)),
            copy: (words.copy.into(), copy),
            shrink: (words.shrink.into(), shrink),
            gif: (words.gif.into(), gif),
            save,
        }
    }
}

fn endings(row: &Row, [copy, shrink, gif]: [&str; 3]) -> [Rect; 4] {
    let transport = row.layout.transport();
    let height = row.px(BUTTON_HEIGHT);
    let top = transport.center().y - height / 2;
    let save = Rect {
        left: transport.right - row.px(SAVE_WIDTH),
        top,
        right: transport.right,
        bottom: top + height,
    };
    let before = |next: Rect, words: &str, extra: i32| {
        let right = next.left - row.px(GAP);

        Rect {
            left: right - row.wide(words, BUTTON_TEXT) - row.px(extra),
            right,
            ..next
        }
    };
    let gif = before(save, gif, 2 * BUTTON_PADDING);
    let shrink = before(gif, shrink, 2 * BUTTON_PADDING);

    [before(shrink, copy, 2 * BUTTON_PADDING + BUTTON_ICON + BUTTON_ICON_GAP), shrink, gif, save]
}

pub fn words_and_cancel(layout: &EditorLayout, button: Rect, words_width: i32) -> [Rect; 2] {
    let (side, gap) = (layout.scale.px(CANCEL_ICON), layout.scale.px(CANCEL_GAP));
    let left = button.left + (button.width() - side - gap - words_width) / 2;
    let words = Rect { left, right: left + words_width, ..button };
    let corner = Point {
        x: words.right + gap,
        y: button.top + (button.height() - side) / 2,
    };

    [words, Rect::sized(corner, Size { width: side, height: side })]
}

pub fn icon_and_words(layout: &EditorLayout, button: Rect, words_width: i32) -> [Rect; 2] {
    let (side, gap) = (layout.scale.px(BUTTON_ICON), layout.scale.px(BUTTON_ICON_GAP));
    let left = button.left + (button.width() - side - gap - words_width) / 2;
    let corner = Point { x: left, y: button.top + (button.height() - side) / 2 };
    let icon = Rect::sized(corner, Size { width: side, height: side });

    [
        icon,
        Rect {
            left: icon.right + gap,
            right: icon.right + gap + words_width,
            ..button
        },
    ]
}

pub fn inside_the_field(layout: &EditorLayout, field: Rect) -> Rect {
    let padding = layout.scale.px(FIELD_PADDING);

    Rect {
        left: field.left + padding,
        right: field.right - padding,
        ..field
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Scale;

    struct SevenWide;

    impl TextMeasure for SevenWide {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 6 * text.chars().count() as i32, height }
        }
    }

    fn transport(width: i32, picked: Option<&str>) -> Transport {
        transport_at(width, picked, ["0:16", " / 0:24"])
    }

    fn transport_at(width: i32, picked: Option<&str>, clock: [&str; 2]) -> Transport {
        let layout = EditorLayout {
            window: Size { width, height: 800 },
            scale: Scale::from_dpi(96),
            video: Size { width: 1280, height: 720 },
            length: 24_000,
        };

        let words = TransportWords {
            clock: clock.map(String::from),
            kept: Some("Fica com 0:21".into()),
            hint: "Puxe as pontas azuis para cortar o começo e o fim.",
            picked: picked.map(|name| PickedWords {
                name: name.into(),
                has_field: true,
                stay: "aparece em 0:14,5 e some em 0:18,2".into(),
                whole: "Mostrar no vídeo todo",
            }),
            copy: "Copiar",
            shrink: "Comprimir",
            gif: "Criar GIF",
        };

        Transport::new(&layout, Lettering { plain: &SevenWide, strong: &SevenWide }, words)
    }

    #[test]
    fn the_row_starts_at_the_play_button_and_ends_at_the_save_button() {
        let row = transport(1280, None);

        let (shrink, gif) = (row.shrink.1, row.gif.1);

        assert_eq!([row.play.left, row.play.right], [70, 102]);
        assert_eq!(row.frames.map(|frame| (frame.left, frame.right)), [(102, 128), (128, 154)]);
        assert_eq!(row.clock[0].1.left, 166);
        assert_eq!([row.save.left, row.save.right], [1118, 1260]);
        assert_eq!([gif.left, gif.right], [1018, 1106]);
        assert_eq!([shrink.left, shrink.right, row.copy.1.right], [918, 1006, 906]);
        assert!(row.hint.is_some() && row.picked.is_none());
    }

    #[test]
    fn a_narrow_window_drops_the_words_and_never_runs_under_the_copy_button() {
        let [widest, wide, narrow] = [1400, 1280, 980].map(|width| transport(width, Some("Texto")));
        let end = |row: &Transport| row.picked.as_ref().unwrap().whole.1.right;
        let says_when = |row: &Transport| row.picked.as_ref().unwrap().stay.is_some();

        assert_eq!([&widest, &wide, &narrow].map(|row| row.kept.is_some()), [true, false, false]);
        assert_eq!([&widest, &wide, &narrow].map(says_when), [true, true, false]);
        assert!([widest, wide, narrow].iter().all(|row| end(row) <= row.copy.1.left));
        assert!(transport(900, None).hint.is_none());
    }

    #[test]
    fn the_field_gets_narrower_and_the_name_leaves_before_the_words_go_under_the_copy_button() {
        for clock in [["0:16", " / 0:24"], ["1:12:16", " / 1:12:24"]] {
            let [usual, narrow] = [1280, 980].map(|width| {
                let row = transport_at(width, Some("Texto"), clock);
                let picked = row.picked.unwrap();
                assert!(picked.whole.1.right <= row.copy.1.left, "{width} {clock:?}");

                (picked.field.unwrap().width(), picked.name.is_some())
            });

            assert!((110..=150).contains(&usual.0) && usual.1, "{usual:?}");
            assert!((40..110).contains(&narrow.0), "{narrow:?}");
            assert_eq!(narrow.1, clock[0].len() < 5);
        }
    }

    #[test]
    fn a_button_centers_its_icon_and_words_or_its_percentage_and_x_together() {
        let layout = EditorLayout {
            window: Size { width: 1280, height: 800 },
            scale: Scale::from_dpi(96),
            video: Size { width: 1280, height: 720 },
            length: 24_000,
        };
        let button = Rect { left: 0, top: 0, right: 142, bottom: 32 };
        let [icon, words] = icon_and_words(&layout, button, 80);

        let [percent, cancel] = words_and_cancel(&layout, button, 30);

        assert_eq!([icon.left, button.right - words.right], [19, 19]);
        assert_eq!([percent.left, button.right - cancel.right, cancel.left - percent.right], [45, 45, 9]);
    }
}
