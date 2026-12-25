use super::{
    geometry::{Point, Rect, Scale, Size},
    shapes::Tool,
    toolbar::{Anchor, BarLook, Button, Contents, EFFECTS, Layout, Metrics, Options, Place, Placement, WORD_HEIGHT},
};

const WIDTH: i32 = 56;
const END: i32 = 8;
const BEFORE_THE_DIVIDER: i32 = 9;
const AFTER_THE_DIVIDER: i32 = 5;
const BETWEEN_PARTS: i32 = 4;
const AROUND_A_DIVIDER: i32 = 6;
const DIVIDER: Grid = Grid { columns: 1, cell: Size { width: 26, height: 1 }, gap: 0 };
const ABOUT_DATA: Grid = Grid { columns: 1, cell: Size { width: 56, height: 40 }, gap: 0 };
const COLORS: Grid = Grid { columns: 2, cell: Size { width: 24, height: 24 }, gap: 0 };
const CHOICES: Grid = Grid { columns: 2, cell: Size { width: 26, height: 28 }, gap: 0 };
const TOOL_COUNT: usize = 8;
const PICTURE_TOOLS: [Button; 3] = [Button::Backdrop, Button::Join, Button::Tool(Tool::Strip)];
const SIZES_IN_A_ROW: Grid = Grid { columns: 3, cell: Size { width: 18, height: 24 }, gap: 0 };
const HISTORY_IN_A_ROW: Grid = Grid { columns: 2, cell: Size { width: 26, height: 28 }, gap: 0 };
const COLOR_COUNT: usize = 8;
const SIZE_COUNT: usize = 3;
const SEAMS: Grid = Grid { columns: 1, cell: Size { width: 32, height: 28 }, gap: 0 };
const MOST_CHOICES: usize = 4;
const HISTORY_COUNT: usize = 2;
const NOTICE_LIFT: i32 = 3;
const ABOUT_DATA_HEIGHT: i32 = 10;
const GOING_ON: char = '…';

const BEFORE_THE_PICTURE: i32 = BEFORE_THE_DIVIDER + DIVIDER.cell.height + AFTER_THE_DIVIDER;
const STACKS: [Stack; 2] = [ROOMY, SNUG];

const ROOMY: Stack = Stack {
    tools: Grid { columns: 1, cell: Size { width: 36, height: 36 }, gap: 0 },
    before_the_picture: BEFORE_THE_PICTURE,
    sizes: Grid { columns: 1, cell: Size { width: 24, height: 24 }, gap: 0 },
    history: Grid { columns: 1, cell: Size { width: 34, height: 34 }, gap: 0 },
};

const SNUG: Stack = Stack {
    tools: Grid { columns: 1, cell: Size { width: 32, height: 32 }, gap: 0 },
    sizes: SIZES_IN_A_ROW,
    history: HISTORY_IN_A_ROW,
    ..ROOMY
};

const COMPACT: Stack = Stack {
    tools: Grid { columns: 2, cell: Size { width: 26, height: 28 }, gap: 0 },
    before_the_picture: 0,
    sizes: SIZES_IN_A_ROW,
    history: HISTORY_IN_A_ROW,
};

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    cell: Size,
    gap: i32,
}

type OptionPart = (Vec<Button>, Grid, Point);

#[derive(Clone, Copy)]
struct Stack {
    tools: Grid,
    before_the_picture: i32,
    sizes: Grid,
    history: Grid,
}

pub struct Spine {
    scale: Scale,
}

pub fn spine_width(scale: Scale) -> i32 {
    scale.px(WIDTH)
}

pub fn snug_height(scale: Scale) -> i32 {
    scale.px(SNUG.height())
}

pub fn compact_height(scale: Scale) -> i32 {
    scale.px(COMPACT.height())
}

fn divider_room() -> i32 {
    2 * AROUND_A_DIVIDER + DIVIDER.cell.height
}

fn in_a_column(groups: &[Vec<Button>]) -> [Vec<Button>; 3] {
    let Some((history, tools)) = groups.split_last() else {
        return Default::default();
    };

    [tools.concat(), PICTURE_TOOLS.to_vec(), history.clone()]
}

fn has_buttons(parts: Option<&[OptionPart]>) -> bool {
    parts.is_some_and(|parts| parts.iter().any(|(buttons, ..)| !buttons.is_empty()))
}

impl Grid {
    fn height(self, count: usize) -> i32 {
        let rows = count.div_ceil(self.columns) as i32;

        rows * (self.cell.height + self.gap) - self.gap
    }

    fn places(self, count: usize) -> impl Iterator<Item = Rect> {
        let columns = self.columns.min(count).max(1);
        let width = columns as i32 * self.cell.width;
        let left = (WIDTH - width) / 2;

        (0..count).map(move |index| {
            let (row, column) = ((index / columns) as i32, (index % columns) as i32);

            let corner = Point {
                x: left + column * self.cell.width,
                y: row * (self.cell.height + self.gap),
            };

            Rect::sized(corner, self.cell)
        })
    }
}

impl Stack {
    fn picture_tools(self) -> i32 {
        END + self.tools.height(TOOL_COUNT) + self.before_the_picture
    }

    fn picture_divider(self) -> Option<i32> {
        (self.before_the_picture > 0).then(|| END + self.tools.height(TOOL_COUNT) + BEFORE_THE_DIVIDER)
    }

    fn divider(self) -> i32 {
        self.picture_tools() + self.tools.height(PICTURE_TOOLS.len()) + BEFORE_THE_DIVIDER
    }

    fn colors(self) -> i32 {
        self.divider() + DIVIDER.cell.height + AFTER_THE_DIVIDER
    }

    fn about_data(self) -> i32 {
        self.colors() + CHOICES.height(EFFECTS.len())
    }

    fn sizes(self) -> i32 {
        self.colors() + COLORS.height(COLOR_COUNT) + divider_room()
    }

    fn choices(self) -> i32 {
        self.sizes() + self.sizes.height(SIZE_COUNT) + divider_room()
    }

    fn divider_tops(self) -> [i32; 3] {
        let above = |part: i32| part - AROUND_A_DIVIDER - DIVIDER.cell.height;

        [self.divider(), above(self.sizes()), above(self.choices())]
    }

    fn height(self) -> i32 {
        self.choices() + CHOICES.height(MOST_CHOICES) + BETWEEN_PARTS + self.history_height()
    }

    fn history_height(self) -> i32 {
        self.history.height(HISTORY_COUNT) + END
    }
}

impl Spine {
    pub fn new(scale: Scale) -> Spine {
        Spine { scale }
    }

    fn panel(&self, bounds: Rect) -> Rect {
        Rect {
            left: bounds.left - spine_width(self.scale),
            right: bounds.left,
            ..bounds
        }
    }

    fn stack_in(&self, panel: Rect) -> Stack {
        let fits = |stack: &Stack| panel.height() >= self.scale.px(stack.height());

        STACKS.into_iter().find(fits).unwrap_or(COMPACT)
    }

    fn placed(&self, buttons: &[Button], grid: Grid, corner: Point) -> Vec<(Button, Rect)> {
        let places = grid.places(buttons.len()).map(|place| self.scaled(place).translated(corner));

        buttons.iter().copied().zip(places).collect()
    }

    fn down(&self, panel: Rect, top: i32) -> Point {
        Point { x: panel.left, y: panel.top + self.scale.px(top) }
    }

    fn fixed_parts(&self, stack: Stack, panel: Rect) -> [(Grid, Point); 3] {
        let history = Point {
            x: panel.left,
            y: panel.bottom - self.scale.px(stack.history_height()),
        };

        [
            (stack.tools, self.down(panel, END)),
            (stack.tools, self.down(panel, stack.picture_tools())),
            (stack.history, history),
        ]
    }

    fn option_parts(&self, options: &Options, stack: Stack, panel: Rect) -> Vec<OptionPart> {
        let offered = options.slots.concat();
        let is_a_color = |one: &Button| matches!(one, Button::Color(_) | Button::AnyColor);
        let is_an_effect = |one: &Button| matches!(one, Button::Variant(tool) if EFFECTS.contains(tool));
        let is_a_size = |one: &Button| matches!(one, Button::Size(_) | Button::Zoom(_));
        let (colors, others): (Vec<_>, Vec<_>) = offered.into_iter().partition(is_a_color);
        let (effects, others): (Vec<_>, Vec<_>) = others.into_iter().partition(is_an_effect);
        let (sizes, others): (Vec<_>, Vec<_>) = others.into_iter().partition(is_a_size);
        let is_a_seam = |one: &Button| matches!(one, Button::Seam(_) | Button::DefaultSeam);
        let (seams, choices): (Vec<_>, Vec<_>) = others.into_iter().partition(is_a_seam);
        let about_data = options.at_the_end.button().into_iter().collect();
        let down = |top: i32| self.down(panel, top);

        vec![
            (colors, COLORS, down(stack.colors())),
            (effects, CHOICES, down(stack.colors())),
            (about_data, ABOUT_DATA, down(stack.about_data())),
            (seams, SEAMS, down(stack.colors())),
            (sizes, stack.sizes, down(stack.sizes())),
            (choices, CHOICES, down(stack.choices())),
        ]
    }

    fn dividers(&self, parts: &[OptionPart], stack: Stack, panel: Rect) -> Vec<Rect> {
        let shown = [
            !parts.is_empty(),
            has_buttons(parts.get(0..4)) && has_buttons(parts.get(4..5)),
            has_buttons(parts.get(0..5)) && has_buttons(parts.get(5..6)),
        ];

        let tops = shown.into_iter().zip(stack.divider_tops()).filter(|(is_shown, _)| *is_shown).map(|(_, top)| top);

        stack
            .picture_divider()
            .into_iter()
            .chain(tops)
            .flat_map(|top| DIVIDER.places(1).map(move |place| self.scaled(place).translated(self.down(panel, top))))
            .collect()
    }

    fn scaled(&self, place: Rect) -> Rect {
        let corner = Point { x: self.scale.px(place.left), y: self.scale.px(place.top) };

        let size = Size {
            width: self.scale.px(place.width()),
            height: self.scale.px(place.height()),
        };

        Rect::sized(corner, size)
    }
}

impl Placement for Spine {
    fn endings(&self) -> &'static [&'static [Button]] {
        &[]
    }

    fn look(&self) -> BarLook {
        BarLook::Column
    }

    fn layout(&self, contents: &Contents, place: &Place, _metrics: &Metrics) -> Layout {
        let panel = self.panel(place.bounds);
        let stack = self.stack_in(panel);
        let options = contents.options.as_ref();
        let columns = in_a_column(&contents.tools);
        let groups = columns.iter().zip(self.fixed_parts(stack, panel));
        let fixed = groups.flat_map(|(buttons, (grid, corner))| self.placed(buttons, grid, corner));
        let parts = options.map(|options| self.option_parts(options, stack, panel)).unwrap_or_default();
        let chosen = parts.iter().flat_map(|(buttons, grid, corner)| self.placed(buttons, *grid, *corner));

        Layout {
            panel,
            title: None,
            buttons: fixed.chain(chosen).collect(),
            dividers: self.dividers(&parts, stack, panel),
        }
    }

    fn reach(&self, _contents: &Contents, place: &Place, _metrics: &Metrics) -> Rect {
        self.panel(place.bounds)
    }

    fn tip_origin(&self, anchor: Anchor, tip: Size, gap: i32, bounds: Rect) -> Point {
        let centered = anchor.button.center().y - tip.height / 2;

        Point {
            x: anchor.panel.right + gap,
            y: centered.min(bounds.bottom - tip.height).max(bounds.top),
        }
    }

    fn notice_origin(&self, _beside: Rect, notice: Size, gap: i32, bounds: Rect) -> Point {
        Point {
            x: bounds.left + (bounds.width() - notice.width) / 2,
            y: (bounds.bottom - NOTICE_LIFT * gap - notice.height).max(bounds.top),
        }
    }

    fn phrased(&self, button: Button, words: String) -> Option<String> {
        match button {
            Button::FindData | Button::HideData => Some(words.trim_end_matches(GOING_ON).replacen(' ', "\n", 1)),
            Button::Zoom(_) => Some(words),
            _ => None,
        }
    }

    fn word_height(&self, button: Button) -> i32 {
        match button {
            Button::FindData | Button::HideData => ABOUT_DATA_HEIGHT,
            _ => WORD_HEIGHT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        assembly::Seam,
        drawing_sizes::LENS,
        shapes::Stroke,
        styles::TOOL_ORDER,
        toolbar::{LastChoices, Options, OptionsEnd, Subject, option_slots, tests::METRICS, tool_groups},
    };

    const STAGE: Rect = Rect { left: 56, top: 36, right: 900, bottom: 740 };
    const TALL: i32 = 820;
    const PEN: Tool = Tool::Stroke(Stroke::Pen);
    const PIXELATE: Tool = Tool::Stroke(Stroke::Pixelate);

    fn contents(subject: Option<Subject>, at_the_end: OptionsEnd) -> Contents {
        Contents {
            tools: tool_groups(LastChoices::default()),
            endings: Vec::new(),
            options: subject.map(|subject| Options { at_the_end, end_width: 0, slots: option_slots(subject) }),
        }
    }

    fn spine_at(scale: Scale, bounds: Rect, contents: &Contents) -> Layout {
        Spine::new(scale).layout(contents, &Place { selection: bounds, bounds }, &METRICS)
    }

    fn spine(bottom: i32, subject: Option<Subject>) -> Layout {
        spine_at(Scale::from_dpi(96), Rect { bottom, ..STAGE }, &contents(subject, OptionsEnd::Title))
    }

    fn in_hand(tool: Tool) -> Option<Subject> {
        Some(Subject { tool, is_picked: false })
    }

    fn area_of(layout: &Layout, wanted: Button) -> Rect {
        layout.buttons.iter().find(|(button, _)| *button == wanted).map(|(_, area)| *area).unwrap()
    }

    #[test]
    fn it_stands_at_the_left_of_the_room_with_the_tools_at_the_top_and_undo_at_the_bottom() {
        let layout = spine(TALL, in_hand(PEN));

        assert_eq!(layout.panel, Rect { left: 0, top: 36, right: 56, bottom: TALL });
        assert_eq!(area_of(&layout, Button::Tool(Tool::Select)), Rect { left: 10, top: 44, right: 46, bottom: 80 });
        assert_eq!(area_of(&layout, Button::Tool(PEN)), Rect { left: 10, top: 80, right: 46, bottom: 116 });
        assert_eq!(layout.dividers.iter().map(|divider| divider.top).collect::<Vec<_>>(), [341, 464, 572]);
        assert_eq!(area_of(&layout, Button::Backdrop), Rect { left: 10, top: 347, right: 46, bottom: 383 });
        assert_eq!(area_of(&layout, Button::Color(0)).center(), Point { x: 16, y: 482 });
        assert_eq!(area_of(&layout, Button::Color(1)).center(), Point { x: 40, y: 482 });
        assert_eq!(area_of(&layout, Button::Size(0)).center(), Point { x: 28, y: 591 });
        assert_eq!(area_of(&layout, Button::Redo), Rect { left: 11, top: 778, right: 45, bottom: 812 });
        assert_eq!(layout.title, None);
    }

    #[test]
    fn a_line_parts_the_colors_from_the_sizes_and_the_sizes_from_the_other_choices() {
        let rectangle = spine(TALL, in_hand(Tool::Stroke(Stroke::Rectangle)));
        let pen = spine(TALL, in_hand(PEN));
        let tops: Vec<i32> = rectangle.dividers.iter().map(|divider| divider.top).collect();
        let last_color = area_of(&rectangle, Button::Color(6));
        let first_size = area_of(&rectangle, Button::Size(0));
        let last_size = area_of(&rectangle, Button::Size(2));

        assert_eq!(tops.len(), 4);
        assert!(last_color.bottom < tops[2] && tops[2] < first_size.top);
        assert!(last_size.bottom < tops[3] && rectangle.buttons.iter().any(|(_, area)| area.top > tops[3]));
        assert_eq!(pen.dividers, rectangle.dividers[..3]);
    }

    #[test]
    fn the_effects_stand_where_the_colors_go_and_a_lens_has_its_zooms_and_shapes_after_them() {
        let [pixelate, lens] = [PIXELATE, LENS].map(|tool| spine(TALL, in_hand(tool)));
        let rectangle = spine(TALL, in_hand(Tool::Stroke(Stroke::Rectangle)));
        let top = |button: Button| area_of(&lens, button).top;

        assert_eq!(pixelate.dividers, rectangle.dividers[..3]);
        assert_eq!(lens.dividers, rectangle.dividers);
        assert_eq!(top(Button::Variant(PIXELATE)), area_of(&rectangle, Button::Color(0)).top);
        assert_eq!(top(Button::Zoom(0)), area_of(&rectangle, Button::Size(0)).top);
        assert!(top(Button::Zoom(2)) < lens.dividers[3].top && lens.dividers[3].top < top(Button::Round(false)));
    }

    #[test]
    fn no_tool_in_hand_leaves_only_the_tools_and_the_history() {
        let layout = spine(TALL, None);

        assert_eq!(layout.buttons.len(), 11 + 2);
        assert_eq!(layout.dividers.len(), 1);
    }

    #[test]
    fn every_button_has_its_own_place_inside_the_spine_however_short_the_window_is() {
        for dpi in [96, 120, 144, 168, 192] {
            let scale = Scale::from_dpi(dpi);
            let heights = [434, 440, snug_height(scale) * 96 / dpi, 740, 900];
            let subjects = TOOL_ORDER
                .into_iter()
                .chain([Tool::Strip])
                .flat_map(|tool| [false, true].map(|is_picked| (tool, is_picked)));

            for ((tool, is_picked), height) in subjects.flat_map(|subject| heights.map(|height| (subject, height))) {
                let bounds = Rect {
                    left: scale.px(56),
                    top: 0,
                    right: 2000,
                    bottom: scale.px(height),
                };
                let layout = spine_at(scale, bounds, &contents(Some(Subject { tool, is_picked }), OptionsEnd::Title));
                let areas: Vec<Rect> = layout.buttons.iter().map(|(_, area)| *area).collect();
                let meets =
                    |index: usize| areas[index + 1..].iter().any(|other| other.intersection(areas[index]).is_some());

                assert!(areas.iter().all(|area| area.intersection(layout.panel) == Some(*area)), "{dpi} {height}");
                assert!(!(0..areas.len()).any(meets), "{dpi} {height} {tool:?}");
            }
        }
    }

    #[test]
    fn a_window_too_short_for_the_whole_column_first_loses_the_space_between_the_tools() {
        let columns = |bottom: i32| {
            let layout = spine(bottom, in_hand(Tool::Stroke(Stroke::Rectangle)));
            let left_of = |button: Button| area_of(&layout, button).left;

            (left_of(Button::Tool(Tool::Select)) == left_of(Button::Tool(PEN)), layout.dividers.len())
        };

        assert_eq!(
            [36 + 764, 36 + 763, 36 + 632, 36 + 631].map(columns),
            [(true, 4), (true, 4), (true, 4), (false, 3)]
        );
    }

    #[test]
    fn the_marks_of_a_seam_stand_one_under_another_where_the_colors_go() {
        let layout = spine(TALL, in_hand(Tool::Strip));
        let seams = [Seam::Bare, Seam::Torn, Seam::Dashed].map(|seam| area_of(&layout, Button::Seam(seam)));

        assert_eq!(seams.map(|seam| seam.top), [470, 498, 526]);
        assert_eq!(area_of(&layout, Button::DefaultSeam).top, 554);
        assert!(seams.iter().all(|seam| seam.center().x == 28));
        assert_eq!(layout.dividers.len(), 2);
    }

    #[test]
    fn changing_tools_moves_no_color_and_no_size() {
        let pen = spine(TALL, in_hand(PEN));
        let is_fixed = |button: &Button| matches!(button, Button::Color(_) | Button::AnyColor | Button::Size(_));

        for tool in TOOL_ORDER {
            let layout = spine(TALL, in_hand(tool));

            assert!(layout.buttons.iter().filter(|(one, _)| is_fixed(one)).all(|place| pen.buttons.contains(place)));
        }
    }

    #[test]
    fn finding_and_hiding_the_data_stand_under_the_effects_in_two_lines() {
        let spine = Spine::new(Scale::from_dpi(96));
        let room = Rect { bottom: TALL, ..STAGE };
        let layout =
            spine_at(Scale::from_dpi(96), room, &contents(in_hand(PIXELATE), OptionsEnd::Button(Button::HideData)));
        let words = spine.phrased(Button::HideData, "Esconder os 3 dados".into());

        assert_eq!(area_of(&layout, Button::HideData), Rect { left: 0, top: 526, right: 56, bottom: 566 });
        assert!(area_of(&layout, Button::Size(0)).top > 566);
        assert_eq!(words.as_deref(), Some("Esconder\nos 3 dados"));
        assert_eq!(spine.phrased(Button::FindData, "Procurar dados".into()).as_deref(), Some("Procurar\ndados"));
        assert_eq!(spine.phrased(Button::FindData, "Procurando…".into()).as_deref(), Some("Procurando"));
        assert_eq!(spine.phrased(Button::Variant(PIXELATE), "Pixelar".into()), None);
    }

    #[test]
    fn a_tip_opens_beside_the_spine_at_the_height_of_its_button_and_stays_in_the_window() {
        let layout = spine(TALL, None);
        let bounds = Rect { bottom: TALL, ..STAGE };
        let tip = Size { width: 80, height: 24 };
        let beside = |button: Button| {
            let anchor = Anchor { button: area_of(&layout, button), panel: layout.panel };

            Spine::new(Scale::from_dpi(96)).tip_origin(anchor, tip, 6, bounds)
        };

        assert_eq!(beside(Button::Tool(PEN)), Point { x: 62, y: 86 });
        assert!(beside(Button::Redo).y + 24 <= TALL);
    }
}
