use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use super::{
    picking::Grab,
    ports::{EditOrder, Film, FilmFacts, FilmNews, Recollection, ShrinkJob, Shrinking, TextMeasure, VideoStudio},
    tips::{name_and_key, tool_tip},
    video_layout::EditorLayout,
    video_transport::{Lettering, PickedWords, Transport, TransportWords},
};
use crate::domain::{
    drawing_sizes::{badge_diameter, exactly, font, ink, nearest_preset, preset_thickness},
    geometry::{Point, Rect, Scale, Size},
    gif::fits_a_gif,
    history::History,
    input::{Cursor, Key, Modifiers},
    montage::{Clip, Drawing, Millis, Montage, SHORTEST_CUT, SHORTEST_STAY, Stay, clock_of, fine_clock_of, lanes},
    selection::{self, handle_at, handle_points, square_around},
    shapes::{Backing, Badge, Color, Extra, Extras, PALETTE, Stroke, Text, Tool},
    styles::{Style, StyleChange, ToolStyles},
    texts::Texts,
};

pub const TOOLS: [Option<Tool>; 8] = [
    None,
    Some(Tool::Stroke(Stroke::Pen)),
    Some(Tool::Stroke(Stroke::Arrow)),
    Some(Tool::Stroke(Stroke::Rectangle)),
    Some(Tool::Stroke(Stroke::Marker)),
    Some(Tool::Text),
    Some(Tool::Badge),
    Some(Tool::Stroke(Stroke::Pixelate)),
];
pub const SIZES: usize = 3;

const PIXELATE: Tool = Tool::Stroke(Stroke::Pixelate);
const END_REACH: Millis = 50;
const STICKING_REACH: i32 = 6;
const NUDGE: Millis = 100;
const PICK_REACH: i32 = 8;
const GRIP_SIZE: i32 = 8;
const GRIP_REACH: i32 = 6;
const GRIP_SHARE: i32 = 3;
const USUAL_VIDEO: Size = Size { width: 1280, height: 720 };
const DPI: i32 = 96;
const DPI_ON_A_USUAL_VIDEO: i32 = 168;
const LONGEST_NUMBER: usize = 3;
const FROM: &str = "{from}";
const TO: &str = "{to}";
const FOLDER: &str = "{folder}";
const FILE: &str = "{file}";
const PERCENT: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Minimize,
    Maximize,
    Close,
    Tool(usize),
    Color(usize),
    Size(usize),
    Delete,
    Undo,
    Redo,
    Play,
    Kept,
    Whole,
    Copy,
    Gif,
    Save,
    Sound,
    CutStart,
    CutEnd,
    Track,
    BarStart(usize),
    BarEnd(usize),
    Bar(usize),
    LanesThumb,
    Picture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Nothing,
    Repaint,
    Minimize,
    Maximize,
    Close,
    Write,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Save,
    Copy,
    Gif,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Pending,
    Finished { file: PathBuf, purpose: Purpose },
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Saving {
    Idle,
    Working(f32),
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Done(String),
    Warning(String),
    Failure(String),
}

enum Drag {
    Head,
    CutStart,
    CutEnd,
    BarStart(usize),
    BarEnd(usize),
    Bar { index: usize, grab: Millis, start: Stay },
    Shape { index: usize, grab: Point, start: Drawing },
    Grip { index: usize, grab: Grab, from: Point, start: Drawing },
    Stroke { stroke: Stroke, points: Vec<Point>, stay: Stay },
    Scroll { grab: i32, start: i32 },
}

struct Rendered {
    montage: Montage,
    is_silent: bool,
    file: PathBuf,
}

#[derive(Clone)]
pub struct EditorFonts {
    pub plain: Rc<dyn TextMeasure>,
    pub strong: Rc<dyn TextMeasure>,
    pub drawn: Rc<dyn TextMeasure>,
}

pub struct Footage {
    pub path: PathBuf,
    pub facts: FilmFacts,
}

pub struct VideoEditor {
    studio: Rc<dyn VideoStudio>,
    film: Box<dyn Film>,
    footage: Footage,
    fonts: EditorFonts,
    texts: &'static Texts,
    layout: EditorLayout,
    history: History<Montage>,
    rendered: Option<Rendered>,
    job: Option<(Box<dyn ShrinkJob>, Rendered, Purpose)>,
    saving: Saving,
    notice: Option<Notice>,
    at: Millis,
    is_playing: bool,
    is_silent: bool,
    is_active: bool,
    tool: Option<Tool>,
    styles: ToolStyles,
    picked: Option<usize>,
    is_retyping: bool,
    drag: Option<Drag>,
    has_recorded: bool,
    pressed_at: Option<Point>,
    held_end: Option<Control>,
    bubble: Option<Millis>,
    hovered: Option<Control>,
    is_tip_shown: bool,
    scroll: i32,
}

pub struct Bar {
    pub area: Rect,
    pub index: usize,
    pub name: String,
}

impl VideoEditor {
    pub fn new(
        studio: Rc<dyn VideoStudio>,
        film: Box<dyn Film>,
        footage: Footage,
        (window, scale): (Size, Scale),
        (fonts, texts): (EditorFonts, &'static Texts),
    ) -> VideoEditor {
        let FilmFacts { size, length, .. } = footage.facts;
        let layout = EditorLayout { window, scale, video: size, length };
        film.show(0);
        film.look_over(layout.strip_slots().len(), layout.strip().height());

        VideoEditor {
            studio,
            film,
            footage,
            fonts,
            texts,
            layout,
            history: History::starting_at(Montage::whole(length)),
            rendered: None,
            job: None,
            saving: Saving::Idle,
            notice: None,
            at: 0,
            is_playing: false,
            is_silent: false,
            is_active: true,
            tool: None,
            styles: ToolStyles::default(),
            picked: None,
            is_retyping: false,
            drag: None,
            has_recorded: false,
            pressed_at: None,
            held_end: None,
            bubble: None,
            hovered: None,
            is_tip_shown: false,
            scroll: 0,
        }
    }

    pub fn recalling(self, recollection: Recollection) -> VideoEditor {
        match recollection {
            Recollection::Nothing => self,
            Recollection::Edit { edited, order } => self.going_on_from(edited, order),
            Recollection::OriginalGone => {
                let told = Notice::Failure(self.texts.video_editor.original_gone.into());

                VideoEditor { notice: Some(told), ..self }
            }
        }
    }

    fn going_on_from(mut self, file: PathBuf, order: EditOrder) -> VideoEditor {
        let montage = order.montage.fitted(self.layout.length);
        let rendered = Rendered { montage: montage.clone(), is_silent: order.is_silent, file };
        self.is_silent = order.is_silent;
        self.film.silence(order.is_silent);
        self.seek(montage.cut.from);

        VideoEditor {
            history: History::starting_at(montage),
            rendered: Some(rendered),
            ..self
        }
    }

    pub fn layout(&self) -> &EditorLayout {
        &self.layout
    }

    pub fn texts(&self) -> &'static Texts {
        self.texts
    }

    pub fn film(&self) -> &dyn Film {
        self.film.as_ref()
    }

    pub fn montage(&self) -> &Montage {
        self.history.current()
    }

    pub fn at(&self) -> Millis {
        self.at
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn is_silent(&self) -> bool {
        self.is_silent
    }

    pub fn has_sound(&self) -> bool {
        self.footage.facts.has_sound
    }

    pub fn is_active(&self) -> bool {
        self.is_active
    }

    pub fn light(&mut self, is_active: bool) {
        self.is_active = is_active;
    }

    pub fn saving(&self) -> Saving {
        [self.saving, Saving::Idle][usize::from(self.is_making_a_gif())]
    }

    pub fn gif_progress(&self) -> Option<f32> {
        match self.saving {
            Saving::Working(done) if self.is_making_a_gif() => Some(done),
            _ => None,
        }
    }

    fn is_making_a_gif(&self) -> bool {
        self.job.as_ref().is_some_and(|(_, _, purpose)| *purpose == Purpose::Gif)
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn hovered(&self) -> Option<Control> {
        self.hovered
    }

    pub fn name(&self) -> String {
        self.footage.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn details(&self) -> String {
        let FilmFacts { size, length, .. } = self.footage.facts;

        format!("{} × {} · {}", size.width, size.height, clock_of(length))
    }

    pub fn shown(&self) -> impl Iterator<Item = &Clip> {
        self.montage().shown_at(self.at).map(|(_, clip)| clip)
    }

    pub fn picked_outline(&self) -> Option<Rect> {
        let outline = self.layout.on_the_window(self.reach_of(self.picked_on_the_picture()?));

        outline.intersection(self.layout.picture())
    }

    fn picked_on_the_picture(&self) -> Option<&Clip> {
        self.montage().shown_at(self.at).find(|(index, _)| Some(*index) == self.picked).map(|(_, clip)| clip)
    }

    pub fn picked_grips(&self) -> Vec<Rect> {
        let size = self.layout.scale.px(GRIP_SIZE);

        self.grips().into_iter().map(|(_, at)| square_around(at, size)).collect()
    }

    fn grips(&self) -> Vec<(Grab, Point)> {
        let Some((clip, outline)) = self.picked_on_the_picture().zip(self.picked_outline()) else {
            return Vec::new();
        };

        if let Some(ends) = clip.shape.ends() {
            let shown = |at: Point| self.layout.whole_video().carry(at, self.layout.picture());

            return ends.into_iter().enumerate().map(|(end, at)| (Grab::End(end), shown(at))).collect();
        }

        let start = clip.shape.frame();
        let resizing = |at: Point| {
            let handle = handle_at(outline, at, 0)?;

            Some((Grab::Frame(selection::Drag::Resize { handle, start }), at))
        };

        handle_points(outline).into_iter().filter_map(resizing).collect()
    }

    fn grip_at(&self, at: Point) -> Option<Grab> {
        let outline = self.picked_outline()?;
        let is_a_frame = self.picked_clip()?.shape.ends().is_none();
        let shorter = [i32::MAX, outline.width().min(outline.height())][usize::from(is_a_frame)];
        let reach = self.layout.scale.px(GRIP_REACH).min(shorter / GRIP_SHARE);

        self.grips().into_iter().find(|(_, grip)| at.is_near_segment(*grip, *grip, reach)).map(|(grab, _)| grab)
    }

    fn reach_of(&self, clip: &Clip) -> Rect {
        clip.shape.bounds().inflated(self.drawing_scale().px(PICK_REACH) * DPI / DPI_ON_A_USUAL_VIDEO)
    }

    fn picked_clip(&self) -> Option<&Clip> {
        self.picked.and_then(|index| self.montage().clips.get(index))
    }

    pub fn drawing_scale(&self) -> Scale {
        let video = self.layout.video;
        let across = DPI_ON_A_USUAL_VIDEO * video.width / USUAL_VIDEO.width;
        let down = DPI_ON_A_USUAL_VIDEO * video.height / USUAL_VIDEO.height;

        Scale::from_dpi(across.max(down).max(DPI))
    }

    pub fn resize(&mut self, window: Size) {
        let before = self.layout.strip_slots().len();
        self.layout.window = window;
        let slots = self.layout.strip_slots().len();

        if slots != before {
            self.film.look_over(slots, self.layout.strip().height());
        }
    }

    pub fn hear(&mut self, news: &FilmNews) {
        match news {
            FilmNews::Opened(facts) => self.settle(*facts),
            FilmNews::Shown { at, .. } if self.is_playing => self.at = *at,
            FilmNews::Failed => self.notice = Some(Notice::Failure(self.texts.video_editor.not_opened.into())),
            FilmNews::Ended if self.is_playing => {
                self.is_playing = false;
                self.at = self.montage().cut.to;
            }
            _ => {}
        }
    }

    fn settle(&mut self, facts: FilmFacts) {
        let has_changed = facts.length != self.footage.facts.length || facts.size != self.footage.facts.size;
        let before = self.layout.length;
        self.footage.facts = facts;
        self.layout = EditorLayout { video: facts.size, length: facts.length, ..self.layout };

        if has_changed {
            let settled = |montage: &Montage| match montage.is_same_as(&Montage::whole(before)) {
                true => Montage::whole(facts.length),
                false => montage.fitted(facts.length),
            };
            self.history = History::starting_at(settled(self.montage()));
            self.rendered.iter_mut().for_each(|rendered| rendered.montage = settled(&rendered.montage));
            self.film.look_over(self.layout.strip_slots().len(), self.layout.strip().height());
        }
    }

    pub fn tool(&self) -> Option<Tool> {
        self.tool
    }

    pub fn style_of(&self, tool: Tool) -> Style {
        Style { backing: Backing::Plate, ..self.styles.of(tool) }
    }

    fn styled_tool(&self) -> Option<Tool> {
        self.picked_clip().map(|clip| clip.shape.tool()).or(self.tool)
    }

    fn restyle(&mut self, change: StyleChange) {
        if let Some(tool) = self.styled_tool() {
            self.styles = self.styles.with(tool, self.styles.of(tool).changed(change));
        }
    }

    fn has_styles(&self) -> bool {
        self.styled_tool().is_some_and(|tool| tool != PIXELATE)
    }

    pub fn chosen_color(&self) -> Option<Color> {
        let in_hand = || self.tool.map(|tool| self.style_of(tool).color);

        self.picked_clip().map_or_else(in_hand, |clip| clip.shape.color())
    }

    pub fn chosen_size(&self) -> Option<usize> {
        let in_hand = || self.tool.map(|tool| self.size_of(tool));

        self.picked_clip().map_or_else(in_hand, |clip| Some(clip.size))
    }

    fn size_of(&self, tool: Tool) -> usize {
        nearest_preset(tool, self.style_of(tool).thickness).unwrap_or_default()
    }

    pub fn dividers(&self) -> Vec<Rect> {
        let dividers = self.layout.dividers(TOOLS.len(), PALETTE.len());

        dividers.into_iter().filter(|_| self.has_styles()).collect()
    }

    pub fn column(&self) -> Vec<(Control, Rect)> {
        let layout = &self.layout;
        let tools = (0..TOOLS.len()).map(|index| (Control::Tool(index), layout.tool(index)));
        let colors = (0..PALETTE.len()).map(|index| (Control::Color(index), layout.color(TOOLS.len(), index)));
        let sizes = (0..SIZES).map(|index| (Control::Size(index), layout.size_cell(TOOLS.len(), PALETTE.len(), index)));
        let styles = colors.chain(sizes).filter(|_| self.has_styles());
        let delete = self.picked.map(|_| (Control::Delete, layout.foot(2)));

        tools
            .chain(styles)
            .chain(delete)
            .chain([(Control::Undo, layout.foot(1)), (Control::Redo, layout.foot(0))])
            .collect()
    }

    pub fn window_buttons(&self) -> [(Control, Rect); 3] {
        [Control::Close, Control::Maximize, Control::Minimize]
            .into_iter()
            .enumerate()
            .map(|(index, control)| (control, self.layout.title_button(index as i32)))
            .collect::<Vec<_>>()
            .try_into()
            .unwrap_or([(Control::Close, Rect::default()); 3])
    }

    pub fn transport(&self) -> Transport {
        let words = &self.texts.video_editor;
        let (now, total) = (clock_of(self.at), clock_of(self.layout.length));
        let hint = [words.pointer_hint, words.drawing_hint][usize::from(self.tool.is_some())];

        let words = TransportWords {
            clock: [now, format!(" / {total}")],
            kept: clock_of(self.montage().cut.length()),
            hint,
            picked: self.picked_clip().map(|clip| self.words_about(clip)),
            copy: words.copy,
            gif: self.texts.gif,
        };
        let lettering = Lettering {
            plain: self.fonts.plain.as_ref(),
            strong: self.fonts.strong.as_ref(),
        };

        Transport::new(&self.layout, lettering, words)
    }

    fn words_about(&self, clip: &Clip) -> PickedWords {
        let words = &self.texts.video_editor;
        let fine = |at| fine_clock_of(at, self.texts.decimal_mark);

        PickedWords {
            name: self.kind_of(clip),
            has_field: matches!(clip.shape.tool(), Tool::Text | Tool::Badge),
            stay: words.stay.replace(FROM, &fine(clip.stay.from)).replace(TO, &fine(clip.stay.to)),
            whole: words.whole,
        }
    }

    fn kind_of(&self, clip: &Clip) -> String {
        match clip.shape.tool() {
            Tool::Badge => self.texts.video_editor.step.into(),
            tool => name_and_key(tool_tip(tool, self.texts)).0.into(),
        }
    }

    fn name_of(&self, clip: &Clip) -> String {
        let written = clip.shape.editable_text().map(|text| text.content().to_owned());
        let numbered = clip.shape.number().map(|number| format!("{} {number}", self.kind_of(clip)));

        written.or(numbered).unwrap_or_else(|| self.kind_of(clip))
    }

    pub fn save_words(&self) -> String {
        let words = &self.texts.video_editor;

        match self.saving() {
            Saving::Idle => words.save.into(),
            Saving::Working(done) => percent_of(done),
            Saving::Done => words.done.into(),
        }
    }

    pub fn gif_words(&self) -> String {
        self.gif_progress().map_or(self.texts.gif.into(), percent_of)
    }

    fn lanes(&self) -> Vec<usize> {
        let stays: Vec<Stay> = self.montage().clips.iter().map(|clip| clip.stay).collect();

        lanes(&stays)
    }

    fn lane_count(&self) -> usize {
        self.lanes().into_iter().max().map_or(0, |lane| lane + 1)
    }

    pub fn bars(&self) -> Vec<Bar> {
        let placed = self.montage().clips.iter().zip(self.lanes()).enumerate();

        placed
            .map(|(index, (clip, lane))| Bar {
                area: self.layout.bar(clip.stay, lane, self.scroll),
                index,
                name: self.name_of(clip),
            })
            .collect()
    }

    pub fn is_picked(&self, index: usize) -> bool {
        self.picked == Some(index)
    }

    pub fn lanes_thumb(&self) -> Option<Rect> {
        self.layout.lanes_thumb(self.lane_count(), self.scroll)
    }

    pub fn bubble(&self) -> Option<(String, Point)> {
        let at = self.bubble?;
        let ruler = self.layout.ruler();

        Some((fine_clock_of(at, self.texts.decimal_mark), Point { x: self.layout.x_of(at), y: ruler.top }))
    }

    pub fn is_dim(&self, control: Control) -> bool {
        match control {
            Control::Undo => !self.history.can_undo(),
            Control::Redo => !self.history.can_redo(),
            Control::Sound => !self.has_sound(),
            Control::Gif => !fits_a_gif(self.montage().cut.length()),
            _ => false,
        }
    }

    fn buttons(&self) -> Vec<(Control, Rect)> {
        let transport = self.transport();
        let whole = transport.picked.map(|picked| (Control::Whole, picked.whole.1));
        let row = [
            (Control::Play, transport.play),
            (Control::Kept, transport.kept.1),
            (Control::Copy, transport.copy.1),
            (Control::Gif, transport.gif),
            (Control::Save, transport.save),
            (Control::Sound, self.layout.sound_button()),
        ];

        self.window_buttons().into_iter().chain(self.column()).chain(whole).chain(row).collect()
    }

    fn zones(&self) -> Vec<(Control, Rect)> {
        let [start, end] = self.layout.cut_handles(self.montage().cut);
        let lanes = self.layout.lanes();
        let thumb = self.lanes_thumb().map(|thumb| (Control::LanesThumb, thumb));

        let bars = self.bars().into_iter().rev().flat_map(|bar| {
            let [from, to] = self.layout.bar_ends(bar.area);
            let zones = [
                (Control::BarStart(bar.index), from),
                (Control::BarEnd(bar.index), to),
                (Control::Bar(bar.index), bar.area),
            ];

            zones.into_iter().filter_map(|(control, area)| Some((control, area.intersection(lanes)?)))
        });

        thumb
            .into_iter()
            .chain([(Control::CutStart, start), (Control::CutEnd, end), (Control::Track, self.layout.track())])
            .chain(bars)
            .chain([(Control::Picture, self.layout.picture())])
            .collect()
    }

    pub fn control_at(&self, at: Point) -> Option<Control> {
        let mut places = self.buttons().into_iter().chain(self.zones());

        places.find(|(_, area)| area.contains(at)).map(|(control, _)| control)
    }

    pub fn moves_the_window_at(&self, at: Point) -> bool {
        self.layout.title().contains(at) && self.control_at(at).is_none()
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        let control = self.control_at(at);

        if let Some(grab) = self.grip_under(control, at) {
            return grab.cursor();
        }

        match control {
            None | Some(Control::Minimize | Control::Maximize | Control::Close | Control::Kept) => Cursor::Arrow,
            Some(Control::Gif) if self.is_dim(Control::Gif) => Cursor::Arrow,
            Some(Control::Picture) => [Cursor::Arrow, Cursor::Crosshair][usize::from(self.tool.is_some())],
            Some(Control::CutStart | Control::CutEnd | Control::BarStart(_) | Control::BarEnd(_)) => {
                Cursor::ResizeHorizontal
            }
            Some(_) => Cursor::Hand,
        }
    }

    fn grip_under(&self, control: Option<Control>, at: Point) -> Option<Grab> {
        matches!(control, None | Some(Control::Picture)).then(|| self.grip_at(at)).flatten()
    }

    pub fn hover(&mut self, at: Option<Point>) -> bool {
        let hovered = at.and_then(|at| self.control_at(at));
        let has_changed = hovered != self.hovered;
        self.hovered = hovered;
        self.is_tip_shown &= !has_changed;

        has_changed
    }

    pub fn show_tip(&mut self) -> bool {
        self.is_tip_shown = self.tip_words().is_some() && self.drag.is_none();

        self.is_tip_shown
    }

    pub fn tip(&self) -> Option<(&'static str, Control, Rect)> {
        let words = self.tip_words().filter(|_| self.is_tip_shown)?;
        let hovered = self.hovered?;
        let (_, area) = self.buttons().into_iter().chain(self.zones()).find(|(control, _)| *control == hovered)?;

        Some((words, hovered, area))
    }

    fn tip_words(&self) -> Option<&'static str> {
        let (texts, words) = (self.texts, &self.texts.video_editor);

        match self.hovered? {
            Control::Minimize => Some(texts.pin_corner[2]),
            Control::Maximize => Some(texts.pin_more[1]),
            Control::Close => Some(texts.close),
            Control::Tool(index) => Some(self.tool_words(index)),
            Control::Color(index) => Some(texts.colors[index]),
            Control::Size(index) => Some(texts.sizes[index]),
            Control::Delete => Some(words.delete),
            Control::Undo => Some(texts.undo),
            Control::Redo => Some(texts.redo),
            Control::Play => Some(words.play[usize::from(self.is_playing)]),
            Control::Kept => Some(words.estimated),
            Control::Copy => Some(texts.copy),
            Control::Gif => Some(texts.gif_hints[usize::from(!self.is_dim(Control::Gif))][0]),
            Control::Save => Some(texts.save),
            Control::Sound if !self.has_sound() => Some(words.no_sound),
            Control::Sound => Some(words.sound[usize::from(!self.is_silent)]),
            Control::CutStart => Some(words.cut_ends[0]),
            Control::CutEnd => Some(words.cut_ends[1]),
            _ => None,
        }
    }

    fn tool_words(&self, index: usize) -> &'static str {
        match TOOLS[index] {
            None => self.texts.video_editor.pointer,
            Some(Tool::Badge) => self.texts.video_editor.badge,
            Some(tool) => tool_tip(tool, self.texts),
        }
    }

    pub fn press(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        let control = self.control_at(at);
        self.is_tip_shown = false;
        self.held_end = None;
        self.pressed_at = Some(at);

        if control != Some(Control::Close) {
            self.withdraw_the_warning();
        }

        if let Some((grab, index)) = self.grip_under(control, at).zip(self.picked) {
            self.hold_a_grip(index, grab, at);
            return Reaction::Repaint;
        }

        control.map_or(Reaction::Repaint, |control| self.press_control(control, at, modifiers))
    }

    fn press_control(&mut self, control: Control, at: Point, modifiers: Modifiers) -> Reaction {
        match control {
            Control::Minimize => return Reaction::Minimize,
            Control::Maximize => return Reaction::Maximize,
            Control::Close => return Reaction::Close,
            Control::Tool(index) => self.take_tool(TOOLS[index]),
            Control::Color(index) => self.choose_color(index),
            Control::Size(index) => self.choose_size(index),
            Control::Delete => self.delete(),
            Control::Undo => self.travel(History::undo),
            Control::Redo => self.travel(History::redo),
            Control::Play => self.play(),
            Control::Kept => return Reaction::Repaint,
            Control::Whole => self.show_in_the_whole_video(),
            Control::Copy => self.render(Purpose::Copy),
            Control::Gif if self.is_dim(Control::Gif) => return Reaction::Nothing,
            Control::Gif => self.render(Purpose::Gif),
            Control::Save => self.render(Purpose::Save),
            Control::Sound => self.switch_the_sound(),
            Control::Picture => return self.press_picture(self.layout.on_the_video(at), modifiers),
            _ => self.grab(control, at),
        }

        Reaction::Repaint
    }

    fn take_tool(&mut self, tool: Option<Tool>) {
        self.tool = tool;
        self.pick(None);
    }

    fn pick(&mut self, picked: Option<usize>) {
        self.picked = picked;
        self.is_retyping = false;
    }

    fn change(&mut self, next: Montage) {
        self.is_retyping = false;
        self.history.record(next);
        self.keep_the_lanes_in_place();
    }

    fn change_while_dragging(&mut self, next: Montage) {
        if !self.has_recorded && next.is_same_as(self.montage()) {
            return;
        }

        match self.has_recorded {
            true => self.history.amend(next),
            false => self.history.record(next),
        }

        self.has_recorded = true;
        self.keep_the_lanes_in_place();
    }

    fn keep_the_lanes_in_place(&mut self) {
        self.scroll = self.scroll.min(self.layout.farthest_scroll(self.lane_count()));
    }

    fn change_picked(&mut self, change: impl FnOnce(&Clip) -> Clip) {
        let Some(index) = self.picked else {
            return;
        };

        let next = self.montage().changing(index, change);

        if !next.is_same_as(self.montage()) {
            self.change(next);
        }
    }

    fn choose_color(&mut self, color: usize) {
        self.restyle(StyleChange { color: Some(PALETTE[color]), ..StyleChange::default() });

        self.change_picked(|clip| Clip {
            shape: Arc::from(clip.shape.recolored(PALETTE[color])),
            ..clip.clone()
        });
    }

    fn choose_size(&mut self, size: usize) {
        let Some(thickness) = self.styled_tool().and_then(|tool| preset_thickness(tool, size)) else {
            return;
        };

        self.restyle(StyleChange { thickness: Some(thickness), ..StyleChange::default() });
        let ([up, down], drawn) = (exactly(thickness, self.drawing_scale()), Rc::clone(&self.fonts.drawn));

        self.change_picked(|clip| {
            let measure = |text: &str, height| drawn.measure(text, height);
            let shape = Arc::from(clip.shape.thickened(up, &measure).thickened(down, &measure));

            Clip { shape, size, ..clip.clone() }
        });
    }

    fn show_in_the_whole_video(&mut self) {
        let stay = Stay { from: 0, to: self.layout.length };
        self.change_picked(|clip| Clip { stay, ..clip.clone() });
    }

    fn delete(&mut self) {
        let Some(index) = self.picked else {
            return;
        };

        self.pick(None);
        self.change(self.montage().without(index));
    }

    fn travel(&mut self, step: fn(&mut History<Montage>)) {
        self.pick(None);
        step(&mut self.history);
        self.keep_the_lanes_in_place();
    }

    fn switch_the_sound(&mut self) {
        if !self.has_sound() {
            return;
        }

        self.is_silent = !self.is_silent;
        self.film.silence(self.is_silent);
    }

    fn play(&mut self) {
        if self.is_playing {
            self.pause();
            return;
        }

        let cut = self.montage().cut;
        let is_outside = self.at < cut.from || self.at >= cut.to - END_REACH;
        self.at = [self.at, cut.from][usize::from(is_outside)];
        self.is_playing = true;
        self.pick(None);
        self.film.play(self.at, cut.to);
    }

    fn pause(&mut self) {
        if self.is_playing {
            self.is_playing = false;
            self.film.pause();
        }
    }

    fn seek(&mut self, at: Millis) {
        self.at = at;
        self.film.show(at);
    }

    fn hold(&mut self, drag: Drag) {
        self.pause();
        self.has_recorded = false;
        self.drag = Some(drag);
    }

    fn grab(&mut self, control: Control, at: Point) {
        let time = self.layout.time_at(at.x);

        match control {
            Control::CutStart => self.hold_a_cut_end(control, Drag::CutStart),
            Control::CutEnd => self.hold_a_cut_end(control, Drag::CutEnd),
            Control::BarStart(index) => self.hold_a_bar(index, Drag::BarStart(index)),
            Control::BarEnd(index) => self.hold_a_bar(index, Drag::BarEnd(index)),
            Control::Bar(index) => {
                let start = self.montage().clips[index].stay;
                self.hold_a_bar(index, Drag::Bar { index, grab: time, start });
            }
            Control::LanesThumb => self.hold(Drag::Scroll { grab: at.y, start: self.scroll }),
            _ => {
                self.hold(Drag::Head);
                self.seek(time);
            }
        }
    }

    fn hold_a_cut_end(&mut self, control: Control, drag: Drag) {
        self.hold(drag);
        self.held_end = Some(control);
    }

    fn hold_a_bar(&mut self, index: usize, drag: Drag) {
        self.hold(drag);
        self.tool = None;
        self.pick(Some(index));
    }

    fn hold_a_grip(&mut self, index: usize, grab: Grab, at: Point) {
        let start = Arc::clone(&self.montage().clips[index].shape);
        self.pick(Some(index));
        self.hold(Drag::Grip { index, grab, from: self.around_the_video(at), start });
    }

    fn around_the_video(&self, at: Point) -> Point {
        self.layout.picture().carry(at, self.layout.whole_video())
    }

    fn press_picture(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        match self.tool {
            None => self.press_a_drawing(at),
            Some(Tool::Text) => self.place(self.first_text(at)),
            Some(Tool::Badge) => self.place(self.next_badge(at)),
            Some(Tool::Stroke(stroke)) => self.start_a_stroke(stroke, at, modifiers),
            Some(Tool::Measure | Tool::Select | Tool::Strip) => {}
        }

        [Reaction::Repaint, Reaction::Write][usize::from(self.is_retyping)]
    }

    fn press_a_drawing(&mut self, at: Point) {
        let hit = self.montage().shown_at(self.at).rev().find(|(_, clip)| self.reach_of(clip).contains(at));
        let found = hit.map(|(index, clip)| (index, Arc::clone(&clip.shape)));
        self.pick(found.as_ref().map(|(index, _)| *index));

        if let Some((index, start)) = found {
            self.hold(Drag::Shape { index, grab: at, start });
        }
    }

    fn stay_from_here(&self) -> Stay {
        Stay::starting_at(self.at, self.montage().cut, self.layout.length)
    }

    fn first_text(&self, at: Point) -> Drawing {
        let text = Text::new(at, font(self.style_of(Tool::Text), self.drawing_scale())).on(Backing::Plate);

        self.written(text, self.texts.video_editor.first_words)
    }

    fn written(&self, mut text: Text, words: &str) -> Drawing {
        text.write(words);
        text.lay_out(&|words, height| self.fonts.drawn.measure(words, height));

        Arc::new(text)
    }

    fn next_badge(&self, at: Point) -> Drawing {
        let style = self.style_of(Tool::Badge);
        let diameter = badge_diameter(style, self.drawing_scale());

        Arc::new(Badge::new(at, self.montage().next_number(), style.color, diameter))
    }

    fn place(&mut self, shape: Drawing) {
        self.pause();
        let clip = Clip {
            size: self.size_of(shape.tool()),
            shape,
            stay: self.stay_from_here(),
        };
        self.change(self.montage().adding(clip));
        self.pick_the_newest();
        self.tool = None;
        self.is_retyping = true;
    }

    fn pick_the_newest(&mut self) {
        let newest = self.montage().clips.len() - 1;
        self.pick(Some(newest));
        let farthest = self.layout.farthest_scroll(self.lane_count());
        self.scroll = self.layout.scroll_to_show(self.lanes()[newest]).min(farthest);
    }

    fn start_a_stroke(&mut self, stroke: Stroke, at: Point, modifiers: Modifiers) {
        self.pick(None);
        let stay = self.stay_from_here();
        self.hold(Drag::Stroke { stroke, points: vec![at], stay });
        self.draw_on(at, modifiers);
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn is_dragging_on_the_picture(&self) -> bool {
        matches!(self.drag, Some(Drag::Shape { .. } | Drag::Grip { .. } | Drag::Stroke { .. }))
    }

    pub fn is_dragging_the_playhead(&self) -> bool {
        matches!(self.drag, Some(Drag::Head))
    }

    pub fn has_recorded(&self) -> bool {
        self.has_recorded
    }

    pub fn move_to(&mut self, at: Point, modifiers: Modifiers) -> bool {
        if self.pressed_at == Some(at) {
            return false;
        }

        self.pressed_at = None;

        let Some(drag) = self.drag.take() else {
            return self.hover(Some(at));
        };

        self.follow(&drag, at, modifiers);
        self.drag.get_or_insert(drag);

        true
    }

    fn follow(&mut self, drag: &Drag, at: Point, modifiers: Modifiers) {
        let time = self.layout.time_at(at.x);

        match drag {
            Drag::Head => self.seek(time),
            Drag::CutStart => self.cut_from(time),
            Drag::CutEnd => self.cut_to(time),
            Drag::BarStart(index) => self.start_showing(*index, self.stuck_to_the_playhead(at.x)),
            Drag::BarEnd(index) => self.stop_showing(*index, self.stuck_to_the_playhead(at.x)),
            Drag::Bar { index, grab, start } => self.stay_put(*index, start.moved(time - grab, self.layout.length)),
            Drag::Shape { index, grab, start } => {
                self.move_drawing(*index, start, self.layout.on_the_video(at).translated(grab.opposite()));
            }
            Drag::Grip { index, grab, from, start } => {
                let by = self.around_the_video(at).translated(from.opposite());
                self.pull_a_grip(*index, start, (*grab, by), modifiers.is_shift);
            }
            Drag::Stroke { stroke, points, stay } => {
                let points = [points.as_slice(), &[self.layout.on_the_video(at)]].concat();
                self.redraw(*stroke, &points, *stay, modifiers);
                self.drag = Some(Drag::Stroke { stroke: *stroke, points, stay: *stay });
            }
            Drag::Scroll { grab, start } => self.scroll_lanes_by(at.y - grab, *start),
        }
    }

    fn stuck_to_the_playhead(&self, x: i32) -> Millis {
        let is_near = (x - self.layout.x_of(self.at)).abs() <= self.layout.scale.px(STICKING_REACH);

        [self.layout.time_at(x), self.at][usize::from(is_near)]
    }

    fn scroll_lanes_by(&mut self, pulled: i32, start: i32) {
        let farthest = self.layout.farthest_scroll(self.lane_count());
        let room = self.layout.lanes().height();
        self.scroll = (start + pulled * (room + farthest) / room.max(1)).clamp(0, farthest);
    }

    fn cut_from(&mut self, at: Millis) {
        let cut = self.montage().cut.with_start(at, SHORTEST_CUT.min(self.layout.length));
        self.change_while_dragging(Montage { cut, ..self.montage().clone() });
        self.show_the_end_being_pulled(cut.from);
    }

    fn cut_to(&mut self, at: Millis) {
        let shortest = SHORTEST_CUT.min(self.layout.length);
        let cut = self.montage().cut.with_end(at, shortest, self.layout.length);
        self.change_while_dragging(Montage { cut, ..self.montage().clone() });
        self.show_the_end_being_pulled(cut.to);
    }

    fn start_showing(&mut self, index: usize, at: Millis) {
        let stay = self.montage().clips[index].stay.with_start(at, SHORTEST_STAY);
        self.stay_put(index, stay);
        self.bubble = Some(stay.from);
    }

    fn stop_showing(&mut self, index: usize, at: Millis) {
        let stay = self.montage().clips[index].stay.with_end(at, SHORTEST_STAY, self.layout.length);
        self.stay_put(index, stay);
        self.bubble = Some(stay.to);
    }

    fn show_the_end_being_pulled(&mut self, end: Millis) {
        self.bubble = Some(end);
        self.seek(end);
    }

    fn stay_put(&mut self, index: usize, stay: Stay) {
        self.change_while_dragging(self.montage().changing(index, |clip| Clip { stay, ..clip.clone() }));
    }

    fn move_drawing(&mut self, index: usize, start: &Drawing, by: Point) {
        let drawn = Rc::clone(&self.fonts.drawn);
        let measure = |text: &str, height| drawn.measure(text, height);
        let shape: Drawing = Arc::from(start.reshaped(start.bounds().translated(by), &measure));
        self.redraw_while_dragging(index, shape);
    }

    fn redraw_while_dragging(&mut self, index: usize, shape: Drawing) {
        self.change_while_dragging(self.montage().changing(index, |clip| Clip { shape, ..clip.clone() }));
    }

    fn pull_a_grip(&mut self, index: usize, start: &Drawing, (grab, by): (Grab, Point), is_shift: bool) {
        let pulled = match grab {
            Grab::Frame(sizing) => self.resized(start, sizing, by, is_shift),
            Grab::End(end) => self.with_end_moved(start, end, by, is_shift),
            Grab::Pointer => None,
        };

        if let Some(shape) = pulled.filter(|shape| shape.is_visible()) {
            self.redraw_while_dragging(index, shape);
        }
    }

    fn resized(&self, start: &Drawing, sizing: selection::Drag, by: Point, keeps_its_shape: bool) -> Option<Drawing> {
        let selection::Drag::Resize { handle, start: frame } = sizing else {
            return None;
        };

        let (to, whole) = (handle.point_on(frame).translated(by), self.layout.whole_video());
        let area = [selection::Drag::selection, selection::Drag::proportional][usize::from(keeps_its_shape)];
        let measure = |text: &str, height| self.fonts.drawn.measure(text, height);

        Some(Arc::from(start.framed(area(sizing, to, whole), &measure)))
    }

    fn with_end_moved(&self, start: &Drawing, end: usize, by: Point, is_straight: bool) -> Option<Drawing> {
        let free = start.ends()?.get(end)?.translated(by);
        let to = [free, start.constrained_end(end, free)][usize::from(is_straight)];

        start.with_end(end, to.clamped(self.layout.whole_video())).map(Arc::from)
    }

    fn draw_on(&mut self, at: Point, modifiers: Modifiers) {
        if let Some(Drag::Stroke { stroke, stay, .. }) = &self.drag {
            self.redraw(*stroke, &[at], *stay, modifiers);
        }
    }

    fn redraw(&mut self, stroke: Stroke, points: &[Point], stay: Stay, modifiers: Modifiers) {
        let shape = self.stroke_through(stroke, points, modifiers);

        if !shape.is_visible() {
            return;
        }

        let clip = Clip { shape, size: self.size_of(Tool::Stroke(stroke)), stay };
        let montage = self.montage();

        let next = match self.has_recorded {
            true => montage.changing(montage.clips.len() - 1, |_| clip),
            false => montage.adding(clip),
        };

        self.change_while_dragging(next);
        self.pick_the_newest();
    }

    fn stroke_through(&self, stroke: Stroke, points: &[Point], modifiers: Modifiers) -> Drawing {
        let (first, last) = (points[0], points[points.len() - 1]);
        let style = self.style_of(Tool::Stroke(stroke));
        let mut shape = stroke.start(first, ink(style, self.drawing_scale()));

        match (stroke, modifiers.is_shift) {
            (_, true) => _ = shape.extend_straight(last),
            (Stroke::Pen | Stroke::Marker, false) => points.iter().for_each(|point| _ = shape.extend(*point)),
            (_, false) => _ = shape.extend(last),
        }

        let rounded = shape.with_extras(Extras::NONE.toggled(Extra::Rounded)).filter(|_| stroke == Stroke::Rectangle);

        Arc::from(rounded.unwrap_or(shape))
    }

    pub fn release(&mut self) -> bool {
        if self.drag.take().is_none() {
            return false;
        }

        self.bubble = None;
        self.pressed_at = None;

        true
    }

    pub fn turn_wheel(&mut self, at: Point, notches: i32) -> bool {
        if !self.layout.lanes().contains(at) {
            return false;
        }

        let farthest = self.layout.farthest_scroll(self.lane_count());
        self.scroll = (self.scroll - notches * self.layout.lane_step()).clamp(0, farthest);

        true
    }

    pub fn written_words(&self) -> Option<String> {
        let clip = self.picked_clip()?;
        let written = clip.shape.editable_text().map(|text| text.content().to_owned());

        written.or(clip.shape.number().map(|number| number.to_string()))
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    pub fn retype(&mut self, words: &str) -> bool {
        let Some((index, clip)) = self.picked.zip(self.picked_clip().cloned()) else {
            return false;
        };

        let text = clip.shape.editable_text().map(|text| self.written(text, words));
        let badge = number_in(words).and_then(|number| clip.shape.with_number(number)).map(Arc::from);

        let Some(shape) = text.or(badge) else {
            return false;
        };

        let next = self.montage().changing(index, |clip| Clip { shape, ..clip.clone() });

        match self.is_retyping {
            true => self.history.amend(next),
            false => self.history.record(next),
        }

        self.is_retyping = true;

        true
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) -> Reaction {
        if self.drag.is_some() {
            return Reaction::Nothing;
        }

        if key == Key::Escape {
            return self.escape();
        }

        self.withdraw_the_warning();

        match modifiers.is_control {
            true => self.key_with_control(key),
            false => self.plain_key(key),
        }
    }

    fn escape(&mut self) -> Reaction {
        if self.tool.is_none() && self.picked.is_none() {
            return Reaction::Close;
        }

        self.withdraw_the_warning();
        self.take_tool(None);

        Reaction::Repaint
    }

    fn key_with_control(&mut self, key: Key) -> Reaction {
        match key {
            Key::Z => self.travel(History::undo),
            Key::Y => self.travel(History::redo),
            Key::S => self.render(Purpose::Save),
            Key::C => self.render(Purpose::Copy),
            _ => return Reaction::Nothing,
        }

        Reaction::Repaint
    }

    fn plain_key(&mut self, key: Key) -> Reaction {
        match key {
            Key::Space => self.play(),
            Key::Delete => self.delete(),
            Key::Left => self.nudge(-NUDGE),
            Key::Right => self.nudge(NUDGE),
            Key::V => self.take_tool(None),
            Key::P => self.take_tool(Some(Tool::Stroke(Stroke::Pen))),
            Key::A => self.take_tool(Some(Tool::Stroke(Stroke::Arrow))),
            Key::R => self.take_tool(Some(Tool::Stroke(Stroke::Rectangle))),
            Key::M => self.take_tool(Some(Tool::Stroke(Stroke::Marker))),
            Key::T => self.take_tool(Some(Tool::Text)),
            Key::N => self.take_tool(Some(Tool::Badge)),
            Key::X => self.take_tool(Some(PIXELATE)),
            _ => return Reaction::Nothing,
        }

        Reaction::Repaint
    }

    fn nudge(&mut self, by: Millis) {
        self.pause();
        self.has_recorded = false;
        let cut = self.montage().cut;

        match self.held_end {
            Some(Control::CutStart) => self.cut_from(cut.from + by),
            Some(Control::CutEnd) => self.cut_to(cut.to + by),
            _ => self.seek((self.at + by).clamp(0, self.layout.length)),
        }

        self.bubble = None;
    }

    fn is_as_recorded(&self) -> bool {
        self.montage().is_same_as(&Montage::whole(self.layout.length)) && !self.is_silent
    }

    fn rendered_file(&self) -> Option<&Path> {
        let is_the_same =
            |rendered: &&Rendered| rendered.is_silent == self.is_silent && rendered.montage.is_same_as(self.montage());

        self.rendered.as_ref().filter(is_the_same).map(|rendered| rendered.file.as_path())
    }

    pub fn rendered_edit(&self) -> Option<EditOrder> {
        let rendered = self.rendered.as_ref().filter(|rendered| rendered.file != self.footage.path)?;

        Some(EditOrder {
            video: self.footage.path.clone(),
            montage: rendered.montage.clone(),
            is_silent: rendered.is_silent,
        })
    }

    pub fn has_unsaved_changes(&self) -> bool {
        !self.is_as_recorded() && self.rendered_file().is_none()
    }

    fn render(&mut self, purpose: Purpose) {
        if self.job.is_some() {
            return;
        }

        self.pause();
        self.pick(None);
        self.saving = Saving::Working(0.0);
        let order = EditOrder {
            video: self.footage.path.clone(),
            montage: self.montage().clone(),
            is_silent: self.is_silent,
        };
        let rendered = Rendered {
            montage: self.montage().clone(),
            is_silent: self.is_silent,
            file: PathBuf::new(),
        };
        let job = match (purpose, self.file_already_there(purpose)) {
            (Purpose::Gif, _) => self.studio.render_gif(order),
            (_, Some(file)) => Box::new(Ready(file)),
            (_, None) => self.studio.render(order),
        };
        self.job = Some((job, rendered, purpose));
    }

    fn file_already_there(&self, purpose: Purpose) -> Option<PathBuf> {
        let is_the_original = purpose == Purpose::Copy && self.is_as_recorded();
        let original = is_the_original.then_some(self.footage.path.as_path());

        self.rendered_file().filter(|file| file.exists()).or(original).map(Path::to_path_buf)
    }

    pub fn is_rendering(&self) -> bool {
        self.job.is_some()
    }

    pub fn check_the_rendering(&mut self) -> Outcome {
        let Some((mut job, rendered, purpose)) = self.job.take() else {
            return Outcome::Pending;
        };

        match job.state() {
            Shrinking::Working(done) => {
                self.saving = Saving::Working(done);
                self.job = Some((job, rendered, purpose));
                Outcome::Pending
            }
            Shrinking::Done(file) if purpose == Purpose::Gif => {
                self.saving = Saving::Idle;
                Outcome::Finished { file, purpose }
            }
            Shrinking::Done(file) => {
                self.saving = Saving::Done;
                self.rendered = Some(Rendered { file: file.clone(), ..rendered });
                Outcome::Finished { file, purpose }
            }
            Shrinking::Failed => {
                let told = [self.texts.video_editor.not_saved, self.texts.not_made[1]];
                self.saving = Saving::Idle;
                self.notice = Some(Notice::Failure(told[usize::from(purpose == Purpose::Gif)].into()));
                Outcome::Failed
            }
        }
    }

    pub fn tell_finished(&mut self, file: &Path, purpose: Purpose) {
        let words = &self.texts.video_editor;
        let name = |path: Option<&Path>| {
            path.and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
        };

        let told = match purpose {
            Purpose::Copy => words.copied.into(),
            Purpose::Gif => self.texts.made[1].into(),
            Purpose::Save => words.saved_in.replace(FOLDER, &name(file.parent())).replace(FILE, &name(Some(file))),
        };

        self.notice = Some(Notice::Done(told));
    }

    pub fn tell_not_copied(&mut self, purpose: Purpose) {
        let words = self.texts.video_editor.not_copied;
        self.notice = Some(Notice::Failure(words[usize::from(purpose == Purpose::Gif)].into()));
    }

    pub fn end_notice(&mut self) {
        self.notice = None;
        self.saving = [self.saving, Saving::Idle][usize::from(self.saving == Saving::Done)];
    }

    pub fn warn_of_unsaved_changes(&mut self) -> bool {
        let has_warned = matches!(self.notice, Some(Notice::Warning(_)));

        if has_warned || !self.has_unsaved_changes() {
            return false;
        }

        self.notice = Some(Notice::Warning(self.texts.video_editor.discards.into()));

        true
    }

    fn withdraw_the_warning(&mut self) {
        self.notice = self.notice.take().filter(|notice| !matches!(notice, Notice::Warning(_)));
    }
}

struct Ready(PathBuf);

impl ShrinkJob for Ready {
    fn state(&mut self) -> Shrinking {
        Shrinking::Done(self.0.clone())
    }
}

fn number_in(words: &str) -> Option<usize> {
    let digits: String = words.chars().filter(char::is_ascii_digit).take(LONGEST_NUMBER).collect();

    digits.parse().ok()
}

fn percent_of(done: f32) -> String {
    format!("{}%", (done * PERCENT) as i32)
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::{
        application::ports::Wake,
        domain::{
            selection::{Handle, Side},
            settings::Language,
            texts::texts,
        },
    };

    const LENGTH: Millis = 24_000;
    const NONE: Modifiers = Modifiers { is_control: false, is_shift: false };
    const CONTROL: Modifiers = Modifiers { is_control: true, is_shift: false };
    const MIDDLE: Point = Point { x: 640, y: 360 };

    struct HalfHeight;

    impl TextMeasure for HalfHeight {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    #[derive(Default)]
    pub struct Projector {
        asked: RefCell<Vec<String>>,
        orders: RefCell<Vec<EditOrder>>,
    }

    struct FakeFilm(Rc<Projector>);

    impl FakeFilm {
        fn note(&self, asked: String) {
            self.0.asked.borrow_mut().push(asked);
        }
    }

    impl Film for FakeFilm {
        fn news(&self) -> Vec<FilmNews> {
            Vec::new()
        }

        fn show(&self, at: Millis) {
            self.note(format!("show {at}"));
        }

        fn play(&self, from: Millis, until: Millis) {
            self.note(format!("play {from}-{until}"));
        }

        fn pause(&self) {
            self.note("pause".into());
        }

        fn silence(&self, is_silent: bool) {
            self.note(format!("silent {is_silent}"));
        }

        fn look_over(&self, _pictures: usize, _height: i32) {}
    }

    struct Studio(Rc<Projector>);

    impl VideoStudio for Studio {
        fn facts_of(&self, _video: &Path) -> Option<FilmFacts> {
            None
        }

        fn open(&self, _video: &Path, _wake: Wake) -> Box<dyn Film> {
            Box::new(FakeFilm(Rc::clone(&self.0)))
        }

        fn render(&self, order: EditOrder) -> Box<dyn ShrinkJob> {
            self.0.orders.borrow_mut().push(order);

            Box::new(Ready("C:\\Videos\\Screen Recordings\\take (editado).mp4".into()))
        }

        fn render_gif(&self, order: EditOrder) -> Box<dyn ShrinkJob> {
            self.0.orders.borrow_mut().push(order);

            Box::new(Ready("C:\\Videos\\Screen Recordings\\take.gif".into()))
        }
    }

    pub fn editor() -> (VideoEditor, Rc<Projector>) {
        editor_of(Size { width: 1280, height: 720 })
    }

    fn editor_of(size: Size) -> (VideoEditor, Rc<Projector>) {
        let projector = Rc::new(Projector::default());
        let studio = Rc::new(Studio(Rc::clone(&projector)));
        let film = studio.open(Path::new(""), Arc::new(|| {}));
        let footage = Footage {
            path: "C:\\Videos\\Screen Recordings\\take.mp4".into(),
            facts: FilmFacts { size, length: LENGTH, has_sound: true },
        };
        let fonts = EditorFonts {
            plain: Rc::new(HalfHeight),
            strong: Rc::new(HalfHeight),
            drawn: Rc::new(HalfHeight),
        };
        let window = (Size { width: 1280, height: 800 }, Scale::from_dpi(96));

        (VideoEditor::new(studio, film, footage, window, (fonts, texts(Language::Portuguese))), projector)
    }

    fn drag(editor: &mut VideoEditor, from: Point, to: Point) {
        editor.press(from, NONE);
        editor.move_to(to, NONE);
        editor.release();
    }

    fn center(editor: &VideoEditor, control: Control) -> Point {
        let mut places = editor.buttons().into_iter().chain(editor.zones());

        places.find(|(place, _)| *place == control).unwrap().1.center()
    }

    fn press(editor: &mut VideoEditor, control: Control) {
        let at = center(editor, control);
        editor.press(at, NONE);
        editor.release();
    }

    fn sideways(at: Point, milliseconds: Millis) -> Point {
        Point { x: at.x + (milliseconds * 48 / 1_000) as i32, y: at.y }
    }

    fn with_an_arrow() -> VideoEditor {
        with_an_arrow_and_its_projector().0
    }

    fn with_an_arrow_and_its_projector() -> (VideoEditor, Rc<Projector>) {
        let (mut editor, projector) = editor();
        editor.seek(4_000);
        editor.key(Key::A, NONE);
        drag(&mut editor, MIDDLE, Point { x: 800, y: 300 });
        editor.key(Key::V, NONE);

        (editor, projector)
    }

    fn with_a_rectangle() -> VideoEditor {
        let (mut editor, _) = editor();
        editor.seek(4_000);
        editor.key(Key::R, NONE);
        let on_the_window = |editor: &VideoEditor, at| editor.layout.whole_video().carry(at, editor.layout.picture());
        let (from, to) = (Point { x: 400, y: 200 }, Point { x: 800, y: 400 });
        let (from, to) = (on_the_window(&editor, from), on_the_window(&editor, to));
        drag(&mut editor, from, to);

        editor
    }

    fn grip(editor: &VideoEditor, handle: Handle) -> Point {
        let is_it = |grab: &Grab| matches!(grab, Grab::Frame(selection::Drag::Resize { handle: found, .. }) if *found == handle);

        editor.grips().into_iter().find(|(grab, _)| is_it(grab)).unwrap().1
    }

    fn frame(editor: &VideoEditor) -> Rect {
        editor.montage().clips[0].shape.frame()
    }

    const CORNER: Handle = Handle { horizontal: Some(Side::End), vertical: Some(Side::End) };
    const RIGHT: Handle = Handle { horizontal: Some(Side::End), vertical: None };
    const SHIFT: Modifiers = Modifiers { is_shift: true, ..NONE };

    #[test]
    fn pulling_a_corner_resizes_the_drawing_and_leaves_the_opposite_one_in_place() {
        let mut editor = with_a_rectangle();
        let before = frame(&editor);
        let corner = grip(&editor, CORNER);

        assert_eq!(editor.picked_grips().len(), 8);
        assert_eq!(editor.cursor_at(corner), Cursor::ResizeDiagonal);
        drag(&mut editor, corner, Point { x: corner.x - 60, y: corner.y - 20 });
        let after = frame(&editor);
        assert_eq!((after.left, after.top), (before.left, before.top));
        assert!(after.right < before.right - 60 && after.bottom < before.bottom - 20);
        assert_eq!(editor.montage().clips.len(), 1);

        editor.key(Key::Z, Modifiers { is_control: true, ..NONE });
        assert_eq!(frame(&editor), before);
    }

    #[test]
    fn a_side_moves_alone_and_reaches_the_edge_of_the_video() {
        let mut editor = with_a_rectangle();
        let before = frame(&editor);
        let side = grip(&editor, RIGHT);
        drag(&mut editor, side, Point { x: side.x + 2_000, y: side.y + 50 });

        assert_eq!(frame(&editor), Rect { right: editor.layout.video.width, ..before });
    }

    #[test]
    fn shift_keeps_the_proportions_of_the_drawing() {
        let mut editor = with_a_rectangle();
        let before = frame(&editor);
        let corner = grip(&editor, CORNER);
        editor.press(corner, SHIFT);
        editor.move_to(Point { x: corner.x + 90, y: corner.y }, SHIFT);
        editor.release();
        let after = frame(&editor);

        assert!(after.width() != before.width());
        assert!((after.width() * before.height() - after.height() * before.width()).abs() <= before.width());
    }

    #[test]
    fn an_arrow_is_pulled_by_its_ends() {
        let mut editor = with_an_arrow();
        drag(&mut editor, MIDDLE, Point { x: MIDDLE.x + 1, y: MIDDLE.y });
        let ends = |editor: &VideoEditor| editor.montage().clips[0].shape.ends().unwrap();
        let (before, grips) = (ends(&editor), editor.grips());
        assert_eq!(grips.len(), before.len());

        drag(&mut editor, grips[1].1, Point { x: grips[1].1.x + 40, y: grips[1].1.y + 30 });
        assert_eq!(ends(&editor)[0], before[0]);
        assert!(ends(&editor)[1].x > before[1].x + 40 && ends(&editor)[1].y > before[1].y + 30);
    }

    #[test]
    fn a_text_a_number_a_stroke_and_a_mosaic_grow_from_their_corner() {
        for key in [Key::T, Key::N, Key::P, Key::X] {
            let (mut editor, _) = editor();
            editor.seek(4_000);
            editor.key(key, NONE);
            drag(&mut editor, MIDDLE, Point { x: MIDDLE.x + 60, y: MIDDLE.y + 50 });
            let before = frame(&editor);
            let corner = grip(&editor, CORNER);
            drag(&mut editor, corner, Point { x: corner.x + 50, y: corner.y + 50 });
            let after = frame(&editor);

            assert!(after.width() > before.width() && after.height() > before.height(), "{key:?} {before:?} {after:?}");
            assert_eq!(editor.montage().clips.len(), 1);
        }
    }

    #[test]
    fn a_drawing_away_from_the_playhead_has_no_grips() {
        let mut editor = with_a_rectangle();
        let corner = grip(&editor, CORNER);
        editor.seek(0);

        assert!(editor.picked_grips().is_empty());
        assert_ne!(editor.cursor_at(corner), Cursor::ResizeDiagonal);
    }

    #[test]
    fn the_time_kept_only_answers_the_pointer_with_a_tip() {
        let (mut editor, _) = editor();
        let kept = center(&editor, Control::Kept);

        assert_eq!(editor.transport().kept.0, "0:24");
        assert!(editor.hover(Some(kept)));
        assert!(editor.show_tip());
        assert_eq!(editor.tip().map(|(words, ..)| words), Some("Estimado"));
        assert_eq!(editor.cursor_at(kept), Cursor::Arrow);

        press(&mut editor, Control::Kept);
        assert_eq!(editor.montage().cut.length(), LENGTH);
        assert!(!editor.has_unsaved_changes());
    }

    #[test]
    fn a_stroke_drawn_on_the_video_shows_for_three_seconds_from_here_and_is_one_undo_step() {
        let (mut editor, _) = editor();
        editor.seek(4_000);
        editor.key(Key::P, NONE);
        editor.press(MIDDLE, NONE);

        for step in 1..5 {
            editor.move_to(Point { x: 640 + step * 20, y: 360 + step * 5 }, NONE);
        }

        editor.release();

        assert_eq!(editor.montage().clips[0].stay, Stay { from: 4_000, to: 7_000 });
        assert!(editor.is_picked(0) && editor.tool().is_some());
        assert_eq!(editor.shown().count(), 1);

        editor.key(Key::Z, CONTROL);
        assert!(editor.montage().clips.is_empty() && !editor.history.can_undo());
    }

    #[test]
    fn a_click_with_the_pen_leaves_no_drawing_behind() {
        let (mut editor, _) = editor();
        editor.key(Key::R, NONE);
        editor.press(MIDDLE, NONE);
        editor.move_to(MIDDLE, NONE);
        editor.release();

        assert!(editor.montage().clips.is_empty() && !editor.history.can_undo());
    }

    #[test]
    fn a_text_is_placed_with_one_click_and_what_is_typed_belongs_to_the_same_undo_step() {
        let (mut editor, _) = editor();
        editor.key(Key::T, NONE);

        assert_eq!(editor.press(MIDDLE, NONE), Reaction::Write);
        assert_eq!(editor.written_words().as_deref(), Some("Texto"));
        assert_eq!(editor.tool(), None);

        editor.retype("Clique");
        editor.retype("Clique aqui");
        assert_eq!(editor.bars()[0].name, "Clique aqui");

        editor.key(Key::Z, CONTROL);
        assert!(editor.montage().clips.is_empty());
    }

    #[test]
    fn steps_number_themselves_and_take_only_digits() {
        let (mut editor, _) = editor();

        for _ in 0..2 {
            editor.key(Key::N, NONE);
            editor.press(MIDDLE, NONE);
        }

        assert_eq!(editor.bars().iter().map(|bar| bar.name.as_str()).collect::<Vec<_>>(), ["Passo 1", "Passo 2"]);
        assert!(editor.retype("7a") && !editor.retype("abc"));
        assert_eq!(editor.bars()[1].name, "Passo 7");
    }

    #[test]
    fn pulling_the_blue_ends_cuts_the_video_and_shows_the_frame_there() {
        let (mut editor, projector) = editor();
        let (start, end) = (center(&editor, Control::CutStart), center(&editor, Control::CutEnd));
        editor.press(start, NONE);
        editor.move_to(sideways(start, 3_000), NONE);
        assert!(editor.bubble().is_some());
        editor.release();
        let from = editor.montage().cut.from;

        assert!((3_000..3_400).contains(&from) && editor.bubble().is_none());
        assert_eq!(projector.asked.borrow().last(), Some(&format!("show {from}")));

        drag(&mut editor, end, start);
        assert_eq!(editor.montage().cut, Stay { from, to: from + SHORTEST_CUT });
        assert_eq!(editor.transport().kept.0, "0:01");
    }

    #[test]
    fn a_held_end_moves_a_tenth_of_a_second_with_the_arrows() {
        let (mut editor, _) = editor();
        press(&mut editor, Control::CutStart);
        editor.key(Key::Right, NONE);
        editor.key(Key::Right, NONE);

        assert_eq!(editor.montage().cut.from, 200);

        editor.key(Key::Z, CONTROL);
        assert_eq!(editor.montage().cut.from, 100);
    }

    #[test]
    fn a_bar_moves_in_time_and_its_ends_change_how_long_the_drawing_stays() {
        let mut editor = with_an_arrow();
        let bar = center(&editor, Control::Bar(0));
        drag(&mut editor, bar, sideways(bar, 5_000));

        assert_eq!(editor.montage().clips[0].stay, Stay { from: 9_000, to: 12_000 });
        let end = center(&editor, Control::BarEnd(0));
        drag(&mut editor, end, sideways(end, 2_000));
        let stay = editor.montage().clips[0].stay;

        assert_eq!(stay.from, 9_000);
        assert!((13_900..14_100).contains(&stay.to));
    }

    #[test]
    fn the_playhead_stays_as_a_mark_while_a_bar_or_its_ends_are_pulled() {
        let mut editor = with_an_arrow();
        editor.seek(12_000);

        for control in [Control::BarEnd(0), Control::BarStart(0), Control::Bar(0)] {
            let at = center(&editor, control);
            editor.press(at, NONE);
            editor.move_to(sideways(at, 1_000), NONE);
            assert_eq!(editor.at(), 12_000);

            editor.release();
            assert_eq!(editor.at(), 12_000);
        }
    }

    #[test]
    fn the_end_of_a_bar_sticks_to_the_playhead_when_it_comes_near() {
        let mut editor = with_an_arrow();
        editor.seek(5_510);
        let line = editor.layout().x_of(5_510);
        let end = center(&editor, Control::BarEnd(0));

        drag(&mut editor, end, Point { x: line + STICKING_REACH, ..end });
        assert_eq!(editor.montage().clips[0].stay, Stay { from: 4_000, to: 5_510 });

        let end = center(&editor, Control::BarEnd(0));
        drag(&mut editor, end, Point { x: line + STICKING_REACH + 1, ..end });
        assert!(editor.montage().clips[0].stay.to > 5_600);

        let start = center(&editor, Control::BarStart(0));
        editor.seek(4_730);
        let line = editor.layout().x_of(4_730);
        drag(&mut editor, start, Point { x: line - STICKING_REACH, ..start });
        assert_eq!(editor.montage().clips[0].stay.from, 4_730);
        assert_eq!(editor.at(), 4_730);
    }

    #[test]
    fn a_drawing_is_picked_only_while_it_shows_and_follows_the_pointer() {
        let mut editor = with_an_arrow();
        let on_it = Point { x: 720, y: 330 };
        let before = editor.montage().clips[0].shape.bounds();
        editor.press(on_it, NONE);
        editor.move_to(on_it.translated(Point { x: 53, y: 0 }), NONE);
        editor.release();
        let after = editor.montage().clips[0].shape.bounds();

        assert!(editor.is_picked(0) && editor.picked_outline().is_some());
        assert!((79..=81).contains(&(after.left - before.left)) && after.top == before.top);

        editor.seek(12_000);
        press(&mut editor, Control::Picture);
        assert_eq!(editor.picked(), None);
    }

    #[test]
    fn each_tool_keeps_its_own_color_and_size() {
        let (mut editor, _) = editor();
        let chosen = |editor: &VideoEditor| (editor.chosen_color(), editor.chosen_size());
        editor.key(Key::M, NONE);
        assert_eq!(chosen(&editor), (Some(PALETTE[1]), Some(1)));

        editor.key(Key::A, NONE);
        press(&mut editor, Control::Color(3));
        press(&mut editor, Control::Size(2));
        editor.key(Key::R, NONE);
        assert_eq!(chosen(&editor), (Some(PALETTE[0]), Some(1)));

        editor.key(Key::A, NONE);
        assert_eq!(chosen(&editor), (Some(PALETTE[3]), Some(2)));
        drag(&mut editor, MIDDLE, Point { x: 800, y: 300 });
        let clip = &editor.montage().clips[0];
        assert_eq!((clip.shape.color(), clip.size), (Some(PALETTE[3]), 2));
    }

    #[test]
    fn a_color_chosen_for_a_picked_drawing_goes_to_the_tool_that_made_it() {
        let mut editor = with_an_arrow();
        editor.key(Key::R, NONE);
        press(&mut editor, Control::Bar(0));
        press(&mut editor, Control::Color(3));

        assert_eq!(editor.style_of(Tool::Stroke(Stroke::Arrow)).color, PALETTE[3]);
        assert_eq!(editor.style_of(Tool::Stroke(Stroke::Rectangle)).color, PALETTE[0]);
    }

    #[test]
    fn a_color_a_size_and_the_whole_video_change_the_picked_drawing() {
        let mut editor = with_an_arrow();
        press(&mut editor, Control::Bar(0));
        press(&mut editor, Control::Color(3));
        press(&mut editor, Control::Size(2));
        press(&mut editor, Control::Whole);
        let clip = &editor.montage().clips[0];

        assert_eq!((clip.shape.color(), clip.size), (Some(PALETTE[3]), 2));
        assert_eq!(clip.stay, Stay { from: 0, to: LENGTH });
        assert_eq!((editor.chosen_color(), editor.chosen_size()), (Some(PALETTE[3]), Some(2)));

        press(&mut editor, Control::Delete);
        assert!(editor.montage().clips.is_empty() && editor.picked().is_none());
    }

    #[test]
    fn what_changes_nothing_on_a_drawing_or_on_the_cut_leaves_no_step_to_undo() {
        let steps_after = |times: usize| {
            let mut editor = with_an_arrow();
            press(&mut editor, Control::Bar(0));

            for _ in 0..times {
                press(&mut editor, Control::Color(3));
                press(&mut editor, Control::Size(2));
                press(&mut editor, Control::Whole);
            }

            for _ in 1..times {
                let start = center(&editor, Control::CutStart);
                drag(&mut editor, start, sideways(start, -2_000));
            }

            let mut steps = 0;

            while editor.history.can_undo() {
                editor.key(Key::Z, CONTROL);
                steps += 1;
            }

            steps
        };

        assert_eq!([steps_after(1), steps_after(3)], [4, 4]);
    }

    #[test]
    fn a_size_chosen_for_a_picked_drawing_makes_it_as_thick_as_a_new_one_in_a_larger_video() {
        let (mut editor, _) = editor_of(Size { width: 1920, height: 1080 });
        editor.key(Key::A, NONE);
        press(&mut editor, Control::Size(0));
        drag(&mut editor, MIDDLE, Point { x: 800, y: 300 });
        press(&mut editor, Control::Bar(0));
        press(&mut editor, Control::Size(2));
        let picked = editor.montage().clips[0].shape.thickness();

        assert_eq!(picked, Some(ink(editor.style_of(Tool::Stroke(Stroke::Arrow)), editor.drawing_scale()).width));
    }

    #[test]
    fn playing_stays_inside_the_cut_and_any_press_on_the_timeline_pauses() {
        let (mut editor, projector) = editor();
        let start = center(&editor, Control::CutStart);
        drag(&mut editor, start, sideways(start, 2_000));
        editor.seek(500);
        editor.key(Key::Space, NONE);
        let from = editor.montage().cut.from;

        assert!(editor.is_playing());
        assert_eq!(projector.asked.borrow().last(), Some(&format!("play {from}-{LENGTH}")));

        press(&mut editor, Control::Track);
        assert!(!editor.is_playing() && projector.asked.borrow().contains(&"pause".to_owned()));

        editor.key(Key::Space, NONE);
        editor.hear(&FilmNews::Ended);
        assert_eq!((editor.is_playing(), editor.at()), (false, LENGTH));
    }

    #[test]
    fn a_saved_edit_closes_with_no_warning_and_is_not_rendered_again_to_be_copied() {
        let mut editor = with_an_arrow();
        assert!(editor.warn_of_unsaved_changes());
        assert!(!editor.warn_of_unsaved_changes());
        editor.key(Key::S, CONTROL);

        let Outcome::Finished { file, purpose } = editor.check_the_rendering() else {
            panic!("the job was finished");
        };

        editor.tell_finished(&file, purpose);

        assert_eq!(editor.notice(), Some(&Notice::Done("Salvo em Screen Recordings: take (editado).mp4".into())));
        assert!(!editor.has_unsaved_changes());

        editor.key(Key::Z, CONTROL);
        assert!(!editor.has_unsaved_changes());
        editor.key(Key::Y, CONTROL);
        press(&mut editor, Control::Sound);
        assert!(editor.has_unsaved_changes());
    }

    #[test]
    fn a_gif_has_the_cut_and_the_drawings_and_does_not_count_as_the_saved_video() {
        let (mut drawn, projector) = with_an_arrow_and_its_projector();
        let start = center(&drawn, Control::CutStart);
        drag(&mut drawn, start, sideways(start, 2_000));
        press(&mut drawn, Control::Gif);

        assert_eq!((drawn.gif_words(), drawn.save_words()), ("0%".into(), "Salvar vídeo".into()));

        let Outcome::Finished { file, purpose } = drawn.check_the_rendering() else {
            panic!("the job was finished");
        };

        drawn.tell_finished(&file, purpose);
        let order = &projector.orders.borrow()[0].montage;

        assert_eq!((order.cut, order.clips.len()), (drawn.montage().cut, 1));
        assert_eq!((purpose, drawn.notice()), (Purpose::Gif, Some(&Notice::Done("GIF copiado".into()))));
        assert_eq!((drawn.gif_words(), drawn.saving()), ("GIF".into(), Saving::Idle));
        assert!(drawn.has_unsaved_changes() && drawn.rendered_edit().is_none());
    }

    #[test]
    fn a_part_over_a_minute_dims_the_gif_until_it_is_cut() {
        let (mut editor, projector) = editor();
        let length = 90_000;
        editor.hear(&FilmNews::Opened(FilmFacts { length, ..editor.footage.facts }));
        press(&mut editor, Control::Gif);

        assert!(editor.is_dim(Control::Gif) && projector.orders.borrow().is_empty());

        editor.cut_to(50_000);
        press(&mut editor, Control::Gif);

        assert_eq!(projector.orders.borrow().len(), 1);
    }

    #[test]
    fn copying_a_video_with_no_changes_copies_the_recording_itself() {
        let (mut editor, projector) = editor();
        editor.key(Key::C, CONTROL);

        let file = "C:\\Videos\\Screen Recordings\\take.mp4".into();
        assert_eq!(editor.check_the_rendering(), Outcome::Finished { file, purpose: Purpose::Copy });
        assert!(projector.orders.borrow().is_empty());
    }

    #[test]
    fn escape_puts_the_tool_down_then_asks_to_close() {
        let (mut editor, _) = editor();
        editor.key(Key::M, NONE);

        assert_eq!(editor.key(Key::Escape, NONE), Reaction::Repaint);
        assert_eq!(editor.tool(), None);
        assert_eq!(editor.key(Key::Escape, NONE), Reaction::Close);
    }

    fn reopened() -> (VideoEditor, Rc<Projector>) {
        let mut drawn = with_an_arrow();
        let start = center(&drawn, Control::CutStart);
        drag(&mut drawn, start, sideways(start, 2_000));
        press(&mut drawn, Control::Sound);
        drawn.key(Key::S, CONTROL);
        drawn.check_the_rendering();
        let order = drawn.rendered_edit().unwrap();
        let (editor, projector) = editor();

        (editor.recalling(Recollection::Edit { edited: Path::new(file!()).into(), order }), projector)
    }

    #[test]
    fn a_reopened_edit_goes_on_where_it_was_saved_with_nothing_to_undo_or_save() {
        let (editor, projector) = reopened();
        let cut = editor.montage().cut;

        assert!(cut.from > 1_000 && cut.to == LENGTH);
        assert_eq!((editor.at(), editor.is_silent(), editor.montage().clips.len()), (cut.from, true, 1));
        assert!(!editor.has_unsaved_changes() && editor.is_dim(Control::Undo) && editor.is_dim(Control::Redo));
        assert!(projector.asked.borrow().ends_with(&["silent true".into(), format!("show {}", cut.from)]));
    }

    #[test]
    fn learning_the_facts_again_does_not_wipe_a_reopened_edit() {
        for length in [LENGTH, 23_000, 25_000] {
            let (mut editor, _) = reopened();
            editor.hear(&FilmNews::Opened(FilmFacts { length, ..editor.footage.facts }));

            assert_eq!(editor.montage().clips.len(), 1);
            assert!(!editor.has_unsaved_changes(), "{length}");
        }
    }

    #[test]
    fn a_reopened_edit_is_copied_as_it_is_and_written_again_only_after_a_change() {
        let (mut editor, projector) = reopened();
        editor.key(Key::C, CONTROL);
        let file = PathBuf::from(file!());
        assert_eq!(editor.check_the_rendering(), Outcome::Finished { file, purpose: Purpose::Copy });
        assert!(projector.orders.borrow().is_empty());

        press(&mut editor, Control::Sound);
        assert!(editor.has_unsaved_changes());
        editor.key(Key::S, CONTROL);
        let orders = projector.orders.borrow();
        assert_eq!((orders.len(), orders[0].video.file_name().unwrap().to_str()), (1, Some("take.mp4")));
    }

    #[test]
    fn what_is_kept_is_what_was_rendered_and_a_copy_of_the_recording_itself_is_not() {
        let mut editor = with_an_arrow();
        editor.key(Key::S, CONTROL);
        editor.seek(4_000);
        editor.key(Key::N, NONE);
        editor.press(MIDDLE, NONE);
        editor.release();
        editor.check_the_rendering();

        assert_eq!((editor.montage().clips.len(), editor.rendered_edit().unwrap().montage.clips.len()), (2, 1));

        let mut untouched = super::tests::editor().0;
        untouched.key(Key::C, CONTROL);
        untouched.check_the_rendering();
        assert!(untouched.rendered_edit().is_none());
    }

    #[test]
    fn a_video_whose_recording_is_gone_opens_flat_says_so_and_still_warns_before_dropping_changes() {
        let mut editor = editor().0.recalling(Recollection::OriginalGone);

        assert!(matches!(editor.notice(), Some(Notice::Failure(_))) && editor.montage().clips.is_empty());

        press(&mut editor, Control::Sound);
        assert!(editor.warn_of_unsaved_changes());
    }

    #[test]
    fn learning_the_real_length_of_the_video_keeps_what_was_drawn() {
        let mut editor = with_an_arrow();
        let facts = FilmFacts { length: 6_000, ..editor.footage.facts };
        editor.hear(&FilmNews::Opened(facts));

        assert_eq!(editor.montage().cut, Stay { from: 0, to: 6_000 });
        assert_eq!(editor.montage().clips[0].stay, Stay { from: 4_000, to: 6_000 });
    }

    #[test]
    fn drawings_keep_the_same_look_on_a_video_twice_as_large() {
        let (mut editor, _) = editor();
        let medium =
            |editor: &VideoEditor| ink(editor.style_of(Tool::Stroke(Stroke::Pen)), editor.drawing_scale()).width;
        assert_eq!(medium(&editor), 7);

        let size = Size { width: 2560, height: 1440 };
        editor.hear(&FilmNews::Opened(FilmFacts { size, length: LENGTH, has_sound: false }));
        assert_eq!(medium(&editor), 14);
        assert!(editor.is_dim(Control::Sound));
    }
}
