use super::{
    chrome::Label,
    color_panel::{ColorLook, ColorPanel, ColorPart, PickButton, Shades, Share, point_in, share_in},
    size_form::FieldBox,
};
use crate::domain::{
    backdrop::{Backdrop, DIALS, Dial, FORMATS, KINDS, Kind, OWN, Paint, SWATCHES},
    geometry::{Point, Rect, Scale, Size},
    shapes::Color,
};

pub const TILE_RADIUS: f32 = 6.0;

const WIDTH: i32 = 211;
const PADDING_X: i32 = 13;
const PADDING_Y: i32 = 11;
const GAP: i32 = 10;
const PART_GAP: i32 = 6;
const WORDS_GAP: i32 = 12;
const KINDS_HEIGHT: i32 = 29;
const SEGMENT_INSET: i32 = 2;
const TILE_COLUMNS: usize = 3;
const TILE_ROWS: i32 = 3;
const TILE_HEIGHT: i32 = 40;
const MINIATURE: Size = Size { width: 37, height: 26 };
const NARROWEST_MINIATURE: i32 = 8;
const LINE_HEIGHT: i32 = 16;
const FADE_HEIGHT: i32 = 29;
const TURN_WIDTH: i32 = 32;
const STOP: i32 = 19;
const SQUARE_HEIGHT: i32 = 62;
const HUE_ROW: i32 = 18;
const HUE_TRACK: i32 = 11;
const FIELD_HEIGHT: i32 = 27;
const SMALL_BUTTON: i32 = 22;
const DIAL_ROW: i32 = 18;
const DIAL_HEIGHT: i32 = LINE_HEIGHT + DIAL_ROW;
const DIAL_GAP: i32 = 2;
const NAME_WIDTH: i32 = 50;
const DIAL_TRACK: i32 = 3;
const DIAL_THUMB: i32 = 13;
const FORMAT_GAP: i32 = 8;
const PAINTED_PAST_THE_EDGE: i32 = 4;
const TEXT_HEIGHT: i32 = 12;
const FORMAT_TEXT_HEIGHT: i32 = 11;
const EDITOR_HEIGHT: i32 = FADE_HEIGHT + SQUARE_HEIGHT + HUE_ROW + FIELD_HEIGHT + 3 * PART_GAP;
const TILES_HEIGHT: i32 = TILE_ROWS * TILE_HEIGHT + (TILE_ROWS - 1) * PART_GAP;
const DIALS_HEIGHT: i32 = DIALS.len() as i32 * (DIAL_HEIGHT + DIAL_GAP) - DIAL_GAP;
const TALLEST: i32 = 2 * PADDING_Y
    + KINDS_HEIGHT
    + TILES_HEIGHT
    + WORDS_GAP
    + LINE_HEIGHT
    + EDITOR_HEIGHT
    + DIALS_HEIGHT
    + FIELD_HEIGHT
    + 4 * GAP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackdropPart {
    Nothing,
    Kind(Kind),
    Swatch(usize),
    End(usize),
    Turn,
    Color(ColorPart),
    Reset,
    Dial(Dial),
    Format(usize),
}

#[derive(Default)]
pub struct BackdropPanel {
    is_open: bool,
    end: usize,
    colors: ColorPanel,
    held: Option<BackdropPart>,
    hovered: Option<BackdropPart>,
    grip: i32,
    pulled_to: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BackdropChrome {
    pub panel: Rect,
    pub kinds: Segments,
    pub words: Vec<Label>,
    pub tiles: Vec<Tile>,
    pub reset: Option<IconButton>,
    pub editor: Option<EditorChrome>,
    pub dials: Vec<DialChrome>,
    pub format: Option<(Label, Segments)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segments {
    pub track: Rect,
    pub items: Vec<Segment>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub text: Label,
    pub is_chosen: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub area: Rect,
    pub paint: Paint,
    pub miniature: Option<Rect>,
    pub is_chosen: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorChrome {
    pub fade: Option<FadeChrome>,
    pub shades: Shades,
    pub code: FieldBox,
    pub pick: PickButton,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeChrome {
    pub bar: Rect,
    pub ends: [Color; 2],
    pub stops: [Rect; 2],
    pub chosen: usize,
    pub turn: IconButton,
    pub eighths: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconButton {
    pub area: Rect,
    pub is_enabled: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialChrome {
    pub name: Label,
    pub value: Label,
    pub track: Rect,
    pub thumb: Rect,
}

pub struct BackdropLook<'a> {
    pub colors: ColorLook<'a>,
    pub card: Size,
}

struct Places {
    kinds: Rect,
    words: Rect,
    choice: Option<ChoicePlaces>,
}

struct ChoicePlaces {
    tiles: [Rect; SWATCHES],
    editor: Option<EditorPlaces>,
    reset: Rect,
    dials: [Rect; DIALS.len()],
    format: Rect,
}

struct EditorPlaces {
    fade: Option<[Rect; 2]>,
    square: Rect,
    hue: Rect,
    code: Rect,
    pick: Rect,
}

struct Stack {
    column: Rect,
    top: i32,
    scale: Scale,
}

impl BackdropPanel {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn is_writing(&self) -> bool {
        self.colors.is_writing()
    }

    pub fn is_picking(&self) -> bool {
        self.colors.is_picking()
    }

    pub fn held(&self) -> Option<BackdropPart> {
        self.held
    }

    pub fn hovered(&self) -> Option<BackdropPart> {
        self.hovered
    }

    pub fn grip(&self) -> i32 {
        self.grip
    }

    pub fn grab(&mut self, grip: i32) {
        self.grip = grip;
    }

    pub fn colors(&mut self) -> &mut ColorPanel {
        &mut self.colors
    }

    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn close(&mut self) -> bool {
        std::mem::take(self).is_open
    }

    pub fn rest(&mut self) {
        self.colors.press(None);
    }

    pub fn hover(&mut self, part: Option<BackdropPart>) {
        self.hovered = part;
        self.colors.hover(color_part(part));
    }

    pub fn press(&mut self, part: Option<BackdropPart>, shown: Option<Backdrop>, last: Backdrop) -> Option<Backdrop> {
        self.held = part.filter(|part| part.is_pulled());
        self.colors.press(color_part(part));
        let backdrop = shown.unwrap_or(last);

        match part {
            Some(BackdropPart::Nothing) => None,
            Some(BackdropPart::Kind(kind)) => Some(Backdrop { kind, ..backdrop }),
            Some(BackdropPart::Swatch(swatch)) => Some(backdrop.with_swatch(swatch)),
            Some(BackdropPart::Turn) => Some(backdrop.turned()),
            Some(BackdropPart::Reset) => Some(backdrop.reset()),
            Some(BackdropPart::Format(index)) => Some(Backdrop { format: FORMATS[index], ..backdrop }),
            Some(BackdropPart::End(end)) => {
                self.end = end;
                shown
            }
            Some(BackdropPart::Color(_) | BackdropPart::Dial(_)) | None => shown,
        }
    }

    pub fn pull(&mut self, share: Share, backdrop: Backdrop) -> Backdrop {
        match self.held {
            Some(BackdropPart::Dial(dial)) => {
                self.pulled_to = Some(share.across);
                backdrop.with_share(dial, share.across)
            }
            Some(BackdropPart::Color(_)) => backdrop.with_own(self.end, self.colors.pull(share)),
            _ => backdrop,
        }
    }

    pub fn let_go(&mut self) -> bool {
        self.colors.let_go();
        self.pulled_to = None;

        self.held.take().is_some()
    }

    fn share(&self, dial: Dial, backdrop: Backdrop) -> f32 {
        let pulled_to = self.pulled_to.filter(|_| self.held == Some(BackdropPart::Dial(dial)));

        pulled_to.unwrap_or(backdrop.share(dial))
    }

    pub fn repaint(&self, backdrop: Backdrop, color: Color) -> Backdrop {
        backdrop.with_own(self.end, color)
    }

    pub fn follow(&mut self, backdrop: Option<Backdrop>) {
        match backdrop.filter(|backdrop| self.is_open && backdrop.is_own()) {
            Some(backdrop) => self.colors.follow(backdrop.own(self.end)),
            None => {
                self.colors.close();
            }
        }
    }
}

impl BackdropChrome {
    pub fn changed_since(&self, before: &BackdropChrome) -> Vec<Rect> {
        let same_but_for_the_dials = BackdropChrome {
            dials: self.dials.clone(),
            reset: self.reset,
            ..before.clone()
        };

        if *self != same_but_for_the_dials {
            return vec![before.panel, self.panel];
        }

        let dials = self.dials.iter().zip(&before.dials).filter(|(now, before)| now != before);
        let pulled = dials.map(|(now, before)| now.area().union(before.area()));

        pulled.chain(self.reset.map(|reset| reset.area)).map(|area| area.inflated(PAINTED_PAST_THE_EDGE)).collect()
    }
}

impl DialChrome {
    fn area(&self) -> Rect {
        [self.value.area, self.track, self.thumb].into_iter().fold(self.name.area, Rect::union)
    }
}

impl BackdropPart {
    fn is_pulled(self) -> bool {
        matches!(self, BackdropPart::Dial(_) | BackdropPart::Color(ColorPart::Square | ColorPart::Hue))
    }
}

impl Stack {
    fn take(&mut self, height: i32) -> Rect {
        let top = self.top;
        self.top = top + self.scale.px(height);

        Rect { top, bottom: self.top, ..self.column }
    }

    fn skip(&mut self, gap: i32) {
        self.top += self.scale.px(gap);
    }
}

impl BackdropLook<'_> {
    pub fn size(&self) -> Size {
        Size { width: self.px(WIDTH), height: self.px(TALLEST) }
    }

    pub fn part_at(&self, panel: Rect, backdrop: Option<Backdrop>, at: Point) -> Option<BackdropPart> {
        let parts = self.parts(&self.places(panel, backdrop));

        parts.into_iter().find(|(_, area)| area.contains(at)).map(|(part, _)| part)
    }

    pub fn share_at(&self, panel: Rect, backdrop: Option<Backdrop>, (part, at): (BackdropPart, Point)) -> Share {
        let places = self.places(panel, backdrop);
        let choice = places.choice.as_ref();
        let editor = choice.and_then(|choice| choice.editor.as_ref());

        let span = match part {
            BackdropPart::Dial(dial) => choice.map(|choice| self.dial_span(choice.dials[dial as usize])),
            BackdropPart::Color(ColorPart::Hue) => editor.map(|editor| self.colors.hue_span(editor.hue)),
            BackdropPart::Color(_) => editor.map(|editor| editor.square),
            _ => None,
        };

        span.map(|span| share_in(span, at)).unwrap_or_default()
    }

    pub fn grip_at(&self, panel: Rect, backdrop: Option<Backdrop>, at: Point) -> i32 {
        let choice = backdrop.zip(self.places(panel, backdrop).choice);

        let thumbs = choice.into_iter().flat_map(|(backdrop, places)| {
            DIALS.map(|dial| self.thumb(places.dials[dial as usize], backdrop.share(dial)))
        });

        thumbs.into_iter().find(|thumb| thumb.contains(at)).map_or(0, |thumb| thumb.center().x - at.x)
    }

    pub fn hovered_button(
        &self,
        panel: Rect,
        state: &BackdropPanel,
        backdrop: Option<Backdrop>,
    ) -> Option<(&'static str, Rect)> {
        let hovered = state.hovered?;

        let name = match hovered {
            BackdropPart::Turn => self.colors.texts.backdrop_turn,
            BackdropPart::Reset => self.colors.texts.backdrop_reset,
            BackdropPart::Color(ColorPart::Pick) => self.colors.texts.color_from_capture,
            _ => return None,
        };

        let parts = self.parts(&self.places(panel, backdrop));

        parts.into_iter().find(|(part, _)| *part == hovered).map(|(_, area)| (name, area))
    }

    pub fn chrome(&self, panel: Rect, state: &BackdropPanel, backdrop: Option<Backdrop>) -> BackdropChrome {
        let places = self.places(panel, backdrop);
        let choice = backdrop.zip(places.choice.as_ref());

        BackdropChrome {
            panel,
            kinds: self.kinds(places.kinds, state, backdrop),
            words: self.words(places.words, state, backdrop),
            tiles: choice.map(|(backdrop, places)| self.tiles(backdrop, places)).unwrap_or_default(),
            reset: choice.map(|(backdrop, places)| IconButton {
                area: places.reset,
                is_enabled: backdrop != backdrop.reset(),
                is_hovered: state.hovered == Some(BackdropPart::Reset),
            }),
            editor: choice.and_then(|(backdrop, places)| self.editor(state, backdrop, places.editor.as_ref()?)),
            dials: choice.map(|(backdrop, places)| self.dials(state, backdrop, places)).unwrap_or_default(),
            format: choice.map(|(backdrop, places)| self.format(places.format, state, backdrop)),
        }
    }

    fn px(&self, logical: i32) -> i32 {
        self.colors.scale.px(logical)
    }

    fn kinds(&self, area: Rect, state: &BackdropPanel, backdrop: Option<Backdrop>) -> Segments {
        let chosen = backdrop.map_or(BackdropPart::Nothing, |backdrop| BackdropPart::Kind(backdrop.kind));
        let names = self.colors.texts.backdrop_kinds;

        self.segments(area, (&kind_parts(), &names, TEXT_HEIGHT), (state, chosen))
    }

    fn format(&self, area: Rect, state: &BackdropPanel, backdrop: Backdrop) -> (Label, Segments) {
        let texts = self.colors.texts;
        let chosen = BackdropPart::Format(backdrop.format as usize);
        let items = (&format_parts()[..], &texts.backdrop_formats[..], FORMAT_TEXT_HEIGHT);
        let name = Rect { right: area.left + self.px(NAME_WIDTH), ..area };

        (
            self.colors.label(texts.backdrop_format, name, TEXT_HEIGHT),
            self.segments(self.format_track(area), items, (state, chosen)),
        )
    }

    fn segments(
        &self,
        track: Rect,
        (parts, names, height): (&[BackdropPart], &[&str], i32),
        (state, chosen): (&BackdropPanel, BackdropPart),
    ) -> Segments {
        let areas = self.split(track, parts.len());
        let items = parts.iter().zip(names).zip(areas).map(|((part, name), area)| Segment {
            text: self.colors.label(name, area, height),
            is_chosen: *part == chosen,
            is_hovered: state.hovered == Some(*part),
        });

        Segments { track, items: items.collect() }
    }

    fn split(&self, track: Rect, count: usize) -> Vec<Rect> {
        let inner = track.deflated(self.px(SEGMENT_INSET));
        let edge = |index: usize| inner.left + inner.width() * index as i32 / count as i32;

        (0..count).map(|index| Rect { left: edge(index), right: edge(index + 1), ..inner }).collect()
    }

    fn words(&self, area: Rect, state: &BackdropPanel, backdrop: Option<Backdrop>) -> Vec<Label> {
        let height = self.px(LINE_HEIGHT);

        let line_at = |index: i32| Rect {
            top: area.top + index * height,
            bottom: area.top + (index + 1) * height,
            ..area
        };

        let said = self.said(state, backdrop);

        said.lines().zip(0..).map(|(line, index)| self.colors.label(line, line_at(index), TEXT_HEIGHT)).collect()
    }

    fn said(&self, state: &BackdropPanel, backdrop: Option<Backdrop>) -> &'static str {
        let texts = self.colors.texts;

        let Some(backdrop) = backdrop else {
            return texts.backdrop_none;
        };

        let names = &texts.backdrop_names[backdrop.kind as usize];

        match state.hovered {
            _ if state.is_picking() => texts.backdrop_picking,
            Some(BackdropPart::Swatch(swatch)) => names[swatch],
            Some(BackdropPart::End(end)) => texts.backdrop_ends[end],
            _ => names[backdrop.swatch()],
        }
    }

    fn tiles(&self, backdrop: Backdrop, places: &ChoicePlaces) -> Vec<Tile> {
        let miniature = self.miniature();

        let tile = |(swatch, area): (usize, &Rect)| Tile {
            area: *area,
            paint: backdrop.paint_of(swatch),
            miniature: (swatch != OWN).then(|| centered(miniature, *area)),
            is_chosen: swatch == backdrop.swatch(),
        };

        places.tiles.iter().enumerate().map(tile).collect()
    }

    fn miniature(&self) -> Size {
        let room = Size {
            width: self.px(MINIATURE.width),
            height: self.px(MINIATURE.height),
        };
        let card = Size {
            width: self.card.width.max(1),
            height: self.card.height.max(1),
        };
        let by_height = (i64::from(card.width) * i64::from(room.height) / i64::from(card.height)) as i32;

        match by_height <= room.width {
            true => Size { width: by_height.max(self.px(NARROWEST_MINIATURE)), ..room },
            false => Size {
                height: (room.width * card.height / card.width).max(1),
                ..room
            },
        }
    }

    fn editor(&self, state: &BackdropPanel, backdrop: Backdrop, places: &EditorPlaces) -> Option<EditorChrome> {
        let fade = places.fade.map(|[bar, turn]| FadeChrome {
            bar,
            ends: backdrop.own_ends,
            stops: self.stops(bar),
            chosen: state.end,
            turn: IconButton {
                area: turn,
                is_enabled: true,
                is_hovered: state.hovered == Some(BackdropPart::Turn),
            },
            eighths: backdrop.turn,
        });

        Some(EditorChrome {
            fade,
            shades: self.colors.shades((places.square, self.hue_track(places.hue)), &state.colors),
            code: self.colors.code_box(places.code, &state.colors),
            pick: self.colors.pick_button(places.pick, &state.colors),
        })
    }

    fn dials(&self, state: &BackdropPanel, backdrop: Backdrop, places: &ChoicePlaces) -> Vec<DialChrome> {
        let texts = self.colors.texts;
        let Backdrop { margin, corner, shadow, .. } = backdrop;
        let values = [format!("{margin} px"), format!("{corner} px"), format!("{shadow}%")];
        let dials = DIALS.iter().zip(places.dials).zip(values);

        dials
            .map(|((dial, row), value)| {
                self.dial((texts.backdrop_dials[*dial as usize], value), row, state.share(*dial, backdrop))
            })
            .collect()
    }

    fn dial(&self, (name, value): (&str, String), row: Rect, share: f32) -> DialChrome {
        let track = self.dial_track(row);
        let line = Rect { bottom: track.top, ..row };
        let width = self.colors.measure.measure(&value, self.px(TEXT_HEIGHT)).width;
        let value_area = Rect { left: row.right - width, ..line };
        let name_area = Rect { right: value_area.left - self.px(PART_GAP), ..line };

        DialChrome {
            name: self.colors.label(name, name_area, TEXT_HEIGHT),
            value: self.colors.label(&value, value_area, TEXT_HEIGHT),
            track: centered(Size { width: track.width(), height: self.px(DIAL_TRACK) }, track),
            thumb: self.thumb(row, share),
        }
    }

    fn thumb(&self, row: Rect, share: f32) -> Rect {
        let (track, side) = (self.dial_track(row), self.px(DIAL_THUMB));
        let at = point_in(self.dial_span(row), Share { across: share, down: 0.0 });

        Rect::sized(
            Point {
                x: at.x - side / 2,
                y: track.top + (track.height() - side) / 2,
            },
            Size { width: side, height: side },
        )
    }

    fn dial_track(&self, row: Rect) -> Rect {
        Rect { top: row.bottom - self.px(DIAL_ROW), ..row }
    }

    fn dial_span(&self, row: Rect) -> Rect {
        let (track, reach) = (self.dial_track(row), self.px(DIAL_THUMB) / 2);

        Rect {
            left: track.left + reach,
            right: track.right - reach,
            ..track
        }
    }

    fn hue_track(&self, row: Rect) -> Rect {
        centered(Size { width: row.width(), height: self.px(HUE_TRACK) }, row)
    }

    fn format_track(&self, row: Rect) -> Rect {
        Rect { left: row.left + self.px(NAME_WIDTH + FORMAT_GAP), ..row }
    }

    fn stops(&self, bar: Rect) -> [Rect; 2] {
        let side = self.px(STOP);
        let inset = (bar.height() - side) / 2;

        [bar.left + inset, bar.right - inset - side]
            .map(|left| Rect::sized(Point { x: left, y: bar.top + inset }, Size { width: side, height: side }))
    }

    fn parts(&self, places: &Places) -> Vec<(BackdropPart, Rect)> {
        let kinds = kind_parts().into_iter().zip(self.split(places.kinds, KINDS.len() + 1));
        let choice = places.choice.iter().flat_map(|choice| self.choice_parts(choice));

        kinds.chain(choice).collect()
    }

    fn choice_parts(&self, places: &ChoicePlaces) -> Vec<(BackdropPart, Rect)> {
        let tiles = places.tiles.into_iter().enumerate().map(|(swatch, area)| (BackdropPart::Swatch(swatch), area));
        let dials = DIALS.iter().zip(places.dials).map(|(dial, row)| (BackdropPart::Dial(*dial), self.dial_track(row)));
        let formats = format_parts().into_iter().zip(self.split(self.format_track(places.format), FORMATS.len()));
        let editor = places.editor.iter().flat_map(editor_parts);
        let reset = [(BackdropPart::Reset, places.reset)];

        tiles.chain(editor).chain(reset).chain(dials).chain(formats).collect()
    }

    fn places(&self, panel: Rect, backdrop: Option<Backdrop>) -> Places {
        let mut stack = Stack {
            column: Rect {
                left: panel.left + self.px(PADDING_X),
                right: panel.right - self.px(PADDING_X),
                ..panel
            },
            top: panel.top + self.px(PADDING_Y),
            scale: self.colors.scale,
        };

        let kinds = stack.take(KINDS_HEIGHT);
        stack.skip(GAP);

        let Some(backdrop) = backdrop else {
            return Places { kinds, words: stack.take(LINE_HEIGHT), choice: None };
        };

        let tiles = self.tile_places(&mut stack);
        stack.skip(WORDS_GAP);
        let words = stack.take(LINE_HEIGHT);
        stack.skip(GAP);
        let choice = self.choice_places(&mut stack, (tiles, words), backdrop);
        let right = [choice.reset.left - self.px(PART_GAP), words.right][usize::from(backdrop.is_own())];

        Places { kinds, words: Rect { right, ..words }, choice: Some(choice) }
    }

    fn choice_places(
        &self,
        stack: &mut Stack,
        (tiles, words): ([Rect; SWATCHES], Rect),
        backdrop: Backdrop,
    ) -> ChoicePlaces {
        let editor = backdrop.is_own().then(|| self.editor_places(stack, backdrop.kind));
        let reset = editor.as_ref().map_or(self.end_of_the_line(words), |editor| self.beside_the_pick(editor.pick));

        let dials = DIALS.map(|_| {
            let row = stack.take(DIAL_HEIGHT);
            stack.skip(DIAL_GAP);

            row
        });

        stack.skip(GAP - DIAL_GAP);

        ChoicePlaces {
            tiles,
            editor,
            reset,
            dials,
            format: stack.take(FIELD_HEIGHT),
        }
    }

    fn end_of_the_line(&self, line: Rect) -> Rect {
        let side = self.px(SMALL_BUTTON);

        centered(Size { width: side, height: side }, Rect { left: line.right - side, ..line })
    }

    fn beside_the_pick(&self, pick: Rect) -> Rect {
        let left = pick.right + self.px(PART_GAP);

        Rect { left, right: left + pick.height(), ..pick }
    }

    fn tile_places(&self, stack: &mut Stack) -> [Rect; SWATCHES] {
        let gap = self.px(PART_GAP);
        let (column, top, height) = (stack.column, stack.top, self.px(TILE_HEIGHT));
        let width = (column.width() - (TILE_COLUMNS as i32 - 1) * gap) / TILE_COLUMNS as i32;
        stack.top = top + TILE_ROWS * height + (TILE_ROWS - 1) * gap;

        std::array::from_fn(|index| {
            let (across, down) = ((index % TILE_COLUMNS) as i32, (index / TILE_COLUMNS) as i32);
            let corner = Point {
                x: column.left + across * (width + gap),
                y: top + down * (height + gap),
            };

            Rect::sized(corner, Size { width, height })
        })
    }

    fn editor_places(&self, stack: &mut Stack, kind: Kind) -> EditorPlaces {
        let gap = self.px(PART_GAP);

        let fade = (kind == Kind::Gradient).then(|| {
            let row = stack.take(FADE_HEIGHT);
            let turn = Rect { left: row.right - self.px(TURN_WIDTH), ..row };
            stack.skip(PART_GAP);

            [Rect { right: turn.left - gap, ..row }, turn]
        });

        let square = stack.take(SQUARE_HEIGHT);
        stack.skip(PART_GAP);
        let hue = stack.take(HUE_ROW);
        stack.skip(PART_GAP);
        let row = stack.take(FIELD_HEIGHT);
        stack.skip(GAP);
        let reset_left = row.right - row.height();
        let pick = Rect {
            left: reset_left - gap - row.height(),
            right: reset_left - gap,
            ..row
        };

        EditorPlaces {
            fade,
            square,
            hue,
            code: Rect { right: pick.left - gap, ..row },
            pick,
        }
    }
}

fn kind_parts() -> [BackdropPart; KINDS.len() + 1] {
    let [plain, gradient] = KINDS.map(BackdropPart::Kind);

    [BackdropPart::Nothing, plain, gradient]
}

fn format_parts() -> [BackdropPart; FORMATS.len()] {
    std::array::from_fn(BackdropPart::Format)
}

fn editor_parts(places: &EditorPlaces) -> Vec<(BackdropPart, Rect)> {
    let fade = places.fade.into_iter().flat_map(|[bar, turn]| {
        let middle = bar.center().x;

        [
            (BackdropPart::End(0), Rect { right: middle, ..bar }),
            (BackdropPart::End(1), Rect { left: middle, ..bar }),
            (BackdropPart::Turn, turn),
        ]
    });

    let mixing = [
        (BackdropPart::Color(ColorPart::Square), places.square),
        (BackdropPart::Color(ColorPart::Hue), places.hue),
        (BackdropPart::Color(ColorPart::Code), places.code),
        (BackdropPart::Color(ColorPart::Pick), places.pick),
    ];

    fade.chain(mixing).collect()
}

fn color_part(part: Option<BackdropPart>) -> Option<ColorPart> {
    match part {
        Some(BackdropPart::Color(part)) => Some(part),
        _ => None,
    }
}

fn centered(size: Size, area: Rect) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - size.width) / 2,
        y: area.top + (area.height() - size.height) / 2,
    };

    Rect::sized(corner, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{application::ports::TextMeasure, domain::texts::PORTUGUESE};

    const PANEL: Rect = Rect { left: 60, top: 40, right: 271, bottom: 600 };
    const CARD: Size = Size { width: 853, height: 533 };

    struct FixedWidth;

    impl TextMeasure for FixedWidth {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * 6, height }
        }
    }

    fn look() -> BackdropLook<'static> {
        BackdropLook {
            colors: ColorLook {
                scale: Scale::from_dpi(96),
                measure: &FixedWidth,
                texts: &PORTUGUESE,
            },
            card: CARD,
        }
    }

    fn own(kind: Kind) -> Backdrop {
        Backdrop { kind, ..Backdrop::default() }.with_swatch(OWN)
    }

    fn opened(backdrop: Backdrop) -> BackdropPanel {
        let mut panel = BackdropPanel::default();
        panel.open();
        panel.follow(Some(backdrop));

        panel
    }

    fn pressed(panel: &mut BackdropPanel, part: BackdropPart, backdrop: Backdrop) -> Option<Backdrop> {
        let next = panel.press(Some(part), Some(backdrop), Backdrop::default());
        panel.follow(next);

        next
    }

    fn area_of(part: BackdropPart, backdrop: Option<Backdrop>) -> Rect {
        let parts = look().parts(&look().places(PANEL, backdrop));

        parts.into_iter().find(|(one, _)| *one == part).unwrap().1
    }

    #[test]
    fn every_part_stands_inside_the_panel_without_touching_another() {
        for backdrop in [None, Some(Backdrop::default()), Some(own(Kind::Plain)), Some(own(Kind::Gradient))] {
            let parts = look().parts(&look().places(PANEL, backdrop));
            let areas: Vec<Rect> = parts.iter().map(|(_, area)| *area).collect();

            assert!(areas.iter().all(|area| area.intersection(PANEL.deflated(PADDING_Y)) == Some(*area)));
            assert!(
                areas
                    .iter()
                    .enumerate()
                    .all(|(index, area)| areas[index + 1..].iter().all(|other| area.intersection(*other).is_none()))
            );
            assert!(parts.iter().all(|(part, area)| look().part_at(PANEL, backdrop, area.center()) == Some(*part)));
        }
    }

    #[test]
    fn the_tallest_panel_is_the_one_of_your_own_gradient() {
        let format = area_of(BackdropPart::Format(0), Some(own(Kind::Gradient)));

        assert_eq!(look().size(), Size { width: 211, height: 538 });
        assert_eq!(format.bottom + SEGMENT_INSET + PADDING_Y - PANEL.top, look().size().height);
    }

    #[test]
    fn nothing_shows_only_the_kinds_and_a_line_of_words() {
        let chrome = look().chrome(PANEL, &opened(Backdrop::default()), None);

        assert!(chrome.kinds.items[0].is_chosen && chrome.tiles.is_empty() && chrome.format.is_none());
        assert_eq!(chrome.words.len(), 2);
    }

    #[test]
    fn a_kind_a_swatch_and_a_format_change_only_what_they_name() {
        let first = Backdrop::default();
        let mut panel = opened(first);

        assert_eq!(pressed(&mut panel, BackdropPart::Nothing, first), None);
        assert_eq!(
            pressed(&mut panel, BackdropPart::Kind(Kind::Plain), first),
            Some(Backdrop { kind: Kind::Plain, ..first })
        );
        assert_eq!(pressed(&mut panel, BackdropPart::Swatch(4), first), Some(first.with_swatch(4)));
        assert_eq!(pressed(&mut panel, BackdropPart::Format(2), first), Some(Backdrop { format: FORMATS[2], ..first }));
    }

    #[test]
    fn with_no_background_a_kind_brings_back_the_last_one() {
        let last = Backdrop { margin: 4, ..Backdrop::default() }.with_swatch(5);
        let next = BackdropPanel::default().press(Some(BackdropPart::Kind(Kind::Gradient)), None, last);

        assert_eq!(next, Some(last));
    }

    #[test]
    fn a_slider_goes_to_its_ends_and_says_its_value() {
        let backdrop = Backdrop::default();
        let mut panel = opened(backdrop);
        let row = area_of(BackdropPart::Dial(Dial::Margin), Some(backdrop));
        pressed(&mut panel, BackdropPart::Dial(Dial::Margin), backdrop);
        let share_at = |x: i32| {
            look().share_at(PANEL, Some(backdrop), (BackdropPart::Dial(Dial::Margin), Point { x, y: row.top }))
        };
        let [least, most] = [row.left, row.right].map(|x| panel.pull(share_at(x), backdrop));
        let said = |backdrop| look().chrome(PANEL, &panel, Some(backdrop)).dials[0].value.text.clone();

        assert_eq!([said(least), said(backdrop), said(most)], ["0 px", "60 px", "160 px"]);
        assert!(panel.let_go() && !panel.let_go());
    }

    #[test]
    fn a_pull_skips_no_value_of_any_dial_at_any_scale() {
        for (dpi, dial) in [96, 120, 144, 168, 192].into_iter().flat_map(|dpi| DIALS.map(|dial| (dpi, dial))) {
            let colors = ColorLook { scale: Scale::from_dpi(dpi), ..look().colors };
            let look = BackdropLook { colors, ..look() };
            let panel = Rect::sized(Point::default(), look.size());
            let backdrop = Backdrop::default();

            let shares = (panel.left..panel.right).map(|x| {
                let at = Point { x, y: 0 };
                let share = look.share_at(panel, Some(backdrop), (BackdropPart::Dial(dial), at)).across;

                backdrop.with_share(dial, share)
            });

            let values: Vec<i32> = shares.map(|it| [it.margin, it.corner, it.shadow][dial as usize]).collect();

            assert_eq!((values[0], values[values.len() - 1]), (0, [160, 40, 100][dial as usize]));
            assert!(values.windows(2).all(|pair| (0..=1).contains(&(pair[1] - pair[0]))), "{dpi} {dial:?}");
        }
    }

    #[test]
    fn a_thumb_taken_off_its_middle_stays_where_it_is_and_follows_the_pointer() {
        let backdrop = Backdrop::default();
        let mut panel = opened(backdrop);
        let thumb_of = |panel: &BackdropPanel, now| look().chrome(PANEL, panel, Some(now)).dials[1].thumb;
        let thumb = thumb_of(&panel, backdrop);
        let taken = Point { x: thumb.right - 2, y: thumb.center().y };
        let part = BackdropPart::Dial(Dial::Corner);
        pressed(&mut panel, part, backdrop);
        panel.grab(look().grip_at(PANEL, Some(backdrop), taken));

        let mut pulled_to = |x: i32| {
            let at = Point { x: x + panel.grip(), ..taken };
            let pulled = panel.pull(look().share_at(PANEL, Some(backdrop), (part, at)), backdrop);

            (pulled.corner, thumb_of(&panel, pulled).left)
        };

        assert_eq!(pulled_to(taken.x), (12, thumb.left));
        assert_eq!([1, 2, 3, 4].map(|by| pulled_to(taken.x + by).1), [1, 2, 3, 4].map(|by| thumb.left + by));
        assert_eq!(look().grip_at(PANEL, Some(backdrop), Point { x: thumb.right + 3, ..taken }), 0);
    }

    #[test]
    fn each_end_of_your_own_gradient_is_mixed_apart() {
        let backdrop = own(Kind::Gradient);
        let mut panel = opened(backdrop);
        let code = |panel: &BackdropPanel, backdrop| {
            look().chrome(PANEL, panel, Some(backdrop)).editor.unwrap().code.text.text
        };

        assert_eq!(code(&panel, backdrop), "#FFD98E");

        pressed(&mut panel, BackdropPart::End(1), backdrop);

        assert_eq!(code(&panel, backdrop), "#E4577A");

        pressed(&mut panel, BackdropPart::Color(ColorPart::Square), backdrop);
        let black = panel.pull(Share { across: 0.0, down: 1.0 }, backdrop);

        assert_eq!(black.own_ends.map(Color::hex), ["#FFD98E", "#000000"]);
        assert_eq!(code(&panel, black), "#000000");
    }

    #[test]
    fn everything_goes_back_to_the_default_only_after_a_change() {
        let ready = Backdrop::default().with_swatch(4);
        let is_enabled =
            |backdrop| look().chrome(PANEL, &opened(backdrop), Some(backdrop)).reset.is_some_and(|it| it.is_enabled);

        let mixed = [own(Kind::Plain), own(Kind::Gradient)];
        let recolored = mixed.map(|first| (first, first.with_own(0, Color::from_bgra(0x12_3456))));

        let reshaped = [mixed[0], mixed[1], ready].into_iter().flat_map(|first| {
            let pulled = DIALS.map(|dial| (first, first.with_share(dial, 1.0)));

            pulled.into_iter().chain([(first, Backdrop { format: FORMATS[1], ..first })])
        });

        for (first, changed) in reshaped.chain(recolored) {
            assert_eq!([first, changed].map(is_enabled), [false, true]);
            assert_eq!(pressed(&mut opened(changed), BackdropPart::Reset, changed), Some(first));
        }
    }

    #[test]
    fn the_reset_stands_beside_the_pick_or_at_the_end_of_the_line_of_a_ready_one() {
        let ready = Some(Backdrop::default());
        let mixed = Some(own(Kind::Plain));
        let pick = area_of(BackdropPart::Color(ColorPart::Pick), mixed);
        let line = look().places(PANEL, ready).words;

        assert_eq!(area_of(BackdropPart::Reset, mixed), Rect { left: pick.right + 6, right: PANEL.right - 13, ..pick });
        assert_eq!(area_of(BackdropPart::Reset, ready).center().y, line.center().y);
        assert_eq!(area_of(BackdropPart::Reset, ready).left, line.right + 6);
    }

    #[test]
    fn the_line_under_the_swatches_names_what_is_under_the_pointer() {
        let backdrop = own(Kind::Gradient);
        let mut panel = opened(backdrop);
        let said = |panel: &BackdropPanel| look().chrome(PANEL, panel, Some(backdrop)).words[0].text.clone();

        assert_eq!(said(&panel), "Suas cores");

        panel.hover(Some(BackdropPart::Swatch(5)));

        assert_eq!(said(&panel), "Mata");

        pressed(&mut panel, BackdropPart::Color(ColorPart::Pick), backdrop);

        assert_eq!(said(&panel), PORTUGUESE.backdrop_picking);
    }

    #[test]
    fn the_miniature_keeps_the_shape_of_the_picture_down_to_a_narrow_strip() {
        let size_for = |card| BackdropLook { card, ..look() }.miniature();

        assert_eq!(size_for(CARD), Size { width: 37, height: 23 });
        assert_eq!(size_for(Size { width: 500, height: 500 }), Size { width: 26, height: 26 });
        assert_eq!(size_for(Size { width: 1920, height: 20_000 }), Size { width: 8, height: 26 });
        assert_eq!(size_for(Size { width: 4000, height: 10 }), Size { width: 37, height: 1 });
    }
}
