use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    montage::{Millis, Stay, tick_step},
};

pub const WAVE_STEP: i32 = 4;

const FIRST_SIZE: Size = Size { width: 1280, height: 800 };
const SMALLEST_SIZE: Size = Size { width: 980, height: 560 };
const SHARE_OF_THE_WORK_AREA: i32 = 96;
const HUNDRED: i32 = 100;
const TITLE_HEIGHT: i32 = 36;
const TITLE_BUTTON: i32 = 46;
const COLUMN: i32 = 56;
const COLUMN_PADDING: i32 = 8;
const CELL_GAP: i32 = 2;
const DIVIDER: Size = Size { width: 26, height: 1 };
const DIVIDER_MARGIN: i32 = 6;
const SWATCH: i32 = 24;
const SWATCHES_IN_A_ROW: usize = 2;
const PANEL_GAP: i32 = 10;
const SIZE_CELL: Size = Size { width: 26, height: 24 };
const PAIR_CELL: Size = Size { width: 24, height: 26 };
const FOOT_CELL: i32 = 34;
const PANEL_HEIGHT: i32 = 256;
const PANEL_LINE: i32 = 1;
const TRANSPORT_HEIGHT: i32 = 52;
const PICTURE_ROOM: i32 = 35;
const TRACK_INSET: i32 = 52;
const RIGHT_MARGIN: i32 = 20;
const STRIP_TOP: i32 = 22;
const STRIP_HEIGHT: i32 = 54;
const WAVE_HEIGHT: i32 = 28;
const TAG_LEFT: i32 = 24;
const TAG_TOP: i32 = 3;
const TAG_PADDING: i32 = 9;
const TAG_HEIGHT: i32 = 18;
const FRAME_REACH: i32 = 2;
const HANDLE_WIDTH: i32 = 14;
const LANES_TOP: i32 = 108;
const LANES_HEIGHT: i32 = 84;
const LANES_OVERHANG: i32 = 12;
const LANE: i32 = 28;
const LANE_PADDING: i32 = 2;
const BAR_HEIGHT: i32 = 24;
const BAR_END: i32 = 6;
const SMALLEST_BAR: i32 = 14;
const HEAD_TOP: i32 = 12;
const HEAD_LENGTH: i32 = 180;
const HEAD_WIDTH: i32 = 2;
const HEAD_KNOB: i32 = 12;
const HEAD_KNOB_RISE: i32 = 4;
const ICON_LEFT: i32 = 19;
const ICON_SIDE: i32 = 14;
const GAP_BUTTON: i32 = 24;
const GAP_BUTTON_MARGIN: i32 = 4;
const LANES_ICON_TOP: i32 = 112;
const SCISSORS_BUTTON: Rect = Rect { left: 11, top: 34, right: 41, bottom: 64 };
const SOUND_BUTTON: Rect = Rect { left: 11, top: 68, right: 41, bottom: 98 };
const LEAST_TICK_GAP: i32 = 80;

struct Density {
    height: i32,
    in_a_row: usize,
    cell: Size,
}

const DENSITIES: [Density; 4] = [
    Density {
        height: 731,
        in_a_row: 1,
        cell: Size { width: 38, height: 38 },
    },
    Density {
        height: 683,
        in_a_row: 1,
        cell: Size { width: 38, height: 32 },
    },
    Density {
        height: 640,
        in_a_row: 1,
        cell: Size { width: 38, height: 26 },
    },
    Density { height: 0, in_a_row: 2, cell: Size { width: 26, height: 30 } },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorLayout {
    pub window: Size,
    pub scale: Scale,
    pub video: Size,
    pub length: Millis,
}

pub fn first_window(work: Rect, scale: Scale) -> Rect {
    let fitting = |wanted: i32, room: i32| scale.px(wanted).min(room * SHARE_OF_THE_WORK_AREA / HUNDRED);
    let size = Size {
        width: fitting(FIRST_SIZE.width, work.width()),
        height: fitting(FIRST_SIZE.height, work.height()),
    };
    let corner = Point {
        x: work.left + (work.width() - size.width) / 2,
        y: work.top + (work.height() - size.height) / 2,
    };

    Rect::sized(corner, size)
}

pub fn smallest_window(scale: Scale) -> Size {
    Size {
        width: scale.px(SMALLEST_SIZE.width),
        height: scale.px(SMALLEST_SIZE.height),
    }
}

impl EditorLayout {
    fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }

    fn square(&self, corner: Point, side: i32) -> Rect {
        Rect::sized(corner, Size { width: self.px(side), height: self.px(side) })
    }

    pub fn title(&self) -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: self.window.width,
            bottom: self.px(TITLE_HEIGHT),
        }
    }

    pub fn title_button(&self, from_the_right: i32) -> Rect {
        let right = self.window.width - from_the_right * self.px(TITLE_BUTTON);

        Rect { left: right - self.px(TITLE_BUTTON), right, ..self.title() }
    }

    pub fn column(&self) -> Rect {
        Rect {
            left: 0,
            top: self.title().bottom,
            right: self.px(COLUMN),
            bottom: self.window.height,
        }
    }

    fn density(&self) -> &'static Density {
        let fitting = DENSITIES.iter().find(|density| self.window.height >= self.px(density.height));

        fitting.unwrap_or(&DENSITIES[DENSITIES.len() - 1])
    }

    pub fn tool(&self, index: usize) -> Rect {
        let Density { in_a_row, cell, .. } = self.density();
        let size = Size { width: self.px(cell.width), height: self.px(cell.height) };
        let top = self.column().top + self.px(COLUMN_PADDING);

        self.cell_in_the_column(index, *in_a_row, size, top)
    }

    fn cell_in_the_column(&self, index: usize, in_a_row: usize, cell: Size, top: i32) -> Rect {
        let (row, column) = ((index / in_a_row) as i32, (index % in_a_row) as i32);
        let left = (self.px(COLUMN) - in_a_row as i32 * cell.width) / 2;

        Rect::sized(
            Point {
                x: left + column * cell.width,
                y: top + row * (cell.height + self.px(CELL_GAP)),
            },
            cell,
        )
    }

    fn divider_under(&self, bottom: i32) -> Rect {
        let size = Size {
            width: self.px(DIVIDER.width),
            height: self.px(DIVIDER.height).max(1),
        };
        let left = (self.px(COLUMN) - size.width) / 2;

        Rect::sized(Point { x: left, y: bottom + self.px(CELL_GAP + DIVIDER_MARGIN) }, size)
    }

    pub fn dividers(&self, tools: usize, colors: usize) -> [Rect; 2] {
        let last_color = self.color(tools, colors - 1);

        [self.divider_under(self.tool(tools - 1).bottom), self.divider_under(last_color.bottom)]
    }

    pub fn color(&self, tools: usize, index: usize) -> Rect {
        let first = self.divider_under(self.tool(tools - 1).bottom);
        let top = first.bottom + self.px(DIVIDER_MARGIN + CELL_GAP);
        let side = self.px(SWATCH);
        let (row, column) = ((index / SWATCHES_IN_A_ROW) as i32, (index % SWATCHES_IN_A_ROW) as i32);
        let left = (self.px(COLUMN) - SWATCHES_IN_A_ROW as i32 * side) / 2;

        Rect::sized(Point { x: left + column * side, y: top + row * side }, Size { width: side, height: side })
    }

    pub fn beside_the_column(&self, button: Rect, size: Size) -> Rect {
        let gap = self.px(PANEL_GAP);
        let corner = Point {
            x: self.column().right + gap,
            y: button.center().y - size.height / 2,
        };

        Rect::sized(corner, size).moved_inside(self.desk().deflated(gap))
    }

    pub fn size_cell(&self, tools: usize, colors: usize, index: usize) -> Rect {
        let [_, divider] = self.dividers(tools, colors);
        let cell = Size {
            width: self.px(SIZE_CELL.width),
            height: self.px(SIZE_CELL.height),
        };

        self.cell_in_the_column(index, 1, cell, divider.bottom + self.px(DIVIDER_MARGIN + CELL_GAP))
    }

    pub fn pair_under(&self, above: Rect) -> (Rect, [Rect; 2]) {
        let divider = self.divider_under(above.bottom);
        let (width, gap) = (self.px(PAIR_CELL.width), self.px(CELL_GAP));
        let size = Size { width, height: self.px(PAIR_CELL.height) };
        let left = (self.px(COLUMN) - 2 * width - gap) / 2;
        let top = divider.bottom + self.px(DIVIDER_MARGIN + CELL_GAP);
        let cell = |index: i32| Rect::sized(Point { x: left + index * (width + gap), y: top }, size);

        (divider, [cell(0), cell(1)])
    }

    pub fn foot(&self, from_the_bottom: i32) -> Rect {
        let (side, gap) = (self.px(FOOT_CELL), self.px(CELL_GAP));
        let corner = Point {
            x: (self.px(COLUMN) - side) / 2,
            y: self.window.height - self.px(COLUMN_PADDING) - side - from_the_bottom * (side + gap),
        };

        self.square(corner, FOOT_CELL)
    }

    pub fn panel(&self) -> Rect {
        Rect {
            left: self.px(COLUMN),
            top: self.window.height - self.px(PANEL_HEIGHT),
            right: self.window.width,
            bottom: self.window.height,
        }
    }

    pub fn panel_line(&self) -> Rect {
        Rect {
            bottom: self.panel().top + self.px(PANEL_LINE).max(1),
            ..self.panel()
        }
    }

    pub fn desk(&self) -> Rect {
        Rect {
            left: self.px(COLUMN),
            top: self.title().bottom,
            right: self.window.width,
            bottom: self.panel().top,
        }
    }

    pub fn picture(&self) -> Rect {
        let desk = self.desk();
        let room = Size {
            width: desk.width() - self.px(PICTURE_ROOM),
            height: desk.height() - self.px(PICTURE_ROOM),
        };
        let size = self.video.shrunk_to_fit(room);
        let corner = Point {
            x: desk.left + (desk.width() - size.width + 1) / 2,
            y: desk.top + (desk.height() - size.height + 1) / 2,
        };

        Rect::sized(corner, size)
    }

    pub fn whole_video(&self) -> Rect {
        Rect::sized(Point::default(), self.video)
    }

    pub fn on_the_video(&self, at: Point) -> Point {
        self.picture().carry(at, self.whole_video()).clamped(self.whole_video())
    }

    pub fn on_the_window(&self, area: Rect) -> Rect {
        let [from, _, to, _] = area.corners().map(|corner| self.whole_video().carry(corner, self.picture()));

        Rect::spanning(from, to)
    }

    pub fn transport(&self) -> Rect {
        let top = self.panel_line().bottom;

        Rect {
            top,
            bottom: top + self.px(TRANSPORT_HEIGHT),
            right: self.window.width - self.px(RIGHT_MARGIN),
            ..self.panel()
        }
    }

    fn timeline(&self) -> Rect {
        let transport = self.transport();

        Rect {
            left: transport.left + self.px(TRACK_INSET),
            top: transport.bottom,
            right: transport.right,
            bottom: self.window.height,
        }
    }

    fn band(&self, top: i32, height: i32) -> Rect {
        let timeline = self.timeline();
        let top = timeline.top + self.px(top);

        Rect { top, bottom: top + self.px(height), ..timeline }
    }

    pub fn ruler(&self) -> Rect {
        self.band(0, STRIP_TOP)
    }

    pub fn strip(&self) -> Rect {
        self.band(STRIP_TOP, STRIP_HEIGHT)
    }

    pub fn wave(&self) -> Rect {
        self.band(STRIP_TOP + STRIP_HEIGHT, WAVE_HEIGHT)
    }

    pub fn silent_tag(&self, cut: Stay, words_width: i32) -> Option<Rect> {
        let corner = Point {
            x: self.x_of(cut.from) + self.px(TAG_LEFT),
            y: self.wave().top + self.px(TAG_TOP),
        };
        let size = Size {
            width: words_width + 2 * self.px(TAG_PADDING),
            height: self.px(TAG_HEIGHT),
        };

        Some(Rect::sized(corner, size)).filter(|tag| tag.right + self.px(TAG_LEFT) <= self.x_of(cut.to))
    }

    pub fn track(&self) -> Rect {
        self.ruler().union(self.wave())
    }

    pub fn strip_slots(&self) -> Vec<Rect> {
        let strip = self.strip();
        let wide = (strip.height() * self.video.width / self.video.height.max(1)).max(1);
        let count = ((strip.width() + wide / 2) / wide).max(1);
        let edge = |index: i32| strip.left + strip.width() * index / count;

        (0..count).map(|index| Rect { left: edge(index), right: edge(index + 1), ..strip }).collect()
    }

    pub fn x_of(&self, at: Millis) -> i32 {
        let timeline = self.timeline();
        let along = at as f64 / self.length.max(1) as f64;

        timeline.left + (along * f64::from(timeline.width())).round() as i32
    }

    pub fn time_at(&self, x: i32) -> Millis {
        let timeline = self.timeline();
        let along = f64::from(x - timeline.left) / f64::from(timeline.width().max(1));

        ((along * self.length as f64).round() as Millis).clamp(0, self.length)
    }

    pub fn ticks(&self) -> Vec<Millis> {
        let gap = i64::from(self.px(LEAST_TICK_GAP)) * self.length / i64::from(self.timeline().width().max(1));

        (0..=self.length).step_by(tick_step(gap) as usize).collect()
    }

    pub fn kept_frame(&self, cut: Stay) -> Rect {
        let reach = self.px(FRAME_REACH);
        let (strip, wave) = (self.strip(), self.wave());

        Rect {
            left: self.x_of(cut.from),
            top: strip.top - reach,
            right: self.x_of(cut.to),
            bottom: wave.bottom + reach,
        }
    }

    pub fn cut_handles(&self, cut: Stay) -> [Rect; 2] {
        let (frame, width) = (self.kept_frame(cut), self.px(HANDLE_WIDTH));

        [Rect { right: frame.left + width, ..frame }, Rect { left: frame.right - width, ..frame }]
    }

    fn covered(&self, stay: Stay) -> Rect {
        Rect {
            left: self.x_of(stay.from),
            right: self.x_of(stay.to),
            ..self.strip().union(self.wave())
        }
    }

    pub fn veils(&self, kept: &[Stay]) -> Vec<Rect> {
        let edges = kept.iter().flat_map(|stay| [stay.from, stay.to]);
        let edges: Vec<Millis> = [0].into_iter().chain(edges).chain([self.length]).collect();
        let (left_out, _) = edges.as_chunks::<2>();

        left_out.iter().map(|[from, to]| self.covered(Stay { from: *from, to: *to })).collect()
    }

    pub fn gap_button(&self, gap: Stay) -> Option<Rect> {
        let room = self.covered(gap);
        let side = self.px(GAP_BUTTON);
        let corner = Point {
            x: room.left + (room.width() - side + 1) / 2,
            y: self.strip().top + (self.strip().height() - side) / 2,
        };

        (room.width() >= side + 2 * self.px(GAP_BUTTON_MARGIN)).then(|| self.square(corner, GAP_BUTTON))
    }

    pub fn lanes(&self) -> Rect {
        let lanes = self.band(LANES_TOP, LANES_HEIGHT);

        Rect { right: lanes.right + self.px(LANES_OVERHANG), ..lanes }
    }

    pub fn farthest_scroll(&self, lanes: usize) -> i32 {
        (lanes as i32 * self.px(LANE) - self.px(LANES_HEIGHT)).max(0)
    }

    pub fn scroll_to_show(&self, lane: usize) -> i32 {
        ((lane as i32 + 1) * self.px(LANE) - self.px(LANES_HEIGHT)).max(0)
    }

    pub fn lane_step(&self) -> i32 {
        self.px(LANE)
    }

    pub fn lanes_thumb(&self, lanes: usize, scroll: i32) -> Option<Rect> {
        let farthest = self.farthest_scroll(lanes);
        let (room, thickness) = (self.lanes(), self.px(HANDLE_WIDTH / 2));

        if farthest == 0 {
            return None;
        }

        let height = room.height() * room.height() / (room.height() + farthest);
        let top = room.top + (room.height() - height) * scroll / farthest;

        Some(Rect {
            left: room.right - thickness,
            top,
            right: room.right,
            bottom: top + height,
        })
    }

    pub fn bar(&self, stay: Stay, lane: usize, scroll: i32) -> Rect {
        let top = self.lanes().top + self.px(LANE_PADDING) + lane as i32 * self.px(LANE) - scroll;
        let left = self.x_of(stay.from);

        Rect {
            left,
            top,
            right: self.x_of(stay.to).max(left + self.px(SMALLEST_BAR)),
            bottom: top + self.px(BAR_HEIGHT),
        }
    }

    pub fn bar_ends(&self, bar: Rect) -> [Rect; 2] {
        let width = self.px(BAR_END);

        [Rect { right: bar.left + width, ..bar }, Rect { left: bar.right - width, ..bar }]
    }

    pub fn head(&self, at: Millis) -> Rect {
        let band = self.band(HEAD_TOP, HEAD_LENGTH);
        let width = self.px(HEAD_WIDTH);
        let left = self.x_of(at) - width / 2;

        Rect { left, right: left + width, ..band }
    }

    pub fn head_knob(&self, at: Millis) -> Rect {
        let head = self.head(at);
        let side = self.px(HEAD_KNOB);
        let corner = Point {
            x: head.left - (side - head.width()) / 2,
            y: head.top - self.px(HEAD_KNOB_RISE),
        };

        self.square(corner, HEAD_KNOB)
    }

    pub fn sound_button(&self) -> Rect {
        self.beside_the_tracks(SOUND_BUTTON)
    }

    pub fn scissors_button(&self) -> Rect {
        self.beside_the_tracks(SCISSORS_BUTTON)
    }

    fn beside_the_tracks(&self, button: Rect) -> Rect {
        let corner = Point { x: self.panel().left, y: self.timeline().top };
        let [from, _, to, _] = button.corners().map(|at| Point { x: self.px(at.x), y: self.px(at.y) });

        Rect::spanning(from, to).translated(corner)
    }

    pub fn lanes_icon(&self) -> Rect {
        let corner = Point {
            x: self.panel().left + self.px(ICON_LEFT),
            y: self.timeline().top + self.px(LANES_ICON_TOP),
        };

        self.square(corner, ICON_SIDE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: Millis = 24_000;
    const TOOLS: usize = 8;
    const COLORS: usize = 7;

    fn layout(width: i32, height: i32) -> EditorLayout {
        EditorLayout {
            window: Size { width, height },
            scale: Scale::from_dpi(96),
            video: Size { width: 1280, height: 720 },
            length: LENGTH,
        }
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    #[test]
    fn everything_sits_where_the_approved_drawing_puts_it() {
        let editor = layout(1280, 800);
        let middles = |areas: [Rect; 3]| areas.map(|area| area.center().y);

        assert_eq!(editor.desk(), rect(56, 36, 1280, 544));
        assert_eq!(editor.picture().size(), Size { width: 841, height: 473 });
        assert_eq!(editor.strip(), rect(108, 619, 1260, 673));
        assert_eq!(editor.wave(), rect(108, 673, 1260, 701));
        assert_eq!(editor.sound_button(), rect(67, 665, 97, 695));
        assert_eq!(editor.scissors_button(), rect(67, 631, 97, 661));
        assert_eq!(editor.scissors_button().center().y, editor.strip().center().y);
        assert_eq!(middles([0, 1, 7].map(|index| editor.tool(index))), [63, 103, 343]);
        assert_eq!(middles([0, 2, 6].map(|index| editor.color(TOOLS, index))), [391, 415, 463]);
        assert_eq!(middles([0, 1, 2].map(|index| editor.size_cell(TOOLS, COLORS, index))), [504, 530, 556]);
        assert_eq!(middles([2, 1, 0].map(|index| editor.foot(index))), [703, 739, 775]);

        let pair = editor.pair_under(editor.size_cell(TOOLS, COLORS, 2));
        assert_eq!(pair, (rect(15, 576, 41, 577), [rect(3, 585, 27, 611), rect(29, 585, 53, 611)]));
    }

    #[test]
    fn the_column_never_runs_into_the_undo_button_down_to_the_smallest_window() {
        for (height, dpi) in
            [560, 639, 640, 682, 683, 730, 731, 800].map(|height| [96, 144, 192].map(|dpi| (height, dpi))).concat()
        {
            let scale = Scale::from_dpi(dpi);
            let editor = EditorLayout { scale, ..layout(scale.px(1280), scale.px(height)) };
            let (_, [last, _]) = editor.pair_under(editor.size_cell(TOOLS, COLORS, 2));

            assert!(last.bottom < editor.foot(2).top, "{height} at {dpi}: {last:?}");
        }
    }

    #[test]
    fn the_silent_tag_stands_inside_the_cut_and_leaves_when_there_is_no_room() {
        let editor = layout(1280, 800);
        let tag = |from, to| editor.silent_tag(Stay { from, to }, 46);

        assert_eq!(tag(1_000, LENGTH), Some(rect(180, 676, 244, 694)));
        assert_eq!(tag(1_000, 3_000), None);
    }

    #[test]
    fn what_is_not_kept_is_veiled_and_a_gap_with_room_has_a_button_in_its_middle() {
        let editor = layout(1280, 800);
        let kept = [Stay { from: 0, to: 1_000 }, Stay { from: 3_000, to: 20_000 }];
        let across = |veil: &Rect| (veil.left, veil.right);
        let veils: Vec<(i32, i32)> = editor.veils(&kept).iter().map(across).collect();

        assert_eq!(veils, [(108, 108), (156, 252), (1068, 1260)]);
        assert_eq!(editor.gap_button(Stay { from: 1_000, to: 3_000 }), Some(rect(192, 634, 216, 658)));
        assert_eq!(editor.gap_button(Stay { from: 1_000, to: 1_600 }), None);
    }

    #[test]
    fn a_time_and_its_place_on_the_track_lead_to_each_other() {
        let editor = layout(1280, 800);

        assert_eq!([editor.x_of(0), editor.x_of(1_000), editor.x_of(LENGTH)], [108, 156, 1260]);
        assert_eq!([editor.time_at(156), editor.time_at(-90), editor.time_at(9_000)], [1_000, 0, LENGTH]);
        assert_eq!(editor.ticks().len(), 13);
        assert_eq!(editor.strip_slots().len(), 12);
    }

    #[test]
    fn a_small_video_is_not_enlarged_and_a_press_on_it_lands_on_its_own_pixels() {
        let small = EditorLayout { video: Size { width: 320, height: 240 }, ..layout(1280, 800) };
        let picture = small.picture();

        assert_eq!(picture.size(), small.video);
        assert_eq!(small.on_the_video(picture.origin()), Point::default());
        assert_eq!(small.on_the_video(Point { x: 0, y: 9_000 }), Point { x: 0, y: 240 });
        assert_eq!(small.on_the_window(small.whole_video()), picture);
    }

    #[test]
    fn three_lanes_fit_and_a_fourth_scrolls() {
        let editor = layout(1280, 800);

        assert_eq!([editor.farthest_scroll(3), editor.farthest_scroll(5)], [0, 56]);
        assert_eq!([editor.scroll_to_show(0), editor.scroll_to_show(3)], [0, 28]);
        assert!(editor.lanes_thumb(3, 0).is_none());
        assert_eq!(editor.lanes_thumb(5, 56).unwrap().bottom, editor.lanes().bottom);
    }

    #[test]
    fn the_first_window_is_the_drawing_s_size_and_shrinks_to_a_small_screen() {
        let scale = Scale::from_dpi(144);

        assert_eq!(first_window(rect(0, 0, 3840, 2300), scale).size(), Size { width: 1920, height: 1200 });
        assert_eq!(first_window(rect(0, 0, 1920, 1008), scale).size(), Size { width: 1843, height: 967 });
    }
}
