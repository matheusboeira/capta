use super::{
    chrome::{LABEL_TEXT_HEIGHT, Label},
    ports::TextMeasure,
};
use crate::domain::{
    assembly::{Seam, Strip},
    bands::Bands,
    geometry::{Point, Rect, Scale, Size},
    input::Cursor,
};

const EDGE: i32 = 2;
const EDGE_REACH: i32 = 5;
const GRIP: Size = Size { width: 27, height: 8 };
const PILL_HEIGHT: i32 = 38;
const PILL_START: i32 = 14;
const PILL_END: i32 = 5;
const PILL_GAP: i32 = 12;
const PILL_MARGIN: i32 = 8;
const LEAST_HEIGHT_SAID: i32 = 56;
const BUTTON_START: i32 = 13;
const BUTTON_END: i32 = 7;
const KEY_GAP: i32 = 8;
const KEY_PADDING: i32 = 6;
const KEY_HEIGHT: i32 = 18;
const KEY_TEXT: i32 = 11;
const GIVE_UP_GAP: i32 = 3;
const SHORT_STRIP: i32 = 56;
const BESIDE_A_SHORT_STRIP: i32 = 32;
const PILL_FROM_THE_ENDS: i32 = 24;
const CHIP_HEIGHT: i32 = 26;
const CHIP_PADDING: i32 = 9;
const CHIP_ICON: i32 = 13;
const CHIP_ICON_GAP: i32 = 4;
const CHIP_TEXT: i32 = 11;
const CHIP_GAP: i32 = 6;
const BETWEEN_CHIPS: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutPart {
    Take,
    GiveUp,
    Whole,
    Top,
    Bottom,
    Return(usize),
}

impl CutPart {
    pub fn cursor(self) -> Cursor {
        match self {
            CutPart::Top | CutPart::Bottom => Cursor::ResizeVertical,
            CutPart::Whole => Cursor::Move,
            CutPart::Take | CutPart::GiveUp | CutPart::Return(_) => Cursor::Arrow,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Page(i32),
    Sweep(i32),
    Top(i32),
    Bottom(i32),
    Whole(i32, Strip),
}

#[derive(Clone, Copy)]
pub struct Reach {
    pub slop: i32,
    pub stick: i32,
    pub least: i32,
    pub page: i32,
}

#[derive(Default)]
pub struct Cutting {
    bands: Option<Bands>,
    marked: Option<Strip>,
    lit: Option<Strip>,
    held: Option<Held>,
    hovered: Option<CutPart>,
    seam: Seam,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StripChrome {
    pub shade: Rect,
    pub edges: Vec<Rect>,
    pub grips: Vec<Rect>,
    pub pill: Rect,
    pub height: Label,
    pub take: Option<TakeButton>,
    pub give_up: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeButton {
    pub area: Rect,
    pub words: Label,
    pub key: Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReturnChip {
    pub index: usize,
    pub line: Rect,
    pub area: Rect,
    pub icon: Rect,
    pub height: Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CutChrome {
    pub lit: Option<Rect>,
    pub strip: Option<StripChrome>,
    pub chips: Vec<ReturnChip>,
    pub hovered: Option<CutPart>,
}

pub struct CutWords {
    pub take: &'static str,
    pub key: &'static str,
    pub nothing_left: &'static str,
    pub give_back: &'static str,
}

pub struct CutLook<'a> {
    pub scale: Scale,
    pub measure: &'a dyn TextMeasure,
    pub words: CutWords,
    pub page: Rect,
    pub stage: Rect,
}

pub struct ShownStrip {
    pub area: Rect,
    pub height: i32,
    pub is_everything: bool,
}

impl Cutting {
    pub fn has_no_bands(&self) -> bool {
        self.bands.is_none()
    }

    pub fn read(&mut self, bands: Bands) {
        self.bands = Some(bands);
    }

    pub fn forget_the_page(&mut self) {
        *self = Cutting { seam: self.seam, ..Cutting::default() };
    }

    pub fn put_away(&mut self) {
        (self.marked, self.lit, self.held, self.hovered) = (None, None, None, None);
    }

    pub fn marked(&self) -> Option<Strip> {
        self.marked
    }

    pub fn lit(&self) -> Option<Strip> {
        self.lit.filter(|lit| self.marked.is_none_or(|marked| lit.top < marked.top || lit.bottom > marked.bottom))
    }

    pub fn unmark(&mut self) -> bool {
        self.held = None;

        self.marked.take().is_some()
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn cursor_of_the_hold(&self) -> Option<Cursor> {
        match self.held? {
            Held::Top(_) | Held::Bottom(_) => Some(Cursor::ResizeVertical),
            Held::Whole(..) => Some(Cursor::Move),
            Held::Page(_) | Held::Sweep(_) => None,
        }
    }

    pub fn hovered(&self) -> Option<CutPart> {
        self.hovered
    }

    pub fn seam(&self) -> Seam {
        self.seam
    }

    pub fn choose_seam(&mut self, seam: Seam) {
        self.seam = seam;
    }

    pub fn hover(&mut self, part: Option<CutPart>, row: Option<i32>) {
        if self.held.is_some() {
            return;
        }

        self.hovered = part;
        self.lit = row.filter(|_| part.is_none()).and_then(|row| self.bands.as_ref()?.block_at(row));
    }

    pub fn grab(&mut self, part: CutPart, row: i32) {
        self.held = self.marked.and_then(|marked| match part {
            CutPart::Top => Some(Held::Top(marked.bottom)),
            CutPart::Bottom => Some(Held::Bottom(marked.top)),
            CutPart::Whole => Some(Held::Whole(row, marked)),
            _ => None,
        });
    }

    pub fn press_page(&mut self, row: i32) {
        self.held = Some(Held::Page(row));
    }

    pub fn pull(&mut self, row: i32, reach: Reach) {
        let settled = |row: i32| self.bands.as_ref().map_or(row, |bands| bands.settled(row, reach.stick));

        match self.held {
            Some(Held::Top(bottom)) => {
                self.marked = Some(Strip { top: settled(row).min(bottom - reach.least).max(0), bottom });
            }
            Some(Held::Bottom(top)) => {
                self.marked = Some(Strip { top, bottom: settled(row).max(top + reach.least) });
            }
            Some(Held::Whole(from, strip)) if (row - from).abs() < reach.slop => self.marked = Some(strip),
            Some(Held::Whole(from, strip)) => {
                let moved = strip.moved_inside(row - from, reach.page);
                let stuck = [moved.top, moved.bottom].map(|end| settled(end) - end);
                let nearest = stuck.into_iter().filter(|by| *by != 0).min_by_key(|by| by.abs());
                self.marked = Some(moved.moved_inside(nearest.unwrap_or_default(), reach.page));
            }
            Some(Held::Page(from)) if (row - from).abs() < reach.slop => {}
            Some(Held::Page(from) | Held::Sweep(from)) => {
                let swept = Strip::spanning(settled(from), settled(row));
                self.held = Some(Held::Sweep(from));
                self.lit = None;
                self.marked = Some(swept).filter(|strip| strip.height() >= reach.least).or(self.marked);
            }
            None => {}
        }
    }

    pub fn let_go(&mut self) -> bool {
        let held = self.held.take();

        if let Some(Held::Page(row)) = held {
            self.marked = self.bands.as_ref().and_then(|bands| bands.block_at(row)).or(self.marked);
            self.lit = None;
        }

        held.is_some()
    }
}

impl CutChrome {
    pub fn part_at(&self, at: Point, reach: i32) -> Option<CutPart> {
        let on_a_chip = self.chips.iter().find(|chip| chip.area.contains(at)).map(|chip| CutPart::Return(chip.index));

        on_a_chip.or_else(|| self.strip.as_ref().and_then(|strip| strip.part_at(at, reach)))
    }

    pub fn areas(&self, reach: i32) -> Vec<Rect> {
        let strip = self.strip.iter().flat_map(|strip| [strip.shade.inflated(reach), strip.pill.inflated(2 * reach)]);
        let chips = self.chips.iter().flat_map(|chip| [chip.area.inflated(reach), chip.line.inflated(reach)]);

        self.lit.into_iter().chain(strip).chain(chips).collect()
    }
}

impl StripChrome {
    fn part_at(&self, at: Point, reach: i32) -> Option<CutPart> {
        if self.pill.contains(at) {
            let is_on_the_button = self.take.as_ref().is_some_and(|take| take.area.contains(at));

            let parts = [(is_on_the_button, CutPart::Take), (self.give_up.contains(at), CutPart::GiveUp)];
            let part = parts.into_iter().find(|(is_there, _)| *is_there).map(|(_, part)| part);

            return part.or(Some(CutPart::Whole));
        }

        let ends = [(self.shade.top, CutPart::Top), (self.shade.bottom, CutPart::Bottom)];
        let is_across = (self.shade.left..self.shade.right).contains(&at.x);
        let near = ends.into_iter().filter(|(row, _)| is_across && (at.y - row).abs() <= reach);

        let end = near.min_by_key(|(row, _)| (at.y - row).abs()).map(|(_, part)| part);

        end.or_else(|| self.shade.contains(at).then_some(CutPart::Whole))
    }
}

impl CutLook<'_> {
    pub fn reach(scale: Scale) -> i32 {
        scale.px(EDGE_REACH)
    }

    pub fn strip(&self, shown: &ShownStrip) -> Option<StripChrome> {
        let shade = shown.area.intersection(self.stage)?;
        let is_in_sight = |row: &i32| (self.stage.top..=self.stage.bottom).contains(row);
        let ends = [shown.area.top, shown.area.bottom].into_iter().filter(is_in_sight);
        let (line, grip) = (self.px(EDGE), Size { width: self.px(GRIP.width), height: self.px(GRIP.height) });

        let edges: Vec<Rect> =
            ends.map(|row| Rect { top: row - line / 2, bottom: row - line / 2 + line, ..shade }).collect();
        let grips = edges.iter().map(|edge| centered_on(edge.center(), grip)).collect();
        let pill = self.pill(shown);
        let by = self.pill_center(shown.area, shade).translated(pill.pill.center().opposite());
        let room = self.stage.deflated(self.px(PILL_MARGIN));
        let place = pill.pill.translated(by).moved_inside(room);
        let from = pill.pill.origin().opposite();

        Some(StripChrome {
            shade,
            edges,
            grips,
            ..pill.moved(place.origin().translated(from))
        })
    }

    pub fn chips(&self, seams: &[(i32, i32)]) -> Vec<ReturnChip> {
        let page = self.page.intersection(self.stage).unwrap_or(self.stage);
        let mut free_from = i32::MIN;
        let mut chips = Vec::new();

        for (index, (row, height)) in seams.iter().enumerate() {
            if !(self.stage.top..=self.stage.bottom).contains(row) {
                continue;
            }

            let chip = self.chip(index, (*row, *height), page, free_from);
            free_from = chip.area.bottom + self.px(BETWEEN_CHIPS);
            chips.push(chip);
        }

        chips
    }

    fn chip(&self, index: usize, (row, height): (i32, i32), page: Rect, free_from: i32) -> ReturnChip {
        let words = self.measured(format!("{} {}", self.words.give_back, pixels_in_words(height)), CHIP_TEXT);
        let (padding, icon) = (self.px(CHIP_PADDING), self.px(CHIP_ICON));

        let size = Size {
            width: 2 * padding + icon + self.px(CHIP_ICON_GAP) + words.area.width(),
            height: self.px(CHIP_HEIGHT),
        };

        let farthest = self.stage.right - self.px(CHIP_GAP) - size.width;

        let corner = Point {
            x: (page.right + self.px(CHIP_GAP)).min(farthest),
            y: (row - size.height / 2).max(free_from),
        };

        let area = Rect::sized(corner, size);
        let icon = Rect::sized(Point { x: area.left + padding, y: area.center().y - icon / 2 }, square(icon));

        ReturnChip {
            index,
            line: Rect { top: row, bottom: row, ..page },
            area,
            icon,
            height: words.starting_at(icon.right + self.px(CHIP_ICON_GAP), area),
        }
    }

    fn pill(&self, shown: &ShownStrip) -> StripChrome {
        let height = self.px(PILL_HEIGHT);
        let whole = Rect::sized(Point::default(), Size { width: 0, height });
        let said = [pixels_in_words(shown.height), self.words.nothing_left.to_owned()];
        let [size, warning] = said.map(|words| self.measured(words, LABEL_TEXT_HEIGHT));
        let label = if shown.is_everything { warning } else { size }.starting_at(self.px(PILL_START), whole);
        let least = self.px(LEAST_HEIGHT_SAID);
        let after = label.area.right.max(label.area.left + least) + self.px(PILL_GAP);
        let take = (!shown.is_everything).then(|| self.take_button(after, whole));
        let side = height - 2 * self.px(PILL_END);
        let left = take.as_ref().map_or(after - self.px(PILL_GAP), |take| take.area.right) + self.px(GIVE_UP_GAP);
        let give_up = Rect::sized(Point { x: left, y: self.px(PILL_END) }, square(side));

        StripChrome {
            shade: Rect::default(),
            edges: Vec::new(),
            grips: Vec::new(),
            pill: Rect { right: give_up.right + self.px(PILL_END), ..whole },
            height: label,
            take,
            give_up,
        }
    }

    fn take_button(&self, left: i32, pill: Rect) -> TakeButton {
        let inside = Rect { left, ..pill.deflated(self.px(PILL_END)) };
        let words = self.measured(self.words.take.to_owned(), LABEL_TEXT_HEIGHT);
        let words = words.starting_at(left + self.px(BUTTON_START), pill);
        let key = self.measured(self.words.key.to_owned(), KEY_TEXT);

        let corner = Point {
            x: words.area.right + self.px(KEY_GAP),
            y: pill.center().y - self.px(KEY_HEIGHT) / 2,
        };

        let place = Rect::sized(
            corner,
            Size {
                width: key.area.width() + 2 * self.px(KEY_PADDING),
                height: self.px(KEY_HEIGHT),
            },
        );

        TakeButton {
            area: Rect { right: place.right + self.px(BUTTON_END), ..inside },
            words,
            key: Label { area: place, ..key },
        }
    }

    fn pill_center(&self, strip: Rect, shade: Rect) -> Point {
        let x = shade.center().x;

        if strip.height() < self.px(SHORT_STRIP) {
            let beside = self.px(BESIDE_A_SHORT_STRIP);
            let is_room_above = strip.top - 2 * beside >= self.stage.top;
            let y = if is_room_above { strip.top - beside } else { strip.bottom + beside };

            return Point { x, y };
        }

        let from_the_ends = self.px(PILL_FROM_THE_ENDS);
        let y = shade.center().y.min(strip.bottom - from_the_ends).max(strip.top + from_the_ends);

        Point { x, y }
    }

    fn measured(&self, text: String, height: i32) -> Label {
        let text_height = self.px(height);
        let size = self.measure.measure(&text, text_height);

        Label { text, area: Rect::sized(Point::default(), size), text_height }
    }

    fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }
}

impl StripChrome {
    fn moved(self, by: Point) -> StripChrome {
        StripChrome {
            pill: self.pill.translated(by),
            height: self.height.translated(by),
            take: self.take.map(|take| TakeButton {
                area: take.area.translated(by),
                words: take.words.translated(by),
                key: take.key.translated(by),
            }),
            give_up: self.give_up.translated(by),
            ..self
        }
    }
}

fn square(side: i32) -> Size {
    Size { width: side, height: side }
}

fn centered_on(at: Point, size: Size) -> Rect {
    Rect::sized(Point { x: at.x - size.width / 2, y: at.y - size.height / 2 }, size)
}

fn pixels_in_words(height: i32) -> String {
    format!("{height} px")
}
