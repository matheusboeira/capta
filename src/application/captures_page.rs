use super::{
    page::{
        BUTTON_HEIGHT, BUTTON_PADDING, CAPTURE_ACTIONS, CARD_PADDING, Control, Filter, GLYPH_GAP, GLYPH_SIZE,
        GROUP_LABEL_HEIGHT, Glyph, HINT_HEIGHT, Look, Page, Piece, SEGMENT_HEIGHT, SMALL_TEXT, TITLE_HEIGHT,
        TITLE_TEXT, TextStyle, WELL_PADDING,
    },
    ports::TextMeasure,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    recent::KEPT_CAPTURES,
    search::matches,
    settings::Settings,
    texts::{PLACEHOLDER, Texts},
};

const CLIENT: Size = Size { width: 896, height: 540 };
const SMALLEST_CLIENT: Size = Size { width: 680, height: 360 };
const SIDE: i32 = 22;
const TOP: i32 = 16;
const GAP: i32 = 13;
const SEARCH_GAP: i32 = 10;
const DAY_GAP: i32 = 16;
const BOTTOM: i32 = 16;
const THUMBNAIL: Size = Size { width: 201, height: 112 };
const TILE_EDGE: i32 = 1;
const TILE_LABEL_HEIGHT: i32 = 32;
const TILE_LABEL_INSET: i32 = 10;
const ACTION: Size = Size { width: 28, height: 26 };
const PILL_PADDING: i32 = 2;
const PILL_INSET: i32 = 6;
const EMPTY_ICON_SIZE: i32 = 40;
const EMPTY_GAP: i32 = 14;
const EMPTY_HINT_GAP: i32 = 4;
const BAR_WIDTH: i32 = 6;
const BAR_INSET: i32 = 6;
const SMALLEST_BAR: i32 = 32;
const FIELD_TEXT_LEFT: i32 = 36;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub size: String,
    pub day: String,
    pub time: String,
    pub is_copy: bool,
    pub text: Option<String>,
}

pub struct Shelf<'a> {
    pub captures: &'a [Capture],
    pub settings: &'a Settings,
    pub filter: Filter,
    pub query: &'a str,
    pub client: Size,
    pub scroll: i32,
    pub is_confirming: bool,
    pub is_typing: bool,
    pub scale: Scale,
}

pub struct ScrollBar {
    pub track: Rect,
    pub thumb: Rect,
}

struct Arrangement {
    days: Vec<(String, i32)>,
    tiles: Vec<(usize, Rect)>,
    height: i32,
}

pub fn client_size(scale: Scale) -> Size {
    Size {
        width: scale.px(CLIENT.width),
        height: scale.px(CLIENT.height),
    }
}

pub fn smallest_client(scale: Scale) -> Size {
    Size {
        width: scale.px(SMALLEST_CLIENT.width),
        height: scale.px(SMALLEST_CLIENT.height),
    }
}

pub fn thumbnail_size(scale: Scale) -> Size {
    Size {
        width: scale.px(THUMBNAIL.width),
        height: scale.px(THUMBNAIL.height),
    }
}

pub fn text_field(search: Rect, scale: Scale) -> Rect {
    Rect {
        left: search.left + scale.px(FIELD_TEXT_LEFT),
        right: search.right - scale.px(GAP),
        ..search
    }
}

impl Shelf<'_> {
    pub fn shown(&self) -> Vec<usize> {
        (0..self.captures.len()).filter(|index| self.shows(&self.captures[*index])).collect()
    }

    fn shows(&self, capture: &Capture) -> bool {
        let passes = match self.filter {
            Filter::All => true,
            Filter::Copied => capture.is_copy,
            Filter::Saved => !capture.is_copy,
        };

        passes && (!self.is_searching() || capture.text.as_ref().is_some_and(|text| matches(text, self.query)))
    }

    fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    fn unread(&self) -> usize {
        self.captures.iter().filter(|capture| capture.text.is_none()).count()
    }

    fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }

    fn tile(&self) -> Size {
        let (thumbnail, edges) = (thumbnail_size(self.scale), 2 * self.px(TILE_EDGE));

        Size {
            width: thumbnail.width + edges,
            height: thumbnail.height + self.px(TILE_LABEL_HEIGHT) + edges,
        }
    }

    fn columns(&self) -> i32 {
        let (room, gap) = (self.client.width - 2 * self.px(SIDE), self.px(GAP));

        ((room + gap) / (self.tile().width + gap)).max(1)
    }

    fn strip(&self, top: i32, height: i32) -> Rect {
        let width = self.columns() * (self.tile().width + self.px(GAP)) - self.px(GAP);
        let left = (self.client.width - width) / 2;

        Rect { left, top, right: left + width, bottom: top + height }
    }

    fn list_top(&self) -> i32 {
        self.px(TOP) + self.field_height() + self.px(GAP)
    }

    fn field_height(&self) -> i32 {
        self.px(SEGMENT_HEIGHT + 2 * WELL_PADDING)
    }

    fn footer_height(&self) -> i32 {
        self.px(GAP + BUTTON_HEIGHT + BOTTOM)
    }

    fn room(&self) -> i32 {
        self.client.height - self.list_top() - self.footer_height()
    }

    fn arrangement(&self) -> Arrangement {
        let (tile, gap) = (self.tile(), self.px(GAP));
        let (left, columns) = (self.strip(0, 0).left, self.columns());
        let shown = self.shown();
        let empty_height = [0, self.room()][usize::from(shown.is_empty())];
        let mut arranged = Arrangement { days: Vec::new(), tiles: Vec::new(), height: empty_height };
        let is_same_day = |one: &usize, other: &usize| self.captures[*one].day == self.captures[*other].day;

        for day in shown.chunk_by(is_same_day) {
            let label_top = arranged.height + [self.px(DAY_GAP), 0][usize::from(arranged.days.is_empty())];
            let top = label_top + self.px(GROUP_LABEL_HEIGHT) + gap;
            arranged.days.push((self.captures[day[0]].day.clone(), label_top));

            for (place, index) in (0..).zip(day) {
                let x = left + place % columns * (tile.width + gap);
                let y = top + place / columns * (tile.height + gap);
                arranged.tiles.push((*index, Rect::sized(Point { x, y }, tile)));
                arranged.height = y + tile.height;
            }
        }

        arranged
    }

    pub fn farthest(&self) -> i32 {
        (self.arrangement().height - self.room()).max(0)
    }

    pub fn page(&self) -> i32 {
        self.room() - self.px(GROUP_LABEL_HEIGHT)
    }

    pub fn scroll_showing(&self, index: usize) -> i32 {
        let tiles = self.arrangement().tiles;

        let Some((_, tile)) = tiles.into_iter().find(|(shown, _)| *shown == index) else {
            return self.scroll;
        };

        let above = tile.top - self.px(GROUP_LABEL_HEIGHT + GAP);

        self.scroll.max(tile.bottom - self.room()).min(above).max(0)
    }

    pub fn scroll_bar(&self) -> Option<ScrollBar> {
        let farthest = Some(self.farthest()).filter(|farthest| *farthest > 0)?;
        let right = self.client.width - self.px(BAR_INSET);
        let track = Rect {
            left: right - self.px(BAR_WIDTH),
            top: self.list_top(),
            right,
            bottom: self.list_top() + self.room(),
        };
        let length = (track.height() * self.room() / (self.room() + farthest)).max(self.px(SMALLEST_BAR));
        let top = track.top + (track.height() - length) * self.scroll.min(farthest) / farthest;

        Some(ScrollBar { track, thumb: Rect { top, bottom: top + length, ..track } })
    }

    pub fn scroll_with_thumb_at(&self, top: i32) -> i32 {
        let Some(ScrollBar { track, thumb }) = self.scroll_bar() else {
            return 0;
        };

        let travel = (track.height() - thumb.height()).max(1);

        (top - track.top).clamp(0, travel) * self.farthest() / travel
    }

    pub fn pieces(&self, texts: &Texts, measure: &dyn TextMeasure) -> Vec<Piece> {
        let content = self.strip(0, 0);

        let mut page = Page {
            scale: self.scale,
            measure,
            settings: self.settings,
            left: content.left,
            width: content.width(),
            pieces: Vec::new(),
        };

        let arranged = self.arrangement();
        self.add_list(&mut page, &arranged, texts);
        self.add_header(&mut page, texts);
        self.add_footer(&mut page, arranged.height, texts);

        if let Some(bar) = self.scroll_bar() {
            page.add(bar.thumb, Look::ScrollThumb, None);
        }

        page.pieces
    }

    fn add_list(&self, page: &mut Page, arranged: &Arrangement, texts: &Texts) {
        if arranged.tiles.is_empty() {
            self.add_nothing(page, texts);
            return;
        }

        let to_window = Point { x: 0, y: self.list_top() - self.scroll };

        for (day, top) in &arranged.days {
            page.text(self.strip(top + to_window.y, self.px(GROUP_LABEL_HEIGHT)), day, TextStyle::Group);
        }

        for (index, tile) in &arranged.tiles {
            self.add_tile(page, tile.translated(to_window), *index, texts);
        }
    }

    fn add_tile(&self, page: &mut Page, tile: Rect, index: usize, texts: &Texts) {
        let capture = &self.captures[index];
        let inside = tile.deflated(self.px(TILE_EDGE));
        let thumbnail = Rect::sized(inside.origin(), thumbnail_size(self.scale));
        let pill = self.action_pill(thumbnail);
        page.add(tile, Look::Tile, Some(Control::Capture(index)));
        page.add(thumbnail, Look::Thumbnail(index), None);
        page.add(pill, Look::ActionStrip(index), None);
        self.add_actions(page, pill.deflated(self.px(PILL_PADDING)), index);

        let kind = texts.capture_kinds[usize::from(capture.is_copy)];
        let saved = format!("{kind}, {}", capture.time);
        let inset = self.px(TILE_LABEL_INSET);
        let line = Rect {
            left: inside.left + inset,
            top: thumbnail.bottom,
            right: inside.right - inset,
            bottom: inside.bottom,
        };
        let saved_left = line.right - page.width_of(&saved, SMALL_TEXT);
        page.text(Rect { right: saved_left - inset, ..line }, &capture.size, TextStyle::Small);
        page.text(Rect { left: saved_left, ..line }, &saved, TextStyle::Hint);
    }

    fn action_pill(&self, thumbnail: Rect) -> Rect {
        let (padding, inset) = (self.px(PILL_PADDING), self.px(PILL_INSET));
        let count = CAPTURE_ACTIONS.len() as i32;

        let size = Size {
            width: count * self.px(ACTION.width) + 2 * padding,
            height: self.px(ACTION.height) + 2 * padding,
        };

        Rect::sized(
            Point {
                x: thumbnail.right - inset - size.width,
                y: thumbnail.top + inset,
            },
            size,
        )
    }

    fn add_actions(&self, page: &mut Page, row: Rect, index: usize) {
        let size = Size { width: self.px(ACTION.width), height: self.px(ACTION.height) };

        for (place, action) in (0..).zip(CAPTURE_ACTIONS) {
            let area = Rect::sized(Point { x: row.left + place * size.width, y: row.top }, size);
            page.add(area, Look::CaptureAction(action), Some(Control::CaptureAction(index, action)));
        }
    }

    fn add_header(&self, page: &mut Page, texts: &Texts) {
        page.add(
            Rect {
                left: 0,
                top: 0,
                right: self.client.width,
                bottom: self.list_top(),
            },
            Look::Backdrop,
            None,
        );
        let row = self.strip(self.px(TOP), self.field_height());
        let filters =
            Filter::ALL.map(|filter| (Control::Filter(filter), texts.filters[filter as usize], filter == self.filter));
        let search_at = page.pieces.len();
        let segments = Rect { right: row.right + self.px(CARD_PADDING), ..row };
        page.segments(segments, &filters);
        let field = Rect {
            right: page.pieces[search_at].area.left - self.px(SEARCH_GAP),
            ..row
        };
        let placeholder = [texts.search_text, ""][usize::from(self.is_typing || !self.query.is_empty())];
        let placeholder = Look::Text(placeholder.into(), TextStyle::Hint);
        let typed = Piece {
            area: text_field(field, self.scale),
            look: placeholder,
            control: None,
        };
        let search = Piece {
            area: field,
            look: Look::SearchField,
            control: Some(Control::Search),
        };
        page.pieces.splice(search_at..search_at, [search, typed]);
    }

    fn add_footer(&self, page: &mut Page, list_height: i32, texts: &Texts) {
        let top = self.list_top() + list_height.clamp(0, self.room());
        let bottom = self.client.height;
        page.add(Rect { left: 0, top, right: self.client.width, bottom }, Look::Backdrop, None);
        let row = self.strip(top + self.px(GAP), self.px(BUTTON_HEIGHT));
        let keeps = [texts.keeps_saved, texts.keeps_all][usize::from(self.settings.keeps_copies)];

        let note = match (self.is_searching(), self.unread()) {
            (true, unread) if unread > 0 => texts.reading_text.replace(PLACEHOLDER, &unread.to_string()),
            _ => keeps.replace(PLACEHOLDER, &KEPT_CAPTURES.to_string()),
        };

        page.text(row, &note, TextStyle::Hint);
        self.add_delete_all(page, row, texts);
    }

    fn add_delete_all(&self, page: &mut Page, row: Rect, texts: &Texts) {
        let count = self.shown().len();

        if count == 0 {
            return;
        }

        let confirm = texts.confirm_delete.replace(PLACEHOLDER, &count.to_string());
        let label = [texts.delete_all.to_string(), confirm][usize::from(self.is_confirming)].clone();
        let width = page.width_of(&label, SMALL_TEXT) + self.px(GLYPH_SIZE + GLYPH_GAP + 2 * BUTTON_PADDING);

        let look = match self.is_confirming {
            true => Look::DangerButton(Glyph::Trash, label),
            false => Look::GlyphButton(Glyph::Trash, label),
        };

        page.add(Rect { left: row.right - width, ..row }, look, Some(Control::DeleteAll));
    }

    fn add_nothing(&self, page: &mut Page, texts: &Texts) {
        let side = self.px(EMPTY_ICON_SIZE);
        let block = side + self.px(EMPTY_GAP + TITLE_HEIGHT + EMPTY_HINT_GAP + HINT_HEIGHT);
        let top = self.list_top() + (self.room() - block) / 2;
        let middle = self.client.width / 2;
        let icon = Rect::sized(Point { x: middle - side / 2, y: top }, Size { width: side, height: side });
        let title_top = icon.bottom + self.px(EMPTY_GAP);
        let hint_top = title_top + self.px(TITLE_HEIGHT + EMPTY_HINT_GAP);
        let copies = usize::from(self.settings.keeps_copies);

        let [title, hint] = match self.captures.is_empty() {
            true => [
                [texts.no_recent, texts.no_recent_copies][copies],
                [texts.no_recent_hint, texts.no_recent_copies_hint][copies],
            ],
            false => [texts.nothing_found, texts.nothing_found_hint],
        };

        page.add(icon, Look::EmptyIcon, None);

        for (text, style, size, top, height) in [
            (title, TextStyle::Title, TITLE_TEXT, title_top, TITLE_HEIGHT),
            (hint, TextStyle::Hint, SMALL_TEXT, hint_top, HINT_HEIGHT),
        ] {
            let width = page.width_of(text, size);
            let corner = Point { x: middle - width / 2, y: top };
            page.text(Rect::sized(corner, Size { width, height: self.px(height) }), text, style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::page::{area_of, control_at},
        domain::texts::PORTUGUESE,
    };

    const FIRST: Control = Control::Capture(0);

    fn scale() -> Scale {
        Scale::from_dpi(96)
    }

    struct HalfHeightText;

    impl TextMeasure for HalfHeightText {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    fn capture(day: &str, is_copy: bool, text: &str) -> Capture {
        Capture {
            size: "640 × 480".into(),
            day: day.into(),
            time: "14:02".into(),
            is_copy,
            text: Some(text.into()),
        }
    }

    fn three() -> [Capture; 3] {
        [
            capture("Hoje", true, "Pedido 4021"),
            Capture { text: None, ..capture("Hoje", false, "") },
            capture("Ontem", false, "Relatório de março"),
        ]
    }

    fn many(count: usize) -> Vec<Capture> {
        (0..count).map(|_| capture("Hoje", true, "")).collect()
    }

    fn shelf<'a>(captures: &'a [Capture], settings: &'a Settings) -> Shelf<'a> {
        Shelf {
            captures,
            settings,
            filter: Filter::All,
            query: "",
            client: client_size(scale()),
            scroll: 0,
            is_confirming: false,
            is_typing: false,
            scale: scale(),
        }
    }

    fn pieces(shelf: &Shelf) -> Vec<Piece> {
        shelf.pieces(&PORTUGUESE, &HalfHeightText)
    }

    fn words(pieces: &[Piece]) -> Vec<&str> {
        let words = pieces.iter().filter_map(|piece| match &piece.look {
            Look::Text(text, _) | Look::DangerButton(_, text) | Look::GlyphButton(_, text) => Some(text.as_str()),
            _ => None,
        });

        words.collect()
    }

    #[test]
    fn captures_are_grouped_by_day_four_to_a_row_and_centered() {
        let (settings, captures) = (Settings::default(), three());
        let pieces = pieces(&shelf(&captures, &settings));
        let [first, second, third] = [0, 1, 2].map(|index| area_of(&pieces, Control::Capture(index)).unwrap());
        let labels = words(&pieces);

        assert_eq!((first.top, first.width()), (second.top, third.width()));
        assert_eq!(second.left - first.right, GAP);
        assert_eq!((third.left, third.top > first.bottom), (first.left, true));
        assert_eq!(first.left, (CLIENT.width - 4 * first.width() - 3 * GAP) / 2);
        assert_eq!(labels.iter().filter(|label| ["Hoje", "Ontem"].contains(label)).count(), 2);
        assert!(labels.contains(&"Cópia, 14:02") && labels.contains(&"Salva, 14:02"));
    }

    #[test]
    fn a_narrower_window_puts_fewer_captures_in_a_row() {
        let (settings, captures) = (Settings::default(), many(5));
        let narrow = Shelf {
            client: smallest_client(scale()),
            ..shelf(&captures, &settings)
        };

        assert_eq!((shelf(&captures, &settings).columns(), narrow.columns()), (4, 3));
    }

    #[test]
    fn the_filter_and_the_search_narrow_what_is_shown() {
        let (settings, captures) = (Settings::default(), three());
        let filtered = |filter: Filter| Shelf { filter, ..shelf(&captures, &settings) }.shown();
        let found = |query: &str| Shelf { query, ..shelf(&captures, &settings) }.shown();

        assert_eq!(
            [filtered(Filter::All), filtered(Filter::Copied), filtered(Filter::Saved)],
            [vec![0, 1, 2], vec![0], vec![1, 2]]
        );
        assert_eq!(
            [found("pedido"), found("marco relatorio"), found(" "), found("nada")],
            [vec![0], vec![2], vec![0, 1, 2], vec![]]
        );
    }

    #[test]
    fn a_search_says_how_many_captures_are_still_being_read() {
        let (settings, captures) = (Settings::default(), three());
        let searching = Shelf { query: "pedido", ..shelf(&captures, &settings) };

        assert!(words(&pieces(&searching)).contains(&"Lendo o texto das capturas, faltam 1"));
        assert!(words(&pieces(&shelf(&captures, &settings))).contains(&"Guarda as últimas 50 capturas"));
    }

    #[test]
    fn what_scrolls_under_the_header_and_the_footer_cannot_be_clicked() {
        let (settings, captures) = (Settings::default(), many(40));
        let scrolled = Shelf { scroll: 60, ..shelf(&captures, &settings) };
        let pieces = pieces(&scrolled);
        let tile = area_of(&pieces, FIRST).unwrap();
        let under_the_header = Point { x: tile.left + 4, y: scrolled.list_top() - 4 };

        assert!(tile.contains(under_the_header));
        assert!(!matches!(control_at(&pieces, under_the_header), Some(Control::Capture(_))));
        assert_eq!(control_at(&pieces, Point { y: scrolled.list_top() + 4, ..under_the_header }), Some(FIRST));
    }

    #[test]
    fn the_thumb_of_the_scroll_bar_and_the_list_say_the_same_place() {
        let (settings, captures) = (Settings::default(), many(50));
        let top = shelf(&captures, &settings);
        let end = Shelf { scroll: top.farthest(), ..shelf(&captures, &settings) };
        let (at_top, at_end) = (top.scroll_bar().unwrap(), end.scroll_bar().unwrap());

        assert_eq!((at_top.thumb.top, at_end.thumb.bottom), (at_top.track.top, at_end.track.bottom));
        assert_eq!(top.scroll_with_thumb_at(at_end.thumb.top), top.farthest());
        assert_eq!(top.scroll_with_thumb_at(0), 0);
        assert!(shelf(&captures[..3], &settings).scroll_bar().is_none());
    }

    #[test]
    fn a_capture_reached_with_the_keyboard_scrolls_into_view() {
        let (settings, captures) = (Settings::default(), many(50));
        let top = shelf(&captures, &settings);
        let shown = Shelf {
            scroll: top.scroll_showing(49),
            ..shelf(&captures, &settings)
        };
        let last = area_of(&pieces(&shown), Control::Capture(49)).unwrap();

        assert_eq!(top.scroll_showing(0), 0);
        assert_eq!(last.bottom, shown.list_top() + shown.room());
    }

    #[test]
    fn deleting_all_asks_first_and_counts_only_what_is_shown() {
        let (settings, captures) = (Settings::default(), three());
        let saved = Shelf { filter: Filter::Saved, ..shelf(&captures, &settings) };
        let confirming = Shelf {
            is_confirming: true,
            filter: Filter::Saved,
            ..shelf(&captures, &settings)
        };
        let nothing = Shelf { query: "nada", ..shelf(&captures, &settings) };

        assert!(words(&pieces(&saved)).contains(&"Apagar todas"));
        assert!(words(&pieces(&confirming)).contains(&"Mandar 2 para a Lixeira?"));
        assert_eq!(area_of(&pieces(&nothing), Control::DeleteAll), None);
    }

    #[test]
    fn with_nothing_to_show_the_message_stands_clear_of_the_footer() {
        let (settings, captures) = (Settings::default(), three());
        let nothing = Shelf { query: "nada", ..shelf(&captures, &settings) };

        for (shelf, title) in [(nothing, "Nada encontrado"), (shelf(&[], &settings), "Nenhuma captura ainda")] {
            let pieces = pieces(&shelf);
            let footer = pieces.iter().rposition(|piece| piece.look == Look::Backdrop).unwrap();
            let message = pieces.iter().find(|piece| piece.look == Look::Text(title.into(), TextStyle::Title)).unwrap();

            assert!(message.area.bottom < pieces[footer].area.top, "{title}");
        }
    }

    #[test]
    fn the_actions_sit_side_by_side_in_a_pill_at_the_top_right_of_the_picture() {
        let (settings, captures) = (Settings::default(), three());
        let pieces = pieces(&shelf(&captures, &settings));
        let actions = CAPTURE_ACTIONS.map(|action| area_of(&pieces, Control::CaptureAction(0, action)).unwrap());
        let picture = pieces.iter().find(|piece| piece.look == Look::Thumbnail(0)).unwrap().area;
        let pill = pieces.iter().find(|piece| piece.look == Look::ActionStrip(0)).unwrap().area;

        assert_eq!((picture.right - pill.right, pill.top - picture.top), (PILL_INSET, PILL_INSET));
        assert_eq!(pill.deflated(PILL_PADDING).left, actions[0].left);
        assert_eq!(pill.deflated(PILL_PADDING).right, actions[4].right);
        assert!(actions.windows(2).all(|pair| pair[1].left == pair[0].right));
    }
}
