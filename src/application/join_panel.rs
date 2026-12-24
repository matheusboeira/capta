use super::{
    chrome::Label,
    color_panel::{ColorLook, share_in},
    panel_parts::{
        DIAL_HEIGHT, DialChrome, IconButton, LINE_HEIGHT, PADDING_Y, PANEL_WIDTH, PART_GAP, SEGMENTS_HEIGHT,
        SMALL_BUTTON, Segment, Segments, TEXT_HEIGHT, centered,
    },
};
use crate::domain::{
    geometry::{Point, Rect, Size},
    joint::{Arrangement, GAPS, Joint},
};

pub const TILE_COUNT: usize = 9;

const ARRANGEMENTS: [Arrangement; 3] = [Arrangement::Row, Arrangement::Column, Arrangement::Grid];
const GAP: i32 = 11;
const WAY_ICON: i32 = 13;
const WAY_ICON_GAP: i32 = 4;
const WAY_TEXT_HEIGHT: i32 = 11;
const TILE_COLUMNS: usize = 3;
const TILE_ROWS: i32 = 3;
const TILE_HEIGHT: i32 = 50;
const TILE_INSET: i32 = 4;
const TILES_GAP: i32 = 8;
const BADGE: i32 = 17;
const BADGE_OUT: i32 = 4;
const BADGE_TEXT_HEIGHT: i32 = 10;
const PASTE_HEIGHT: i32 = 30;
const PASTE_PADDING: i32 = 8;
const PASTE_ICON: i32 = 14;
const PASTE_ICON_GAP: i32 = 7;
const DIVIDER_HEIGHT: i32 = 1;
const AFTER_THE_DIVIDER: i32 = 9;
const SWITCH_ROW: i32 = 27;
const SWITCH: Size = Size { width: 30, height: 18 };
const DIAL_GAP: i32 = 4;
const PAINTED_PAST_THE_EDGE: i32 = 4;
const TILES_HEIGHT: i32 = TILE_ROWS * TILE_HEIGHT + (TILE_ROWS - 1) * PART_GAP;
const HEIGHT: i32 = 2 * PADDING_Y
    + SEGMENTS_HEIGHT
    + LINE_HEIGHT
    + TILES_GAP
    + TILES_HEIGHT
    + PASTE_HEIGHT
    + DIVIDER_HEIGHT
    + AFTER_THE_DIVIDER
    + DIAL_HEIGHT
    + DIAL_GAP
    + SWITCH_ROW
    + PART_GAP
    + SMALL_BUTTON
    + 3 * GAP;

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
    pub count: Label,
    pub tiles: Vec<CaptureTile>,
    pub paste: PasteButton,
    pub divider: Rect,
    pub gap: DialChrome,
    pub even: Switch,
    pub reset: IconButton,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureTile {
    pub area: Rect,
    pub place: Option<Label>,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PasteButton {
    pub area: Rect,
    pub icon: Rect,
    pub text: Label,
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
    reset: Rect,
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
        let same_but_for_the_gap = JoinChrome { gap: self.gap.clone(), reset: self.reset, ..before.clone() };

        if *self != same_but_for_the_gap {
            return vec![before.panel, self.panel];
        }

        let changed = [self.gap.area().union(before.gap.area()), self.reset.area];

        changed.map(|area| area.inflated(PAINTED_PAST_THE_EDGE)).to_vec()
    }
}

impl JoinLook<'_> {
    pub fn size(&self) -> Size {
        Size { width: self.px(PANEL_WIDTH), height: self.px(HEIGHT) }
    }

    pub fn thumbnail(&self) -> Size {
        let tile = self.places(Rect::sized(Point::default(), self.size())).tiles[0];

        tile.inflated(-self.px(TILE_INSET)).size()
    }

    pub fn part_at(&self, panel: Rect, state: &JoinPanel, at: Point) -> Option<JoinPart> {
        let places = self.places(panel);
        let ways = ARRANGEMENTS.map(JoinPart::Way).into_iter().zip(self.colors.split(places.ways, ARRANGEMENTS.len()));
        let tiles = places
            .tiles
            .into_iter()
            .take(state.tiles.len())
            .enumerate()
            .map(|(tile, area)| (JoinPart::Tile(tile), area));
        let others = [
            (JoinPart::Paste, places.paste),
            (JoinPart::Gap, self.colors.dial_track(places.gap)),
            (JoinPart::Even, places.even),
            (JoinPart::Reset, places.reset),
        ];

        ways.chain(tiles).chain(others).find(|(_, area)| area.contains(at)).map(|(part, _)| part)
    }

    pub fn share_at(&self, panel: Rect, at: Point) -> f32 {
        share_in(self.colors.dial_span(self.places(panel).gap), at).across
    }

    pub fn grip_at(&self, panel: Rect, joint: &Joint, at: Point) -> i32 {
        let thumb = self.colors.thumb(self.places(panel).gap, share_of(joint.gap()));

        [0, thumb.center().x - at.x][usize::from(thumb.contains(at))]
    }

    pub fn hovered_button(&self, panel: Rect, state: &JoinPanel) -> Option<(&'static str, Rect)> {
        let is_over = state.hovered == Some(JoinPart::Reset);

        is_over.then(|| (self.colors.texts.back_to_default, self.places(panel).reset))
    }

    pub fn chrome(&self, panel: Rect, state: &JoinPanel, joint: &Joint) -> JoinChrome {
        let places = self.places(panel);
        let (texts, pieces) = (&self.colors.texts.join, joint.pieces());
        let (ways, way_icons) = self.ways(places.ways, state, joint.arrangement());
        let count = format!("{} {}", pieces.len(), texts.in_the_picture);
        let count_width = self.width_of(&count, TEXT_HEIGHT);
        let count_area = Rect { left: places.heading.right - count_width, ..places.heading };

        let place_of = |source: usize| pieces.iter().position(|piece| piece.tile == source);

        let tile = |(tile, area): (usize, Rect)| CaptureTile {
            area,
            place: state.source_of(tile).and_then(place_of).map(|place| self.badge(area, place + 1)),
            is_hovered: state.hovered == Some(JoinPart::Tile(tile)),
        };

        JoinChrome {
            panel,
            ways,
            way_icons,
            title: self.colors.label(texts.latest, Rect { right: count_area.left, ..places.heading }, TEXT_HEIGHT),
            count: self.colors.label(&count, count_area, TEXT_HEIGHT),
            tiles: places.tiles.into_iter().take(state.tiles.len()).enumerate().map(tile).collect(),
            paste: self.paste(places.paste, state),
            divider: places.divider,
            gap: self.colors.dial((texts.gap, format!("{} px", joint.gap())), places.gap, state.share(joint)),
            even: self.switch(places.even, joint.is_even()),
            reset: IconButton {
                area: places.reset,
                is_enabled: *joint != joint.reset(),
                is_hovered: state.hovered == Some(JoinPart::Reset),
            },
        }
    }

    fn px(&self, logical: i32) -> i32 {
        self.colors.scale.px(logical)
    }

    fn width_of(&self, text: &str, height: i32) -> i32 {
        self.colors.measure.measure(text, self.px(height)).width
    }

    fn ways(&self, track: Rect, state: &JoinPanel, chosen: Arrangement) -> (Segments, Vec<Rect>) {
        let areas = self.colors.split(track, ARRANGEMENTS.len());
        let ways = ARRANGEMENTS.into_iter().zip(self.colors.texts.join.ways).zip(areas);

        let (items, icons) = ways
            .map(|((way, name), area)| {
                let (icon, words) = self.beside_an_icon(area, self.width_of(name, WAY_TEXT_HEIGHT));

                let segment = Segment {
                    area,
                    text: self.colors.label(name, words, WAY_TEXT_HEIGHT),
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
        let (side, out) = (self.px(BADGE), self.px(BADGE_OUT));
        let corner = Point { x: tile.right + out - side, y: tile.top - out };
        let area = Rect::sized(corner, Size { width: side, height: side });

        self.colors.label(&place.to_string(), area, BADGE_TEXT_HEIGHT)
    }

    fn paste(&self, area: Rect, state: &JoinPanel) -> PasteButton {
        let side = self.px(PASTE_ICON);
        let left = area.left + self.px(PASTE_PADDING);
        let icon = centered(Size { width: side, height: side }, Rect { left, right: left + side, ..area });
        let words = Rect { left: icon.right + self.px(PASTE_ICON_GAP), ..area };

        PasteButton {
            area,
            icon,
            text: self.colors.label(self.colors.texts.join.paste, words, TEXT_HEIGHT),
            is_enabled: state.can_paste,
            is_hovered: state.hovered == Some(JoinPart::Paste),
        }
    }

    fn switch(&self, row: Rect, is_on: bool) -> Switch {
        let size = Size { width: self.px(SWITCH.width), height: self.px(SWITCH.height) };
        let area = centered(size, Rect { left: row.right - size.width, ..row });

        Switch {
            name: self.colors.label(self.colors.texts.join.even, Rect { right: area.left, ..row }, TEXT_HEIGHT),
            area,
            is_on,
        }
    }

    fn places(&self, panel: Rect) -> Places {
        let mut stack = self.colors.stack_in(panel);
        let ways = stack.take(SEGMENTS_HEIGHT);
        stack.skip(GAP);
        let heading = stack.take(LINE_HEIGHT);
        stack.skip(TILES_GAP);
        let tiles = self.tiles_in(stack.take(TILES_HEIGHT));
        stack.skip(GAP);
        let paste = stack.take(PASTE_HEIGHT);
        stack.skip(GAP);
        let divider = stack.take(DIVIDER_HEIGHT);
        stack.skip(AFTER_THE_DIVIDER);
        let gap = stack.take(DIAL_HEIGHT);
        stack.skip(DIAL_GAP);
        let even = stack.take(SWITCH_ROW);
        stack.skip(PART_GAP);

        Places {
            ways,
            heading,
            tiles,
            paste,
            divider,
            gap,
            even,
            reset: self.colors.end_of_the_line(stack.take(SMALL_BUTTON)),
        }
    }

    fn tiles_in(&self, area: Rect) -> [Rect; TILE_COUNT] {
        let (gap, height) = (self.px(PART_GAP), self.px(TILE_HEIGHT));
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
            let chrome = look.chrome(panel, &state, &Joint::of(piece(0)));
            let part = |area: Rect| look.part_at(panel, &state, area.center());

            assert_eq!(chrome.tiles.len(), TILE_COUNT);
            assert!(chrome.tiles.iter().enumerate().all(|(tile, one)| part(one.area) == Some(JoinPart::Tile(tile))));
            assert_eq!(part(chrome.ways.items[2].area), Some(JoinPart::Way(Arrangement::Grid)));
            assert_eq!(part(chrome.paste.area), Some(JoinPart::Paste));
            assert_eq!(part(chrome.gap.track), Some(JoinPart::Gap));
            assert_eq!(part(chrome.even.area), Some(JoinPart::Even));
            assert_eq!(part(chrome.reset.area), Some(JoinPart::Reset));
            assert!(panel.bottom - chrome.reset.area.bottom >= Scale::from_dpi(dpi).px(PADDING_Y));
        }
    }

    #[test]
    fn a_capture_in_the_picture_wears_its_place_and_the_heading_counts_them() {
        let (look, state) = (look(96), open_with(4));
        let panel = Rect::sized(Point::default(), look.size());
        let joint = Joint::of(piece(2)).with(piece(0)).with(piece(TILE_COUNT));
        let chrome = look.chrome(panel, &state, &joint);
        let places: Vec<Option<&str>> =
            chrome.tiles.iter().map(|tile| tile.place.as_ref().map(|place| place.text.as_str())).collect();

        assert_eq!(places, [Some("2"), None, Some("1"), None]);
        assert_eq!(chrome.count.text, "3 na imagem");
        assert_eq!(look.part_at(panel, &state, look.places(panel).tiles[4].center()), None);
    }

    #[test]
    fn the_space_follows_the_pointer_from_none_to_the_widest() {
        let look = look(96);
        let panel = Rect::sized(Point::default(), look.size());
        let mut state = open_with(1);
        let track = look.colors.dial_track(look.places(panel).gap);
        let gaps = [track.left, track.center().x, track.right]
            .map(|x| state.pull(look.share_at(panel, Point { x, y: track.top })));

        assert_eq!(gaps, [0, 40, 80]);
        state.grab(0);
        assert!(state.let_go() && !state.let_go());
    }
}
