use super::{
    geometry::{Point, Rect, Size},
    shapes::{PALETTE, Stroke, Tool},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Tool(Tool),
    Color(usize),
    Size(usize),
    Undo,
    Redo,
    Copy,
    Save,
    Pin,
    Close,
}

const TOOLS: [Button; 9] = [
    Button::Tool(Tool::Stroke(Stroke::Pen)),
    Button::Tool(Tool::Stroke(Stroke::Line)),
    Button::Tool(Tool::Stroke(Stroke::Arrow)),
    Button::Tool(Tool::Stroke(Stroke::Rectangle)),
    Button::Tool(Tool::Stroke(Stroke::Ellipse)),
    Button::Tool(Tool::Stroke(Stroke::Marker)),
    Button::Tool(Tool::Stroke(Stroke::Pixelate)),
    Button::Tool(Tool::Text),
    Button::Tool(Tool::Badge),
];

const COLORS: [Button; PALETTE.len()] =
    [Button::Color(0), Button::Color(1), Button::Color(2), Button::Color(3), Button::Color(4), Button::Color(5)];

const SIZES: [Button; 3] = [Button::Size(0), Button::Size(1), Button::Size(2)];
const HISTORY: [Button; 2] = [Button::Undo, Button::Redo];
const ACTIONS: [Button; 4] = [Button::Copy, Button::Save, Button::Pin, Button::Close];
const GROUPS: [&[Button]; 5] = [&TOOLS, &COLORS, &SIZES, &HISTORY, &ACTIONS];

pub struct Metrics {
    pub button: i32,
    pub swatch: i32,
    pub group_gap: i32,
    pub distance: i32,
    pub padding: i32,
}

pub fn layout(selection: Rect, bounds: Rect, metrics: &Metrics) -> Vec<(Button, Rect)> {
    let size = Size {
        width: total_width(metrics) + 2 * metrics.padding,
        height: metrics.button + 2 * metrics.padding,
    };

    let left = (selection.right - size.width).min(bounds.right - size.width).max(bounds.left);
    let mut x = left + metrics.padding;
    let y = top_edge(selection, bounds, size.height, metrics.distance) + metrics.padding;
    let mut placed = Vec::new();

    for group in GROUPS {
        for button in group {
            let width = width_of(*button, metrics);
            placed.push((*button, Rect::sized(Point { x, y }, Size { width, height: metrics.button })));
            x += width;
        }

        x += metrics.group_gap;
    }

    placed
}

fn width_of(button: Button, metrics: &Metrics) -> i32 {
    match button {
        Button::Color(_) | Button::Size(_) => metrics.swatch,
        _ => metrics.button,
    }
}

fn total_width(metrics: &Metrics) -> i32 {
    let buttons: i32 = GROUPS.iter().flat_map(|group| group.iter()).map(|button| width_of(*button, metrics)).sum();

    buttons + metrics.group_gap * (GROUPS.len() as i32 - 1)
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

pub fn button_at(layout: &[(Button, Rect)], at: Point) -> Option<Button> {
    layout.iter().find(|(_, area)| area.contains(at)).map(|(button, _)| *button)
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
        swatch: 20,
        group_gap: 8,
        distance: 6,
        padding: 3,
    };

    const WIDTH: i32 = 15 * 30 + 9 * 20 + 4 * 8 + 2 * 3;

    const SELECTION: Rect = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
    const PEN: Button = Button::Tool(Tool::Stroke(Stroke::Pen));

    #[test]
    fn it_sits_under_the_selection_aligned_to_its_right_edge() {
        let placed = layout(SELECTION, SCREEN, &METRICS);
        let left = 1000 - WIDTH;

        assert_eq!(panel(&placed, 3), Some(Rect { left, top: 506, right: 1000, bottom: 542 }));
        assert_eq!(placed[0], (PEN, Rect { left: left + 3, top: 509, right: left + 33, bottom: 539 }));
    }

    #[test]
    fn it_moves_above_then_inside_when_the_screen_ends() {
        let near_bottom = layout(Rect { bottom: 1070, ..SELECTION }, SCREEN, &METRICS);
        let whole_screen = layout(SCREEN, SCREEN, &METRICS);

        assert_eq!(panel(&near_bottom, 3).map(|area| area.top), Some(58));
        assert_eq!(panel(&whole_screen, 3), Some(Rect { left: 1920 - WIDTH, top: 1038, right: 1920, bottom: 1074 }));
    }

    #[test]
    fn a_narrow_selection_at_the_left_edge_keeps_it_on_screen() {
        let placed = layout(Rect { left: 0, top: 100, right: 50, bottom: 150 }, SCREEN, &METRICS);

        assert_eq!(panel(&placed, 3).map(|area| area.left), Some(0));
    }

    #[test]
    fn clicks_find_their_button_and_gaps_find_none() {
        let placed = layout(SELECTION, SCREEN, &METRICS);
        let left = 1000 - WIDTH + 3;

        assert_eq!(button_at(&placed, Point { x: left + 1, y: 510 }), Some(PEN));
        assert_eq!(button_at(&placed, Point { x: left + 9 * 30 + 4, y: 510 }), None);
        assert_eq!(button_at(&placed, Point { x: left + 9 * 30 + 8 + 25, y: 510 }), Some(Button::Color(1)));
        assert_eq!(button_at(&placed, Point { x: 996, y: 530 }), Some(Button::Close));
        assert_eq!(button_at(&placed, Point { x: 998, y: 530 }), None);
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
