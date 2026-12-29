use std::slice;

use super::{
    assembly::Seam,
    backdrop::Backdrop,
    drawing_sizes::LENS,
    geometry::{Point, Rect, Size},
    shapes::{Backing, Color, Extra, PALETTE, Stroke, Tool},
    styles::{FIRST_OWN_COLOR, Style, StyleChange, TOOL_ORDER, ToolStyles},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Tool(Tool),
    Variant(Tool),
    Backing(Backing),
    Extra(Extra),
    Color(usize),
    AnyColor,
    Size(usize),
    Zoom(usize),
    Round(bool),
    FindData,
    HideData,
    Backdrop,
    Join,
    Seam(Seam),
    Duplicate,
    Delete,
    Undo,
    Redo,
    Copy,
    CopyText,
    Save,
    Pin,
    Scroll,
    Record,
    Close,
    ExactSize,
    AreaLock(bool),
}

impl Button {
    pub fn restyles(self) -> bool {
        let is_a_color = matches!(self, Button::Color(_) | Button::AnyColor);

        let is_a_size = matches!(self, Button::Size(_) | Button::Zoom(_));

        is_a_color || is_a_size || matches!(self, Button::Backing(_) | Button::Extra(_) | Button::Round(_))
    }

    pub fn keeps_typing(self) -> bool {
        self.restyles() || matches!(self, Button::Undo | Button::Redo)
    }
}

pub const LINES: [Tool; 2] = [Tool::Stroke(Stroke::Arrow), Tool::Stroke(Stroke::Line)];
pub const BOXES: [Tool; 2] = [Tool::Stroke(Stroke::Rectangle), Tool::Stroke(Stroke::Ellipse)];
pub const EFFECTS: [Tool; 4] = [PIXELATE, SPOTLIGHT, BLUR, LENS];

const BACKING_BUTTONS: [Button; 2] = [Button::Backing(Backing::Plate), Button::Backing(Backing::Outline)];
const PEN: Tool = Tool::Stroke(Stroke::Pen);
const MARKER: Tool = Tool::Stroke(Stroke::Marker);
const PIXELATE: Tool = Tool::Stroke(Stroke::Pixelate);
const SPOTLIGHT: Tool = Tool::Stroke(Stroke::Spotlight);
const BLUR: Tool = Tool::Stroke(Stroke::Blur);
const FAMILIES: [&[Tool]; 7] = [&[PEN], &LINES, &BOXES, &[MARKER], &[Tool::Text], &[Tool::Badge], &EFFECTS];
const FAMILIES_WITH_VARIANTS: [&[Tool]; 3] = [&LINES, &BOXES, &EFFECTS];
const TOOL_EXTRAS: [(Tool, &[Extra]); 4] = [
    (Tool::Stroke(Stroke::Arrow), &[Extra::TwoHeads]),
    (Tool::Stroke(Stroke::Rectangle), &[Extra::Filled, Extra::Rounded]),
    (Tool::Stroke(Stroke::Ellipse), &[Extra::Filled]),
    (Tool::Stroke(Stroke::Marker), &[Extra::SquareEnds]),
];

const COLORS: [Button; PALETTE.len() + 1] = [
    Button::Color(0),
    Button::Color(1),
    Button::Color(2),
    Button::Color(3),
    Button::Color(4),
    Button::Color(5),
    Button::Color(6),
    Button::AnyColor,
];

const SIZES: [Button; 3] = [Button::Size(0), Button::Size(1), Button::Size(2)];
const ZOOMS: [Button; 3] = [Button::Zoom(0), Button::Zoom(1), Button::Zoom(2)];
const GLASSES: [Button; 2] = [Button::Round(false), Button::Round(true)];
const SEAMS: [Button; 3] = [Button::Seam(Seam::Bare), Button::Seam(Seam::Torn), Button::Seam(Seam::Dashed)];
const HISTORY: [Button; 2] = [Button::Undo, Button::Redo];
const SCREEN_ENDINGS: &[&[Button]] =
    &[&[Button::Record, Button::Scroll], &[Button::CopyText, Button::Pin, Button::Save, Button::Copy, Button::Close]];

type Groups = Vec<Vec<Button>>;
type Slots = [Vec<Button>; 3];

#[derive(Clone, Copy)]
pub struct Metrics {
    pub button: i32,
    pub option: i32,
    pub color: i32,
    pub size: i32,
    pub effects: [i32; EFFECTS.len()],
    pub group_gap: i32,
    pub option_gap: i32,
    pub title_gap: i32,
    pub padding: i32,
    pub options_height: i32,
    pub options_left: i32,
    pub options_right: i32,
    pub least_width: i32,
    pub divider: Size,
    pub distance: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subject {
    pub tool: Tool,
    pub is_picked: bool,
}

impl Metrics {
    fn width(&self, button: Button) -> i32 {
        match button {
            Button::Variant(tool) => self.variant_width(tool),
            Button::Color(_) | Button::AnyColor => self.color,
            Button::Size(_) | Button::Zoom(_) => self.size,
            Button::Backing(_) | Button::Extra(_) | Button::Round(_) | Button::Delete => self.option,
            _ => self.button,
        }
    }

    fn variant_width(&self, tool: Tool) -> i32 {
        let effect = EFFECTS.iter().position(|effect| *effect == tool);

        effect.map_or(self.option, |effect| self.effects[effect])
    }

    fn width_of_all(&self, buttons: &[Button]) -> i32 {
        buttons.iter().map(|button| self.width(*button)).sum()
    }

    fn slot_starts(&self, left: i32) -> [i32; 3] {
        let widest_first = self.width_of_all(&COLORS).max(self.effects.iter().sum());
        let first = left + self.options_left;
        let second = first + widest_first + self.option_gap;
        let third = second + self.width_of_all(&SIZES) + self.option_gap;

        [first, second, third]
    }
}

pub struct Contents {
    pub tools: Groups,
    pub endings: Groups,
    pub options: Option<Options>,
}

pub struct Options {
    pub at_the_end: OptionsEnd,
    pub end_width: i32,
    pub slots: Slots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsEnd {
    Title,
    Button(Button),
}

#[derive(Clone, Copy)]
struct Spot {
    main: Rect,
    options: Rect,
}

#[derive(Debug, Default, PartialEq)]
pub struct Layout {
    pub panel: Rect,
    pub title: Option<Rect>,
    pub buttons: Vec<(Button, Rect)>,
    pub dividers: Vec<Rect>,
}

pub struct Place {
    pub selection: Rect,
    pub bounds: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarLook {
    #[default]
    Floating,
    Column,
}

#[derive(Clone, Copy)]
pub struct Anchor {
    pub button: Rect,
    pub panel: Rect,
}

pub trait Placement {
    fn endings(&self) -> &'static [&'static [Button]];
    fn look(&self) -> BarLook;
    fn layout(&self, contents: &Contents, place: &Place, metrics: &Metrics) -> Layout;
    fn reach(&self, contents: &Contents, place: &Place, metrics: &Metrics) -> Rect;
    fn tip_origin(&self, anchor: Anchor, tip: Size, gap: i32, bounds: Rect) -> Point;
    fn notice_origin(&self, beside: Rect, notice: Size, gap: i32, bounds: Rect) -> Point;
    fn phrased(&self, button: Button, words: String) -> Option<String>;
    fn word_height(&self, button: Button) -> i32;
}

pub const WORD_HEIGHT: i32 = 12;

pub struct Floating;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastChoices {
    positions: [usize; 3],
    tool: usize,
    styles: ToolStyles,
    own_color: Color,
    backdrop: Backdrop,
}

impl Default for LastChoices {
    fn default() -> LastChoices {
        LastChoices {
            positions: Default::default(),
            tool: 0,
            styles: ToolStyles::default(),
            own_color: FIRST_OWN_COLOR,
            backdrop: Backdrop::default(),
        }
    }
}

impl LastChoices {
    pub fn from_positions(positions: [usize; 3]) -> LastChoices {
        let last = |family: usize| FAMILIES_WITH_VARIANTS[family].len() - 1;

        LastChoices {
            positions: std::array::from_fn(|family| positions[family].min(last(family))),
            ..LastChoices::default()
        }
    }

    pub fn with_styles(self, styles: ToolStyles) -> LastChoices {
        LastChoices { styles, ..self }
    }

    pub fn with_own_color(self, own_color: Color) -> LastChoices {
        LastChoices { own_color, ..self }
    }

    pub fn with_backdrop(self, backdrop: Backdrop) -> LastChoices {
        LastChoices { backdrop, ..self }
    }

    pub fn with_tool_at(self, position: usize) -> LastChoices {
        LastChoices { tool: position.min(TOOL_ORDER.len() - 1), ..self }
    }

    pub fn positions(self) -> [usize; 3] {
        self.positions
    }

    pub fn tool_position(self) -> usize {
        self.tool
    }

    pub fn tool(self) -> Tool {
        TOOL_ORDER[self.tool]
    }

    pub fn own_color(self) -> Color {
        self.own_color
    }

    pub fn backdrop(self) -> Backdrop {
        self.backdrop
    }

    pub fn styles(self) -> ToolStyles {
        self.styles
    }

    pub fn style_of(self, tool: Tool) -> Style {
        self.styles.of(tool)
    }

    pub fn styling(self, tool: Tool, change: StyleChange) -> LastChoices {
        self.with_styles(self.styles.with(tool, self.style_of(tool).changed(change)))
    }

    pub fn using(self, tool: Tool) -> LastChoices {
        let positions = std::array::from_fn(|family| {
            let chosen = FAMILIES_WITH_VARIANTS[family].iter().position(|variant| *variant == tool);

            chosen.unwrap_or(self.positions[family])
        });

        let tool = TOOL_ORDER.iter().position(|known| *known == tool).unwrap_or(self.tool);

        LastChoices { positions, tool, ..self }
    }

    fn faces(self) -> Vec<Button> {
        let position = |family: &[Tool]| {
            let remembered = FAMILIES_WITH_VARIANTS.iter().position(|variants| *variants == family);

            remembered.map_or(0, |index| self.positions[index])
        };

        FAMILIES.iter().map(|family| Button::Tool(family[position(family)])).collect()
    }
}

impl Spot {
    fn downwards(origin: Point, width: i32, metrics: &Metrics) -> Spot {
        let main = Rect::sized(origin, Size { width, height: metrics.button + 2 * metrics.padding });
        let under = Point { x: origin.x, y: main.bottom };
        let options = Rect::sized(under, Size { width, height: metrics.options_height });

        Spot { main, options }
    }

    fn upwards(corner: Point, width: i32, metrics: &Metrics) -> Spot {
        let height = metrics.button + 2 * metrics.padding;
        let main = Rect::sized(Point { x: corner.x, y: corner.y - height }, Size { width, height });

        let options = Rect {
            top: main.top - metrics.options_height,
            bottom: main.top,
            ..main
        };

        Spot { main, options }
    }

    fn rows(self) -> Rect {
        self.main.union(self.options)
    }
}

impl Floating {
    fn spot(&self, width: i32, place: &Place, metrics: &Metrics) -> Spot {
        let Place { selection, bounds } = place;
        let x = (selection.right - width).min(bounds.right - width).max(bounds.left);
        let height = metrics.button + 2 * metrics.padding + metrics.options_height;
        let below = selection.bottom + metrics.distance;
        let above = selection.top - metrics.distance;

        match (below + height <= bounds.bottom, above - height >= bounds.top) {
            (true, _) => Spot::downwards(Point { x, y: below }, width, metrics),
            (false, true) => Spot::upwards(Point { x, y: above }, width, metrics),
            (false, false) => Spot::upwards(Point { x, y: selection.bottom - metrics.distance }, width, metrics),
        }
    }
}

impl Placement for Floating {
    fn endings(&self) -> &'static [&'static [Button]] {
        SCREEN_ENDINGS
    }

    fn look(&self) -> BarLook {
        BarLook::Floating
    }

    fn layout(&self, contents: &Contents, place: &Place, metrics: &Metrics) -> Layout {
        let spot = self.spot(width_of(contents, metrics), place, metrics);

        in_a_row(contents, spot, metrics)
    }

    fn reach(&self, contents: &Contents, place: &Place, metrics: &Metrics) -> Rect {
        self.spot(width_of(contents, metrics), place, metrics).rows()
    }

    fn tip_origin(&self, anchor: Anchor, tip: Size, gap: i32, bounds: Rect) -> Point {
        under_or_over(anchor, tip, gap, bounds)
    }

    fn notice_origin(&self, beside: Rect, notice: Size, gap: i32, bounds: Rect) -> Point {
        under_or_over(Anchor { button: beside, panel: beside }, notice, gap, bounds)
    }

    fn phrased(&self, _button: Button, words: String) -> Option<String> {
        Some(words)
    }

    fn word_height(&self, _button: Button) -> i32 {
        WORD_HEIGHT
    }
}

impl Layout {
    pub fn control_at(&self, at: Point) -> Option<(Button, Rect)> {
        self.buttons.iter().find(|(_, area)| area.contains(at)).copied()
    }

    fn joined(self, other: Layout) -> Layout {
        Layout {
            buttons: [self.buttons, other.buttons].concat(),
            dividers: [self.dividers, other.dividers].concat(),
            ..self
        }
    }

    fn with_options(self, options: &Options, spot: Spot, metrics: &Metrics) -> Layout {
        let row = Row {
            strip: spot.options,
            height: metrics.option,
            gap: metrics.option_gap,
            metrics,
        };

        let right = spot.options.right - metrics.options_right;
        let end = Rect { left: right - options.end_width, right, ..spot.options };
        let slots = options.filled(metrics.slot_starts(spot.options.left));
        let placed = slots.iter().map(|(slot, start)| row.placed(slice::from_ref(slot), *start));
        let between = slots.iter().skip(1).map(|(_, start)| row.divider_between(start - metrics.option_gap, *start));

        let lines = Layout {
            dividers: between.chain([seam(spot, metrics.divider.width)]).collect(),
            ..Layout::default()
        };

        let filled = placed.fold(self, Layout::joined).joined(lines);

        match options.at_the_end {
            OptionsEnd::Title => Layout { title: Some(end), ..filled },
            OptionsEnd::Button(button) => filled.joined(row.single(button, end)),
        }
    }
}

impl OptionsEnd {
    pub fn button(self) -> Option<Button> {
        match self {
            OptionsEnd::Title => None,
            OptionsEnd::Button(button) => Some(button),
        }
    }
}

impl Options {
    fn filled(&self, starts: [i32; 3]) -> Vec<(&Vec<Button>, i32)> {
        self.slots.iter().zip(starts).filter(|(slot, _)| !slot.is_empty()).collect()
    }

    fn width(&self, metrics: &Metrics) -> i32 {
        let ends =
            self.filled(metrics.slot_starts(0)).into_iter().map(|(slot, start)| start + metrics.width_of_all(slot));
        let end = ends.max().unwrap_or_default();

        end + metrics.title_gap + self.end_width + metrics.options_right
    }
}

pub fn tool_groups(choices: LastChoices) -> Groups {
    vec![vec![Button::Tool(Tool::Select)], choices.faces(), HISTORY.to_vec()]
}

pub fn option_slots(subject: Subject) -> Slots {
    let Subject { tool, is_picked } = subject;

    if tool == Tool::Measure {
        return [Vec::new(), Vec::new(), vec![Button::Delete]];
    }

    if tool == Tool::Select {
        return group_options(is_picked);
    }

    if tool == Tool::Strip {
        return [Vec::new(), Vec::new(), SEAMS.to_vec()];
    }

    let family = FAMILIES_WITH_VARIANTS.iter().find(|family| family.contains(&tool));
    let variants: Vec<Button> =
        family.into_iter().flat_map(|family| family.iter().map(|variant| Button::Variant(*variant))).collect();
    let backing: Vec<Button> = BACKING_BUTTONS.into_iter().filter(|_| tool == Tool::Text).collect();
    let extras = [backing, extras_of(tool)].concat();
    let sizes = sizes_of(tool);

    match (EFFECTS.contains(&tool), is_picked) {
        (false, false) => [COLORS.to_vec(), sizes, [variants, extras].concat()],
        (false, true) => [COLORS.to_vec(), sizes, [extras, vec![Button::Delete]].concat()],
        (true, false) => [variants, sizes, extras],
        (true, true) => [variants, sizes, [extras, vec![Button::Delete]].concat()],
    }
}

fn sizes_of(tool: Tool) -> Vec<Button> {
    match tool {
        SPOTLIGHT => Vec::new(),
        LENS => ZOOMS.to_vec(),
        _ => SIZES.to_vec(),
    }
}

fn extras_of(tool: Tool) -> Vec<Button> {
    if tool == LENS {
        return GLASSES.to_vec();
    }

    let found = TOOL_EXTRAS.iter().find(|(owner, _)| *owner == tool);

    found.into_iter().flat_map(|(_, extras)| extras.iter().map(|extra| Button::Extra(*extra))).collect()
}

fn group_options(is_picked: bool) -> Slots {
    if !is_picked {
        return Slots::default();
    }

    [COLORS.to_vec(), SIZES.to_vec(), vec![Button::Delete]]
}

pub fn others_like(tool: Tool) -> impl Iterator<Item = Tool> {
    let family = FAMILIES_WITH_VARIANTS.into_iter().find(|family| family.contains(&tool)).unwrap_or_default();

    family.iter().copied().filter(move |other| *other != tool)
}

pub fn has_color(tool: Tool) -> bool {
    !EFFECTS.contains(&tool) && !matches!(tool, Tool::Select | Tool::Strip)
}

pub fn width_of(contents: &Contents, metrics: &Metrics) -> i32 {
    let options = contents.options.as_ref().map_or(0, |options| options.width(metrics));

    main_width(contents, metrics).max(options).max(metrics.least_width)
}

fn main_width(contents: &Contents, metrics: &Metrics) -> i32 {
    let first_row = [contents.tools.as_slice(), &contents.endings].concat();

    row_width(&first_row, metrics.group_gap, metrics) + 2 * metrics.padding
}

fn in_a_row(contents: &Contents, spot: Spot, metrics: &Metrics) -> Layout {
    let main = Row {
        strip: spot.main,
        height: metrics.button,
        gap: metrics.group_gap,
        metrics,
    };

    let spare = spot.main.width() - main_width(contents, metrics);
    let start = spot.main.left + metrics.padding;
    let tools_end = start + row_width(&contents.tools, main.gap, metrics);
    let endings_start = tools_end + main.gap + spare;
    let between = contents.endings.first().map(|_| main.divider_between(endings_start - main.gap, endings_start));

    let panel = Layout {
        panel: contents.options.as_ref().map_or(spot.main, |_| spot.rows()),
        dividers: between.into_iter().collect(),
        ..Layout::default()
    };

    let tools = main.placed(&contents.tools, start);
    let first_row = panel.joined(tools).joined(main.placed(&contents.endings, endings_start));

    contents.options.iter().fold(first_row, |layout, options| layout.with_options(options, spot, metrics))
}

struct Row<'a> {
    strip: Rect,
    height: i32,
    gap: i32,
    metrics: &'a Metrics,
}

impl Row<'_> {
    fn single(&self, button: Button, area: Rect) -> Layout {
        let top = self.strip.top + (self.strip.height() - self.height) / 2;

        Layout {
            buttons: vec![(button, Rect { top, bottom: top + self.height, ..area })],
            ..Layout::default()
        }
    }

    fn placed(&self, groups: &[Vec<Button>], start: i32) -> Layout {
        let y = self.strip.top + (self.strip.height() - self.height) / 2;
        let mut x = start;
        let mut layout = Layout::default();

        for (index, group) in groups.iter().enumerate() {
            if index > 0 {
                x += self.gap;
                layout.dividers.push(self.divider_between(x - self.gap, x));
            }

            for button in group {
                let size = Size { width: self.metrics.width(*button), height: self.height };
                layout.buttons.push((*button, Rect::sized(Point { x, y }, size)));
                x += size.width;
            }
        }

        layout
    }

    fn divider_between(&self, left: i32, right: i32) -> Rect {
        let divider = self.metrics.divider;

        let corner = Point {
            x: (left + right - divider.width) / 2,
            y: self.strip.top + (self.strip.height() - divider.height) / 2,
        };

        Rect::sized(corner, divider)
    }
}

fn seam(spot: Spot, thickness: i32) -> Rect {
    let y = spot.main.bottom.min(spot.options.bottom);
    let corner = Point { x: spot.options.left + thickness, y };

    Rect::sized(
        corner,
        Size {
            width: spot.options.width() - 2 * thickness,
            height: thickness,
        },
    )
}

fn row_width(groups: &[Vec<Button>], gap: i32, metrics: &Metrics) -> i32 {
    let buttons: i32 = groups.iter().map(|group| metrics.width_of_all(group)).sum();

    buttons + gap * (groups.len() as i32 - 1).max(0)
}

fn under_or_over(anchor: Anchor, tip: Size, gap: i32, bounds: Rect) -> Point {
    let Anchor { button, panel } = anchor;
    let below = panel.bottom + gap;
    let y = if below + tip.height <= bounds.bottom { below } else { panel.top - gap - tip.height };
    let centered = button.left + (button.width() - tip.width) / 2;
    let x = centered.min(bounds.right - tip.width).max(bounds.left);

    Point { x, y }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const SELECTION: Rect = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
    const ARROW: Tool = LINES[0];
    const LINE: Tool = LINES[1];
    const ELLIPSE: Tool = BOXES[1];
    const TITLE: i32 = 50;

    pub const METRICS: Metrics = Metrics {
        button: 30,
        option: 28,
        color: 26,
        size: 25,
        effects: [60, 70, 50, 40],
        group_gap: 9,
        option_gap: 15,
        title_gap: 8,
        padding: 3,
        options_height: 34,
        options_left: 5,
        options_right: 7,
        least_width: 0,
        divider: Size { width: 1, height: 18 },
        distance: 10,
    };

    const MAIN_WIDTH: i32 = 17 * 30 + 4 * 9 + 2 * 3;

    fn contents(placement: &dyn Placement, subject: Option<Subject>) -> Contents {
        Contents {
            tools: tool_groups(LastChoices::default()),
            endings: placement.endings().iter().map(|group| group.to_vec()).collect(),
            options: subject.map(|subject| Options {
                at_the_end: OptionsEnd::Title,
                end_width: TITLE,
                slots: option_slots(subject),
            }),
        }
    }

    fn in_hand(tool: Tool) -> Option<Subject> {
        Some(Subject { tool, is_picked: false })
    }

    fn floating(selection: Rect, subject: Option<Subject>) -> Layout {
        let place = Place { selection, bounds: SCREEN };

        Floating.layout(&contents(&Floating, subject), &place, &METRICS)
    }

    fn area_of(layout: &Layout, wanted: Button) -> Rect {
        layout.buttons.iter().find(|(button, _)| *button == wanted).map(|(_, area)| *area).unwrap()
    }

    #[test]
    fn it_sits_under_the_selection_aligned_to_its_right_edge() {
        let layout = floating(SELECTION, None);
        let left = 1000 - MAIN_WIDTH;

        assert_eq!(layout.panel, Rect { left, top: 510, right: 1000, bottom: 546 });
        assert_eq!(
            layout.buttons[0],
            (Button::Tool(Tool::Select), Rect { left: left + 3, top: 513, right: left + 33, bottom: 543 })
        );
        assert_eq!(layout.dividers.len(), 4);
        assert_eq!(layout.title, None);
    }

    #[test]
    fn taking_a_tool_adds_its_options_and_moves_no_button_of_the_first_row() {
        let places = [SELECTION, Rect { top: 300, bottom: 1070, ..SELECTION }, SCREEN];

        for selection in places {
            let without = floating(selection, None);
            let with = floating(selection, in_hand(ARROW));

            assert!(without.buttons.iter().all(|button| with.buttons.contains(button)));
            assert_eq!(with.panel.height(), without.panel.height() + 34);
            assert_eq!(with.panel.union(SCREEN), SCREEN);
        }
    }

    #[test]
    fn the_options_go_on_the_side_away_from_the_selection() {
        let below = floating(SELECTION, in_hand(ARROW));
        let above = floating(Rect { top: 300, bottom: 1070, ..SELECTION }, in_hand(ARROW));

        assert!(area_of(&below, Button::Color(0)).top > area_of(&below, Button::Undo).bottom);
        assert!(area_of(&above, Button::Color(0)).bottom < area_of(&above, Button::Undo).top);
        assert_eq!(above.panel.bottom, 290);
    }

    #[test]
    fn it_goes_inside_the_selection_when_the_screen_has_no_room_around_it() {
        assert_eq!(floating(SCREEN, None).panel.bottom, 1070);
        assert_eq!(floating(SCREEN, None).panel.right, 1920);
    }

    #[test]
    fn a_narrow_selection_at_the_left_edge_keeps_it_on_screen() {
        assert_eq!(floating(Rect { left: 0, top: 100, right: 50, bottom: 150 }, None).panel.left, 0);
    }

    #[test]
    fn clicks_find_their_button_and_gaps_find_none() {
        let layout = floating(SELECTION, None);
        let left = 1000 - MAIN_WIDTH + 3;
        let button_at = |x: i32| layout.control_at(Point { x, y: 520 }).map(|(button, _)| button);

        assert_eq!(button_at(left + 1), Some(Button::Tool(Tool::Select)));
        assert_eq!(button_at(left + 30 + 4), None);
        assert_eq!(button_at(left + 30 + 9 + 1), Some(Button::Tool(PEN)));
        assert_eq!(button_at(left + 2 * 30 + 9 + 1), Some(Button::Tool(ARROW)));
        assert_eq!(button_at(left + 8 * 30 + 9 + 4), None);
        assert_eq!(button_at(left + 8 * 30 + 2 * 9), Some(Button::Undo));
        assert_eq!(button_at(left + 10 * 30 + 3 * 9), Some(Button::Record));
        assert_eq!(button_at(left + 11 * 30 + 3 * 9), Some(Button::Scroll));
        assert_eq!(button_at(996), Some(Button::Close));
        assert_eq!(button_at(998), None);
    }

    #[test]
    fn each_tool_offers_only_the_options_that_change_it() {
        let offered = |tool: Tool| option_slots(Subject { tool, is_picked: false }).concat();
        let count = |tool: Tool| offered(tool).len();

        assert_eq!(count(PEN), 8 + 3);
        assert_eq!(count(ARROW), 2 + 8 + 3 + 1);
        assert_eq!(count(PIXELATE), 4 + 3);
        assert_eq!(offered(LENS), [EFFECTS.map(Button::Variant).to_vec(), ZOOMS.to_vec(), GLASSES.to_vec()].concat());
        assert_eq!(offered(SPOTLIGHT), EFFECTS.map(Button::Variant));
    }

    fn as_wide_as_the_widest(subject: Option<Subject>) -> Layout {
        let place = Place { selection: SELECTION, bounds: SCREEN };
        let text = contents(&Floating, Some(Subject { tool: Tool::Text, is_picked: true }));
        let settled = Metrics { least_width: width_of(&text, &METRICS), ..METRICS };

        Floating.layout(&contents(&Floating, subject), &place, &settled)
    }

    #[test]
    fn in_a_bar_wider_than_its_buttons_the_divider_stays_by_the_endings() {
        let distance = |layout: &Layout| area_of(layout, Button::Scroll).left - layout.dividers[0].left;

        assert_eq!(distance(&as_wide_as_the_widest(None)), distance(&floating(SELECTION, None)));
    }

    #[test]
    fn an_arrow_offers_its_second_head_in_hand_and_picked_and_a_line_does_not() {
        let slots = |tool, is_picked| option_slots(Subject { tool, is_picked });
        let two_heads = Button::Extra(Extra::TwoHeads);

        assert_eq!(slots(ARROW, false)[2], [LINES.map(Button::Variant).to_vec(), vec![two_heads]].concat());
        assert_eq!(slots(ARROW, true)[2], [two_heads, Button::Delete]);
        assert!(!slots(Tool::Stroke(Stroke::Line), false)[2].contains(&two_heads));
    }

    #[test]
    fn a_text_offers_its_background_in_hand_and_picked() {
        let slots = |is_picked| option_slots(Subject { tool: Tool::Text, is_picked });

        assert_eq!(slots(false)[2], BACKING_BUTTONS);
        assert_eq!(slots(true)[2], [BACKING_BUTTONS.as_slice(), &[Button::Delete]].concat());
    }

    #[test]
    fn changing_tools_moves_no_color_no_size_and_no_end_of_the_title() {
        let layouts: Vec<Layout> = TOOL_ORDER
            .into_iter()
            .flat_map(|tool| [false, true].map(|is_picked| Subject { tool, is_picked }))
            .map(|subject| as_wide_as_the_widest(Some(subject)))
            .collect();
        let pen = as_wide_as_the_widest(in_hand(PEN));
        let is_fixed = |button: &Button| matches!(button, Button::Color(_) | Button::AnyColor | Button::Size(_));

        for layout in &layouts {
            let mut fixed = layout.buttons.iter().filter(|(button, _)| is_fixed(button));

            assert!(fixed.all(|place| pen.buttons.contains(place)));
            assert_eq!(layout.title.map(|title| title.right), pen.title.map(|title| title.right));
        }
    }

    #[test]
    fn an_area_bar_wider_than_its_buttons_keeps_the_endings_at_its_right_edge() {
        let layout = wide(&Floating);

        assert_eq!(layout.panel.width(), 600);
        assert_eq!(area_of(&layout, Button::Close).right, layout.panel.right - 3);
        assert_eq!(area_of(&layout, Button::Tool(Tool::Select)).left, layout.panel.left + 3);
    }

    fn wide(placement: &dyn Placement) -> Layout {
        let place = Place { selection: SELECTION, bounds: SCREEN };
        let wide = Metrics { least_width: 600, ..METRICS };

        placement.layout(&contents(placement, None), &place, &wide)
    }

    #[test]
    fn a_picked_effect_offers_the_other_effects_it_can_turn_into() {
        let offered = |tool: Tool| option_slots(Subject { tool, is_picked: true }).concat();
        let variants = EFFECTS.map(Button::Variant).to_vec();

        assert_eq!(offered(BLUR), [variants.clone(), SIZES.to_vec(), vec![Button::Delete]].concat());
        assert_eq!(offered(SPOTLIGHT), [variants, vec![Button::Delete]].concat());
    }

    #[test]
    fn dividers_part_the_effects_from_the_zooms_and_the_zooms_from_the_shapes_of_a_lens() {
        for is_picked in [false, true] {
            let layout = floating(SELECTION, Some(Subject { tool: LENS, is_picked }));
            let between = |left: Button, right: Button| {
                let gap = area_of(&layout, left).right..area_of(&layout, right).left;

                let row = area_of(&layout, left);
                let beside = layout.dividers.iter().filter(|divider| divider.top >= row.top);

                beside.filter(|divider| gap.contains(&divider.left)).count()
            };

            assert_eq!(between(Button::Variant(LENS), Button::Zoom(0)), 1);
            assert_eq!(between(Button::Zoom(2), Button::Round(false)), 1);
            assert_eq!(between(Button::Zoom(0), Button::Zoom(2)), 0);
        }
    }

    #[test]
    fn a_picked_drawing_offers_the_bin_and_no_other_kind_of_drawing() {
        let buttons = option_slots(Subject { tool: ARROW, is_picked: true }).concat();

        assert_eq!(buttons.last(), Some(&Button::Delete));
        assert!(!buttons.iter().any(|button| matches!(button, Button::Variant(_))));
    }

    #[test]
    fn the_last_tool_chosen_is_remembered_and_starts_as_the_pen() {
        let choices = LastChoices::default().using(LINE).using(Tool::Badge);

        assert_eq!(LastChoices::default().tool(), PEN);
        assert_eq!(choices.tool(), Tool::Badge);
        assert_eq!(LastChoices::default().with_tool_at(choices.tool_position()).tool(), Tool::Badge);
        assert_eq!(LastChoices::default().with_tool_at(99).tool(), LENS);
    }

    #[test]
    fn each_family_shows_the_variant_last_chosen_from_it() {
        let faces = LastChoices::default().using(LINE).using(PEN).faces();

        assert_eq!(faces.len(), 7);
        assert!(faces.contains(&Button::Tool(LINE)) && !faces.contains(&Button::Tool(ARROW)));
        assert!(faces.contains(&Button::Tool(BOXES[0])));
    }

    #[test]
    fn stored_choices_past_the_last_variant_fall_back_to_it() {
        let choices = LastChoices::from_positions([5, 1, 9]);

        assert_eq!(choices.positions(), [1, 1, 3]);
        assert!([LINE, ELLIPSE, LENS].iter().all(|tool| choices.faces().contains(&Button::Tool(*tool))));
    }

    #[test]
    fn a_tip_sits_centered_under_its_button_and_stays_on_screen() {
        let button = Rect { left: 500, top: 509, right: 530, bottom: 539 };
        let panel = Rect { left: 400, top: 506, right: 1000, bottom: 542 };
        let tip = Size { width: 60, height: 20 };

        let origin = |button: Rect| Floating.tip_origin(Anchor { button, panel }, tip, 6, SCREEN);

        assert_eq!(origin(button), Point { x: 485, y: 548 });
        assert_eq!(origin(Rect { left: 0, right: 30, ..button }).x, 0);
    }

    #[test]
    fn a_tip_goes_above_the_toolbar_when_the_screen_ends_below() {
        let button = Rect { left: 500, top: 1043, right: 530, bottom: 1073 };
        let panel = Rect { left: 400, top: 1040, right: 1000, bottom: 1076 };

        let tip = Size { width: 60, height: 20 };

        assert_eq!(Floating.tip_origin(Anchor { button, panel }, tip, 6, SCREEN).y, 1014);
    }

    #[test]
    fn the_screen_bar_puts_record_before_scroll_and_the_tools_start_with_select_alone() {
        let tools = tool_groups(LastChoices::default());

        assert_eq!(Floating.endings()[0], [Button::Record, Button::Scroll]);
        assert_eq!(tools[0], [Button::Tool(Tool::Select)]);
    }
}
