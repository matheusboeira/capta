mod marks;

use std::rc::Rc;

use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{HDC, HFONT},
};

use super::{
    chrome_painter::{ChromePainter, more_mark_in, rgb, tool_icon, with_viewport, write_centered, write_left},
    picture_scene::{Shadow, cast_shadow},
};
use crate::{
    application::{
        ports::{Neighbor, TextMeasure},
        video_editor::{Bar, Control, TOOLS, VideoEditor, has_others, percent_of},
        video_layout::{EditorLayout, WAVE_STEP},
        video_notice::NoticeButton,
        video_transport::{
            BUTTON_ICON, BUTTON_TEXT, CANCEL_ICON, CLOCK_TEXT, HINT_TEXT, PickedPieces, Piece, TEXT, Transport,
            icon_and_words, words_and_cancel,
        },
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        montage::{Stay, clock_of},
        shapes::{Color, FULL_OPACITY, PALETTE},
        toolbar::has_color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Dashes, Tint},
        dark_theme,
        fonts::Fonts,
        frame::Frame,
        gdi::colorref,
        icons::{self, Icon},
        light_theme,
        theme::Theme,
    },
};

pub use marks::PanelMarks;

const WHITE: Color = rgb(0xFFFFFF);
const BLACK: Color = rgb(0x000000);
const BLUE: Color = rgb(0x3B82F6);
const SAVE_FILL: Color = rgb(0x2563EB);
const SAVING_FILL: Color = rgb(0x1B3A7A);
const NOTICE_INK: Color = rgb(0xF5F5F5);
const SAVE_HOVER: Color = rgb(0x1D4ED8);
const CHECK_MARK: Color = rgb(0x86EFAC);
const CLOSE_HOVER: Color = rgb(0xC42B1C);
const COVER_BAR: Color = rgb(0x8A93A0);
const SWATCH_EDGE: Tint = Tint { color: rgb(0x80848C), opacity: 153 };
const HEAD_EDGE: Tint = Tint { color: BLACK, opacity: 64 };
const DIM: u8 = 115;
const PICTURE_SHADOW: Shadow = Shadow { drop: 6, blur: 24, lip: 0, opacity: 0.35 };
const NOTICE_SHADOW: Shadow = Shadow { drop: 8, blur: 26, lip: 0, opacity: 0.45 };

const EDGE_REACH: i32 = 2;
const NAME_TEXT: f32 = 12.5;
const SMALL_TEXT: f32 = 11.0;
const BAR_TEXT: f32 = 11.8;
const TAG_TEXT: f32 = 11.5;
const TIP_TEXT: f32 = 12.5;
const NAME_LEFT: i32 = 14;
const NAME_GAP: i32 = 10;
const TITLE_ICON: i32 = 16;
const TITLE_LINE: f32 = 1.8;
const BUTTON_LINE: f32 = 1.6;
const TOOL_ICON: i32 = 18;
const TOOL_LINE: f32 = 2.0;
const CELL_RADIUS: f32 = 8.0;
const PAIR_ICON: i32 = 16;
const FRAME_ICON: i32 = 14;
const TRACE: Size = Size { width: 10, height: 2 };
const TRACE_GAP: i32 = 3;
const SWATCH_DOT: i32 = 14;
const RAINBOW: f32 = 15.5;
const RAINBOW_GAP: f32 = 1.25;
const OWN_DOT: f32 = 8.5;
const RING_GAP: i32 = 2;
const RING_REACH: i32 = 4;
const SIZE_DOTS: [f32; 3] = [4.0, 7.0, 11.0];
const SMALL_RADIUS: f32 = 6.0;
const PICTURE_RADIUS: i32 = 3;
const OUTLINE_WIDTH: f32 = 1.65;
const OUTLINE_DASH: f32 = 5.0;
const GRIP_LINE: f32 = 1.5;
const PLAY_ICON: i32 = 26;
const HAIRLINE: f32 = 1.0;
const FRAME_LINE: f32 = 2.0;
const FRAME_RADIUS: f32 = 4.0;
const GRIP: Size = Size { width: 2, height: 22 };
const WAVE_BAR: i32 = 2;
const WAVE_REACH: f32 = 8.0;
const BAR_END: i32 = 6;
const BAR_PADDING: i32 = 10;
const BAR_ICON: i32 = 13;
const BAR_ICON_GAP: i32 = 7;
const BAR_LINE: f32 = 2.2;
const TICK_REACH: i32 = 60;
const SOUND_ICON: i32 = 16;
const TRACK_ICON: i32 = 14;
const GAP_ICON: i32 = 14;
const BUBBLE_PADDING: i32 = 8;
const BUBBLE_HEIGHT: i32 = 22;
const BUBBLE_RISE: i32 = 8;
const BUBBLE_MARGIN: i32 = 24;
const MARK_LINE: f32 = 2.2;
const ICON_LINE: f32 = 1.6;
const TIP_PADDING: i32 = 13;
const TIP_HEIGHT: i32 = 32;
const TIP_GAP: i32 = 6;

pub struct Colors {
    pub text: Color,
    pub well: Color,
    pub empty_strip: u32,
    bar: Color,
    line: Color,
    desk: Color,
    muted: Color,
    hover: Color,
    chosen: Color,
    chosen_icon: Color,
    sky: Color,
    wave: Color,
    veil: Tint,
    head: Color,
    button: Color,
    button_hover: Color,
    button_edge: Color,
    kept: Color,
    side_sign: Color,
    tag: Color,
    tag_ink: Color,
    silent_wave: Color,
    bar_ground: Color,
    bar_opacity: u8,
}

const DARK: Colors = Colors {
    text: dark_theme::TEXT,
    well: dark_theme::WELL,
    empty_strip: dark_theme::RAISED.opaque(),
    bar: dark_theme::GROUND,
    line: dark_theme::LINE,
    desk: dark_theme::DESK,
    muted: dark_theme::MUTED,
    hover: dark_theme::HOVERED,
    chosen: dark_theme::CHOSEN,
    chosen_icon: dark_theme::CHOSEN_TEXT,
    sky: rgb(0x60A5FA),
    wave: dark_theme::DIMMED,
    veil: Tint { color: dark_theme::WELL, opacity: 184 },
    head: WHITE,
    button: dark_theme::RAISED,
    button_hover: dark_theme::RAISED_HOVERED,
    button_edge: dark_theme::EDGE,
    kept: rgb(0xDCEBFF),
    side_sign: dark_theme::DIMMED,
    tag: dark_theme::SURFACE,
    tag_ink: dark_theme::LABEL,
    silent_wave: dark_theme::DIMMED,
    bar_ground: BLACK,
    bar_opacity: 0x82,
};

const LIGHT: Colors = Colors {
    text: light_theme::TEXT,
    well: light_theme::SURFACE,
    empty_strip: light_theme::WELL.opaque(),
    bar: light_theme::GROUND,
    line: light_theme::LINE,
    desk: light_theme::DESK,
    muted: light_theme::MUTED,
    hover: light_theme::HOVERED,
    chosen: light_theme::CHOSEN,
    chosen_icon: light_theme::CHOSEN_TEXT,
    sky: rgb(0x2563EB),
    wave: light_theme::DIMMED,
    veil: Tint { color: light_theme::GROUND, opacity: 199 },
    head: light_theme::TEXT,
    button: light_theme::RAISED,
    button_hover: light_theme::RAISED_HOVERED,
    button_edge: light_theme::EDGE,
    kept: light_theme::CHOSEN_TEXT,
    side_sign: light_theme::DIMMED,
    tag: light_theme::SURFACE,
    tag_ink: light_theme::LABEL,
    silent_wave: light_theme::DIMMED,
    bar_ground: WHITE,
    bar_opacity: 0x38,
};

pub fn colors_for(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

pub struct Reel<'a> {
    pub picture: Option<&'a Frame>,
    pub strip: &'a Image,
    pub loudness: &'a [f32],
}

pub struct VideoPainter {
    pub plain: Rc<Fonts>,
    pub strong: Rc<Fonts>,
    pub scale: Scale,
    pub colors: &'static Colors,
    pub chrome: ChromePainter,
}

struct Brush<'a> {
    scene: &'a mut Frame,
    origin: Point,
    painter: &'a VideoPainter,
}

type Letters<'a> = (&'a Fonts, f32, Color);

impl Brush<'_> {
    fn canvas(&mut self) -> ChromeCanvas<'_> {
        ChromeCanvas::new(self.scene, self.origin)
    }

    fn fill(&mut self, area: Rect, radius: f32, tint: Tint) {
        if self.sees(area) {
            self.canvas().fill_rounded(area, radius, tint);
        }
    }

    fn color(&mut self, area: Rect, color: Color) {
        self.fill(area, 0.0, Tint::opaque(color));
    }

    fn icon(&mut self, icon: Icon, area: Rect, tint: Tint, line: f32) {
        if self.sees(area) {
            self.canvas().icon_lined(icon, area, tint, line);
        }
    }

    fn letter(
        &self,
        (fonts, height, color): Letters,
        write: fn(HDC, &str, Rect, HFONT, COLORREF),
        (text, area): (&str, Rect),
    ) {
        if !self.sees(area) {
            return;
        }

        let dc = self.scene.dc();
        let font = fonts.font(self.painter.text_px(height));
        with_viewport(dc, self.origin, || write(dc, text, area, font, colorref(color)));
    }

    fn left(&self, letters: Letters, text: &str, area: Rect) {
        self.letter(letters, write_left, (text, area));
    }

    fn middle(&self, letters: Letters, text: &str, area: Rect) {
        self.letter(letters, write_centered, (text, area));
    }

    fn picture(&mut self, picture: &Frame, at: Point, radius: i32) {
        let area = Rect::sized(at, picture.size());
        let corners = area.corners().map(|corner| Rect::sized(corner, Size::default()).inflated(radius));
        let square: Vec<Rect> = corners.into_iter().filter_map(|corner| corner.intersection(area)).collect();

        let seen = self.seen();

        for piece in area.without(&square).into_iter().filter_map(|piece| piece.intersection(seen)) {
            let origin = self.origin.translated(at.opposite());
            self.scene.copy_area(picture, piece.translated(at.opposite()), origin, std::convert::identity);
        }

        for corner in square {
            let Ok(piece) = picture.region(corner.translated(at.opposite())) else {
                continue;
            };

            self.inside(corner, |part| {
                part.canvas().picture_within(&piece.image(), corner.origin(), (area, radius as f32));
            });
        }
    }

    fn seen(&self) -> Rect {
        Rect::sized(self.origin, self.scene.size())
    }

    fn sees(&self, area: Rect) -> bool {
        area.inflated(EDGE_REACH).intersection(self.seen()).is_some()
    }

    fn cast(&mut self, area: Rect, radius: i32, shadow: &Shadow) {
        let scale = self.painter.scale;

        for band in self.seen().without(&[area.deflated(radius)]) {
            cast_shadow(self.scene, (band, self.origin), area, (shadow, scale));
        }
    }

    fn inside(&mut self, area: Rect, paint: impl FnOnce(&mut Brush)) {
        let Some(seen) = area.intersection(self.seen()) else {
            return;
        };

        if seen == self.seen() {
            return paint(self);
        }

        let Ok(mut part) = self.scene.region(seen.translated(self.origin.opposite())) else {
            return;
        };

        paint(&mut Brush {
            scene: &mut part,
            origin: seen.origin(),
            painter: self.painter,
        });
        let from = self.origin.translated(seen.origin().opposite());
        self.scene.copy_area(&part, part.bounds(), from, std::convert::identity);
    }
}

impl VideoPainter {
    fn px(&self, logical: i32) -> i32 {
        self.scale.px(logical)
    }

    fn exact(&self, logical: f32) -> f32 {
        self.scale.exact_px(logical)
    }

    fn hairline(&self) -> f32 {
        self.exact(HAIRLINE).floor()
    }

    fn text_px(&self, height: f32) -> i32 {
        self.exact(height).round() as i32
    }

    fn plain(&self, height: f32, color: Color) -> Letters<'_> {
        (&self.plain, height, color)
    }

    fn strong(&self, height: f32, color: Color) -> Letters<'_> {
        (&self.strong, height, color)
    }

    fn wide(&self, text: &str, height: f32) -> i32 {
        self.plain.measure(text, self.text_px(height)).width
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, editor: &VideoEditor, reel: Reel) {
        let mut brush = Brush { scene, origin, painter: self };
        let layout = editor.layout();
        let dirty = brush.seen();
        dirty.without(&[layout.desk()]).into_iter().for_each(|piece| brush.color(piece, self.colors.bar));
        let is_dirty = |area: Rect| area.intersection(dirty).is_some();

        if is_dirty(layout.desk()) {
            self.paint_desk(&mut brush, editor, reel.picture);
        }

        if is_dirty(layout.title()) {
            self.paint_title(&mut brush, editor);
        }

        if is_dirty(layout.column()) {
            self.paint_column(&mut brush, editor);
        }

        if is_dirty(layout.panel_line().union(layout.transport())) {
            self.paint_transport(&mut brush, editor);
        }

        if is_dirty(layout.panel()) {
            self.paint_timeline(&mut brush, editor, &reel);
        }

        self.paint_notice(&mut brush, editor);
        editor.color_chrome().iter().for_each(|colors| self.chrome.paint_colors(brush.scene, origin, colors));
        self.paint_bubble(&mut brush, editor);
        self.paint_tip(&mut brush, editor);
    }

    fn paint_desk(&self, brush: &mut Brush, editor: &VideoEditor, picture: Option<&Frame>) {
        let (layout, area) = (editor.layout(), editor.layout().picture());

        brush.inside(layout.desk(), |desk| {
            let hidden = area.deflated(self.px(PICTURE_RADIUS));
            desk.seen().without(&[hidden]).into_iter().for_each(|piece| desk.color(piece, self.colors.desk));
            desk.cast(area, self.px(PICTURE_RADIUS), &PICTURE_SHADOW);

            match picture {
                Some(picture) => desk.picture(picture, area.origin(), self.px(PICTURE_RADIUS)),
                None => desk.fill(area, self.px(PICTURE_RADIUS) as f32, Tint::opaque(BLACK)),
            }
        });

        let Some(outline) = editor.picked_outline() else {
            return;
        };

        let dashes = Dashes {
            width: self.exact(OUTLINE_WIDTH),
            length: self.exact(OUTLINE_DASH),
        };
        brush.canvas().outline_dashed(outline, 0.0, Tint::opaque(BLUE), dashes);

        for grip in editor.picked_grips() {
            brush.fill(grip, CIRCLE, Tint::opaque(WHITE));
            brush.canvas().outline_rounded(grip, CIRCLE, Tint::opaque(BLUE), self.exact(GRIP_LINE));
        }
    }

    fn paint_title(&self, brush: &mut Brush, editor: &VideoEditor) {
        let layout = editor.layout();
        let title = layout.title();
        let over_the_column = Rect { right: layout.column().right, ..title };
        let icon = centered_square(over_the_column, self.px(TITLE_ICON));
        brush.icon(icons::RECORD, icon, Tint::opaque(self.colors.muted), self.exact(TITLE_LINE) * 2.0 / 3.0);

        let buttons = editor.window_buttons();
        let color = [self.colors.muted, self.colors.text][usize::from(editor.is_active())];
        let (name, details) = (editor.name(), editor.details());
        let left = over_the_column.right + self.px(NAME_LEFT);
        let end = buttons[2].1.left - self.px(NAME_GAP);
        let area = Rect {
            left,
            right: (left + self.wide(&name, NAME_TEXT)).min(end),
            ..title
        };
        brush.left(self.plain(NAME_TEXT, color), &name, area);
        let after = Rect { left: area.right + self.px(NAME_GAP), right: end, ..title };
        brush.left(self.plain(NAME_TEXT, self.colors.muted), &details, after);

        for (control, area) in buttons {
            self.paint_window_button(brush, editor, control, area);
        }
    }

    fn paint_window_button(&self, brush: &mut Brush, editor: &VideoEditor, control: Control, area: Rect) {
        let is_hovered = editor.hovered() == Some(control);
        let is_closing = control == Control::Close;

        let icon = match control {
            Control::Minimize => icons::MINUS,
            Control::Maximize => icons::MAXIMIZE,
            _ => icons::CLOSE,
        };

        if is_hovered {
            brush.color(area, [self.colors.hover, CLOSE_HOVER][usize::from(is_closing)]);
        }

        let ink = [self.colors.text, WHITE][usize::from(is_hovered && is_closing)];
        let line = self.exact(BUTTON_LINE) * 2.0 / 3.0;
        brush.icon(icon, centered_square(area, self.px(TITLE_ICON)), Tint::opaque(ink), line);
    }

    fn paint_column(&self, brush: &mut Brush, editor: &VideoEditor) {
        editor.dividers().into_iter().for_each(|divider| brush.color(divider, self.colors.line));

        for (control, area) in editor.column() {
            match control {
                Control::Tool(index) => self.paint_tool(brush, editor, index, area),
                Control::Variant(index) => self.paint_variant(brush, editor, index, area),
                Control::Color(index) => self.paint_swatch(brush, editor, index, area),
                Control::AnyColor => self.paint_rainbow(brush, editor, area),
                Control::Size(index) => self.paint_size(brush, editor, index, area),
                _ => self.paint_foot(brush, editor, control, area),
            }
        }
    }

    fn paint_cell(&self, brush: &mut Brush, area: Rect, radius: f32, [is_chosen, is_hovered]: [bool; 2]) -> Color {
        let background = match (is_chosen, is_hovered) {
            (true, _) => Some(self.colors.chosen),
            (false, true) => Some(self.colors.hover),
            (false, false) => None,
        };

        background.into_iter().for_each(|color| brush.fill(area, self.exact(radius), Tint::opaque(color)));

        [self.colors.text, self.colors.chosen_icon][usize::from(is_chosen)]
    }

    fn paint_tool(&self, brush: &mut Brush, editor: &VideoEditor, index: usize, area: Rect) {
        let is_hovered = editor.hovered() == Some(Control::Tool(index));
        let face = editor.face(index);
        let ink = self.paint_cell(brush, area, CELL_RADIUS, [face == editor.tool(), is_hovered]);
        let (side, gap) = (self.px(TOOL_ICON), self.px(TRACE_GAP));
        let trace = Size { width: self.px(TRACE.width), height: self.px(TRACE.height) };
        let pile = centered(area, Size { width: side, height: side + gap + trace.height });
        let icon = Rect { bottom: pile.top + side, ..pile };
        let drawn = face.map_or(icons::POINTER, tool_icon);
        brush.icon(drawn, icon, Tint::opaque(ink), self.exact(TOOL_LINE) * 0.75);

        if let Some(tool) = face.filter(|tool| has_color(*tool)) {
            let line = centered(Rect { top: pile.bottom - trace.height, bottom: pile.bottom, ..area }, trace);
            brush.fill(line, CIRCLE, Tint::opaque(editor.style_of(tool).color));
        }

        if has_others(TOOLS[index]) {
            let mark = more_mark_in(area, self.scale);
            brush.canvas().icon_filled(icons::CORNER, mark, Tint::opaque(self.colors.muted));
        }
    }

    fn paint_variant(&self, brush: &mut Brush, editor: &VideoEditor, index: usize, area: Rect) {
        let tool = editor.variants()[index];
        let states = [editor.tool() == Some(tool), editor.hovered() == Some(Control::Variant(index))];
        let ink = self.paint_cell(brush, area, SMALL_RADIUS, states);
        let line = self.exact(PAIR_ICON as f32) / icons::GRID * icons::STROKE_WIDTH;
        brush.icon(tool_icon(tool), centered_square(area, self.px(PAIR_ICON)), Tint::opaque(ink), line);
    }

    fn paint_swatch(&self, brush: &mut Brush, editor: &VideoEditor, index: usize, area: Rect) {
        let dot = centered_square(area, self.px(SWATCH_DOT));

        match editor.chosen_color() == Some(PALETTE[index]) {
            true => self.paint_ring(brush, dot),
            false => brush.fill(dot.inflated(self.px(1)), CIRCLE, SWATCH_EDGE),
        }

        brush.fill(dot, CIRCLE, Tint::opaque(PALETTE[index]));
    }

    fn paint_ring(&self, brush: &mut Brush, dot: Rect) {
        brush.fill(dot.inflated(self.px(RING_REACH)), CIRCLE, Tint::opaque(self.colors.chosen_icon));
        brush.fill(dot.inflated(self.px(RING_GAP)), CIRCLE, Tint::opaque(self.colors.bar));
    }

    fn paint_rainbow(&self, brush: &mut Brush, editor: &VideoEditor, area: Rect) {
        if editor.has_a_color_of_its_own() {
            self.paint_ring(brush, centered_square(area, self.px(SWATCH_DOT)));
        }

        let mut canvas = brush.canvas();
        canvas.fill_rainbow(area, self.exact(RAINBOW));
        canvas.fill_circle(area, self.exact(OWN_DOT + 2.0 * RAINBOW_GAP), Tint::opaque(self.colors.bar));
        canvas.fill_circle(area, self.exact(OWN_DOT), Tint::opaque(editor.shown_own_color()));
    }

    fn paint_size(&self, brush: &mut Brush, editor: &VideoEditor, index: usize, area: Rect) {
        let is_hovered = editor.hovered() == Some(Control::Size(index));
        let ink = self.paint_cell(brush, area, SMALL_RADIUS, [editor.chosen_size() == Some(index), is_hovered]);
        brush.canvas().fill_circle(area, self.exact(SIZE_DOTS[index]), Tint::opaque(ink));
    }

    fn paint_foot(&self, brush: &mut Brush, editor: &VideoEditor, control: Control, area: Rect) {
        let icon = match control {
            Control::Undo => icons::UNDO,
            Control::Redo => icons::REDO,
            _ => icons::TRASH,
        };

        let ink = self.colors.text;
        self.paint_icon_button(brush, editor, (control, area), (icon, TOOL_ICON, ink));
    }

    fn paint_icon_button(
        &self,
        brush: &mut Brush,
        editor: &VideoEditor,
        (control, area): (Control, Rect),
        (icon, side, ink): (Icon, i32, Color),
    ) {
        let is_dim = editor.is_dim(control);
        let is_hovered = editor.hovered() == Some(control) && !is_dim;
        self.paint_cell(brush, area, CELL_RADIUS, [false, is_hovered]);
        let tint = Tint {
            color: ink,
            opacity: [FULL_OPACITY, DIM][usize::from(is_dim)],
        };
        let line = self.exact(side as f32) / icons::GRID * icons::STROKE_WIDTH;
        brush.icon(icon, centered_square(area, self.px(side)), tint, line);
    }

    fn paint_transport(&self, brush: &mut Brush, editor: &VideoEditor) {
        let row = editor.transport();
        let [now, total] = &row.clock;
        brush.color(editor.layout().panel_line(), self.colors.line);
        self.paint_play(brush, editor, row.play);
        self.paint_frame_steps(brush, editor, row.frames);
        brush.left(self.plain(CLOCK_TEXT, self.colors.text), &now.0, now.1);
        brush.left(self.plain(CLOCK_TEXT, self.colors.muted), &total.0, total.1);
        brush.color(row.divider, self.colors.line);
        let inks = [self.colors.kept, self.colors.muted];

        for ((words, area), ink) in
            [&row.kept, &row.hint].into_iter().zip(inks).filter_map(|(piece, ink)| Some((piece.as_ref()?, ink)))
        {
            brush.left(self.plain(HINT_TEXT, ink), words, *area);
        }

        row.picked.iter().for_each(|picked| self.paint_picked(brush, editor, picked));
        self.paint_endings(brush, editor, &row);
    }

    fn paint_play(&self, brush: &mut Brush, editor: &VideoEditor, area: Rect) {
        if editor.hovered() == Some(Control::Play) {
            brush.fill(area, CIRCLE, Tint::opaque(self.colors.hover));
        }

        let (icon, ink) = (centered_square(area, self.px(PLAY_ICON)), Tint::opaque(self.colors.text));
        let line = self.exact(PLAY_ICON as f32) / icons::GRID * icons::STROKE_WIDTH;

        match editor.is_playing() {
            true => brush.icon(icons::PAUSE, icon, ink, line),
            false => brush.canvas().icon_solid(icons::RESUME, icon, ink, line),
        }
    }

    fn paint_frame_steps(&self, brush: &mut Brush, editor: &VideoEditor, areas: [Rect; 2]) {
        let steps = [(Neighbor::Previous, icons::PREVIOUS_FRAME), (Neighbor::Next, icons::NEXT_FRAME)];

        for ((to, icon), area) in steps.into_iter().zip(areas) {
            let is_hovered = editor.hovered() == Some(Control::Frame(to));
            let ink = self.paint_cell(brush, area, CELL_RADIUS, [false, is_hovered]);
            brush.icon(icon, centered_square(area, self.px(FRAME_ICON)), Tint::opaque(ink), self.exact(ICON_LINE));
        }
    }

    fn paint_button(&self, brush: &mut Brush, area: Rect, [fill, edge]: [Color; 2]) {
        brush.fill(area, CIRCLE, Tint::opaque(fill));
        brush.canvas().outline_rounded(area, CIRCLE, Tint::opaque(edge), self.hairline());
    }

    fn quiet(&self, editor: &VideoEditor, control: Control) -> [Color; 2] {
        let is_lit = editor.hovered() == Some(control) && !editor.is_dim(control);

        [[self.colors.button, self.colors.button_hover][usize::from(is_lit)], self.colors.button_edge]
    }

    fn paint_picked(&self, brush: &mut Brush, editor: &VideoEditor, picked: &PickedPieces) {
        picked.name.iter().for_each(|(name, area)| brush.left(self.strong(TEXT, self.colors.text), name, *area));
        picked.stay.iter().for_each(|(words, area)| {
            brush.left(self.plain(TEXT, self.colors.muted), words, *area);
        });
        self.paint_button(brush, picked.whole.1, self.quiet(editor, Control::Whole));
        brush.middle(self.plain(TEXT, self.colors.text), &picked.whole.0, picked.whole.1);

        if let Some(field) = picked.field {
            brush.fill(field, self.exact(SMALL_RADIUS), Tint::opaque(self.colors.well));
            let line = Tint::opaque(self.colors.line);
            brush.canvas().outline_rounded(field, self.exact(SMALL_RADIUS), line, self.hairline());
        }
    }

    fn paint_endings(&self, brush: &mut Brush, editor: &VideoEditor, row: &Transport) {
        let copy = &row.copy;
        let text = self.plain(BUTTON_TEXT, self.colors.text);
        let save = (editor.texts().video_editor.save, row.save);
        let save_fill = [SAVE_FILL, SAVE_HOVER][usize::from(editor.hovered() == Some(Control::Save))];

        self.paint_button(brush, copy.1, self.quiet(editor, Control::Copy));
        self.paint_words_with(brush, editor, icons::COPY, (&copy.0, copy.1), text);

        for (ending, (words, area)) in [(Control::Shrink, &row.shrink), (Control::Gif, &row.gif)] {
            self.paint_button(brush, *area, self.quiet(editor, ending));
            brush.middle(text, words, *area);
        }

        self.paint_button(brush, save.1, [save_fill, BLUE]);
        self.paint_words_with(brush, editor, icons::SAVE, save, self.plain(BUTTON_TEXT, WHITE));

        let endings = [
            (Control::Copy, copy.1),
            (Control::Shrink, row.shrink.1),
            (Control::Gif, row.gif.1),
            (Control::Save, save.1),
        ];

        for (ending, area) in endings {
            self.paint_progress(brush, editor, ending, area);
            self.dim(brush, editor.is_dim(ending), area);
        }
    }

    fn paint_words_with(
        &self,
        brush: &mut Brush,
        editor: &VideoEditor,
        icon: Icon,
        (words, area): (&str, Rect),
        letters: Letters,
    ) {
        let [mark, place] = icon_and_words(editor.layout(), area, self.wide(words, letters.1));
        let line = self.exact(ICON_LINE * BUTTON_ICON as f32 / icons::GRID);
        brush.icon(icon, mark, Tint::opaque(letters.2), line);
        brush.left(letters, words, place);
    }

    fn dim(&self, brush: &mut Brush, is_dim: bool, area: Rect) {
        if is_dim {
            let gone = FULL_OPACITY - DIM;
            brush.fill(area.inflated(self.px(1)), 0.0, Tint { color: self.colors.bar, opacity: gone });
        }
    }

    fn paint_progress(&self, brush: &mut Brush, editor: &VideoEditor, ending: Control, area: Rect) {
        let Some(done) = editor.progress_of(ending) else {
            return;
        };

        let right = area.left + (area.width() as f32 * done).round() as i32;
        let words = percent_of(done);
        let [place, cancel] = words_and_cancel(editor.layout(), area, self.wide(&words, BUTTON_TEXT));
        let line = self.exact(ICON_LINE * CANCEL_ICON as f32 / icons::GRID);
        brush.fill(area, CIRCLE, Tint::opaque(SAVING_FILL));
        brush.inside(Rect { right, ..area }, |part| part.fill(area, CIRCLE, Tint::opaque(SAVE_FILL)));
        brush.canvas().outline_rounded(area, CIRCLE, Tint::opaque(BLUE), self.hairline());
        brush.left(self.plain(BUTTON_TEXT, WHITE), &words, place);
        brush.icon(icons::CLOSE, cancel, Tint::opaque(WHITE), line);
    }

    fn paint_timeline(&self, brush: &mut Brush, editor: &VideoEditor, reel: &Reel) {
        let layout = editor.layout();
        self.paint_ticks(brush, editor);
        brush.canvas().picture_in(reel.strip, layout.strip().origin(), layout.strip(), self.exact(SMALL_RADIUS));
        self.paint_wave(brush, editor, reel.loudness);
        self.paint_cut(brush, editor);
        self.paint_silent_tag(brush, editor);
        self.paint_lanes(brush, editor);
        self.paint_track_icons(brush, editor);
        self.paint_head(brush, editor);
    }

    fn paint_ticks(&self, brush: &mut Brush, editor: &VideoEditor) {
        let (layout, reach) = (editor.layout(), self.px(TICK_REACH));
        let ruler = layout.ruler();

        if !brush.sees(ruler) {
            return;
        }

        let letters = self.plain(SMALL_TEXT, self.colors.muted);
        let line = self.plain.measure("0", self.text_px(SMALL_TEXT)).height;
        let top = ruler.top + self.px(1);

        let near = |x: i32| Rect { left: x - reach, right: x + reach, ..ruler };

        for (at, x) in layout.ticks().into_iter().map(|at| (at, layout.x_of(at))).filter(|(_, x)| brush.sees(near(*x)))
        {
            let words = clock_of(at);
            let width = self.wide(&words, SMALL_TEXT);
            let left = (x - width / 2).clamp(ruler.left, ruler.right - width);
            let area = Rect { left, top, right: left + reach, bottom: top + line };
            brush.left(letters, &words, area);
        }
    }

    fn paint_wave(&self, brush: &mut Brush, editor: &VideoEditor, loudness: &[f32]) {
        let wave = editor.layout().wave();
        let is_heard = editor.has_sound() && !editor.is_silent();
        let (loudness, ink) = match is_heard {
            true => (loudness, self.colors.wave),
            false => (&[][..], self.colors.silent_wave),
        };
        let radius = self.exact(SMALL_RADIUS);

        brush.inside(wave, |part| {
            let rounded_below = Rect { top: wave.top - self.px(WAVE_BAR + BAR_END), ..wave };
            part.fill(rounded_below, radius, Tint::opaque(self.colors.well));

            for (index, left) in (wave.left..wave.right).step_by(self.px(WAVE_STEP) as usize).enumerate() {
                let bars = wave.width() / self.px(WAVE_STEP);
                let reach =
                    self.exact(1.0 + WAVE_REACH * loudest(loudness, index, bars as usize).sqrt()).round() as i32;
                let (left, middle) = (left + self.px(1), wave.center().y);
                let bar = Rect {
                    left,
                    top: middle - reach,
                    right: left + self.px(WAVE_BAR),
                    bottom: middle + reach,
                };
                part.fill(bar, 0.0, Tint::opaque(ink));
            }
        });
    }

    fn paint_cut(&self, brush: &mut Brush, editor: &VideoEditor) {
        let kept = editor.montage().kept_from(0);

        for veil in editor.layout().veils(&kept).into_iter().filter(|veil| !veil.is_empty()) {
            brush.fill(veil, 0.0, self.colors.veil);
        }

        for (index, area) in editor.gap_buttons() {
            let [fill, edge] = self.quiet(editor, Control::BringBack(index));
            let line = ICON_LINE * GAP_ICON as f32 / icons::GRID;
            self.paint_button(brush, area, [fill, edge]);
            brush.icon(
                icons::UNDO,
                centered_square(area, self.px(GAP_ICON)),
                Tint::opaque(self.colors.text),
                self.exact(line),
            );
        }

        kept.into_iter().for_each(|piece| self.paint_kept(brush, editor.layout(), piece));
    }

    fn paint_kept(&self, brush: &mut Brush, layout: &EditorLayout, piece: Stay) {
        let blue = Tint::opaque(BLUE);
        let (radius, line) = (self.exact(FRAME_RADIUS), self.exact(FRAME_LINE));
        brush.canvas().outline_rounded(layout.kept_frame(piece), radius, blue, line);

        let [start, end] = layout.cut_handles(piece);
        let inner = [Rect { left: start.center().x, ..start }, Rect { right: end.center().x, ..end }];

        for (handle, inner) in [start, end].into_iter().zip(inner) {
            brush.fill(handle, self.exact(SMALL_RADIUS), blue);
            brush.fill(inner, 0.0, blue);
            let grip = Size { width: self.px(GRIP.width), height: self.px(GRIP.height) };
            brush.fill(centered(handle, grip), CIRCLE, Tint::opaque(WHITE));
        }
    }

    fn paint_silent_tag(&self, brush: &mut Brush, editor: &VideoEditor) {
        let Some(tag) = self.silent_tag(editor) else {
            return;
        };

        brush.fill(tag, CIRCLE, Tint::opaque(self.colors.tag));
        brush.middle(self.plain(TAG_TEXT, self.colors.tag_ink), editor.texts().video_editor.silent, tag);
    }

    fn silent_tag(&self, editor: &VideoEditor) -> Option<Rect> {
        if editor.has_sound() && !editor.is_silent() {
            return None;
        }

        let width = self.wide(editor.texts().video_editor.silent, TAG_TEXT);
        let kept = editor.montage().kept_from(0);

        kept.into_iter().find_map(|piece| editor.layout().silent_tag(piece, width))
    }

    fn paint_lanes(&self, brush: &mut Brush, editor: &VideoEditor) {
        brush.inside(editor.layout().lanes(), |lanes| {
            editor.bars().iter().for_each(|bar| self.paint_bar(lanes, editor, bar));
            let thumb = editor.lanes_thumb();
            thumb.iter().for_each(|thumb| lanes.fill(*thumb, CIRCLE, Tint::opaque(self.colors.line)));
        });
    }

    fn paint_bar(&self, brush: &mut Brush, editor: &VideoEditor, bar: &Bar) {
        let shape = &editor.montage().clips[bar.index].shape;
        let color = shape.color().filter(|_| has_color(shape.tool())).unwrap_or(COVER_BAR);
        let (area, radius) = (bar.area, self.exact(SMALL_RADIUS));
        brush.fill(area, radius, Tint::opaque(self.colors.bar_ground));
        brush.fill(area, radius, Tint { color, opacity: self.colors.bar_opacity });

        let (edge, line) = match editor.is_picked(bar.index) {
            true => (self.colors.sky, FRAME_LINE),
            false => (color, HAIRLINE),
        };
        self.paint_bar_words(brush, bar, tool_icon(shape.tool()));
        brush.canvas().outline_rounded(area, radius, Tint::opaque(edge), self.exact(line));
    }

    fn paint_bar_words(&self, brush: &mut Brush, bar: &Bar, icon: Icon) {
        let (side, padding) = (self.px(BAR_ICON), self.px(BAR_PADDING));
        let corner = Point {
            x: bar.area.left + padding,
            y: bar.area.top + (bar.area.height() - side) / 2,
        };
        let words = Rect {
            left: corner.x + side + self.px(BAR_ICON_GAP),
            right: bar.area.right - self.px(BAR_END),
            ..bar.area
        };

        brush.inside(Rect { right: words.right, ..bar.area }, |part| {
            let place = Rect::sized(corner, Size { width: side, height: side });
            let line = self.exact(BAR_LINE) * BAR_ICON as f32 / icons::GRID;
            part.icon(icon, place, Tint::opaque(self.colors.text), line);
        });
        brush.left(self.plain(BAR_TEXT, self.colors.text), &bar.name, words);
    }

    fn paint_track_icons(&self, brush: &mut Brush, editor: &VideoEditor) {
        let layout = editor.layout();
        let line = ICON_LINE * TRACK_ICON as f32 / icons::GRID;

        brush.icon(icons::PEN, layout.lanes_icon(), Tint::opaque(self.colors.side_sign), self.exact(line));
        self.paint_scissors(brush, editor);

        let is_heard = editor.has_sound() && !editor.is_silent();
        let icon = [icons::SPEAKER_OFF, icons::SPEAKER][usize::from(is_heard)];
        let button = layout.sound_button();
        let line = ICON_LINE * SOUND_ICON as f32 / icons::GRID;
        brush.fill(button, CIRCLE, Tint::opaque(self.quiet(editor, Control::Sound)[0]));
        brush.icon(
            icon,
            centered_square(button, self.px(SOUND_ICON)),
            Tint::opaque(self.colors.text),
            self.exact(line),
        );
        self.dim(brush, editor.is_dim(Control::Sound), button);
    }

    fn paint_scissors(&self, brush: &mut Brush, editor: &VideoEditor) {
        let button = editor.layout().scissors_button();
        let line = ICON_LINE * SOUND_ICON as f32 / icons::GRID;
        let (fill, ink) = match editor.is_on_a_gap() {
            true => (self.colors.chosen, self.colors.chosen_icon),
            false => (self.quiet(editor, Control::TakeOut)[0], self.colors.text),
        };
        brush.fill(button, CIRCLE, Tint::opaque(fill));
        brush.icon(icons::SCISSORS, centered_square(button, self.px(SOUND_ICON)), Tint::opaque(ink), self.exact(line));
        self.dim(brush, editor.is_dim(Control::TakeOut), button);
    }

    fn paint_head(&self, brush: &mut Brush, editor: &VideoEditor) {
        let (line, knob) = (editor.layout().head(editor.at()), editor.layout().head_knob(editor.at()));
        let head = Tint::opaque(self.colors.head);
        brush.fill(line.inflated(self.px(1)), 0.0, HEAD_EDGE);
        brush.fill(knob.inflated(self.px(1)), CIRCLE, HEAD_EDGE);
        brush.fill(line, 0.0, head);
        brush.fill(knob, CIRCLE, head);
    }

    fn paint_notice(&self, brush: &mut Brush, editor: &VideoEditor) {
        let Some(notice) = editor.notice_look() else {
            return;
        };

        let (words, place) = &notice.words;
        brush.cast(notice.area, notice.area.height() / 2, &NOTICE_SHADOW);
        self.paint_button(brush, notice.area, [dark_theme::SURFACE, dark_theme::LINE]);
        brush.left(self.plain(notice.text, NOTICE_INK), words, *place);
        notice.mark.iter().for_each(|mark| {
            let line = MARK_LINE * mark.width() as f32 / icons::GRID;
            brush.icon(icons::CHECK, *mark, Tint::opaque(CHECK_MARK), line);
        });
        notice.button.iter().for_each(|button| {
            self.paint_notice_button(brush, button, editor.hovered() == Some(button.form.control));
        });
    }

    fn paint_notice_button(&self, brush: &mut Brush, button: &NoticeButton, is_hovered: bool) {
        let (icon, fills, edge, ink) = match button.form.control {
            Control::SaveAndClose => (icons::SAVE, [SAVE_FILL, SAVE_HOVER], BLUE, WHITE),
            _ => (icons::FOLDER, [dark_theme::RAISED, dark_theme::RAISED_HOVERED], dark_theme::EDGE, NOTICE_INK),
        };
        let line = ICON_LINE * button.icon.width() as f32 / icons::GRID;
        self.paint_button(brush, button.area, [fills[usize::from(is_hovered)], edge]);
        brush.icon(icon, button.icon, Tint::opaque(ink), line);
        brush.left(self.plain(button.form.text, ink), button.form.words, button.words);
    }

    fn paint_bubble(&self, brush: &mut Brush, editor: &VideoEditor) {
        self.bubble(editor).iter().for_each(|(words, area)| self.paint_label(brush, words, *area));
    }

    fn bubble(&self, editor: &VideoEditor) -> Option<Piece> {
        let (words, at) = editor.bubble()?;
        let (ruler, margin) = (editor.layout().ruler(), self.px(BUBBLE_MARGIN));
        let middle = at.x.clamp(ruler.left + margin, ruler.right - margin);
        let width = self.wide(&words, TIP_TEXT) + 2 * self.px(BUBBLE_PADDING);
        let corner = Point { x: middle - width / 2, y: at.y - self.px(BUBBLE_RISE) };

        Some((words, Rect::sized(corner, Size { width, height: self.px(BUBBLE_HEIGHT) })))
    }

    fn paint_label(&self, brush: &mut Brush, words: &str, area: Rect) {
        let (radius, edge) = (self.exact(CELL_RADIUS), Tint::opaque(dark_theme::EDGE));
        brush.fill(area, radius, Tint::opaque(dark_theme::SURFACE));
        brush.canvas().outline_rounded(area, radius, edge, self.hairline());
        brush.middle(self.plain(TIP_TEXT, NOTICE_INK), words, area);
    }

    fn paint_tip(&self, brush: &mut Brush, editor: &VideoEditor) {
        let Some((words, control, over)) = editor.tip() else {
            return;
        };

        let (gap, middle) = (self.px(TIP_GAP), over.center());
        let size = Size {
            width: self.wide(&words, TIP_TEXT) + 2 * self.px(TIP_PADDING),
            height: self.px(TIP_HEIGHT),
        };
        let left = middle.x - size.width / 2;
        let corner = match control {
            Control::Minimize | Control::Maximize | Control::Close => Point { x: left, y: over.bottom + gap },
            _ if over.right <= editor.layout().column().right => {
                Point { x: over.right + gap, y: middle.y - size.height / 2 }
            }
            _ => Point { x: left, y: over.top - gap - size.height },
        };
        let window = Rect::sized(Point::default(), editor.layout().window).deflated(gap);
        self.paint_label(brush, &words, Rect::sized(corner, size).moved_inside(window));
    }
}

fn centered(area: Rect, size: Size) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - size.width + 1) / 2,
        y: area.top + (area.height() - size.height + 1) / 2,
    };

    Rect::sized(corner, size)
}

fn centered_square(area: Rect, side: i32) -> Rect {
    centered(area, Size { width: side, height: side })
}

fn loudest(loudness: &[f32], index: usize, bars: usize) -> f32 {
    let place = |bar: usize| bar * loudness.len() / bars.max(1);
    let end = place(index + 1).min(loudness.len());

    loudness.get(place(index).min(end)..end).unwrap_or_default().iter().copied().fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        infrastructure::fonts::CHROME_FACE,
        interface::{chrome_painter, settings_painter::tests::contrast},
    };

    const DESK: u32 = 0xFF2B_2D31;
    const APART_FROM_BLACK: f32 = 1.5;

    #[test]
    fn a_black_picture_stands_out_from_the_desk_both_editors_share() {
        for theme in [Theme::Dark, Theme::Light] {
            assert_eq!(colors_for(theme).desk.opaque(), chrome_painter::desk(theme));
            assert!(contrast(colors_for(theme).desk, BLACK) >= APART_FROM_BLACK);
        }
    }

    #[test]
    fn the_shadow_goes_on_behind_the_round_corners() {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        let painter = VideoPainter {
            plain: fonts.clone(),
            chrome: ChromePainter::new(fonts.clone(), Scale::from_dpi(96), Theme::Dark),
            strong: fonts,
            scale: Scale::from_dpi(96),
            colors: colors_for(Theme::Dark),
        };

        let mut scene = Frame::blank(Size { width: 300, height: 100 }).unwrap();
        scene.fill(scene.bounds(), Point::default(), DESK);
        let pill = Rect { left: 40, top: 30, right: 260, bottom: 62 };
        let mut brush = Brush {
            scene: &mut scene,
            origin: Point::default(),
            painter: &painter,
        };
        brush.cast(pill, pill.height() / 2, &NOTICE_SHADOW);

        let red = |x: i32, y: i32| (scene.pixels()[(y * 300 + x) as usize] >> 16 & 0xFF) as i32;
        let (outside, inside) = (red(pill.left - 1, pill.bottom - 1), red(pill.left, pill.bottom - 1));

        assert!(inside < 0x2B);
        assert!((outside - inside).abs() <= 2);
    }
}
