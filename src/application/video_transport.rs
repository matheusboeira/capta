use super::{ports::TextMeasure, video_layout::EditorLayout};
use crate::domain::geometry::{Point, Rect, Size};

pub const TEXT: i32 = 12;
pub const CLOCK_TEXT: i32 = 14;
pub const BUTTON_TEXT: i32 = 13;
pub const BUTTON_ICON: i32 = 15;

const GAP: i32 = 12;
const PICKED_GAP: i32 = 10;
const LEFT: i32 = 6;
const PLAY: i32 = 36;
const KEPT_HEIGHT: i32 = 24;
const KEPT_PADDING: i32 = 10;
const DIVIDER: Size = Size { width: 1, height: 20 };
const FIELD: Size = Size { width: 150, height: 28 };
const FIELD_PADDING: i32 = 9;
const WHOLE_HEIGHT: i32 = 28;
const WHOLE_PADDING: i32 = 12;
const BUTTON_HEIGHT: i32 = 32;
const BUTTON_PADDING: i32 = 14;
const SAVE_WIDTH: i32 = 142;
const BUTTON_ICON_GAP: i32 = 7;

pub type Piece = (String, Rect);

pub struct PickedWords {
    pub name: String,
    pub has_field: bool,
    pub stay: String,
    pub whole: &'static str,
}

pub struct TransportWords {
    pub clock: [String; 2],
    pub kept: String,
    pub hint: &'static str,
    pub picked: Option<PickedWords>,
    pub copy: &'static str,
    pub gif: &'static str,
}

#[derive(Default)]
pub struct PickedPieces {
    pub name: Piece,
    pub field: Option<Rect>,
    pub stay: Option<Piece>,
    pub whole: Piece,
}

#[derive(Default)]
pub struct Transport {
    pub play: Rect,
    pub clock: [Piece; 2],
    pub kept: Piece,
    pub divider: Rect,
    pub hint: Option<Piece>,
    pub picked: Option<PickedPieces>,
    pub copy: Piece,
    pub gif: Rect,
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

    fn wide(&self, text: &str, height: i32) -> i32 {
        self.lettering.plain.measure(text, self.px(height)).width
    }

    fn words(&mut self, text: String, height: i32, gap: i32) -> Piece {
        let area = self.take(self.wide(&text, height), self.px(FIELD.height), gap);

        (text, area)
    }

    fn pill(&mut self, text: String, [padding, height, gap]: [i32; 3]) -> Piece {
        let width = self.wide(&text, TEXT) + 2 * self.px(padding);
        let area = self.take(width, self.px(height), gap);

        (text, area)
    }

    fn picked(&mut self, words: PickedWords, end: i32) -> PickedPieces {
        let width = self.lettering.strong.measure(&words.name, self.px(TEXT)).width;
        let name = self.take(width, self.px(FIELD.height), PICKED_GAP);
        let field = words.has_field.then(|| self.take(self.px(FIELD.width), self.px(FIELD.height), PICKED_GAP));
        let whole = self.wide(words.whole, TEXT) + 2 * self.px(WHOLE_PADDING);
        let has_room = self.next + self.wide(&words.stay, TEXT) + self.px(PICKED_GAP) + whole <= end;
        let stay = has_room.then(|| self.words(words.stay, TEXT, PICKED_GAP));

        PickedPieces {
            name: (words.name, name),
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
        let play = row.take(row.px(PLAY), row.px(PLAY), GAP);
        let [now, total] = words.clock;
        let clock = [row.words(now, CLOCK_TEXT, 0), row.words(total, CLOCK_TEXT, GAP)];
        let kept = row.pill(words.kept, [KEPT_PADDING, KEPT_HEIGHT, GAP]);
        let divider = row.take(row.px(DIVIDER.width).max(1), row.px(DIVIDER.height), GAP);
        let [copy, gif, save] = endings(&row, [words.copy, words.gif]);
        let end = copy.left - row.px(GAP);
        let fits = row.next + row.wide(words.hint, TEXT) <= end;
        let has_hint = fits && words.picked.is_none();

        Transport {
            play,
            clock,
            kept,
            divider,
            hint: has_hint.then(|| row.words(words.hint.into(), TEXT, 0)),
            picked: words.picked.map(|picked| row.picked(picked, end)),
            copy: (words.copy.into(), copy),
            gif,
            save,
        }
    }
}

fn endings(row: &Row, [copy, gif]: [&str; 2]) -> [Rect; 3] {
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

    [before(gif, copy, 2 * BUTTON_PADDING + BUTTON_ICON + BUTTON_ICON_GAP), gif, save]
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
        let layout = EditorLayout {
            window: Size { width, height: 800 },
            scale: Scale::from_dpi(96),
            video: Size { width: 1280, height: 720 },
            length: 24_000,
        };

        let words = TransportWords {
            clock: ["0:16".into(), " / 0:24".into()],
            kept: "0:21".into(),
            hint: "Arraste as pontas azuis para cortar. Clique em um desenho para mudar.",
            picked: picked.map(|name| PickedWords {
                name: name.into(),
                has_field: true,
                stay: "aparece em 0:14,5 e some em 0:18,2".into(),
                whole: "Mostrar no vídeo todo",
            }),
            copy: "Copiar",
            gif: "GIF",
        };

        Transport::new(&layout, Lettering { plain: &SevenWide, strong: &SevenWide }, words)
    }

    #[test]
    fn the_row_starts_at_the_play_button_and_ends_at_the_save_button() {
        let row = transport(1280, None);

        assert_eq!([row.play.left, row.clock[0].1.left], [62, 110]);
        assert_eq!([row.save.left, row.save.right], [1114, 1256]);
        assert_eq!([row.gif.left, row.gif.right, row.copy.1.right], [1056, 1102, 1044]);
        assert!(row.hint.is_some() && row.picked.is_none());
    }

    #[test]
    fn a_narrow_window_drops_the_words_and_never_runs_under_the_copy_button() {
        let (wide, narrow) = (transport(1280, Some("Texto")), transport(980, Some("Texto")));
        let end = |row: &Transport| row.picked.as_ref().unwrap().whole.1.right;

        assert!(wide.picked.as_ref().unwrap().stay.is_some());
        assert!(narrow.picked.as_ref().unwrap().stay.is_none());
        assert!(end(&narrow) <= narrow.copy.1.left && end(&wide) <= wide.copy.1.left);
        assert!(transport(900, None).hint.is_none());
    }

    #[test]
    fn a_button_centers_its_icon_and_words_together() {
        let layout = EditorLayout {
            window: Size { width: 1280, height: 800 },
            scale: Scale::from_dpi(96),
            video: Size { width: 1280, height: 720 },
            length: 24_000,
        };
        let button = Rect { left: 0, top: 0, right: 142, bottom: 32 };
        let [icon, words] = icon_and_words(&layout, button, 80);

        assert_eq!([icon.left, button.right - words.right], [20, 20]);
    }
}
