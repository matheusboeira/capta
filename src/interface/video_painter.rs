use std::rc::Rc;

use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{HDC, HFONT},
};

use super::{
    chrome_painter::{with_viewport, write_centered, write_left},
    picture_scene::{Shadow, cast_shadow},
};
use crate::{
    application::{
        ports::TextMeasure,
        video_editor::{Bar, Control, Notice, Saving, TOOLS, VideoEditor},
        video_layout::WAVE_STEP,
        video_transport::{BUTTON_TEXT, CLOCK_TEXT, PickedPieces, Piece, TEXT, Transport, icon_and_words},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        montage::clock_of,
        shapes::{Color, FULL_OPACITY, PALETTE, Stroke, Tool},
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Dashes, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::colorref,
        icons::{self, Icon},
        theme::Theme,
    },
};

const WHITE: Color = rgb(0xFFFFFF);
const BLACK: Color = rgb(0x000000);
const BLUE: Color = rgb(0x3B82F6);
const SAVE_FILL: Color = rgb(0x2563EB);
const SAVING_FILL: Color = rgb(0x33445F);
const LABEL: Color = rgb(0x1F1F1F);
const CHECK_MARK: Color = rgb(0x4ADE80);
const CLOSE_HOVER: Color = rgb(0xC42B1C);
const PIXELATE_BAR: Color = rgb(0x8A93A0);
const SWATCH_EDGE: Tint = Tint { color: rgb(0x80848C), opacity: 153 };
const HEAD_EDGE: Tint = Tint { color: BLACK, opacity: 64 };
const LABEL_EDGE: Tint = Tint { color: WHITE, opacity: 26 };
const DIM: u8 = 102;
const SILENT: u8 = 64;
const PICTURE_SHADOW: Shadow = Shadow { drop: 6, blur: 24, lip: 0, opacity: 0.35 };
const NOTICE_SHADOW: Shadow = Shadow { drop: 4, blur: 16, lip: 0, opacity: 0.35 };

const EDGE_REACH: i32 = 2;
const NAME_TEXT: i32 = 13;
const SMALL_TEXT: i32 = 11;
const NAME_LEFT: i32 = 14;
const NAME_GAP: i32 = 10;
const TITLE_ICON: i32 = 16;
const TITLE_LINE: f32 = 1.8;
const BUTTON_LINE: f32 = 1.6;
const TOOL_ICON: i32 = 18;
const TOOL_LINE: f32 = 2.0;
const CELL_RADIUS: f32 = 8.0;
const TRACE: Size = Size { width: 10, height: 2 };
const TRACE_GAP: i32 = 3;
const SWATCH_DOT: i32 = 14;
const RING_GAP: i32 = 2;
const RING_REACH: i32 = 4;
const SIZE_DOTS: [f32; 3] = [4.0, 7.0, 11.0];
const SMALL_RADIUS: f32 = 6.0;
const PICTURE_RADIUS: i32 = 3;
const OUTLINE_WIDTH: f32 = 1.65;
const OUTLINE_DASH: f32 = 5.0;
const GRIP_LINE: f32 = 1.5;
const PLAY_ICON: i32 = 22;
const ACTION_LINE: f32 = 1.9;
const HAIRLINE: f32 = 1.0;
const FRAME_LINE: f32 = 2.0;
const FRAME_RADIUS: f32 = 4.0;
const GRIP: Size = Size { width: 2, height: 22 };
const WAVE_BAR: i32 = 2;
const WAVE_REACH: f32 = 8.0;
const BAR_END: i32 = 6;
const BAR_PADDING: i32 = 11;
const BAR_ICON: i32 = 13;
const BAR_ICON_GAP: i32 = 6;
const BAR_LINE: f32 = 2.2;
const TICK_REACH: i32 = 60;
const SOUND_ICON: i32 = 17;
const BUBBLE_PADDING: i32 = 8;
const BUBBLE_HEIGHT: i32 = 22;
const BUBBLE_RISE: i32 = 8;
const BUBBLE_MARGIN: i32 = 24;
const NOTICE_HEIGHT: i32 = 32;
const NOTICE_PADDING: i32 = 14;
const NOTICE_GAP: i32 = 8;
const NOTICE_BOTTOM: i32 = 30;
const NOTICE_ICON: i32 = 14;
const NOTICE_LINE: f32 = 2.6;
const TIP_PADDING: i32 = 8;
const TIP_HEIGHT: i32 = 24;
const TIP_GAP: i32 = 6;
const TOOL_ICONS: [Icon; TOOLS.len()] = [
    icons::POINTER,
    icons::PEN,
    icons::ARROW,
    icons::RECTANGLE,
    icons::MARKER,
    icons::TEXT,
    icons::BADGE,
    icons::PIXELATE,
];

pub struct Colors {
    pub text: Color,
    pub well: Color,
    pub empty_strip: u32,
    bar: Color,
    line: Color,
    desk: Color,
    muted: Color,
    icon: Color,
    hover: Color,
    chosen: Color,
    chosen_hover: Color,
    chosen_icon: Color,
    quiet: Color,
    sky: Color,
    wave: Color,
    veil: Tint,
    head: Color,
    bar_opacity: u8,
}

const DARK: Colors = Colors {
    text: WHITE,
    well: rgb(0x171717),
    empty_strip: 0xFF36_3636,
    bar: rgb(0x202020),
    line: rgb(0x3B3B3B),
    desk: rgb(0x2B2D31),
    muted: rgb(0xA3A3A3),
    icon: rgb(0xC3C3C3),
    hover: rgb(0x393939),
    chosen: rgb(0x2E3D50),
    chosen_hover: rgb(0x33475F),
    chosen_icon: rgb(0x93C5FD),
    quiet: rgb(0x363636),
    sky: rgb(0x60A5FA),
    wave: rgb(0x7C8794),
    veil: Tint { color: rgb(0x171717), opacity: 189 },
    head: WHITE,
    bar_opacity: 0x40,
};

const LIGHT: Colors = Colors {
    text: rgb(0x1A1A1A),
    well: WHITE,
    empty_strip: 0xFFE2_E2E2,
    bar: rgb(0xF3F3F3),
    line: rgb(0xD6D6D6),
    desk: rgb(0xE3E5E9),
    muted: rgb(0x5D5D5D),
    icon: rgb(0x494949),
    hover: rgb(0xE4E4E4),
    chosen: rgb(0xDAE2F2),
    chosen_hover: rgb(0xCCD8F0),
    chosen_icon: rgb(0x1D4ED8),
    quiet: rgb(0xE2E2E2),
    sky: rgb(0x2563EB),
    wave: rgb(0x7D8794),
    veil: Tint { color: rgb(0xF3F3F3), opacity: 199 },
    head: rgb(0x1A1A1A),
    bar_opacity: 0x38,
};

const fn rgb(hex: u32) -> Color {
    Color {
        red: (hex >> 16) as u8,
        green: (hex >> 8) as u8,
        blue: hex as u8,
    }
}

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
}

struct Brush<'a> {
    scene: &'a mut Frame,
    origin: Point,
    painter: &'a VideoPainter,
}

type Letters<'a> = (&'a Fonts, i32, Color);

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
        let font = fonts.font(self.painter.scale.px(height));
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

    fn plain(&self, height: i32, color: Color) -> Letters<'_> {
        (&self.plain, height, color)
    }

    fn strong(&self, height: i32, color: Color) -> Letters<'_> {
        (&self.strong, height, color)
    }

    fn wide(&self, text: &str, height: i32) -> i32 {
        self.plain.measure(text, self.px(height)).width
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, editor: &VideoEditor, reel: Reel) {
        let mut brush = Brush { scene, origin, painter: self };
        let whole = Rect::sized(Point::default(), editor.layout().window);
        brush.color(whole, self.colors.bar);
        let layout = editor.layout();
        let dirty = brush.seen();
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

        if is_dirty(layout.panel()) {
            self.paint_transport(&mut brush, editor);
            self.paint_timeline(&mut brush, editor, &reel);
        }

        self.paint_notice(&mut brush, editor);
        self.paint_bubble(&mut brush, editor);
        self.paint_tip(&mut brush, editor);
    }

    fn paint_desk(&self, brush: &mut Brush, editor: &VideoEditor, picture: Option<&Frame>) {
        let (layout, area) = (editor.layout(), editor.layout().picture());

        brush.inside(layout.desk(), |desk| {
            desk.color(layout.desk(), self.colors.desk);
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
        brush.icon(icons::RECORD, icon, Tint::opaque(self.colors.sky), self.exact(TITLE_LINE) * 2.0 / 3.0);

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
        brush.left(self.plain(TEXT, self.colors.muted), &details, after);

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
                Control::Color(index) => self.paint_swatch(brush, editor, index, area),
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
        let ink = self.paint_cell(brush, area, CELL_RADIUS, [TOOLS[index] == editor.tool(), is_hovered]);
        let (side, gap) = (self.px(TOOL_ICON), self.px(TRACE_GAP));
        let trace = Size { width: self.px(TRACE.width), height: self.px(TRACE.height) };
        let pile = centered(area, Size { width: side, height: side + gap + trace.height });
        let icon = Rect { bottom: pile.top + side, ..pile };
        brush.icon(TOOL_ICONS[index], icon, Tint::opaque(ink), self.exact(TOOL_LINE) * 0.75);

        if let Some(tool) = TOOLS[index].filter(|tool| *tool != Tool::Stroke(Stroke::Pixelate)) {
            let line = centered(Rect { top: pile.bottom - trace.height, bottom: pile.bottom, ..area }, trace);
            brush.fill(line, CIRCLE, Tint::opaque(editor.style_of(tool).color));
        }
    }

    fn paint_swatch(&self, brush: &mut Brush, editor: &VideoEditor, index: usize, area: Rect) {
        let dot = centered_square(area, self.px(SWATCH_DOT));

        if editor.chosen_color() == Some(PALETTE[index]) {
            brush.fill(dot.inflated(self.px(RING_REACH)), CIRCLE, Tint::opaque(self.colors.chosen_icon));
            brush.fill(dot.inflated(self.px(RING_GAP)), CIRCLE, Tint::opaque(self.colors.bar));
        } else {
            brush.fill(dot.inflated(self.px(1)), CIRCLE, SWATCH_EDGE);
        }

        brush.fill(dot, CIRCLE, Tint::opaque(PALETTE[index]));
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
        brush.left(self.plain(CLOCK_TEXT, self.colors.text), &now.0, now.1);
        brush.left(self.plain(CLOCK_TEXT, self.colors.muted), &total.0, total.1);
        let is_over_the_kept = editor.hovered() == Some(Control::Kept);
        let kept = [self.colors.chosen, self.colors.chosen_hover][usize::from(is_over_the_kept)];
        self.paint_pill(brush, &row.kept, [kept, self.colors.chosen_icon]);
        brush.color(row.divider, self.colors.line);
        row.hint.iter().for_each(|(hint, area)| brush.left(self.plain(TEXT, self.colors.muted), hint, *area));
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

    fn paint_pill(&self, brush: &mut Brush, (words, area): &Piece, [background, ink]: [Color; 2]) {
        brush.fill(*area, CIRCLE, Tint::opaque(background));
        brush.middle(self.plain(TEXT, ink), words, *area);
    }

    fn quiet(&self, editor: &VideoEditor, control: Control) -> Color {
        [self.colors.quiet, self.colors.hover][usize::from(editor.hovered() == Some(control))]
    }

    fn paint_picked(&self, brush: &mut Brush, editor: &VideoEditor, picked: &PickedPieces) {
        brush.left(self.strong(TEXT, self.colors.text), &picked.name.0, picked.name.1);
        picked.stay.iter().for_each(|(words, area)| {
            brush.left(self.plain(TEXT, self.colors.muted), words, *area);
        });
        self.paint_pill(brush, &picked.whole, [self.quiet(editor, Control::Whole), self.colors.text]);

        if let Some(field) = picked.field {
            brush.fill(field, self.exact(SMALL_RADIUS), Tint::opaque(self.colors.well));
            let line = Tint::opaque(self.colors.line);
            brush.canvas().outline_rounded(field, self.exact(SMALL_RADIUS), line, self.exact(HAIRLINE));
        }
    }

    fn paint_endings(&self, brush: &mut Brush, editor: &VideoEditor, row: &Transport) {
        let (words, area) = &row.copy;
        brush.fill(*area, CIRCLE, Tint::opaque(self.quiet(editor, Control::Copy)));
        let [icon, place] = icon_and_words(editor.layout(), *area, self.wide(words, BUTTON_TEXT));
        brush.icon(icons::COPY, icon, Tint::opaque(self.colors.text), self.exact(ACTION_LINE) * 0.625);
        brush.left(self.plain(BUTTON_TEXT, self.colors.text), words, place);
        self.paint_gif(brush, editor, row.gif);
        self.paint_save(brush, editor, row.save);
    }

    fn paint_gif(&self, brush: &mut Brush, editor: &VideoEditor, area: Rect) {
        let is_dim = editor.is_dim(Control::Gif);
        let fill = [self.quiet(editor, Control::Gif), self.colors.quiet][usize::from(is_dim)];
        let ink = [self.colors.text, self.colors.muted][usize::from(is_dim)];
        brush.fill(area, CIRCLE, Tint::opaque(fill));

        if let Some(done) = editor.gif_progress() {
            self.paint_progress(brush, area, done);
        }

        let ink = [ink, WHITE][usize::from(editor.gif_progress().is_some())];
        brush.middle(self.plain(BUTTON_TEXT, ink), &editor.gif_words(), area);
    }

    fn paint_progress(&self, brush: &mut Brush, area: Rect, done: f32) {
        let right = area.left + (area.width() as f32 * done).round() as i32;
        brush.fill(area, CIRCLE, Tint::opaque(SAVING_FILL));
        brush.inside(Rect { right, ..area }, |part| part.fill(area, CIRCLE, Tint::opaque(SAVE_FILL)));
    }

    fn paint_save(&self, brush: &mut Brush, editor: &VideoEditor, area: Rect) {
        match editor.saving() {
            Saving::Working(done) => self.paint_progress(brush, area, done),
            Saving::Idle | Saving::Done => brush.fill(area, CIRCLE, Tint::opaque(SAVE_FILL)),
        }

        let words = editor.save_words();
        let width = self.strong.measure(&words, self.px(BUTTON_TEXT)).width;
        let [icon, place] = icon_and_words(editor.layout(), area, width);
        let shown = [icons::SAVE, icons::CHECK][usize::from(editor.saving() == Saving::Done)];
        brush.icon(shown, icon, Tint::opaque(WHITE), self.exact(ACTION_LINE) * 0.625);
        brush.left(self.strong(BUTTON_TEXT, WHITE), &words, place);
    }

    fn paint_timeline(&self, brush: &mut Brush, editor: &VideoEditor, reel: &Reel) {
        let layout = editor.layout();
        self.paint_ticks(brush, editor);
        brush.canvas().picture_in(reel.strip, layout.strip().origin(), layout.strip(), self.exact(SMALL_RADIUS));
        self.paint_wave(brush, editor, reel.loudness);
        self.paint_cut(brush, editor);
        self.paint_lanes(brush, editor);
        self.paint_track_icons(brush, editor);
        self.paint_head(brush, editor);
    }

    fn paint_ticks(&self, brush: &mut Brush, editor: &VideoEditor) {
        let (layout, reach) = (editor.layout(), self.px(TICK_REACH));
        let ruler = layout.ruler();
        let letters = self.plain(SMALL_TEXT, self.colors.muted);
        let line = self.plain.measure("0", self.px(SMALL_TEXT)).height;
        let top = ruler.top + self.px(1);

        for at in layout.ticks() {
            let (words, x) = (clock_of(at), layout.x_of(at));
            let width = self.wide(&words, SMALL_TEXT);
            let left = (x - width / 2).clamp(ruler.left, ruler.right - width);
            let area = Rect { left, top, right: left + reach, bottom: top + line };
            brush.left(letters, &words, area);
        }
    }

    fn paint_wave(&self, brush: &mut Brush, editor: &VideoEditor, loudness: &[f32]) {
        let wave = editor.layout().wave();
        let is_heard = editor.has_sound() && !editor.is_silent();
        let opacity = [SILENT, FULL_OPACITY][usize::from(is_heard)];
        let radius = self.exact(SMALL_RADIUS);

        brush.inside(wave, |part| {
            let rounded_below = Rect { top: wave.top - self.px(WAVE_BAR + BAR_END), ..wave };
            part.fill(rounded_below, radius, Tint { color: self.colors.well, opacity });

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
                part.fill(bar, 0.0, Tint { color: self.colors.wave, opacity });
            }
        });
    }

    fn paint_cut(&self, brush: &mut Brush, editor: &VideoEditor) {
        let (layout, cut) = (editor.layout(), editor.montage().cut);
        let blue = Tint::opaque(BLUE);
        layout.veils(cut).into_iter().filter(|veil| !veil.is_empty()).for_each(|veil| {
            brush.fill(veil, 0.0, self.colors.veil);
        });
        let (radius, line) = (self.exact(FRAME_RADIUS), self.exact(FRAME_LINE));
        brush.canvas().outline_rounded(layout.kept_frame(cut), radius, blue, line);

        let [start, end] = layout.cut_handles(cut);
        let inner = [Rect { left: start.center().x, ..start }, Rect { right: end.center().x, ..end }];

        for (handle, inner) in [start, end].into_iter().zip(inner) {
            brush.fill(handle, self.exact(SMALL_RADIUS), blue);
            brush.fill(inner, 0.0, blue);
            let grip = Size { width: self.px(GRIP.width), height: self.px(GRIP.height) };
            brush.fill(centered(handle, grip), CIRCLE, Tint::opaque(WHITE));
        }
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
        let color = shape.color().filter(|_| shape.tool() != Tool::Stroke(Stroke::Pixelate)).unwrap_or(PIXELATE_BAR);
        let (area, radius) = (bar.area, self.exact(SMALL_RADIUS));
        let between = Rect {
            left: area.left + self.px(BAR_END),
            right: area.right - self.px(BAR_END),
            ..area
        };
        brush.fill(area, radius, Tint::opaque(color));
        brush.color(between, self.colors.bar);
        brush.fill(between, 0.0, Tint { color, opacity: self.colors.bar_opacity });

        let (edge, line) = match editor.is_picked(bar.index) {
            true => (self.colors.sky, FRAME_LINE),
            false => (self.colors.line, HAIRLINE),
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
        brush.left(self.plain(TEXT, self.colors.text), &bar.name, words);
    }

    fn paint_track_icons(&self, brush: &mut Brush, editor: &VideoEditor) {
        let layout = editor.layout();
        let line = SOUND_ICON as f32 / icons::GRID * icons::STROKE_WIDTH;

        for (icon, area) in [icons::RECORD, icons::PEN].into_iter().zip(layout.track_icons()) {
            brush.icon(icon, area, Tint::opaque(self.colors.icon), self.exact(line));
        }

        let is_heard = editor.has_sound() && !editor.is_silent();
        let icon = [icons::SPEAKER_OFF, icons::SPEAKER][usize::from(is_heard)];
        self.paint_icon_button(
            brush,
            editor,
            (Control::Sound, layout.sound_button()),
            (icon, SOUND_ICON, self.colors.icon),
        );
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
        let Some(notice) = editor.notice() else {
            return;
        };

        let (words, mark) = match notice {
            Notice::Done(words) => (words, self.px(NOTICE_ICON + NOTICE_GAP)),
            Notice::Warning(words) | Notice::Failure(words) => (words, 0),
        };
        let desk = editor.layout().desk();
        let width = self.wide(words, TEXT) + mark + 2 * self.px(NOTICE_PADDING);
        let bottom = desk.bottom - self.px(NOTICE_BOTTOM);
        let left = desk.left + (desk.width() - width) / 2;
        let pill = Rect {
            left,
            top: bottom - self.px(NOTICE_HEIGHT),
            right: left + width,
            bottom,
        };
        brush.cast(pill, pill.height() / 2, &NOTICE_SHADOW);
        brush.fill(pill, CIRCLE, Tint::opaque(LABEL));
        let inside = Rect { left: pill.left + self.px(NOTICE_PADDING), ..pill };
        brush.left(self.plain(TEXT, WHITE), words, Rect { left: inside.left + mark, ..inside });

        if mark > 0 {
            let side = self.px(NOTICE_ICON);
            let area = centered_square(Rect { right: inside.left + side, ..inside }, side);
            let line = NOTICE_LINE * NOTICE_ICON as f32 / icons::GRID;
            brush.icon(icons::CHECK, area, Tint::opaque(CHECK_MARK), self.exact(line));
        }
    }

    fn paint_bubble(&self, brush: &mut Brush, editor: &VideoEditor) {
        let Some((words, at)) = editor.bubble() else {
            return;
        };

        let (ruler, margin) = (editor.layout().ruler(), self.px(BUBBLE_MARGIN));
        let middle = at.x.clamp(ruler.left + margin, ruler.right - margin);
        let width = self.wide(&words, TEXT) + 2 * self.px(BUBBLE_PADDING);
        let corner = Point { x: middle - width / 2, y: at.y - self.px(BUBBLE_RISE) };
        self.paint_label(brush, &words, Rect::sized(corner, Size { width, height: self.px(BUBBLE_HEIGHT) }));
    }

    fn paint_label(&self, brush: &mut Brush, words: &str, area: Rect) {
        brush.fill(area, self.exact(SMALL_RADIUS), Tint::opaque(LABEL));
        brush.canvas().outline_rounded(area, self.exact(SMALL_RADIUS), LABEL_EDGE, self.exact(HAIRLINE));
        brush.middle(self.plain(TEXT, WHITE), words, area);
    }

    fn paint_tip(&self, brush: &mut Brush, editor: &VideoEditor) {
        let Some((words, control, over)) = editor.tip() else {
            return;
        };

        let (gap, middle) = (self.px(TIP_GAP), over.center());
        let size = Size {
            width: self.wide(words, TEXT) + 2 * self.px(TIP_PADDING),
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
        self.paint_label(brush, words, Rect::sized(corner, size).moved_inside(window));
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

fn tool_icon(tool: Tool) -> Icon {
    let index = TOOLS.iter().position(|known| *known == Some(tool)).unwrap_or_default();

    TOOL_ICONS[index]
}

fn loudest(loudness: &[f32], index: usize, bars: usize) -> f32 {
    let place = |bar: usize| bar * loudness.len() / bars.max(1);
    let end = place(index + 1).min(loudness.len());

    loudness.get(place(index).min(end)..end).unwrap_or_default().iter().copied().fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::fonts::CHROME_FACE;

    const DESK: u32 = 0xFF2B_2D31;

    #[test]
    fn the_shadow_goes_on_behind_the_round_corners() {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        let painter = VideoPainter {
            plain: fonts.clone(),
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
