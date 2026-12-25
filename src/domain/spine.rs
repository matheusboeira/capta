use super::{
    geometry::{Point, Rect, Scale, Size},
    shapes::Tool,
    toolbar::{Anchor, BarLook, Button, Contents, EFFECTS, Layout, Metrics, Options, Place, Placement, WORD_HEIGHT},
};

const WIDTH: i32 = 56;
const END: i32 = 10;
const AROUND_A_DIVIDER: i32 = 5;
const ABOVE_THE_COLORS: i32 = 4;
const BELOW_THE_COLORS: i32 = 3;
const DIVIDER: Grid = Grid {
    columns: 1,
    cell: Size { width: 26, height: 1 },
    gap: Size { width: 0, height: 0 },
};
const ABOUT_DATA: Grid = Grid { cell: Size { width: 56, height: 40 }, ..DIVIDER };
const COLORS: Grid = Grid { columns: 2, cell: Size { width: 24, height: 24 }, ..DIVIDER };
const CHOICES: Grid = Grid {
    columns: 2,
    cell: Size { width: 25, height: 25 },
    gap: Size { width: 2, height: 2 },
};
const SIZES: Grid = Grid { columns: 3, cell: Size { width: 17, height: 22 }, ..DIVIDER };
const ZOOMS: Grid = Grid {
    columns: 2,
    cell: Size { width: 25, height: 22 },
    gap: Size { width: 2, height: 0 },
};
const ABOVE_THE_ZOOMS: i32 = 8;
const HISTORY: Grid = Grid {
    columns: 2,
    cell: Size { width: 24, height: 24 },
    gap: Size { width: 1, height: 1 },
};
const SEAMS: Grid = Grid {
    columns: 1,
    cell: Size { width: 32, height: 28 },
    gap: Size { width: 1, height: 1 },
};
const SEAM_TITLE: i32 = 17;
const TOOL_COUNT: usize = 8;
const PICTURE_TOOLS: [Button; 3] = [Button::Backdrop, Button::Join, Button::Tool(Tool::Strip)];
const COLOR_COUNT: usize = 8;
const SIZE_COUNT: usize = 3;
const MOST_CHOICES: usize = 4;
const HISTORY_COUNT: usize = 2;
const NOTICE_LIFT: i32 = 21;
const TIP_GAP: i32 = 10;
const ABOUT_DATA_HEIGHT: i32 = 10;
const GOING_ON: char = '…';

const SNUG: Stack = Stack {
    top: 8,
    tools: Grid {
        columns: 1,
        cell: Size { width: 32, height: 31 },
        gap: Size { width: 0, height: 1 },
    },
    before_the_history: 29,
};

const COMPACT: Stack = Stack {
    top: 10,
    tools: Grid {
        columns: 2,
        cell: Size { width: 26, height: 31 },
        gap: Size { width: 2, height: 4 },
    },
    before_the_history: 4,
};

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    cell: Size,
    gap: Size,
}

type OptionPart = (Vec<Button>, Grid, Point);

#[derive(Clone, Copy)]
struct Stack {
    top: i32,
    tools: Grid,
    before_the_history: i32,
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

fn in_a_column(groups: &[Vec<Button>]) -> [Vec<Button>; 3] {
    let Some((history, tools)) = groups.split_last() else {
        return Default::default();
    };

    [tools.concat(), PICTURE_TOOLS.to_vec(), history.clone()]
}

fn with_a_copy_before_the_bin(button: Button) -> Vec<Button> {
    match button {
        Button::Delete => vec![Button::Duplicate, Button::Delete],
        other => vec![other],
    }
}

fn has_buttons(parts: Option<&[OptionPart]>) -> bool {
    parts.is_some_and(|parts| parts.iter().any(|(buttons, ..)| !buttons.is_empty()))
}

impl Grid {
    fn height(self, count: usize) -> i32 {
        let rows = count.div_ceil(self.columns) as i32;

        rows * (self.cell.height + self.gap.height) - self.gap.height
    }

    fn places(self, count: usize) -> impl Iterator<Item = Rect> {
        let columns = self.columns.min(count).max(1);
        let step = Size {
            width: self.cell.width + self.gap.width,
            height: self.cell.height + self.gap.height,
        };
        let width = columns as i32 * step.width - self.gap.width;
        let left = (WIDTH - width) / 2;

        (0..count).map(move |index| {
            let (row, column) = ((index / columns) as i32, (index % columns) as i32);

            let corner = Point { x: left + column * step.width, y: row * step.height };

            Rect::sized(corner, self.cell)
        })
    }
}

impl Stack {
    fn picture_divider(self) -> i32 {
        self.top + self.tools.height(TOOL_COUNT) + AROUND_A_DIVIDER
    }

    fn picture_tools(self) -> i32 {
        below(self.picture_divider())
    }

    fn divider(self) -> i32 {
        self.picture_tools() + self.tools.height(PICTURE_TOOLS.len()) + AROUND_A_DIVIDER
    }

    fn colors(self) -> i32 {
        self.divider() + DIVIDER.cell.height + ABOVE_THE_COLORS
    }

    fn effects(self) -> i32 {
        below(self.divider())
    }

    fn about_data(self) -> i32 {
        self.effects() + CHOICES.height(EFFECTS.len())
    }

    fn zooms(self) -> i32 {
        self.about_data() + ABOVE_THE_ZOOMS
    }

    fn sizes_divider(self) -> i32 {
        self.colors() + COLORS.height(COLOR_COUNT) + BELOW_THE_COLORS
    }

    fn sizes(self) -> i32 {
        below(self.sizes_divider())
    }

    fn choices_divider(self) -> i32 {
        self.sizes() + SIZES.height(SIZE_COUNT) + AROUND_A_DIVIDER
    }

    fn choices(self) -> i32 {
        below(self.choices_divider())
    }

    fn height(self) -> i32 {
        self.choices() + CHOICES.height(MOST_CHOICES) + self.before_the_history + history_height()
    }
}

fn below(divider: i32) -> i32 {
    divider + DIVIDER.cell.height + AROUND_A_DIVIDER
}

fn history_height() -> i32 {
    HISTORY.height(HISTORY_COUNT) + END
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
        let is_snug = panel.height() >= snug_height(self.scale);

        [COMPACT, SNUG][usize::from(is_snug)]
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
            y: panel.bottom - self.scale.px(history_height()),
        };

        [
            (stack.tools, self.down(panel, stack.top)),
            (stack.tools, self.down(panel, stack.picture_tools())),
            (HISTORY, history),
        ]
    }

    fn option_parts(&self, options: &Options, stack: Stack, panel: Rect) -> Vec<OptionPart> {
        let offered = options.slots.concat();
        let is_a_color = |one: &Button| matches!(one, Button::Color(_) | Button::AnyColor);
        let is_an_effect = |one: &Button| matches!(one, Button::Variant(tool) if EFFECTS.contains(tool));
        let is_a_size = |one: &Button| matches!(one, Button::Size(_));
        let is_a_zoom = |one: &Button| matches!(one, Button::Zoom(_));
        let (colors, others): (Vec<_>, Vec<_>) = offered.into_iter().partition(is_a_color);
        let (effects, others): (Vec<_>, Vec<_>) = others.into_iter().partition(is_an_effect);
        let (sizes, others): (Vec<_>, Vec<_>) = others.into_iter().partition(is_a_size);
        let (zooms, others): (Vec<_>, Vec<_>) = others.into_iter().partition(is_a_zoom);
        let is_a_seam = |one: &Button| matches!(one, Button::Seam(_));
        let (seams, others): (Vec<_>, Vec<_>) = others.into_iter().partition(is_a_seam);
        let choices = others.into_iter().flat_map(with_a_copy_before_the_bin).collect();
        let about_data = options.at_the_end.button().into_iter().collect();
        let down = |top: i32| self.down(panel, top);

        vec![
            (colors, COLORS, down(stack.colors())),
            (effects, CHOICES, down(stack.effects())),
            (about_data, ABOUT_DATA, down(stack.about_data())),
            (seams, SEAMS, down(stack.effects() + SEAM_TITLE)),
            (zooms, ZOOMS, down(stack.zooms())),
            (sizes, SIZES, down(stack.sizes())),
            (choices, CHOICES, down(stack.choices())),
        ]
    }

    fn dividers(&self, parts: &[OptionPart], stack: Stack, panel: Rect) -> Vec<Rect> {
        let shown = [
            !parts.is_empty(),
            has_buttons(parts.get(0..5)) && has_buttons(parts.get(5..6)),
            has_buttons(parts.get(0..6)) && has_buttons(parts.get(6..7)),
        ];

        let tops = [stack.divider(), stack.sizes_divider(), stack.choices_divider()];
        let tops = shown.into_iter().zip(tops).filter(|(is_shown, _)| *is_shown).map(|(_, top)| top);

        [stack.picture_divider()]
            .into_iter()
            .chain(tops)
            .flat_map(|top| DIVIDER.places(1).map(move |place| self.scaled(place).translated(self.down(panel, top))))
            .collect()
    }

    fn seam_title(&self, options: &Options, stack: Stack, panel: Rect) -> Option<Rect> {
        let offers_seams = options.slots.iter().flatten().any(|button| matches!(button, Button::Seam(_)));
        let corner = self.down(panel, stack.effects());

        offers_seams.then(|| Rect::sized(corner, Size { width: panel.width(), height: self.scale.px(SEAM_TITLE) }))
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
            title: options.and_then(|options| self.seam_title(options, stack, panel)),
            buttons: fixed.chain(chosen).collect(),
            dividers: self.dividers(&parts, stack, panel),
        }
    }

    fn reach(&self, _contents: &Contents, place: &Place, _metrics: &Metrics) -> Rect {
        self.panel(place.bounds)
    }

    fn tip_origin(&self, anchor: Anchor, tip: Size, _gap: i32, bounds: Rect) -> Point {
        let centered = anchor.button.center().y - tip.height / 2;

        Point {
            x: anchor.panel.right + self.scale.px(TIP_GAP),
            y: centered.min(bounds.bottom - tip.height).max(bounds.top),
        }
    }

    fn notice_origin(&self, _beside: Rect, notice: Size, _gap: i32, bounds: Rect) -> Point {
        Point {
            x: bounds.left + (bounds.width() - notice.width) / 2,
            y: (bounds.bottom - self.scale.px(NOTICE_LIFT) - notice.height).max(bounds.top),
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
        assert_eq!(area_of(&layout, Button::Tool(Tool::Select)), Rect { left: 12, top: 44, right: 44, bottom: 75 });
        assert_eq!(area_of(&layout, Button::Tool(PEN)), Rect { left: 12, top: 76, right: 44, bottom: 107 });
        assert_eq!(layout.dividers.iter().map(|divider| divider.top).collect::<Vec<_>>(), [304, 410, 514]);
        assert_eq!(area_of(&layout, Button::Backdrop), Rect { left: 12, top: 310, right: 44, bottom: 341 });
        assert_eq!(area_of(&layout, Button::Color(0)).center(), Point { x: 16, y: 427 });
        assert_eq!(area_of(&layout, Button::Color(1)).center(), Point { x: 40, y: 427 });
        assert_eq!(area_of(&layout, Button::Size(0)).center(), Point { x: 10, y: 531 });
        assert_eq!(area_of(&layout, Button::Redo), Rect { left: 28, top: 786, right: 52, bottom: 810 });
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
        assert_eq!(lens.dividers, [&rectangle.dividers[..2], &rectangle.dividers[3..]].concat());
        assert!(top(Button::Variant(PIXELATE)) > lens.dividers[1].top);
        assert!(top(Button::Zoom(2)) < lens.dividers[2].top && lens.dividers[2].top < top(Button::Round(false)));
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
            let heights = [compact_height(scale) * 96 / dpi + 36, snug_height(scale) * 96 / dpi, 740, 900];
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
            [(true, 4), (true, 4), (true, 4), (false, 4)]
        );
    }

    #[test]
    fn the_marks_of_a_seam_stand_one_under_another_where_the_colors_go() {
        let layout = spine(TALL, in_hand(Tool::Strip));
        let seams = [Seam::Bare, Seam::Torn, Seam::Dashed].map(|seam| area_of(&layout, Button::Seam(seam)));

        assert_eq!(seams.map(|seam| seam.top), [433, 462, 491]);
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

        assert_eq!(area_of(&layout, Button::HideData), Rect { left: 0, top: 468, right: 56, bottom: 508 });
        assert!(area_of(&layout, Button::Size(0)).top > 508);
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

        assert_eq!(beside(Button::Tool(PEN)), Point { x: 66, y: 79 });
        assert!(beside(Button::Redo).y + 24 <= TALL);
    }
}
