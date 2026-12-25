use super::{
    chrome::Label,
    color_panel::{ColorLook, share_in},
    panel_parts::{
        DIAL_HEIGHT, DialChrome, LINE_HEIGHT, PADDING_X, PADDING_Y, PANEL_WIDTH, RESET_HEIGHT, ResetWord,
        SEGMENTS_HEIGHT, Segment, Segments, TEXT_HEIGHT, centered,
    },
};
use crate::domain::{
    geometry::{Point, Rect, Size},
    joint::{Arrangement, GAPS, Joint},
};

pub const TILE_COUNT: usize = 9;

const ARRANGEMENTS: [Arrangement; 3] = [Arrangement::Row, Arrangement::Column, Arrangement::Grid];
const GAP: i32 = 10;
const WAY_ICON: i32 = 12;
const WAY_ICON_GAP: i32 = 4;
const WAY_TEXT_HEIGHT: f32 = 11.6;
const TILE_COLUMNS: usize = 3;
const TILE_ROWS: i32 = 3;
const TILE_HEIGHT: i32 = 49;
const TILE_INSET: i32 = 4;
const TILES_GAP: i32 = 7;
const BADGE: i32 = 17;
const BADGE_OUT: Size = Size { width: 4, height: 5 };
const BADGE_TEXT_HEIGHT: i32 = 11;
const PLUS: i32 = 18;
const PLUS_INSET: i32 = 4;
const PASTE_HEIGHT: i32 = 32;
const PASTE_PADDING: i32 = 9;
const PASTE_ICON: i32 = 14;
const PASTE_ICON_GAP: i32 = 8;
const PASTE_TEXT_HEIGHT: f32 = 12.3;
const PASTE_KEY_TEXT_HEIGHT: f32 = 11.5;
const DIVIDER_HEIGHT: i32 = 1;
const SWITCH: Size = Size { width: 30, height: 17 };
const NOTE_HEIGHT: i32 = 16;
const NOTE_TEXT_HEIGHT: f32 = 11.8;
const PAINTED_PAST_THE_EDGE: i32 = 4;
const HEIGHT: i32 = 2 * PADDING_Y
    + SEGMENTS_HEIGHT
    + LINE_HEIGHT
    + TILE_ROWS * TILE_HEIGHT
    + (TILE_ROWS - 1) * TILES_GAP
    + PASTE_HEIGHT
    + DIVIDER_HEIGHT
    + DIAL_HEIGHT
    + SWITCH.height
    + NOTE_HEIGHT
    + RESET_HEIGHT
    + 8 * GAP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinPart {
    Way(Arrangement),
    Tile(usize),
    Paste,
    Gap,
    Even,
    Reset,
}

#[derive(Default)]
pub struct JoinPanel {
    is_open: bool,
    tiles: Vec<Option<usize>>,
    can_paste: bool,
    hovered: Option<JoinPart>,
    grip: Option<i32>,
    pulled_to: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JoinChrome {
    pub panel: Rect,
    pub ways: Segments,
    pub way_icons: Vec<Rect>,
    pub title: Label,
    pub count: Option<Label>,
    pub tiles: Vec<CaptureTile>,
    pub paste: PasteButton,
    pub divider: Rect,
    pub gap: DialChrome,
    pub even: Switch,
    pub note: Option<Label>,
    pub reset: Option<ResetWord>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureTile {
    pub area: Rect,
    pub place: Option<Label>,
    pub plus: Option<Rect>,
    pub is_leaving: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PasteButton {
    pub area: Rect,
    pub icon: Rect,
    pub text: Label,
    pub key: Option<Label>,
    pub is_enabled: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    pub name: Label,
    pub area: Rect,
    pub is_on: bool,
}

pub struct JoinLook<'a> {
    pub colors: ColorLook<'a>,
}

struct Places {
    ways: Rect,
    heading: Rect,
    tiles: [Rect; TILE_COUNT],
    paste: Rect,
    divider: Rect,
    gap: Rect,
    even: Rect,
    note: Option<Rect>,
    reset: Option<Rect>,
}

impl JoinPanel {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn close(&mut self) -> bool {
        self.let_go();
        self.hovered = None;

        std::mem::take(&mut self.is_open)
    }

    pub fn offer(&mut self, mut tiles: Vec<Option<usize>>) {
        tiles.truncate(TILE_COUNT);
        self.tiles = tiles;
    }

    pub fn source_of(&self, tile: usize) -> Option<usize> {
        self.tiles.get(tile).copied().flatten()
    }

    pub fn can_paste(&self) -> bool {
        self.can_paste
    }

    pub fn allow_pasting(&mut self, can_paste: bool) {
        self.can_paste = can_paste;
    }

    pub fn hover(&mut self, part: Option<JoinPart>) {
        self.hovered = part;
    }

    pub fn hovered(&self) -> Option<JoinPart> {
        self.hovered
    }

    pub fn grab(&mut self, grip: i32) {
        self.grip = Some(grip);
    }

    pub fn grip(&self) -> Option<i32> {
        self.grip
    }

    pub fn pull(&mut self, share: f32) -> i32 {
        self.pulled_to = Some(share);
        let (narrowest, widest) = (*GAPS.start(), *GAPS.end());

        narrowest + (share * (widest - narrowest) as f32).round() as i32
    }

    pub fn let_go(&mut self) -> bool {
        self.pulled_to = None;

        self.grip.take().is_some()
    }

    fn share(&self, joint: &Joint) -> f32 {
        self.pulled_to.unwrap_or(share_of(joint.gap()))
    }
}

impl JoinChrome {
    pub fn changed_since(&self, before: &JoinChrome) -> Vec<Rect> {
        let same_but_for_the_gap = JoinChrome {
            gap: self.gap.clone(),
            reset: self.reset.clone(),
            ..before.clone()
        };

        if *self != same_but_for_the_gap {
            return vec![before.panel, self.panel];
        }

        let resets = [&self.reset, &before.reset].into_iter().flatten().map(|reset| reset.word.area);
        let changed = resets.chain([self.gap.area().union(before.gap.area())]);

        changed.map(|area| area.inflated(PAINTED_PAST_THE_EDGE)).collect()
    }
}

impl JoinLook<'_> {
    pub fn size(&self) -> Size {
        Size { width: self.px(PANEL_WIDTH), height: self.px(HEIGHT) }
    }

    pub fn thumbnail(&self) -> Size {
        let tile = self.tiles_in(Rect {
            right: self.px(PANEL_WIDTH - 2 * PADDING_X),
            ..Rect::default()
        })[0];

        tile.inflated(-self.px(TILE_INSET)).size()
    }

    pub fn part_at(&self, panel: Rect, (state, joint): (&JoinPanel, &Joint), at: Point) -> Option<JoinPart> {
        let places = self.places(panel, state, joint);
        let has_others = joint.pieces().len() > 1;
        let ways = ARRANGEMENTS.map(JoinPart::Way).into_iter().zip(self.colors.split(places.ways, ARRANGEMENTS.len()));
        let tiles = places
            .tiles
            .into_iter()
            .take(state.tiles.len())
            .enumerate()
            .map(|(tile, area)| (JoinPart::Tile(tile), area));
        let of_many = [(JoinPart::Gap, self.colors.dial_reach(places.gap)), (JoinPart::Even, places.even)];
        let others = [(JoinPart::Paste, places.paste)]
            .into_iter()
            .chain(places.reset.map(|area| (JoinPart::Reset, area)))
            .chain(of_many.into_iter().filter(|_| has_others));

        ways.chain(tiles).chain(others).find(|(_, area)| area.contains(at)).map(|(part, _)| part)
    }

    pub fn share_at(&self, panel: Rect, (state, joint): (&JoinPanel, &Joint), at: Point) -> f32 {
        share_in(self.colors.dial_span(self.places(panel, state, joint).gap), at).across
    }

    pub fn grip_at(&self, panel: Rect, (state, joint): (&JoinPanel, &Joint), at: Point) -> i32 {
        let thumb = self.colors.thumb(self.places(panel, state, joint).gap, share_of(joint.gap()));

        [0, thumb.center().x - at.x][usize::from(thumb.contains(at))]
    }

    pub fn hovered_button(&self, panel: Rect, state: &JoinPanel, joint: &Joint) -> Option<(&'static str, Rect)> {
        let reset = self.places(panel, state, joint).reset.filter(|_| state.hovered == Some(JoinPart::Reset));

        reset.map(|area| (self.colors.texts.join.resets, area))
    }

    pub fn chrome(&self, panel: Rect, state: &JoinPanel, joint: &Joint) -> JoinChrome {
        let places = self.places(panel, state, joint);
        let (texts, pieces) = (&self.colors.texts.join, joint.pieces());
        let (ways, way_icons) = self.ways(places.ways, state, joint.arrangement());
        let (title, count) = self.heading(places.heading, pieces.len());

        let place_of = |source: usize| pieces.iter().position(|piece| piece.tile == source);

        let tile = |(tile, area): (usize, Rect)| {
            let is_hovered = state.hovered == Some(JoinPart::Tile(tile));
            let place = state.source_of(tile).and_then(place_of).map(|place| self.badge(area, place + 1));

            CaptureTile {
                area,
                plus: (is_hovered && place.is_none()).then(|| self.plus(area)),
                is_leaving: is_hovered && place.is_some() && pieces.len() > 1,
                place,
            }
        };

        JoinChrome {
            panel,
            ways,
            way_icons,
            title,
            count,
            tiles: places.tiles.into_iter().take(state.tiles.len()).enumerate().map(tile).collect(),
            paste: self.paste(places.paste, state),
            divider: places.divider,
            gap: self.colors.dial((texts.gap, format!("{} px", joint.gap())), places.gap, state.share(joint)),
            even: self.switch(places.even, joint.is_even()),
            note: places.note.map(|area| self.colors.phrase(texts.needs_two, area, NOTE_TEXT_HEIGHT)),
            reset: places.reset.map(|area| self.colors.reset(area, state.hovered == Some(JoinPart::Reset))),
        }
    }

    fn heading(&self, area: Rect, pieces: usize) -> (Label, Option<Label>) {
        let texts = &self.colors.texts.join;

        if pieces > 1 {
            return (self.colors.phrase(texts.order, area, NOTE_TEXT_HEIGHT), None);
        }

        let count = format!("{pieces} {}", texts.in_the_picture);
        let count_area = Rect {
            left: area.right - self.width_of(&count, TEXT_HEIGHT),
            ..area
        };
        let title = self.colors.phrase(texts.start, Rect { right: count_area.left, ..area }, TEXT_HEIGHT);

        (title, Some(self.colors.phrase(&count, count_area, TEXT_HEIGHT)))
    }

    fn px(&self, logical: i32) -> i32 {
        self.colors.scale.px(logical)
    }

    fn width_of(&self, text: &str, height: f32) -> i32 {
        self.colors.measure.measure(text, self.colors.scale.nearest_px(height)).width
    }

    fn ways(&self, track: Rect, state: &JoinPanel, chosen: Arrangement) -> (Segments, Vec<Rect>) {
        let areas = self.colors.split(track, ARRANGEMENTS.len());
        let ways = ARRANGEMENTS.into_iter().zip(self.colors.texts.join.ways).zip(areas);

        let (items, icons) = ways
            .map(|((way, name), area)| {
                let (icon, words) = self.beside_an_icon(area, self.width_of(name, WAY_TEXT_HEIGHT));

                let segment = Segment {
                    area,
                    text: self.colors.phrase(name, words, WAY_TEXT_HEIGHT),
                    is_chosen: way == chosen,
                    is_hovered: state.hovered == Some(JoinPart::Way(way)),
                };

                (segment, icon)
            })
            .unzip();

        (Segments { track, items }, icons)
    }

    fn beside_an_icon(&self, area: Rect, words: i32) -> (Rect, Rect) {
        let (side, gap) = (self.px(WAY_ICON), self.px(WAY_ICON_GAP));
        let both = centered(Size { width: side + gap + words, height: area.height() }, area);
        let icon = Rect { right: both.left + side, ..both };

        (centered(Size { width: side, height: side }, icon), Rect { left: icon.right + gap, ..both })
    }

    fn badge(&self, tile: Rect, place: usize) -> Label {
        let side = self.px(BADGE);
        let corner = Point {
            x: tile.right + self.px(BADGE_OUT.width) - side,
            y: tile.top - self.px(BADGE_OUT.height),
        };
        let area = Rect::sized(corner, Size { width: side, height: side });

        self.colors.label(&place.to_string(), area, BADGE_TEXT_HEIGHT)
    }

    fn plus(&self, tile: Rect) -> Rect {
        let (side, inset) = (self.px(PLUS), self.px(PLUS_INSET));
        let corner = Point { x: tile.right - inset - side, y: tile.top + inset };

        Rect::sized(corner, Size { width: side, height: side })
    }

    fn paste(&self, area: Rect, state: &JoinPanel) -> PasteButton {
        let side = self.px(PASTE_ICON);
        let left = area.left + self.px(PASTE_PADDING);
        let icon = centered(Size { width: side, height: side }, Rect { left, right: left + side, ..area });
        let words = Rect { left: icon.right + self.px(PASTE_ICON_GAP), ..area };
        let texts = &self.colors.texts.join;
        let said = [texts.nothing_to_paste, texts.paste][usize::from(state.can_paste)];
        let right = area.right - self.px(PASTE_PADDING);
        let key = Rect {
            left: right - self.width_of(texts.paste_key, PASTE_KEY_TEXT_HEIGHT),
            right,
            ..area
        };

        PasteButton {
            area,
            icon,
            text: self.colors.phrase(said, words, PASTE_TEXT_HEIGHT),
            key: state.can_paste.then(|| self.colors.phrase(texts.paste_key, key, PASTE_KEY_TEXT_HEIGHT)),
            is_enabled: state.can_paste,
            is_hovered: state.hovered == Some(JoinPart::Paste),
        }
    }

    fn switch(&self, row: Rect, is_on: bool) -> Switch {
        let size = Size { width: self.px(SWITCH.width), height: self.px(SWITCH.height) };
        let area = centered(size, Rect { left: row.right - size.width, ..row });

        Switch {
            name: self.colors.phrase(self.colors.texts.join.even, Rect { right: area.left, ..row }, TEXT_HEIGHT),
            area,
            is_on,
        }
    }

    fn places(&self, panel: Rect, state: &JoinPanel, joint: &Joint) -> Places {
        let mut stack = self.colors.stack_in(panel);

        let mut take = |height: i32| {
            let part = stack.take(height);
            stack.skip(GAP);

            part
        };

        let rows = state.tiles.len().div_ceil(TILE_COLUMNS).max(1) as i32;
        let is_alone = joint.pieces().len() < 2;

        Places {
            ways: take(SEGMENTS_HEIGHT),
            heading: take(LINE_HEIGHT),
            tiles: self.tiles_in(take(rows * TILE_HEIGHT + (rows - 1) * TILES_GAP)),
            paste: take(PASTE_HEIGHT),
            divider: take(DIVIDER_HEIGHT),
            gap: take(DIAL_HEIGHT),
            even: take(SWITCH.height),
            note: is_alone.then(|| take(NOTE_HEIGHT)),
            reset: (*joint != joint.reset()).then(|| self.colors.reset_in(take(RESET_HEIGHT))),
        }
    }

    fn tiles_in(&self, area: Rect) -> [Rect; TILE_COUNT] {
        let (gap, height) = (self.px(TILES_GAP), self.px(TILE_HEIGHT));
        let width = (area.width() - (TILE_COLUMNS as i32 - 1) * gap) / TILE_COLUMNS as i32;

        std::array::from_fn(|index| {
            let (across, down) = ((index % TILE_COLUMNS) as i32, (index / TILE_COLUMNS) as i32);

            let corner = Point {
                x: area.left + across * (width + gap),
                y: area.top + down * (height + gap),
            };

            Rect::sized(corner, Size { width, height })
        })
    }
}

fn share_of(gap: i32) -> f32 {
    (gap - GAPS.start()) as f32 / (GAPS.end() - GAPS.start()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::ports::TextMeasure,
        domain::{geometry::Scale, joint::Piece, settings::Language, texts::texts},
    };

    struct SixWide;

    impl TextMeasure for SixWide {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    fn look(dpi: i32) -> JoinLook<'static> {
        JoinLook {
            colors: ColorLook {
                scale: Scale::from_dpi(dpi),
                measure: &SixWide,
                texts: texts(Language::Portuguese),
                picking: [""; 2],
            },
        }
    }

    fn piece(tile: usize) -> Piece {
        Piece {
            source: tile,
            tile,
            from: Rect { left: 0, top: 0, right: 100, bottom: 50 },
        }
    }

    fn open_with(tiles: usize) -> JoinPanel {
        let mut panel = JoinPanel::default();
        panel.open();
        panel.offer((0..tiles).map(Some).collect());

        panel
    }

    #[test]
    fn every_part_stands_inside_the_panel_and_answers_where_it_is_drawn() {
        for dpi in [96, 120, 144, 192] {
            let (look, state) = (look(dpi), open_with(TILE_COUNT));
            let panel = Rect::sized(Point { x: 84, y: 54 }, look.size());
            let joint = Joint::of(piece(0)).with(piece(1)).evened(true);
            let chrome = look.chrome(panel, &state, &joint);
            let part = |area: Rect| look.part_at(panel, (&state, &joint), area.center());
            let reset = chrome.reset.unwrap().word.area;

            assert_eq!(chrome.tiles.len(), TILE_COUNT);
            assert!(chrome.tiles.iter().enumerate().all(|(tile, one)| part(one.area) == Some(JoinPart::Tile(tile))));
            assert_eq!(part(chrome.ways.items[2].area), Some(JoinPart::Way(Arrangement::Grid)));
            assert_eq!(part(chrome.paste.area), Some(JoinPart::Paste));
            assert_eq!(part(chrome.gap.track), Some(JoinPart::Gap));
            assert_eq!(part(chrome.even.area), Some(JoinPart::Even));
            assert_eq!(part(reset), Some(JoinPart::Reset));
            assert!(panel.bottom - reset.bottom >= Scale::from_dpi(dpi).px(PADDING_Y));
        }
    }

    #[test]
    fn with_a_single_capture_the_space_and_the_sizes_rest_and_a_line_says_why() {
        let (look, state) = (look(96), open_with(2));
        let panel = Rect::sized(Point::default(), look.size());
        let alone = Joint::of(piece(0));
        let chrome = look.chrome(panel, &state, &alone);
        let part = |area: Rect| look.part_at(panel, (&state, &alone), area.center());

        assert_eq!(chrome.title.text, "Clique para juntar");
        assert_eq!(chrome.count.map(|count| count.text).as_deref(), Some("1 na imagem"));
        assert_eq!(chrome.note.map(|note| note.text).as_deref(), Some("Valem a partir da segunda captura."));
        assert_eq!((part(chrome.gap.track), part(chrome.even.area)), (None, None));
        assert!(chrome.reset.is_none());
    }

    #[test]
    fn a_capture_under_the_pointer_shows_whether_a_click_brings_it_or_takes_it_out() {
        let (look, mut state) = (look(96), open_with(2));
        let panel = Rect::sized(Point::default(), look.size());

        let mut signs = |joint: Joint, tile: usize| {
            state.hover(Some(JoinPart::Tile(tile)));
            let tile = look.chrome(panel, &state, &joint).tiles.swap_remove(tile);

            (tile.plus.is_some(), tile.is_leaving)
        };

        assert_eq!(signs(Joint::of(piece(0)), 0), (false, false));
        assert_eq!(signs(Joint::of(piece(0)), 1), (true, false));
        assert_eq!(signs(Joint::of(piece(0)).with(piece(1)), 1), (false, true));
    }

    #[test]
    fn a_capture_in_the_picture_wears_its_place_and_the_heading_says_how_to_order_them() {
        let (look, state) = (look(96), open_with(4));
        let panel = Rect::sized(Point::default(), look.size());
        let joint = Joint::of(piece(2)).with(piece(0)).with(piece(TILE_COUNT));
        let chrome = look.chrome(panel, &state, &joint);
        let places: Vec<Option<&str>> =
            chrome.tiles.iter().map(|tile| tile.place.as_ref().map(|place| place.text.as_str())).collect();

        assert_eq!(places, [Some("2"), None, Some("1"), None]);
        assert_eq!((chrome.title.text.as_str(), chrome.count), ("Arraste na imagem para ordenar", None));
        assert_eq!(look.part_at(panel, (&state, &joint), look.places(panel, &state, &joint).tiles[4].center()), None);
    }

    #[test]
    fn the_space_follows_the_pointer_from_none_to_the_widest() {
        let look = look(96);
        let panel = Rect::sized(Point::default(), look.size());
        let mut state = open_with(1);
        let joint = Joint::of(piece(0)).with(piece(1));
        let track = look.colors.dial_track(look.places(panel, &state, &joint).gap);
        let gaps = [track.left, track.center().x, track.right]
            .map(|x| look.share_at(panel, (&state, &joint), Point { x, y: track.top }))
            .map(|share| state.pull(share));

        assert_eq!(gaps, [0, 40, 80]);
        state.grab(0);
        assert!(state.let_go() && !state.let_go());
    }
}
