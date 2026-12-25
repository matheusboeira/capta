use super::{
    page::{
        BUTTON_HEIGHT, BUTTON_PADDING, BUTTON_TEXT, CAPTURE_ACTIONS, CARD_PADDING, CaptureAction, Control, EmptyShelf,
        Filter, GLYPH_GAP, GLYPH_SIZE, GROUP_LABEL_HEIGHT, Glyph, Look, Page, Piece, SEGMENT_HEIGHT, SMALL_TEXT,
        TITLE_TEXT, TextStyle, TileLabel, WELL_PADDING, area_of,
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

const CLIENT: Size = Size { width: 900, height: 551 };
const SMALLEST_CLIENT: Size = Size { width: 680, height: 360 };
const SIDE: i32 = 22;
const TOP: i32 = 16;
const GAP: i32 = 14;
const SEARCH_GAP: i32 = 12;
const DAY_GAP: i32 = 16;
const BOTTOM: i32 = 22;
const THUMBNAIL: Size = Size { width: 199, height: 112 };
const TILE_EDGE: i32 = 1;
const TILE_LABEL_HEIGHT: i32 = 32;
const TILE_LABEL_INSET: i32 = 10;
const TILE_LABEL_GAP: i32 = 8;
const ACTION: i32 = 27;
const ACTION_GAP: i32 = 1;
const PILL_HEIGHT: i32 = 32;
const PILL_PADDING: i32 = 5;
const PILL_INSET: i32 = 7;
const ACTION_DIVIDER: Size = Size { width: 1, height: 16 };
const ACTION_DIVIDER_GAP: i32 = 4;
const NOTICE_HEIGHT: i32 = 42;
const NOTICE_PADDING: i32 = 6;
const NOTICE_TEXT_LEFT: i32 = 16;
const EMPTY_ICON_SIZE: i32 = 30;
const EMPTY_GAP: i32 = 8;
const EMPTY_ACTION_GAP: i32 = 20;
const EMPTY_TITLE_HEIGHT: i32 = 22;
const EMPTY_HINT_HEIGHT: i32 = 18;
const CLEAR_HEIGHT: i32 = 32;
const CAPTURE_HEIGHT: i32 = 34;
const KEYS_ROW_HEIGHT: i32 = 22;
const KEY_PADDING: i32 = 7;
const KEY_GAP: i32 = 4;
const CLEAR_SEARCH: i32 = 24;
const CLEAR_SEARCH_INSET: i32 = 4;
const TIP_PADDING: i32 = 10;
const TIP_HEIGHT: i32 = 26;
const TIP_GAP: i32 = 4;
const BAR_WIDTH: i32 = 6;
const BAR_INSET: i32 = 6;
const SMALLEST_BAR: i32 = 32;
const FIELD_TEXT_LEFT: i32 = 39;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub name: Option<String>,
    pub size: String,
    pub day: String,
    pub time: String,
    pub is_copy: bool,
    pub text: Option<String>,
    pub is_leaving: bool,
}

impl Capture {
    fn matches(&self, query: &str) -> bool {
        let words = [self.name.as_deref(), self.text.as_deref()].map(Option::unwrap_or_default).join(" ");

        matches(&words, query)
    }
}

pub struct Shelf<'a> {
    pub captures: &'a [Capture],
    pub copied: Option<usize>,
    pub keycaps: &'a [String],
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
        right: search.right - scale.px(2 * CLEAR_SEARCH_INSET + CLEAR_SEARCH),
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

        passes && !capture.is_leaving && (!self.is_searching() || capture.matches(self.query))
    }

    fn leaving(&self) -> usize {
        self.captures.iter().filter(|capture| capture.is_leaving).count()
    }

    fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    fn unread(&self) -> usize {
        self.captures.iter().filter(|capture| capture.text.is_none() && !capture.is_leaving).count()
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
        self.add_footer(&mut page, texts);

        if let Some(bar) = self.scroll_bar() {
            page.add(bar.thumb, Look::ScrollThumb, None);
        }

        self.add_tip(&mut page, texts);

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
        self.add_actions(page, pill, index);

        let inset = self.px(TILE_LABEL_INSET);
        let line = Rect {
            left: inside.left + inset,
            top: thumbnail.bottom,
            right: inside.right - inset,
            bottom: inside.bottom,
        };
        let moment = match capture.is_copy {
            true => format!("{}, {}", texts.capture_kinds[1], capture.time),
            false => capture.time.clone(),
        };
        let title = capture.name.as_ref().unwrap_or(&capture.size).clone();
        let taken = page.width_of(&title, TITLE_TEXT)
            + page.width_of(&capture.size, SMALL_TEXT)
            + page.width_of(&moment, SMALL_TEXT)
            + 2 * self.px(TILE_LABEL_GAP);
        let shows_size = capture.name.is_some() && taken <= line.width();

        let label = TileLabel {
            capture: index,
            title,
            detail: [String::new(), capture.size.clone()][usize::from(shows_size)].clone(),
            moment,
            copied: (self.copied == Some(index)).then_some(texts.copied),
            actions: texts.capture_actions,
        };
        page.add(line, Look::TileLabel(label), None);
    }

    fn action_pill(&self, thumbnail: Rect) -> Rect {
        let inset = self.px(PILL_INSET);
        let count = CAPTURE_ACTIONS.len() as i32;
        let divider = self.px(ACTION_DIVIDER.width).max(1) + 2 * self.px(ACTION_DIVIDER_GAP);

        let size = Size {
            width: count * self.px(ACTION) + (count - 2) * self.px(ACTION_GAP) + divider + 2 * self.px(PILL_PADDING),
            height: self.px(PILL_HEIGHT),
        };

        Rect::sized(
            Point {
                x: thumbnail.right - inset - size.width,
                y: thumbnail.top + inset,
            },
            size,
        )
    }

    fn add_actions(&self, page: &mut Page, pill: Rect, index: usize) {
        let side = self.px(ACTION);
        let top = pill.top + (pill.height() - side) / 2;
        let size = Size { width: side, height: side };
        let mut left = pill.left + self.px(PILL_PADDING);

        for action in CAPTURE_ACTIONS {
            if action == CaptureAction::Delete {
                left = self.add_action_divider(page, pill, left, index);
            }

            let is_done = action == CaptureAction::Copy && self.copied == Some(index);
            let look = [Look::CaptureAction(action), Look::CopyDone][usize::from(is_done)].clone();
            let area = Rect::sized(Point { x: left, y: top }, size);
            page.add(area, look, Some(Control::CaptureAction(index, action)));
            left = area.right + self.px(ACTION_GAP);
        }
    }

    fn add_action_divider(&self, page: &mut Page, pill: Rect, after: i32, index: usize) -> i32 {
        let height = self.px(ACTION_DIVIDER.height);
        let corner = Point {
            x: after - self.px(ACTION_GAP) + self.px(ACTION_DIVIDER_GAP),
            y: pill.top + (pill.height() - height) / 2,
        };
        let line = Rect::sized(corner, Size { width: self.px(ACTION_DIVIDER.width).max(1), height });
        page.add(line, Look::ActionDivider(index), None);

        line.right + self.px(ACTION_DIVIDER_GAP)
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
        let placeholder = Look::Text(placeholder.into(), TextStyle::Soft);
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

        if !self.query.is_empty() {
            page.add(self.clear_search(field), Look::ClearSearch, Some(Control::ClearSearch));
        }
    }

    fn clear_search(&self, field: Rect) -> Rect {
        let side = self.px(CLEAR_SEARCH);
        let corner = Point {
            x: field.right - self.px(CLEAR_SEARCH_INSET) - side,
            y: field.top + (field.height() - side) / 2,
        };

        Rect::sized(corner, Size { width: side, height: side })
    }

    fn add_tip(&self, page: &mut Page, texts: &Texts) {
        let Some(button) = area_of(&page.pieces, Control::ClearSearch) else {
            return;
        };

        let words = texts.clear_search[1];
        let size = Size {
            width: page.width_of(words, SMALL_TEXT) + 2 * self.px(TIP_PADDING),
            height: self.px(TIP_HEIGHT),
        };
        let corner = Point {
            x: button.center().x - size.width / 2,
            y: button.bottom + self.px(CLEAR_SEARCH_INSET + TIP_GAP),
        };
        page.add(Rect::sized(corner, size), Look::Tip(Control::ClearSearch, words.into()), None);
    }

    fn add_footer(&self, page: &mut Page, texts: &Texts) {
        let top = self.list_top() + self.room();
        let bottom = self.client.height;
        page.add(Rect { left: 0, top, right: self.client.width, bottom }, Look::Backdrop, None);
        let row = self.strip(top + self.px(GAP), self.px(BUTTON_HEIGHT));
        let taken = self.add_delete_all(page, row, texts);
        let free = Rect { right: row.right - taken, ..row };

        match self.leaving() {
            0 if self.shown().is_empty() => {}
            0 => page.text(free, &self.note(texts), TextStyle::Soft),
            count => self.add_undo(page, free, &counted(texts.deleted, count), texts),
        }
    }

    fn note(&self, texts: &Texts) -> String {
        let keeps = [texts.keeps_saved, texts.keeps_all][usize::from(self.settings.keeps_copies)];

        match (self.is_searching(), self.unread()) {
            (true, unread) if unread > 0 => counted(texts.reading_text, unread),
            _ => keeps.replace(PLACEHOLDER, &KEPT_CAPTURES.to_string()),
        }
    }

    fn add_undo(&self, page: &mut Page, row: Rect, words: &str, texts: &Texts) {
        let (height, padding) = (self.px(NOTICE_HEIGHT), self.px(NOTICE_PADDING));
        let text_left = row.left + self.px(NOTICE_TEXT_LEFT);
        let text_right = text_left + page.width_of(words, TITLE_TEXT);
        let button = Rect {
            left: text_right + self.px(NOTICE_TEXT_LEFT),
            right: text_right + self.px(NOTICE_TEXT_LEFT) + self.glyph_button_width(page, texts.undo_delete),
            ..row
        };
        let top = row.center().y - height / 2;
        let plate = Rect {
            left: row.left,
            top,
            right: button.right + padding,
            bottom: top + height,
        };

        page.add(plate, Look::Notice, None);
        page.text(Rect { left: text_left, right: text_right, ..row }, words, TextStyle::Title);
        page.add(button, Look::GlyphButton(Glyph::Undo, texts.undo_delete.into()), Some(Control::UndoDelete));
    }

    fn glyph_button_width(&self, page: &Page, label: &str) -> i32 {
        page.width_of(label, BUTTON_TEXT) + self.px(GLYPH_SIZE + GLYPH_GAP + 2 * BUTTON_PADDING)
    }

    fn add_delete_all(&self, page: &mut Page, row: Rect, texts: &Texts) -> i32 {
        let count = self.shown().len();

        if count == 0 {
            return 0;
        }

        let shows_all = self.filter == Filter::All && !self.is_searching();

        let label = match (self.is_confirming, shows_all) {
            (true, _) => texts.confirm_delete.replace(PLACEHOLDER, &count.to_string()),
            (false, true) => texts.delete_all.into(),
            (false, false) => texts.delete_shown.replace(PLACEHOLDER, &count.to_string()),
        };
        let width = self.glyph_button_width(page, &label);

        let look = match self.is_confirming {
            true => Look::DangerButton(Glyph::Trash, label),
            false => Look::GlyphButton(Glyph::Trash, label),
        };

        page.add(Rect { left: row.right - width, ..row }, look, Some(Control::DeleteAll));

        width + self.px(GAP)
    }

    fn add_nothing(&self, page: &mut Page, texts: &Texts) {
        let way_out = self.way_out();
        let height = self.px(EMPTY_ICON_SIZE + 2 * EMPTY_GAP + EMPTY_TITLE_HEIGHT + EMPTY_HINT_HEIGHT);
        let below = way_out.map_or(0, |way_out| self.px(EMPTY_ACTION_GAP) + self.way_out_height(way_out));
        let top = self.list_top() + (self.room() - height - below) / 2;
        let (title, hint) = self.empty_words(texts);
        let emptiness = [EmptyShelf::WithoutCaptures, EmptyShelf::WithoutMatches][usize::from(self.is_searching())];
        let title_top = top + self.px(EMPTY_ICON_SIZE + EMPTY_GAP);
        let hint_top = title_top + self.px(EMPTY_TITLE_HEIGHT + EMPTY_GAP);

        let line = |top: i32, height: i32| self.strip(top, self.px(height));

        page.add(
            self.in_the_middle(top, page.size(EMPTY_ICON_SIZE, EMPTY_ICON_SIZE)),
            Look::EmptyIcon(emptiness),
            None,
        );
        page.add(line(title_top, EMPTY_TITLE_HEIGHT), Look::Centered(title, TextStyle::Subheading), None);
        page.add(line(hint_top, EMPTY_HINT_HEIGHT), Look::Centered(hint, TextStyle::Soft), None);

        if let Some(way_out) = way_out {
            let action_top = hint_top + self.px(EMPTY_HINT_HEIGHT + EMPTY_ACTION_GAP);
            self.add_way_out(page, action_top, way_out, texts);
        }
    }

    fn in_the_middle(&self, top: i32, size: Size) -> Rect {
        Rect::sized(Point { x: (self.client.width - size.width) / 2, y: top }, size)
    }

    fn has_no_captures(&self) -> bool {
        self.captures.iter().all(|capture| capture.is_leaving)
    }

    fn way_out(&self) -> Option<WayOut> {
        match (self.is_searching(), self.unread(), self.has_no_captures()) {
            (true, 0, _) => Some(WayOut::ClearTheSearch),
            (false, _, true) => Some(WayOut::Capture),
            _ => None,
        }
    }

    fn empty_words(&self, texts: &Texts) -> (String, String) {
        if self.is_searching() {
            return match self.unread() {
                0 => (texts.nothing_found.replace(PLACEHOLDER, self.query.trim()), texts.nothing_found_hint.into()),
                unread => (texts.searching.into(), counted(texts.reading_text, unread)),
            };
        }

        let kept = [Filter::Saved, Filter::All][usize::from(self.settings.keeps_copies)];
        let filter = [self.filter, kept][usize::from(self.has_no_captures())];
        let [title, hint] = texts.no_captures_yet[filter as usize];

        (title.into(), hint.into())
    }

    fn way_out_height(&self, way_out: WayOut) -> i32 {
        match way_out {
            WayOut::ClearTheSearch => self.px(CLEAR_HEIGHT),
            WayOut::Capture => self.px(CAPTURE_HEIGHT + EMPTY_GAP + KEYS_ROW_HEIGHT),
        }
    }

    fn add_way_out(&self, page: &mut Page, top: i32, way_out: WayOut, texts: &Texts) {
        match way_out {
            WayOut::ClearTheSearch => {
                let label = texts.clear_search[0];
                let size = Size {
                    width: page.button_width(label),
                    height: self.px(CLEAR_HEIGHT),
                };
                page.add(self.in_the_middle(top, size), Look::Button(label.into()), Some(Control::ShowAllAgain));
            }
            WayOut::Capture => {
                let label = texts.capture_now;
                let size = Size {
                    width: self.glyph_button_width(page, label),
                    height: self.px(CAPTURE_HEIGHT),
                };
                let button = self.in_the_middle(top, size);
                let look = Look::PrimaryButton(Glyph::Viewfinder, label.into());
                page.add(button, look, Some(Control::CaptureNow));
                self.add_keys(page, button.bottom + self.px(EMPTY_GAP), texts);
            }
        }
    }

    fn add_keys(&self, page: &mut Page, top: i32, texts: &Texts) {
        let (height, gap) = (self.px(KEYS_ROW_HEIGHT), self.px(KEY_GAP));
        let widths: Vec<i32> = self.keycaps.iter().map(|key| self.key_width(page, key)).collect();
        let words = page.width_of(texts.or_press, SMALL_TEXT);
        let after_the_words = words + self.px(TILE_LABEL_GAP);
        let width = after_the_words + widths.iter().map(|width| width + gap).sum::<i32>() - gap;
        let row = self.in_the_middle(top, Size { width, height });
        page.text(Rect { right: row.left + words, ..row }, texts.or_press, TextStyle::Hint);
        let mut left = row.left + after_the_words;

        for (key, width) in self.keycaps.iter().zip(widths) {
            page.add(Rect { left, right: left + width, ..row }, Look::Key(key.clone()), None);
            left += width + gap;
        }
    }

    fn key_width(&self, page: &Page, key: &str) -> i32 {
        (page.width_of(key, SMALL_TEXT) + 2 * self.px(KEY_PADDING)).max(self.px(KEYS_ROW_HEIGHT))
    }
}

#[derive(Clone, Copy)]
enum WayOut {
    ClearTheSearch,
    Capture,
}

fn counted([one, many]: [&str; 2], count: usize) -> String {
    [many.replace(PLACEHOLDER, &count.to_string()), one.into()][usize::from(count == 1)].clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{application::page::control_at, domain::texts::PORTUGUESE};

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
            name: (!is_copy).then(|| "Pedido".into()),
            size: "640 × 480".into(),
            day: day.into(),
            time: "14:02".into(),
            is_copy,
            text: Some(text.into()),
            is_leaving: false,
        }
    }

    fn label(pieces: &[Piece], index: usize) -> &TileLabel {
        let mut labels = pieces.iter().filter_map(|piece| match &piece.look {
            Look::TileLabel(label) => Some(label),
            _ => None,
        });

        labels.find(|label| label.capture == index).unwrap()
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
            copied: None,
            keycaps: &[],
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
            Look::Text(text, _)
            | Look::Centered(text, _)
            | Look::Button(text)
            | Look::PrimaryButton(_, text)
            | Look::DangerButton(_, text)
            | Look::GlyphButton(_, text)
            | Look::Key(text) => Some(text.as_str()),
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
    }

    #[test]
    fn a_saved_capture_is_called_by_its_file_and_a_copy_by_its_size() {
        let (settings, captures) = (Settings::default(), three());
        let pieces = pieces(&shelf(&captures, &settings));
        let told = [0, 1].map(|index| {
            let label = label(&pieces, index);

            [label.title.as_str(), label.detail.as_str(), label.moment.as_str()]
        });

        assert_eq!(told, [["640 × 480", "", "Cópia, 14:02"], ["Pedido", "640 × 480", "14:02"]]);
    }

    #[test]
    fn a_long_file_name_takes_the_place_of_the_size() {
        let settings = Settings::default();
        let captures = [Capture {
            name: Some("Um nome de arquivo comprido demais".into()),
            ..capture("Hoje", false, "")
        }];

        assert_eq!(label(&pieces(&shelf(&captures, &settings)), 0).detail, "");
    }

    #[test]
    fn a_capture_just_copied_says_so_with_a_check_in_place_of_its_button() {
        let (settings, captures) = (Settings::default(), three());
        let pieces = pieces(&Shelf { copied: Some(1), ..shelf(&captures, &settings) });
        let copy = Some(Control::CaptureAction(1, CaptureAction::Copy));

        assert_eq!([0, 1].map(|index| label(&pieces, index).copied), [None, Some("Copiada")]);
        assert!(pieces.iter().any(|piece| piece.look == Look::CopyDone && piece.control == copy));
    }

    #[test]
    fn a_deleted_capture_leaves_its_place_and_can_be_brought_back() {
        let (settings, mut captures) = (Settings::default(), three());
        captures[1].is_leaving = true;
        let shelf = shelf(&captures, &settings);
        let pieces = pieces(&shelf);

        assert_eq!(shelf.shown(), [0, 2]);
        assert!(words(&pieces).contains(&"Captura apagada"));
        assert!(area_of(&pieces, Control::UndoDelete).is_some());
    }

    #[test]
    fn deleting_the_last_capture_still_offers_to_undo() {
        let (settings, mut captures) = (Settings::default(), three());
        captures.iter_mut().for_each(|capture| capture.is_leaving = true);
        let pieces = pieces(&shelf(&captures, &settings));
        let words = words(&pieces);

        assert!(words.contains(&"3 capturas apagadas") && words.contains(&"Nenhuma captura ainda"));
        assert!(area_of(&pieces, Control::UndoDelete).is_some());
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
            [found("4021"), found("marco relatorio"), found("pedido"), found(" "), found("nada")],
            [vec![0], vec![2], vec![0, 1, 2], vec![0, 1, 2], vec![]]
        );
    }

    #[test]
    fn a_search_says_how_many_captures_are_still_being_read() {
        let (settings, captures) = (Settings::default(), three());
        let reading = "Lendo o texto de mais 1 captura";
        let finding = Shelf { query: "pedido", ..shelf(&captures, &settings) };
        let looking = pieces(&Shelf { query: "nada", ..shelf(&captures, &settings) });
        let kept = "Mostra as últimas 50. Cópias mais antigas são apagadas; as salvas continuam na pasta.";

        assert!(words(&pieces(&finding)).contains(&reading));
        assert!(words(&looking).contains(&"Procurando…") && words(&looking).contains(&reading));
        assert_eq!(area_of(&looking, Control::ShowAllAgain), None);
        assert!(words(&pieces(&shelf(&captures, &settings))).contains(&kept));
    }

    #[test]
    fn a_search_with_no_answer_says_where_it_looked_and_can_be_cleared() {
        let settings = Settings::default();
        let captures = [capture("Hoje", true, "Pedido 4021")];
        let pieces = pieces(&Shelf { query: "nada", ..shelf(&captures, &settings) });
        let words = words(&pieces);

        assert!(words.contains(&"Nada encontrado para “nada”"));
        assert!(words.contains(&"A busca olha o texto e o nome das capturas."));
        assert!([Control::ClearSearch, Control::ShowAllAgain].iter().all(|way| area_of(&pieces, *way).is_some()));
    }

    #[test]
    fn with_no_captures_the_window_offers_to_make_one_and_shows_the_keys() {
        let settings = Settings::default();
        let keycaps = ["Ctrl", "Shift", "S"].map(String::from);
        let pieces = pieces(&Shelf { keycaps: &keycaps, ..shelf(&[], &settings) });
        let words = words(&pieces);

        assert!(area_of(&pieces, Control::CaptureNow).is_some());
        assert!(["ou aperte", "Ctrl", "Shift", "S"].iter().all(|word| words.contains(word)));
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

        assert!(words(&pieces(&shelf(&captures, &settings))).contains(&"Apagar todas"));
        assert!(words(&pieces(&saved)).contains(&"Apagar estas 2"));
        assert!(words(&pieces(&confirming)).contains(&"Mandar 2 para a Lixeira?"));
        assert_eq!(area_of(&pieces(&nothing), Control::DeleteAll), None);
    }

    #[test]
    fn with_nothing_to_show_the_message_stands_clear_of_the_footer() {
        let settings = Settings::default();
        let captures = [capture("Hoje", true, "Pedido 4021")];
        let nothing = Shelf {
            query: "nada",
            client: smallest_client(scale()),
            ..shelf(&captures, &settings)
        };

        for (shelf, title) in
            [(nothing, "Nada encontrado para “nada”"), (shelf(&[], &settings), "Nenhuma captura ainda")]
        {
            let pieces = pieces(&shelf);
            let footer = pieces.iter().rposition(|piece| piece.look == Look::Backdrop).unwrap();
            let ways_out = [Control::ShowAllAgain, Control::CaptureNow];
            let way_out = ways_out.into_iter().find_map(|way| area_of(&pieces, way)).unwrap();

            assert!(words(&pieces).contains(&title));
            assert!(way_out.bottom < pieces[footer].area.top, "{title}");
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
        assert_eq!((actions[0].left - pill.left, pill.right - actions[4].right), (PILL_PADDING, PILL_PADDING));
        assert!(actions[..4].windows(2).all(|pair| pair[1].left - pair[0].right == ACTION_GAP));
        assert_eq!(actions[4].left - actions[3].right, 2 * ACTION_DIVIDER_GAP + ACTION_DIVIDER.width);
    }
}
