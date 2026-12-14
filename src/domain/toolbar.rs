use super::{
    geometry::{Point, Rect, Size},
    shapes::{PALETTE, Stroke, Tool},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Tool(Tool),
    Color(usize),
    Size(usize),
    Open(Menu),
    Undo,
    Redo,
    Copy,
    CopyText,
    Save,
    Pin,
    Scroll,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Style,
    Lines,
    Boxes,
    Effects,
    Endings,
}

#[derive(Clone, Copy)]
enum Slot {
    Single(Button),
    Split(Menu),
}

const PEN: Button = Button::Tool(Tool::Stroke(Stroke::Pen));
const LINES: [Button; 2] = [Button::Tool(Tool::Stroke(Stroke::Arrow)), Button::Tool(Tool::Stroke(Stroke::Line))];
const BOXES: [Button; 2] = [Button::Tool(Tool::Stroke(Stroke::Rectangle)), Button::Tool(Tool::Stroke(Stroke::Ellipse))];
const EFFECTS: [Button; 2] =
    [Button::Tool(Tool::Stroke(Stroke::Pixelate)), Button::Tool(Tool::Stroke(Stroke::Spotlight))];
const ENDINGS: [Button; 4] = [Button::Copy, Button::Save, Button::Pin, Button::CopyText];

const COLORS: [Button; PALETTE.len()] =
    [Button::Color(0), Button::Color(1), Button::Color(2), Button::Color(3), Button::Color(4), Button::Color(5)];

const SIZES: [Button; 3] = [Button::Size(0), Button::Size(1), Button::Size(2)];
const STYLE_OPTIONS: [&[Button]; 2] = [&COLORS, &SIZES];
const LINE_OPTIONS: [&[Button]; 1] = [&LINES];
const BOX_OPTIONS: [&[Button]; 1] = [&BOXES];
const EFFECT_OPTIONS: [&[Button]; 1] = [&EFFECTS];
const ENDING_OPTIONS: [&[Button]; 1] = [&ENDINGS];
const GROUPED: [Menu; 4] = [Menu::Lines, Menu::Boxes, Menu::Effects, Menu::Endings];

const TOOLS: [Slot; 7] = [
    Slot::Single(PEN),
    Slot::Split(Menu::Lines),
    Slot::Split(Menu::Boxes),
    Slot::Split(Menu::Effects),
    Slot::Single(Button::Tool(Tool::Stroke(Stroke::Marker))),
    Slot::Single(Button::Tool(Tool::Text)),
    Slot::Single(Button::Tool(Tool::Badge)),
];

const STYLE: [Slot; 1] = [Slot::Single(Button::Open(Menu::Style))];
const HISTORY: [Slot; 2] = [Slot::Single(Button::Undo), Slot::Single(Button::Redo)];
const ACTIONS: [Slot; 3] = [Slot::Single(Button::Scroll), Slot::Split(Menu::Endings), Slot::Single(Button::Close)];
const GROUPS: [&[Slot]; 4] = [&TOOLS, &STYLE, &HISTORY, &ACTIONS];

pub struct Metrics {
    pub button: i32,
    pub opener: i32,
    pub swatch: i32,
    pub group_gap: i32,
    pub distance: i32,
    pub padding: i32,
}

pub struct MenuSpot {
    pub anchor: Rect,
    pub toolbar: Rect,
    pub selection: Rect,
    pub bounds: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LastChoices {
    positions: [usize; 4],
}

impl Menu {
    pub fn has_labels(self) -> bool {
        self != Menu::Style
    }

    pub fn is_split(self) -> bool {
        GROUPED.contains(&self)
    }

    pub fn stays_open_after(self, choice: Button) -> bool {
        self == Menu::Style && self.options().any(|option| option == choice)
    }

    pub fn options(self) -> impl Iterator<Item = Button> {
        self.groups().iter().flat_map(|group| group.iter().copied())
    }

    fn groups(self) -> &'static [&'static [Button]] {
        match self {
            Menu::Style => &STYLE_OPTIONS,
            Menu::Lines => &LINE_OPTIONS,
            Menu::Boxes => &BOX_OPTIONS,
            Menu::Effects => &EFFECT_OPTIONS,
            Menu::Endings => &ENDING_OPTIONS,
        }
    }
}

impl LastChoices {
    pub fn from_positions(positions: [usize; 4]) -> LastChoices {
        let last = |group: usize| GROUPED[group].options().count() - 1;

        LastChoices {
            positions: std::array::from_fn(|group| positions[group].min(last(group))),
        }
    }

    pub fn positions(self) -> [usize; 4] {
        self.positions
    }

    pub fn face(self, menu: Menu) -> Option<Button> {
        let group = GROUPED.iter().position(|grouped| *grouped == menu)?;

        menu.options().nth(self.positions[group])
    }

    pub fn showing(self, button: Button) -> LastChoices {
        let positions = std::array::from_fn(|group| {
            let chosen = GROUPED[group].options().position(|option| option == button);

            chosen.unwrap_or(self.positions[group])
        });

        LastChoices { positions }
    }
}

pub fn layout(selection: Rect, bounds: Rect, metrics: &Metrics, choices: LastChoices) -> Vec<(Button, Rect)> {
    let groups = GROUPS.map(|group| shown(group, choices));

    let size = Size {
        width: row_width(&groups, metrics) + 2 * metrics.padding,
        height: metrics.button + 2 * metrics.padding,
    };

    let left = (selection.right - size.width).min(bounds.right - size.width).max(bounds.left);
    let top = top_edge(selection, bounds, size.height, metrics.distance);

    row(&groups, Point { x: left + metrics.padding, y: top + metrics.padding }, metrics)
}

pub fn menu_layout(menu: Menu, spot: &MenuSpot, metrics: &Metrics, label_width: i32) -> Vec<(Button, Rect)> {
    let groups: Vec<Vec<Button>> = menu.groups().iter().map(|group| group.to_vec()).collect();
    let content = menu_size(menu, &groups, metrics, label_width);

    let panel = Size {
        width: content.width + 2 * metrics.padding,
        height: content.height + 2 * metrics.padding,
    };

    let corner = menu_corner(spot, panel, metrics.distance);
    let origin = Point { x: corner.x + metrics.padding, y: corner.y + metrics.padding };

    if menu.has_labels() {
        return column(menu, origin, Size { width: label_width, height: metrics.button });
    }

    row(&groups, origin, metrics)
}

fn menu_size(menu: Menu, groups: &[Vec<Button>], metrics: &Metrics, label_width: i32) -> Size {
    if menu.has_labels() {
        return Size {
            width: label_width,
            height: metrics.button * menu.options().count() as i32,
        };
    }

    Size { width: row_width(groups, metrics), height: metrics.button }
}

fn menu_corner(spot: &MenuSpot, size: Size, gap: i32) -> Point {
    let below = spot.toolbar.bottom + gap;
    let above = spot.toolbar.top - gap - size.height;
    let is_toolbar_below = spot.toolbar.top >= spot.selection.bottom;
    let fits_below = below + size.height <= spot.bounds.bottom;

    let y = match (is_toolbar_below && fits_below, above >= spot.bounds.top) {
        (true, _) => below,
        (false, true) => above,
        (false, false) => below,
    };

    Point {
        x: spot.anchor.left.min(spot.bounds.right - size.width).max(spot.bounds.left),
        y,
    }
}

fn shown(slots: &[Slot], choices: LastChoices) -> Vec<Button> {
    slots.iter().flat_map(|slot| buttons_of(*slot, choices)).collect()
}

fn buttons_of(slot: Slot, choices: LastChoices) -> Vec<Button> {
    match slot {
        Slot::Single(button) => vec![button],
        Slot::Split(menu) => choices.face(menu).into_iter().chain([Button::Open(menu)]).collect(),
    }
}

fn row(groups: &[Vec<Button>], origin: Point, metrics: &Metrics) -> Vec<(Button, Rect)> {
    let mut x = origin.x;
    let mut placed = Vec::new();

    for group in groups {
        for button in group {
            let width = width_of(*button, metrics);
            placed.push((*button, Rect::sized(Point { x, y: origin.y }, Size { width, height: metrics.button })));
            x += width;
        }

        x += metrics.group_gap;
    }

    placed
}

fn column(menu: Menu, origin: Point, cell: Size) -> Vec<(Button, Rect)> {
    let top = |index: i32| origin.y + index * cell.height;

    menu.options()
        .zip(0..)
        .map(|(button, index)| (button, Rect::sized(Point { x: origin.x, y: top(index) }, cell)))
        .collect()
}

fn width_of(button: Button, metrics: &Metrics) -> i32 {
    match button {
        Button::Color(_) | Button::Size(_) => metrics.swatch,
        Button::Open(Menu::Style) => metrics.button,
        Button::Open(_) => metrics.opener,
        _ => metrics.button,
    }
}

fn row_width(groups: &[Vec<Button>], metrics: &Metrics) -> i32 {
    let buttons: i32 = groups.iter().flatten().map(|button| width_of(*button, metrics)).sum();

    buttons + metrics.group_gap * (groups.len() as i32 - 1)
}

fn top_edge(selection: Rect, bounds: Rect, height: i32, distance: i32) -> i32 {
    let below = selection.bottom + distance;
    let above = selection.top - distance - height;

    match (below + height <= bounds.bottom, above >= bounds.top) {
        (true, _) => below,
        (false, true) => above,
        (false, false) => selection.bottom - distance - height,
    }
}

pub fn control_at(layout: &[(Button, Rect)], at: Point) -> Option<(Button, Rect)> {
    layout.iter().find(|(_, area)| area.contains(at)).copied()
}

pub fn piece_around(layout: &[(Button, Rect)], area: Rect) -> Rect {
    layout
        .windows(2)
        .filter(|pair| matches!(pair[1].0, Button::Open(menu) if menu.is_split()))
        .map(|pair| pair[0].1.union(pair[1].1))
        .find(|piece| piece.contains(area.origin()))
        .unwrap_or(area)
}

pub fn area_of(layout: &[(Button, Rect)], wanted: Button) -> Option<Rect> {
    layout.iter().find(|(button, _)| *button == wanted).map(|(_, area)| *area)
}

pub fn tip_origin(button: Rect, panel: Rect, tip: Size, gap: i32, bounds: Rect) -> Point {
    let below = panel.bottom + gap;
    let y = if below + tip.height <= bounds.bottom { below } else { panel.top - gap - tip.height };
    let centered = button.left + (button.width() - tip.width) / 2;
    let x = centered.min(bounds.right - tip.width).max(bounds.left);

    Point { x, y }
}

pub fn panel(layout: &[(Button, Rect)], padding: i32) -> Option<Rect> {
    let buttons = layout.iter().map(|(_, area)| *area).reduce(Rect::union)?;

    Some(buttons.inflated(padding))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    const METRICS: Metrics = Metrics {
        button: 30,
        opener: 14,
        swatch: 20,
        group_gap: 8,
        distance: 6,
        padding: 3,
    };

    const WIDTH: i32 = 13 * 30 + 4 * 14 + 3 * 8 + 2 * 3;
    const TOOLS_WIDTH: i32 = 7 * 30 + 3 * 14;
    const SELECTION: Rect = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
    const ARROW: Button = Button::Tool(Tool::Stroke(Stroke::Arrow));
    const LINE: Button = Button::Tool(Tool::Stroke(Stroke::Line));
    const ELLIPSE: Button = Button::Tool(Tool::Stroke(Stroke::Ellipse));

    #[test]
    fn only_the_style_menu_stays_open_after_one_of_its_choices() {
        assert!(Menu::Style.stays_open_after(Button::Color(0)));
        assert!(Menu::Style.stays_open_after(Button::Size(2)));
        assert!(!Menu::Style.stays_open_after(Button::Undo));
        assert!(!Menu::Lines.stays_open_after(LINES[0]));
    }

    fn button_at(layout: &[(Button, Rect)], at: Point) -> Option<Button> {
        control_at(layout, at).map(|(button, _)| button)
    }

    fn placed(selection: Rect) -> Vec<(Button, Rect)> {
        layout(selection, SCREEN, &METRICS, LastChoices::default())
    }

    fn spot(selection: Rect, choices: LastChoices, menu: Menu) -> MenuSpot {
        let toolbar = layout(selection, SCREEN, &METRICS, choices);

        MenuSpot {
            anchor: area_of(&toolbar, Button::Open(menu)).unwrap(),
            toolbar: panel(&toolbar, 3).unwrap(),
            selection,
            bounds: SCREEN,
        }
    }

    #[test]
    fn it_sits_under_the_selection_aligned_to_its_right_edge() {
        let placed = placed(SELECTION);
        let left = 1000 - WIDTH;

        assert_eq!(WIDTH, 476);
        assert_eq!(panel(&placed, 3), Some(Rect { left, top: 506, right: 1000, bottom: 542 }));
        assert_eq!(placed[0], (PEN, Rect { left: left + 3, top: 509, right: left + 33, bottom: 539 }));
    }

    #[test]
    fn it_moves_above_then_inside_when_the_screen_ends() {
        let near_bottom = placed(Rect { bottom: 1070, ..SELECTION });
        let whole_screen = placed(SCREEN);

        assert_eq!(panel(&near_bottom, 3).map(|area| area.top), Some(58));
        assert_eq!(panel(&whole_screen, 3), Some(Rect { left: 1920 - WIDTH, top: 1038, right: 1920, bottom: 1074 }));
    }

    #[test]
    fn a_narrow_selection_at_the_left_edge_keeps_it_on_screen() {
        let placed = placed(Rect { left: 0, top: 100, right: 50, bottom: 150 });

        assert_eq!(panel(&placed, 3).map(|area| area.left), Some(0));
    }

    #[test]
    fn clicks_find_their_button_and_gaps_find_none() {
        let placed = placed(SELECTION);
        let left = 1000 - WIDTH + 3;

        assert_eq!(button_at(&placed, Point { x: left + 1, y: 510 }), Some(PEN));
        assert_eq!(button_at(&placed, Point { x: left + 31, y: 510 }), Some(ARROW));
        assert_eq!(button_at(&placed, Point { x: left + 61, y: 510 }), Some(Button::Open(Menu::Lines)));
        assert_eq!(button_at(&placed, Point { x: left + TOOLS_WIDTH + 4, y: 510 }), None);
        assert_eq!(button_at(&placed, Point { x: left + TOOLS_WIDTH + 9, y: 510 }), Some(Button::Open(Menu::Style)));
        assert_eq!(button_at(&placed, Point { x: 996, y: 530 }), Some(Button::Close));
        assert_eq!(button_at(&placed, Point { x: 998, y: 530 }), None);
    }

    #[test]
    fn each_split_button_shows_the_last_option_chosen_from_it() {
        let choices = LastChoices::default().showing(LINE).showing(Button::Save).showing(PEN);
        let buttons: Vec<Button> =
            layout(SELECTION, SCREEN, &METRICS, choices).into_iter().map(|(button, _)| button).collect();

        assert!(buttons.contains(&LINE) && !buttons.contains(&ARROW));
        assert!(buttons.contains(&Button::Save) && !buttons.contains(&Button::Copy));
        assert_eq!(choices.face(Menu::Boxes), Some(Button::Tool(Tool::Stroke(Stroke::Rectangle))));
        assert_eq!(choices.face(Menu::Style), None);
    }

    #[test]
    fn stored_choices_past_the_last_option_fall_back_to_it() {
        let choices = LastChoices::from_positions([5, 1, 9, 9]);

        assert_eq!(choices.face(Menu::Lines), Some(LINE));
        assert_eq!(choices.face(Menu::Boxes), Some(ELLIPSE));
        assert_eq!(choices.face(Menu::Effects), Some(Button::Tool(Tool::Stroke(Stroke::Spotlight))));
        assert_eq!(choices.face(Menu::Endings), Some(Button::CopyText));
        assert_eq!(choices.positions(), [1, 1, 1, 3]);
    }

    #[test]
    fn the_style_menu_opens_under_the_toolbar_as_one_row_of_colors_then_sizes() {
        let spot = spot(SELECTION, LastChoices::default(), Menu::Style);
        let menu = menu_layout(Menu::Style, &spot, &METRICS, 0);
        let row = Rect::sized(Point { x: spot.anchor.left + 3, y: 551 }, Size { width: 20, height: 30 });

        assert_eq!(menu.len(), 9);
        assert_eq!(menu[0], (Button::Color(0), row));
        assert_eq!(menu[6].1.left, row.left + 6 * 20 + 8);
        assert_eq!(panel(&menu, 3).map(|area| area.top), Some(spot.toolbar.bottom + 6));
    }

    #[test]
    fn a_menu_opens_above_a_toolbar_that_sits_above_the_selection() {
        let selection = Rect { top: 300, bottom: 1070, ..SELECTION };
        let spot = spot(selection, LastChoices::default(), Menu::Endings);
        let menu = menu_layout(Menu::Endings, &spot, &METRICS, 120);
        let menu_panel = panel(&menu, 3).unwrap();

        assert_eq!(menu.iter().map(|(button, _)| *button).collect::<Vec<_>>(), ENDINGS);
        assert_eq!(menu_panel.bottom, spot.toolbar.top - 6);
        assert_eq!(menu_panel.size(), Size { width: 126, height: 126 });
    }

    #[test]
    fn a_menu_near_the_right_edge_stays_on_screen() {
        let spot = spot(SCREEN, LastChoices::default(), Menu::Endings);
        let menu = menu_layout(Menu::Endings, &spot, &METRICS, 120);

        assert_eq!(panel(&menu, 3).map(|area| area.right), Some(1920));
    }

    #[test]
    fn a_tip_sits_centered_under_its_button_and_stays_on_screen() {
        let button = Rect { left: 500, top: 509, right: 530, bottom: 539 };
        let panel = Rect { left: 400, top: 506, right: 1000, bottom: 542 };
        let tip = Size { width: 60, height: 20 };

        assert_eq!(tip_origin(button, panel, tip, 6, SCREEN), Point { x: 485, y: 548 });
        assert_eq!(tip_origin(Rect { left: 0, right: 30, ..button }, panel, tip, 6, SCREEN).x, 0);
    }

    #[test]
    fn a_tip_goes_above_the_toolbar_when_the_screen_ends_below() {
        let button = Rect { left: 500, top: 1043, right: 530, bottom: 1073 };
        let panel = Rect { left: 400, top: 1040, right: 1000, bottom: 1076 };

        assert_eq!(tip_origin(button, panel, Size { width: 60, height: 20 }, 6, SCREEN).y, 1014);
    }
}
