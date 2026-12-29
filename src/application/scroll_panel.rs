use std::{
    iter,
    rc::Rc,
    time::{Duration, Instant},
};

use super::{
    chrome::{LABEL_TEXT_HEIGHT, Label, label_size},
    ports::TextMeasure,
    recording::{RecordPhase, clock, count_left, share_left},
    scrolling::{Direction, LONGEST_CAPTURE, Mode, Phase},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    settings::{FRAME_RATES, FrameRate, RecordingOptions, Settings, VIDEO_QUALITIES},
    sound::Sound,
    texts::{PLACEHOLDER, Texts},
    voice::{LOUDEST_STEP, VOICE_BARS, Voice},
};

pub const SEGMENT_WELL: i32 = 2;

const PANEL_HEIGHT: i32 = 32;
const TEXT_EDGE: i32 = 12;
const BUTTON_EDGE: i32 = 4;
const GAP: i32 = 4;
const DIVIDER: Size = Size { width: 1, height: 16 };
const DIVIDER_MARGIN: i32 = 6;
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_PADDING_X: i32 = 13;
const TEXT_HEIGHT: f32 = 12.5;
const DOT: i32 = 9;
const GRIP: i32 = 12;
const GRIP_MARGINS: [i32; 2] = [11, 8];
const RECORDING_BUTTON: i32 = 84;
const SCROLL_BUTTON: i32 = 132;
const SCROLL_BUTTON_LEFT: i32 = 7;
const CLOCK_MARGINS: [i32; 2] = [6, 10];
const DOT_GAP: i32 = 8;
const SIGN_WIDTH: i32 = 25;
const TEXT_MARGIN: i32 = 4;
const QUESTION_LEAD: i32 = 10;
const QUESTION_MARGIN: i32 = 8;
const SEGMENT_HEIGHT: i32 = 24;
const SEGMENT_PADDING: i32 = 10;
const SEGMENT_GAP: i32 = 1;
const BUTTON_GLYPH: Glyph = Glyph { side: 14, gap: 7 };
const STOP_GLYPH: Glyph = Glyph { side: 9, gap: 9 };
const CHEVRON: Glyph = Glyph { side: 11, gap: 7 };
const SWITCH_GLYPH: Glyph = Glyph { side: 15, gap: 7 };
const SWITCH_PADDING: i32 = 11;
const PAUSE_GLYPH: Glyph = Glyph { side: 14, gap: 0 };
const SEGMENT_GLYPH: Glyph = Glyph { side: 12, gap: 6 };
const VOICE_GAP: i32 = 4;
const VOICE_BAR: i32 = 2;
const VOICE_HEIGHTS: [i32; VOICE_BARS] = [6, 11, 8, 13];
const TIP_GAP: i32 = 12;
const NOTICE_PADDING: Size = Size { width: 12, height: 7 };
const NOTICE_DETAIL_HEIGHT: f32 = 11.8;
const NOTICE_LINE_GAP: i32 = 1;
const DISTANCE: i32 = 8;
const RING: i32 = 2;
const PREVIEW_WIDTH: i32 = 104;
const PREVIEW_PADDING: i32 = 6;
const PREVIEW_EVERY: Duration = Duration::from_millis(33);
const RESULT_HEIGHT_PERCENT: i32 = 50;
const SMALL_SCREEN_RESULT_PERCENT: i32 = 65;
const COMFORTABLE_RESULT_HEIGHT: i32 = 520;
const PERCENT: i32 = 100;
const HOUR: Duration = Duration::from_secs(3_600);
const SHORT_AND_LONG_CLOCKS: [Duration; 2] = [Duration::ZERO, Duration::from_secs(36_000 - 1)];
const LOCK_ICONS: [PanelIcon; 2] = [PanelIcon::Unlock, PanelIcon::Lock];
const BLINKING_DOTS: [PanelLook; 2] = [PanelLook::RollingDot, PanelLook::DimDot];
const PAUSE_BUTTONS: [(PanelIcon, PanelControl); 2] =
    [(PanelIcon::Pause, PanelControl::Pause), (PanelIcon::Resume, PanelControl::Resume)];
const SWITCHES: [(PanelControl, [PanelIcon; 2]); 3] = [
    (PanelControl::Sound(Sound::Computer), [PanelIcon::SpeakerOff, PanelIcon::Speaker]),
    (PanelControl::Sound(Sound::Microphone), [PanelIcon::MicrophoneOff, PanelIcon::Microphone]),
    (PanelControl::Clicks, [PanelIcon::ClicksOff, PanelIcon::Clicks]),
];
const SCROLL_WAYS: [(ScrollWay, PanelIcon); 3] = [
    (ScrollWay::Down, PanelIcon::ChevronDown),
    (ScrollWay::Up, PanelIcon::ChevronUp),
    (ScrollWay::ByHand, PanelIcon::Scroll),
];
const SEGMENT_LOOKS: [PanelLook; 2] = [PanelLook::Segment, PanelLook::ChosenSegment];
const SWITCH_LOOKS: [PanelLook; 2] = [PanelLook::Unlit, PanelLook::Chosen];
const SIGN_LOOKS: [PanelLook; 2] = [PanelLook::DimSign, PanelLook::Sign];
const CLOCK_LOOKS: [PanelLook; 2] = [PanelLook::Clock, PanelLook::PausedClock];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Rate,
    Quality,
}

impl Choice {
    pub fn labels(self, texts: &Texts) -> [String; 3] {
        match self {
            Choice::Rate => FRAME_RATES.map(rate_label),
            Choice::Quality => texts.video_qualities.map(String::from),
        }
    }

    pub fn chosen_in(self, options: RecordingOptions) -> usize {
        match self {
            Choice::Rate => options.rate as usize,
            Choice::Quality => options.quality as usize,
        }
    }

    pub fn choose(self, settings: &mut Settings, index: usize) {
        match self {
            Choice::Rate => settings.video_rate = FRAME_RATES[index],
            Choice::Quality => settings.video_quality = VIDEO_QUALITIES[index],
        }
    }

    pub fn rows(self, texts: &Texts, settings: &Settings, area: Size) -> [String; 3] {
        let labels = self.labels(texts);

        [0, 1, 2].map(|index| {
            let mut settings = settings.clone();
            self.choose(&mut settings, index);
            let weight = settings.megabytes_a_minute(area).max(1).to_string();

            format!("{}\t{}", labels[index], texts.record_weight.replace(PLACEHOLDER, &weight))
        })
    }

    pub fn name(self, texts: &Texts) -> &'static str {
        [texts.video_rate, texts.video_quality][self as usize]
    }
}

fn rate_label(rate: FrameRate) -> String {
    format!("{} fps", rate.per_second())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollWay {
    #[default]
    Down,
    Up,
    ByHand,
}

impl ScrollWay {
    pub fn direction(self) -> Direction {
        [Direction::Down, Direction::Up, Direction::Down][self as usize]
    }

    pub fn mode(self) -> Mode {
        [Mode::Automatic, Mode::Automatic, Mode::Manual][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelControl {
    Start,
    Stop,
    Cancel,
    Keep,
    Delete,
    Lock,
    Hide,
    Pause,
    Resume,
    Way(ScrollWay),
    Sound(Sound),
    Select(Choice),
    Clicks,
    Signs,
}

impl PanelControl {
    pub fn is_a_button(self) -> bool {
        self != PanelControl::Signs
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelLook {
    Primary,
    Secondary,
    Discard,
    Delete,
    Words,
    Size,
    Segment,
    ChosenSegment,
    RollingDot,
    PausedDot,
    Grip,
    Danger,
    Quiet,
    Counting,
    DimDot,
    Clock,
    PausedClock,
    Chosen,
    Unlit,
    Sign,
    DimSign,
    MuteSign,
    Select,
    Divider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelIcon {
    Record,
    Lock,
    Unlock,
    Hide,
    Stop,
    Discard,
    Cancel,
    Pause,
    Resume,
    Scroll,
    ChevronDown,
    ChevronUp,
    Speaker,
    SpeakerOff,
    Microphone,
    MicrophoneOff,
    Clicks,
    ClicksOff,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PieceState {
    #[default]
    Rest,
    Hovered,
    Pressed,
}

#[derive(Debug, PartialEq)]
pub struct PanelPiece {
    pub area: Rect,
    pub look: PanelLook,
    pub text: String,
    pub icon: Option<PanelIcon>,
    pub time_left: Option<f32>,
    pub control: Option<PanelControl>,
    pub icon_area: Option<Rect>,
    pub voice_bars: Vec<Rect>,
    pub text_area: Rect,
    pub state: PieceState,
}

pub struct PanelNotice {
    pub area: Rect,
    pub lines: [Label; 2],
}

pub struct ScrollPanel {
    pub size: Size,
    pub pieces: Vec<PanelPiece>,
    pub text_height: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointing {
    pub hovered: Option<PanelControl>,
    pub pressed: Option<PanelControl>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingLook {
    pub phase: RecordPhase,
    pub elapsed: Duration,
    pub waited: Duration,
    pub options: RecordingOptions,
    pub is_locked: bool,
    pub is_hidden: bool,
    pub is_paused: bool,
    pub is_dot_dim: bool,
    pub asks_to_discard: bool,
    pub voice: Option<Voice>,
    pub pointing: Pointing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollLook {
    pub phase: Phase,
    pub captured: Size,
    pub way: ScrollWay,
    pub is_lost: bool,
    pub asks_to_discard: bool,
    pub pointing: Pointing,
}

#[derive(Debug, Default)]
pub struct PreviewPace {
    drawn: Option<(Instant, PreviewLook)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewLook {
    pub height: i32,
    pub newest: i32,
}

impl PreviewPace {
    pub fn asks_to_draw(&mut self, look: PreviewLook, now: Instant) -> bool {
        let is_fresh = self.drawn.is_some_and(|(_, drawn)| drawn == look);
        let is_too_soon = self.drawn.is_some_and(|(at, _)| now.duration_since(at) < PREVIEW_EVERY);
        let draws = !is_fresh && !is_too_soon;

        if draws {
            self.drawn = Some((now, look));
        }

        draws
    }

    pub fn forget(&mut self) {
        *self = PreviewPace::default();
    }
}

pub struct PanelLayout {
    pub scale: Scale,
    pub measure: Rc<dyn TextMeasure>,
    pub texts: &'static Texts,
}

#[derive(Clone, Copy)]
struct Glyph {
    side: i32,
    gap: i32,
}

struct Content {
    look: PanelLook,
    text: String,
    icon: Option<PanelIcon>,
    time_left: Option<f32>,
    voice: Option<Voice>,
    control: Option<PanelControl>,
    glyph: Glyph,
    width: i32,
    before: i32,
    after: i32,
}

impl ScrollPanel {
    pub fn control_at(&self, at: Point) -> Option<PanelControl> {
        self.pieces.iter().filter(|piece| piece.area.contains(at)).find_map(|piece| piece.control)
    }

    pub fn area_of(&self, control: PanelControl) -> Option<Rect> {
        let held = self.pieces.iter().filter(|piece| piece.control == Some(control));

        held.map(|piece| piece.area).reduce(Rect::union)
    }

    pub fn microphone(&self) -> Rect {
        let whole = Rect::sized(Point::default(), self.size);

        self.pieces.iter().find(|piece| !piece.voice_bars.is_empty()).map_or(whole, |piece| piece.area)
    }

    pub fn segments(&self) -> Option<Rect> {
        let is_segment = |piece: &&PanelPiece| matches!(piece.look, PanelLook::Segment | PanelLook::ChosenSegment);

        self.pieces.iter().filter(is_segment).map(|piece| piece.area).reduce(Rect::union)
    }
}

impl Pointing {
    fn state_of(&self, control: Option<PanelControl>) -> PieceState {
        let states = [(self.pressed, PieceState::Pressed), (self.hovered, PieceState::Hovered)];

        states
            .into_iter()
            .find(|(on, _)| control.is_some() && *on == control)
            .map_or(PieceState::Rest, |(_, state)| state)
    }
}

impl PanelLayout {
    pub fn panel(&self, look: ScrollLook) -> ScrollPanel {
        self.row(self.contents(look), look.pointing)
    }

    pub fn recording_panel(&self, look: RecordingLook) -> ScrollPanel {
        self.row(self.recording_contents(look), look.pointing)
    }

    pub fn scroll_place(&self, look: ScrollLook, area: Rect, screen: Rect) -> Rect {
        let calm = ScrollLook { asks_to_discard: false, is_lost: false, ..look };
        let ready = self.panel(ScrollLook { phase: Phase::Ready, ..calm }).size;
        let stuck = self.panel(ScrollLook { phase: Phase::ByHand, way: ScrollWay::Down, ..calm }).size;
        let widest = Size { width: ready.width.max(stuck.width), ..ready };
        let corner = panel_place(ready, area, screen, self.scale).origin();

        Rect::sized(Rect::sized(corner, widest).moved_inside(screen).origin(), self.panel(look).size)
    }

    pub fn recording_place(&self, look: RecordingLook, area: Rect, screen: Rect) -> Rect {
        let ready = RecordingLook { phase: RecordPhase::Ready, is_hidden: false, ..look };
        let start = panel_place(self.recording_panel(ready).size, area, screen, self.scale).origin();

        Rect::sized(start, self.recording_panel(look).size).moved_inside(screen)
    }

    pub fn tip_text(&self, control: PanelControl, look: RecordingLook) -> Option<&'static str> {
        let texts = self.texts;

        match control {
            PanelControl::Pause => Some(texts.record_pause),
            PanelControl::Resume => Some(texts.record_resume),
            PanelControl::Lock => Some([texts.record_lock, texts.record_unlock][usize::from(look.is_locked)]),
            PanelControl::Hide => Some(texts.record_hide),
            PanelControl::Sound(sound) => {
                Some(texts.record_sounds[sound as usize][usize::from(look.options.sounds[sound as usize])])
            }
            PanelControl::Select(choice) => Some(choice.name(texts)),
            PanelControl::Clicks => Some(texts.record_clicks[usize::from(look.options.marks_clicks)]),
            PanelControl::Signs => Some(texts.record_signs),
            PanelControl::Cancel => {
                Some([texts.record_cancel, texts.record_discard][usize::from(look.phase == RecordPhase::Recording)])
            }
            _ => None,
        }
    }

    pub fn scroll_tip_text(&self, control: PanelControl, look: ScrollLook) -> Option<&'static str> {
        let texts = self.texts;

        match control {
            PanelControl::Way(ScrollWay::ByHand) => Some(texts.scroll_manual_tip),
            PanelControl::Way(_) => Some(texts.scroll_hint),
            PanelControl::Cancel if look.phase == Phase::Ready => Some(texts.scroll_cancel),
            _ => None,
        }
    }

    pub fn tip(&self, text: &str, button: Rect, screen: Rect) -> Label {
        let size = label_size(text, self.measure.as_ref(), self.scale);

        Label {
            text: text.to_string(),
            area: self.place_beside(button, size, screen),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        }
    }

    pub fn mute_notice(&self, microphone: Rect, screen: Rect) -> PanelNotice {
        let heights = [self.text_height(), self.scale.nearest_px(NOTICE_DETAIL_HEIGHT)];
        let words = self.texts.record_mute;
        let [first, second] = [0, 1].map(|line| self.measure.measure(words[line], heights[line]));
        let [across, down] = [NOTICE_PADDING.width, NOTICE_PADDING.height].map(|side| self.scale.px(side));
        let below = first.height + self.scale.px(NOTICE_LINE_GAP);
        let size = Size {
            width: first.width.max(second.width) + 2 * across,
            height: below + second.height + 2 * down,
        };
        let line = |index: usize, top: i32, size: Size| Label {
            text: words[index].into(),
            area: Rect::sized(Point { x: across, y: down + top }, size),
            text_height: heights[index],
        };

        PanelNotice {
            area: self.place_beside(microphone, size, screen),
            lines: [line(0, 0, first), line(1, below, second)],
        }
    }

    fn place_beside(&self, button: Rect, size: Size, screen: Rect) -> Rect {
        let gap = self.scale.px(TIP_GAP);
        let left = button.center().x - size.width / 2;
        let below = button.bottom + gap;
        let is_too_low = below + size.height > screen.bottom;
        let top = [below, button.top - gap - size.height][usize::from(is_too_low)];

        Rect::sized(Point { x: left, y: top }, size).moved_inside(screen)
    }

    fn bars(&self, voice: Voice, icon: Rect) -> Vec<Rect> {
        let width = self.scale.px(VOICE_BAR);
        let start = icon.right + self.scale.px(VOICE_GAP);

        let bar = |(index, step): (usize, u8)| {
            let tallest = self.scale.px(VOICE_HEIGHTS[index]);
            let height = width + (tallest - width) * i32::from(step) / i32::from(LOUDEST_STEP);
            let height = height + (icon.height() - height) % 2;
            let corner = Point {
                x: start + 2 * width * index as i32,
                y: icon.top + (icon.height() - height) / 2,
            };

            Rect::sized(corner, Size { width, height })
        };

        voice.steps.into_iter().enumerate().map(bar).collect()
    }

    fn voice_room(&self, voice: Option<Voice>) -> i32 {
        let bars = self.scale.px(VOICE_BAR) * (2 * VOICE_BARS as i32 - 1);

        voice.map_or(0, |_| self.scale.px(VOICE_GAP) + bars)
    }

    fn row(&self, contents: Vec<Content>, pointing: Pointing) -> ScrollPanel {
        let height = self.scale.px(PANEL_HEIGHT);
        let ends_with_a_button = contents.last().is_some_and(|content| content.control.is_some());
        let mut left = 0;
        let mut pieces = Vec::new();

        for content in contents {
            let size = Size { width: content.width, height: self.height_of(content.look) };
            let corner = Point { x: left + content.before, y: (height - size.height) / 2 };
            let area = Rect::sized(corner, size);
            let (icon_area, text_area) = self.parts(&content, area);
            let voice_bars = content.voice.zip(icon_area).map_or_else(Vec::new, |(voice, icon)| self.bars(voice, icon));
            left = area.right + content.after;

            pieces.push(PanelPiece {
                area,
                look: content.look,
                text: content.text,
                icon: content.icon,
                time_left: content.time_left,
                control: content.control,
                icon_area,
                voice_bars,
                text_area,
                state: pointing.state_of(content.control),
            });
        }

        let end = pieces.last().map_or(left, |piece| piece.area.right);
        let width = end + self.scale.px([TEXT_EDGE, BUTTON_EDGE][usize::from(ends_with_a_button)]);

        ScrollPanel {
            size: Size { width, height },
            pieces,
            text_height: self.text_height(),
        }
    }

    fn parts(&self, content: &Content, area: Rect) -> (Option<Rect>, Rect) {
        if content.icon.is_none() && content.time_left.is_none() {
            return (None, area);
        }

        if content.look == PanelLook::Select {
            return self.select_parts(area, &content.text);
        }

        let side = self.scale.px(content.glyph.side);
        let labeled = self.labeled_width(&content.text, content.glyph);
        let room = [labeled, side][usize::from(content.text.is_empty())];
        let left = area.left + (area.width() - self.voice_room(content.voice) - room) / 2;
        let icon = Rect::sized(Point { x: left, y: area.top + (area.height() - side) / 2 }, square(side));
        let text = Rect {
            left: left + labeled - self.text_width(&content.text),
            right: left + labeled,
            ..area
        };

        (Some(icon), text)
    }

    fn select_parts(&self, area: Rect, text: &str) -> (Option<Rect>, Rect) {
        let (side, padding) = (self.scale.px(CHEVRON.side), self.scale.px(BUTTON_PADDING_X));
        let corner = Point {
            x: area.right - padding - side,
            y: area.top + (area.height() - side) / 2,
        };
        let left = area.left + padding;

        (Some(Rect::sized(corner, square(side))), Rect { left, right: left + self.text_width(text), ..area })
    }

    fn contents(&self, look: ScrollLook) -> Vec<Content> {
        if look.phase == Phase::Ready {
            return self.ready_contents(look.way);
        }

        let main = self.scroll_button(look.phase);

        if look.asks_to_discard {
            return iter::once(main).chain(self.scroll_question()).collect();
        }

        let discard = self.button(PanelLook::Discard, self.texts.scroll_discard, PanelControl::Cancel);

        vec![main, self.words(self.scroll_words(look)), self.size_label(look.captured), self.divider(), discard]
    }

    fn scroll_words(&self, look: ScrollLook) -> &'static str {
        let texts = self.texts;

        match (look.phase, look.is_lost, look.way) {
            (Phase::ByHand, true, _) => texts.scroll_lost,
            (Phase::ByHand, _, ScrollWay::ByHand) => texts.scroll_by_hand,
            (Phase::ByHand, ..) => texts.scroll_needs_the_wheel,
            (Phase::Still, ..) => texts.scroll_still,
            (_, _, way) => texts.scroll_rolling[way.direction() as usize],
        }
    }

    fn scroll_question(&self) -> [Content; 3] {
        let texts = self.texts;
        let question = Content {
            before: self.scale.px(QUESTION_MARGIN),
            after: self.scale.px(QUESTION_MARGIN + GAP),
            ..self.words(texts.scroll_asks)
        };

        [question, self.keep_button(), self.delete_button(texts.scroll_discard)]
    }

    fn keep_button(&self) -> Content {
        self.button(PanelLook::Secondary, self.texts.record_keep, PanelControl::Keep)
    }

    fn delete_button(&self, text: &str) -> Content {
        Content {
            icon: Some(PanelIcon::Discard),
            width: self.labeled_width(text, BUTTON_GLYPH) + 2 * self.scale.px(BUTTON_PADDING_X),
            ..self.button(PanelLook::Delete, text, PanelControl::Delete)
        }
    }

    fn scroll_button(&self, phase: Phase) -> Content {
        let texts = self.texts;

        let (text, icon, control) = match phase {
            Phase::Ready => (texts.scroll_start, Some(PanelIcon::Resume), PanelControl::Start),
            Phase::Still => (texts.scroll_open, None, PanelControl::Stop),
            Phase::Rolling | Phase::ByHand => (texts.scroll_stop, Some(PanelIcon::Stop), PanelControl::Stop),
        };

        Content {
            icon,
            glyph: [BUTTON_GLYPH, STOP_GLYPH][usize::from(icon == Some(PanelIcon::Stop))],
            width: self.scale.px(SCROLL_BUTTON),
            before: self.scale.px(SCROLL_BUTTON_LEFT),
            ..self.button(PanelLook::Primary, text, control)
        }
    }

    fn ready_contents(&self, chosen: ScrollWay) -> Vec<Content> {
        let start = self.scroll_button(Phase::Ready);
        let mut segments = SCROLL_WAYS.map(|(way, icon)| self.segment(way, icon, way == chosen));
        segments[0].before = self.scale.px(SEGMENT_WELL);
        segments[2].after = self.scale.px(SEGMENT_WELL + GAP);

        iter::once(start).chain(segments).chain([self.icon_button(PanelIcon::Cancel, PanelControl::Cancel)]).collect()
    }

    fn segment(&self, way: ScrollWay, icon: PanelIcon, is_chosen: bool) -> Content {
        let text = self.texts.scroll_ways[way as usize];

        Content {
            icon: Some(icon),
            glyph: SEGMENT_GLYPH,
            width: self.labeled_width(text, SEGMENT_GLYPH) + 2 * self.scale.px(SEGMENT_PADDING),
            after: self.scale.px(SEGMENT_GAP),
            ..self.button(SEGMENT_LOOKS[usize::from(is_chosen)], text, PanelControl::Way(way))
        }
    }

    fn recording_contents(&self, look: RecordingLook) -> Vec<Content> {
        if look.is_hidden {
            return self.clock_group(look);
        }

        let mut contents = vec![self.grip()];

        contents.extend(match look.phase {
            RecordPhase::Ready => self.ready_pieces(look),
            RecordPhase::Starting => self.counting_pieces(look),
            RecordPhase::Recording if look.asks_to_discard => self.asking_pieces(look),
            RecordPhase::Recording => self.rolling_pieces(look),
        });

        contents
    }

    fn ready_pieces(&self, look: RecordingLook) -> Vec<Content> {
        let start = self.main_button(PanelLook::Danger, self.texts.record_start, Some(PanelControl::Start));
        let [speaker, microphone, clicks] = SWITCHES.map(|(control, icons)| self.switch(control, icons, look));

        vec![
            Content { icon: Some(PanelIcon::Record), ..start },
            self.select(Choice::Rate, look),
            self.select(Choice::Quality, look),
            self.divider(),
            speaker,
            self.with_its_word(microphone, look.options.sounds[Sound::Microphone as usize]),
            clicks,
            self.divider(),
            self.lock_button(look),
            self.icon_button(PanelIcon::Cancel, PanelControl::Cancel),
        ]
    }

    fn counting_pieces(&self, look: RecordingLook) -> Vec<Content> {
        let count = Content {
            time_left: Some(share_left(look.waited)),
            ..self.main_button(PanelLook::Counting, &self.starting_text(look.waited), None)
        };

        iter::once(count)
            .chain(self.signs(look))
            .chain([self.divider(), self.lock_button(look), self.icon_button(PanelIcon::Cancel, PanelControl::Cancel)])
            .collect()
    }

    fn rolling_pieces(&self, look: RecordingLook) -> Vec<Content> {
        let (icon, control) = PAUSE_BUTTONS[usize::from(look.is_paused)];
        let pause = Content { glyph: PAUSE_GLYPH, ..self.icon_button(icon, control) };

        iter::once(self.stop_button())
            .chain(self.clock_group(look))
            .chain(self.signs(look))
            .chain([
                pause,
                self.divider(),
                self.lock_button(look),
                self.icon_button(PanelIcon::Hide, PanelControl::Hide),
                self.icon_button(PanelIcon::Discard, PanelControl::Cancel),
            ])
            .collect()
    }

    fn asking_pieces(&self, look: RecordingLook) -> Vec<Content> {
        let before = |contents: &[Content]| -> i32 {
            contents.iter().map(|content| content.before + content.width + content.after).sum()
        };
        let rolling = self.rolling_pieces(look);
        let end_of_the_trash = before(&rolling) - rolling.last().map_or(0, |trash| trash.after);
        let (keep, delete) = (self.keep_button(), self.delete_button(self.texts.record_delete));
        let question = Content {
            before: self.scale.px(QUESTION_LEAD),
            after: self.scale.px(QUESTION_MARGIN + GAP),
            ..self.words(self.texts.record_asks)
        };
        let mut pieces: Vec<Content> = iter::once(self.stop_button()).chain(self.clock_group(look)).collect();
        pieces.push(question);
        let short_by = end_of_the_trash - before(&pieces) - keep.width;
        pieces.push(Content { before: short_by.max(0), ..keep });
        pieces.push(delete);

        pieces
    }

    fn stop_button(&self) -> Content {
        Content {
            icon: Some(PanelIcon::Stop),
            glyph: STOP_GLYPH,
            ..self.main_button(PanelLook::Danger, self.texts.record_stop, Some(PanelControl::Stop))
        }
    }

    fn switch(&self, control: PanelControl, icons: [PanelIcon; 2], look: RecordingLook) -> Content {
        let is_on = usize::from(is_switched_on(control, look.options));

        Content {
            look: SWITCH_LOOKS[is_on],
            ..self.icon_button(icons[is_on], control)
        }
    }

    fn with_its_word(&self, switch: Content, is_on: bool) -> Content {
        let words = self.texts.record_microphone;
        let widest = words.map(|word| self.labeled_width(word, SWITCH_GLYPH)).into_iter().max().unwrap_or_default();

        Content {
            text: words[usize::from(is_on)].into(),
            width: widest + 2 * self.scale.px(SWITCH_PADDING),
            ..switch
        }
    }

    fn signs(&self, look: RecordingLook) -> [Content; 3] {
        let mut signs = SWITCHES.map(|(control, icons)| {
            let is_on = usize::from(is_switched_on(control, look.options));

            Content {
                icon: Some(icons[is_on]),
                control: Some(PanelControl::Signs),
                glyph: SWITCH_GLYPH,
                after: 0,
                ..self.content(SIGN_LOOKS[is_on], self.scale.px(SIGN_WIDTH))
            }
        });
        signs[2].after = self.scale.px(GAP);
        let [speaker, microphone, clicks] = signs;

        [speaker, self.with_the_voice(microphone, look.voice), clicks]
    }

    fn with_the_voice(&self, microphone: Content, voice: Option<Voice>) -> Content {
        let Some(shown) = voice else {
            return microphone;
        };

        Content {
            look: [PanelLook::Sign, PanelLook::MuteSign][usize::from(shown.is_mute)],
            voice,
            width: microphone.width + self.voice_room(voice),
            ..microphone
        }
    }

    fn starting_text(&self, waited: Duration) -> String {
        match count_left(waited) {
            0 => self.texts.record_starting.into(),
            count => self.texts.record_counting.replace(PLACEHOLDER, &count.to_string()),
        }
    }

    fn main_button(&self, look: PanelLook, text: &str, control: Option<PanelControl>) -> Content {
        let texts = self.texts;
        let counting = self.starting_text(Duration::ZERO);
        let words = [texts.record_start, texts.record_stop, texts.record_starting, &counting];
        let widest = words.map(|word| self.labeled_width(word, BUTTON_GLYPH)).into_iter().max().unwrap_or_default();
        let width = widest + 2 * self.scale.px(TEXT_MARGIN);

        Content {
            text: text.to_string(),
            control,
            ..self.content(look, width.max(self.scale.px(RECORDING_BUTTON)))
        }
    }

    fn lock_button(&self, look: RecordingLook) -> Content {
        self.icon_button(LOCK_ICONS[usize::from(look.is_locked)], PanelControl::Lock)
    }

    fn icon_button(&self, icon: PanelIcon, control: PanelControl) -> Content {
        Content {
            icon: Some(icon),
            control: Some(control),
            glyph: SWITCH_GLYPH,
            ..self.content(PanelLook::Quiet, self.scale.px(BUTTON_HEIGHT))
        }
    }

    fn select(&self, choice: Choice, look: RecordingLook) -> Content {
        let labels = choice.labels(self.texts);
        let widest = labels.iter().map(|label| self.labeled_width(label, CHEVRON)).max().unwrap_or_default();

        Content {
            text: labels[choice.chosen_in(look.options)].clone(),
            icon: Some(PanelIcon::ChevronDown),
            control: Some(PanelControl::Select(choice)),
            ..self.content(PanelLook::Select, widest + 2 * self.scale.px(BUTTON_PADDING_X))
        }
    }

    fn labeled_width(&self, text: &str, glyph: Glyph) -> i32 {
        self.scale.px(glyph.side) + self.scale.px(glyph.gap) + self.text_width(text)
    }

    fn grip(&self) -> Content {
        let [before, after] = GRIP_MARGINS.map(|margin| self.scale.px(margin));

        Content {
            before,
            after: after + self.scale.px(GAP),
            ..self.content(PanelLook::Grip, self.scale.px(GRIP))
        }
    }

    fn divider(&self) -> Content {
        Content {
            before: self.scale.px(DIVIDER_MARGIN),
            after: self.scale.px(DIVIDER_MARGIN + GAP),
            ..self.content(PanelLook::Divider, self.scale.px(DIVIDER.width).max(1))
        }
    }

    fn clock_group(&self, look: RecordingLook) -> Vec<Content> {
        let [before, after] = CLOCK_MARGINS.map(|margin| self.scale.px(margin));
        let dot = Content {
            before: [before, self.scale.px(TEXT_EDGE)][usize::from(look.is_hidden)],
            after: self.scale.px(DOT_GAP),
            ..self.content(recording_dot(look), self.scale.px(DOT))
        };
        let widest = SHORT_AND_LONG_CLOCKS[usize::from(look.elapsed >= HOUR)];
        let time = Content {
            text: clock(look.elapsed),
            after,
            ..self.content(CLOCK_LOOKS[usize::from(look.is_paused)], self.text_width(&clock(widest)))
        };

        vec![dot, time]
    }

    fn button(&self, look: PanelLook, text: &str, control: PanelControl) -> Content {
        Content {
            text: text.to_string(),
            control: Some(control),
            ..self.content(look, self.text_width(text) + 2 * self.scale.px(BUTTON_PADDING_X))
        }
    }

    fn words(&self, text: &str) -> Content {
        let margin = self.scale.px(TEXT_MARGIN);

        Content {
            text: text.to_string(),
            before: margin,
            after: margin + self.scale.px(GAP),
            ..self.content(PanelLook::Words, self.text_width(text))
        }
    }

    fn size_label(&self, captured: Size) -> Content {
        let widest = size_text(Size { width: captured.width, height: LONGEST_CAPTURE });

        Content {
            look: PanelLook::Size,
            width: self.text_width(&widest),
            ..self.words(&size_text(captured))
        }
    }

    fn content(&self, look: PanelLook, width: i32) -> Content {
        Content {
            look,
            text: String::new(),
            icon: None,
            time_left: None,
            voice: None,
            control: None,
            glyph: BUTTON_GLYPH,
            width,
            before: 0,
            after: self.scale.px(GAP),
        }
    }

    fn height_of(&self, look: PanelLook) -> i32 {
        let height = match look {
            PanelLook::RollingDot | PanelLook::PausedDot | PanelLook::DimDot => DOT,
            PanelLook::Segment | PanelLook::ChosenSegment => SEGMENT_HEIGHT,
            PanelLook::Divider => DIVIDER.height,
            _ => BUTTON_HEIGHT,
        };

        self.scale.px(height)
    }

    fn text_width(&self, text: &str) -> i32 {
        self.measure.measure(text, self.text_height()).width
    }

    fn text_height(&self) -> i32 {
        self.scale.exact_px(TEXT_HEIGHT).round() as i32
    }
}

fn square(side: i32) -> Size {
    Size { width: side, height: side }
}

fn recording_dot(look: RecordingLook) -> PanelLook {
    [BLINKING_DOTS[usize::from(look.is_dot_dim)], PanelLook::PausedDot][usize::from(look.is_paused)]
}

fn is_switched_on(control: PanelControl, options: RecordingOptions) -> bool {
    match control {
        PanelControl::Sound(sound) => options.sounds[sound as usize],
        _ => options.marks_clicks,
    }
}

pub fn panel_place(panel: Size, area: Rect, screen: Rect, scale: Scale) -> Rect {
    let distance = scale.px(DISTANCE) + ring_width(scale);
    let left = area.center().x - panel.width / 2;
    let below = Rect::sized(Point { x: left, y: area.bottom + distance }, panel);
    let above = Rect::sized(Point { x: left, y: area.top - distance - panel.height }, panel);
    let inside = Rect::sized(Point { x: left, y: area.bottom - distance - panel.height }, panel);
    let fits = |place: &Rect| place.top >= screen.top && place.bottom <= screen.bottom;

    [below, above].into_iter().find(fits).unwrap_or(inside).moved_inside(screen)
}

pub fn preview_place(area: Rect, screen: Rect, scale: Scale) -> Option<Rect> {
    let (edge, distance, width) = (area.inflated(ring_width(scale)), scale.px(DISTANCE), scale.px(PREVIEW_WIDTH));
    let size = Size { width, height: edge.height() };
    let right = Rect::sized(Point { x: edge.right + distance, y: edge.top }, size);
    let left = Rect::sized(Point { x: edge.left - distance - width, y: edge.top }, size);
    let fits = |place: &Rect| place.left >= screen.left && place.right <= screen.right;

    [right, left].into_iter().find(fits).map(|place| place.moved_inside(screen))
}

pub fn preview_room(place: Size, scale: Scale) -> Size {
    let padding = 2 * scale.px(PREVIEW_PADDING);

    Size { width: place.width - padding, height: place.height - padding }
}

pub fn picture_spot(place: Size, picture: Size, scale: Scale) -> Point {
    Point {
        x: (place.width - picture.width) / 2,
        y: scale.px(PREVIEW_PADDING),
    }
}

pub fn ring_width(scale: Scale) -> i32 {
    scale.px(RING).max(1)
}

pub fn result_place(picture: Size, area: Rect, screen: Rect) -> Rect {
    let size = Size {
        width: picture.width.min(screen.width()),
        height: picture.height.min(result_height(screen.height())),
    };

    Rect::sized(area.origin(), size).moved_inside(screen)
}

fn result_height(screen: i32) -> i32 {
    let share = |percent: i32| screen * percent / PERCENT;

    share(RESULT_HEIGHT_PERCENT).max(COMFORTABLE_RESULT_HEIGHT.min(share(SMALL_SCREEN_RESULT_PERCENT)))
}

fn size_text(size: Size) -> String {
    format!("{} × {}", size.width, size.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{settings::VideoQuality, texts::PORTUGUESE};

    const CHARACTER_WIDTH: i32 = 7;
    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * CHARACTER_WIDTH, height }
        }
    }

    fn layout() -> PanelLayout {
        PanelLayout {
            scale: Scale::from_dpi(96),
            measure: Rc::new(FixedMeasure),
            texts: &PORTUGUESE,
        }
    }

    fn looks(panel: &ScrollPanel) -> Vec<PanelLook> {
        panel.pieces.iter().map(|piece| piece.look).collect()
    }

    fn scroll_look(phase: Phase, height: i32) -> ScrollLook {
        ScrollLook {
            phase,
            captured: Size { width: 760, height },
            way: ScrollWay::Down,
            is_lost: false,
            asks_to_discard: false,
            pointing: Pointing::default(),
        }
    }

    #[test]
    fn the_ready_panel_starts_with_a_button_then_a_choice_of_three_ways_and_the_x() {
        use PanelLook::{ChosenSegment, Primary, Quiet, Segment};

        let panel = layout().panel(scroll_look(Phase::Ready, 440));
        let start = &panel.pieces[0];

        assert_eq!(looks(&panel), [Primary, ChosenSegment, Segment, Segment, Quiet]);
        assert_eq!((start.text.as_str(), start.control), ("Começar", Some(PanelControl::Start)));
        assert_eq!(start.area, Rect { left: 7, top: 2, right: 139, bottom: 30 });
        assert_eq!(texts_of(&panel)[1..4], ["Para baixo", "Para cima", "Manual"]);
        assert_eq!(icons(&panel)[1..4], [PanelIcon::ChevronDown, PanelIcon::ChevronUp, PanelIcon::Scroll].map(Some));
        assert_eq!(panel.size, Size { width: panel.pieces[4].area.right + 4, height: 32 });
        assert_eq!(panel.pieces[4].control, Some(PanelControl::Cancel));
    }

    #[test]
    fn the_chosen_way_lights_its_part_of_the_choice_and_only_marks_what_start_will_do() {
        let look = ScrollLook { way: ScrollWay::ByHand, ..scroll_look(Phase::Ready, 440) };
        let panel = layout().panel(look);
        let (first, last) = (panel.pieces[1].area, panel.pieces[3].area);
        let tip = |control| layout().scroll_tip_text(control, look);

        assert_eq!(looks(&panel)[1..4], [PanelLook::Segment, PanelLook::Segment, PanelLook::ChosenSegment]);
        assert_eq!(
            controls(&panel)[1..4],
            [ScrollWay::Down, ScrollWay::Up, ScrollWay::ByHand].map(|way| Some(PanelControl::Way(way)))
        );
        assert_eq!(panel.segments(), Some(Rect { right: last.right, ..first }));
        assert_eq!((look.way.mode(), ScrollWay::Up.mode()), (Mode::Manual, Mode::Automatic));
        assert_eq!(ScrollWay::Up.direction(), Direction::Up);
        assert_eq!(tip(PanelControl::Way(ScrollWay::Up)), Some("Rola sozinha até você clicar em Parar"));
        assert_eq!(
            tip(PanelControl::Way(ScrollWay::ByHand)),
            Some("Você rola com a roda do mouse, para cima ou para baixo")
        );
        assert_eq!(tip(PanelControl::Cancel), Some("Cancelar (Esc)"));
        assert_eq!(tip(PanelControl::Start), None);
    }

    #[test]
    fn while_rolling_the_size_keeps_room_for_the_longest_capture_and_discard_stands_apart() {
        use PanelLook::{Discard, Divider, Primary, Size as Measured, Words};

        let short = layout().panel(scroll_look(Phase::Rolling, 440));
        let long = layout().panel(scroll_look(Phase::Rolling, 12_345));

        assert_eq!(looks(&short), [Primary, Words, Measured, Divider, Discard]);
        assert_eq!(texts_of(&short), ["Parar", "Rolando para baixo", "760 × 440", "", "Descartar"]);
        assert_eq!(long.pieces[2].text, "760 × 12345");
        assert_eq!(short.size, long.size);
        assert_eq!([0, 4].map(|at| short.pieces[at].control), [PanelControl::Stop, PanelControl::Cancel].map(Some));
    }

    #[test]
    fn rolling_up_says_so() {
        let up = ScrollLook { way: ScrollWay::Up, ..scroll_look(Phase::Rolling, 440) };

        assert_eq!(layout().panel(up).pieces[1].text, "Rolando para cima");
    }

    #[test]
    fn when_the_page_stops_the_button_opens_the_capture_in_the_same_place_and_width() {
        let area = Rect { left: 400, top: 100, right: 1160, bottom: 500 };
        let near_the_edge = Rect { left: 1500, right: 1900, ..area };
        let ways = [ScrollWay::Down, ScrollWay::ByHand];
        let phases = [Phase::Ready, Phase::Rolling, Phase::Still, Phase::ByHand];

        for area in [area, near_the_edge] {
            let main = |look| {
                layout().panel(look).pieces[0].area.translated(layout().scroll_place(look, area, SCREEN).origin())
            };
            let start = main(scroll_look(Phase::Ready, 440));

            for (phase, way) in phases.into_iter().flat_map(|phase| ways.map(|way| (phase, way))) {
                let look = ScrollLook { way, ..scroll_look(phase, 900) };
                let asking = ScrollLook { asks_to_discard: phase != Phase::Ready, ..look };

                assert!(layout().scroll_place(look, area, SCREEN).right <= SCREEN.right);
                assert_eq!((main(look), main(asking)), (start, start), "{phase:?} {way:?}");
            }
        }

        let still = layout().panel(scroll_look(Phase::Still, 900));
        assert_eq!(texts_of(&still)[..2], ["Abrir a captura", "A página parou de rolar"]);
        assert_eq!((still.pieces[0].icon, still.pieces[0].control), (None, Some(PanelControl::Stop)));
    }

    #[test]
    fn discarding_a_capture_asks_first_with_keep_before_a_discard_that_is_only_an_outline() {
        let asking = ScrollLook { asks_to_discard: true, ..scroll_look(Phase::Rolling, 900) };
        let panel = layout().panel(asking);

        assert_eq!(texts_of(&panel), ["Parar", "Descartar a captura?", "Manter", "Descartar"]);
        assert_eq!(looks(&panel)[2..], [PanelLook::Secondary, PanelLook::Delete]);
        assert_eq!(controls(&panel)[2..], [PanelControl::Keep, PanelControl::Delete].map(Some));
        assert_eq!(panel.pieces[3].icon, Some(PanelIcon::Discard));
    }

    #[test]
    fn by_hand_the_panel_asks_for_the_mouse_wheel_and_says_when_the_page_did_not_scroll_by_itself() {
        let gave_up = scroll_look(Phase::ByHand, 440);
        let words = |way| layout().panel(ScrollLook { way, ..gave_up }).pieces.swap_remove(1).text;

        assert_eq!(words(ScrollWay::ByHand), "Role com a roda do mouse");
        assert_eq!(words(ScrollWay::Down), "Esta página não rola sozinha. Use a roda do mouse");
        assert_eq!(layout().panel(gave_up).pieces[0].text, "Parar");
    }

    #[test]
    fn by_hand_a_turn_too_far_asks_to_go_back_a_little() {
        let lost = ScrollLook { is_lost: true, ..scroll_look(Phase::ByHand, 440) };

        assert_eq!(layout().panel(lost).pieces[1].text, "Rápido demais: volte um pouco");
    }

    #[test]
    fn the_preview_stands_beside_the_area_on_the_side_with_room() {
        let scale = Scale::from_dpi(96);
        let middle = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
        let near_the_right = Rect { left: 1500, right: 1880, ..middle };

        assert_eq!(preview_place(middle, SCREEN, scale), Some(Rect { left: 1010, top: 98, right: 1114, bottom: 502 }));
        assert_eq!(preview_place(near_the_right, SCREEN, scale).map(|place| place.right), Some(1490));
        assert_eq!(preview_place(Rect { left: 0, right: 1920, ..middle }, SCREEN, scale), None);
    }

    #[test]
    fn the_preview_draws_a_change_at_most_every_33_ms() {
        let start = Instant::now();
        let later = |ms: u64| start + Duration::from_millis(ms);
        let look = PreviewLook { height: 100, newest: 0 };
        let mut pace = PreviewPace::default();

        assert!(pace.asks_to_draw(look, start));
        assert!(!pace.asks_to_draw(look, later(200)));
        assert!(!pace.asks_to_draw(PreviewLook { newest: 20, ..look }, later(20)));
        assert!(pace.asks_to_draw(PreviewLook { newest: 20, ..look }, later(40)));
        assert!(!pace.asks_to_draw(PreviewLook { height: 140, ..look }, later(50)));
        assert!(pace.asks_to_draw(PreviewLook { height: 140, ..look }, later(80)));
        pace.forget();
        assert!(pace.asks_to_draw(PreviewLook { height: 140, ..look }, later(81)));
    }

    #[test]
    fn the_preview_picture_sits_centered_inside_its_padding() {
        let scale = Scale::from_dpi(96);
        let place = Size { width: 104, height: 404 };

        assert_eq!(preview_room(place, scale), Size { width: 92, height: 392 });
        assert_eq!(picture_spot(place, Size { width: 40, height: 392 }, scale), Point { x: 32, y: 6 });
    }

    fn recording_look(phase: RecordPhase, seconds: u64) -> RecordingLook {
        RecordingLook {
            voice: None,
            phase,
            elapsed: Duration::from_secs(seconds),
            waited: Duration::ZERO,
            options: Settings::default().recording_options(),
            is_locked: false,
            is_hidden: false,
            is_paused: false,
            is_dot_dim: false,
            asks_to_discard: false,
            pointing: Pointing::default(),
        }
    }

    fn icons(panel: &ScrollPanel) -> Vec<Option<PanelIcon>> {
        panel.pieces.iter().map(|piece| piece.icon).collect()
    }

    fn texts_of(panel: &ScrollPanel) -> Vec<&str> {
        panel.pieces.iter().map(|piece| piece.text.as_str()).collect()
    }

    fn controls(panel: &ScrollPanel) -> Vec<Option<PanelControl>> {
        panel.pieces.iter().map(|piece| piece.control).collect()
    }

    #[test]
    fn before_recording_the_panel_shows_record_then_the_video_the_switches_and_the_window_apart() {
        use PanelLook::{Chosen, Danger, Divider, Grip, Quiet, Select, Unlit};

        let ready = layout().recording_panel(recording_look(RecordPhase::Ready, 0));
        let record = &ready.pieces[1];
        let (icon, text) = (record.icon_area.unwrap(), record.text_area);

        assert_eq!(looks(&ready), [Grip, Danger, Select, Select, Divider, Chosen, Unlit, Unlit, Divider, Quiet, Quiet]);
        assert_eq!((record.icon, record.text.as_str()), (Some(PanelIcon::Record), "Gravar"));
        assert_eq!(
            controls(&ready),
            [
                None,
                Some(PanelControl::Start),
                Some(PanelControl::Select(Choice::Rate)),
                Some(PanelControl::Select(Choice::Quality)),
                None,
                Some(PanelControl::Sound(Sound::Computer)),
                Some(PanelControl::Sound(Sound::Microphone)),
                Some(PanelControl::Clicks),
                None,
                Some(PanelControl::Lock),
                Some(PanelControl::Cancel)
            ]
        );
        assert!(record.area.left < icon.left && icon.right < text.left && text.right < record.area.right);
        assert_eq!(icon.center().y, record.area.center().y);
    }

    #[test]
    fn the_pieces_stand_4_px_apart_and_a_thin_line_with_more_room_parts_the_groups() {
        let ready = layout().recording_panel(recording_look(RecordPhase::Ready, 0));
        let gap = |at: usize| ready.pieces[at + 1].area.left - ready.pieces[at].area.right;
        let line = ready.pieces[4].area;

        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(gap), [12, 4, 4, 10, 10, 4, 4, 10, 10, 4]);
        assert_eq!((line.size(), line.top + line.bottom), (Size { width: 1, height: 16 }, ready.size.height));
        assert_eq!(ready.pieces[1].area, Rect { left: 35, top: 2, right: 119, bottom: 30 });
    }

    #[test]
    fn a_select_shows_its_choice_beside_a_chevron_and_keeps_its_width_when_the_choice_changes() {
        let at = |video_rate, video_quality| {
            let settings = Settings { video_rate, video_quality, ..Settings::default() };
            let look = RecordingLook {
                options: settings.recording_options(),
                ..recording_look(RecordPhase::Ready, 0)
            };

            layout().recording_panel(look)
        };
        let (usual, sharp) = (at(FrameRate::Thirty, VideoQuality::Normal), at(FrameRate::Sixty, VideoQuality::Sharp));
        let texts = |panel: &ScrollPanel| [2, 3].map(|index| panel.pieces[index].text.clone());
        let (select, chevron) = (usual.pieces[2].area, usual.pieces[2].icon_area.unwrap());

        assert_eq!(texts(&usual), ["30 fps", "Normal"]);
        assert_eq!(texts(&sharp), ["60 fps", "Nítido"]);
        assert_eq!(usual.pieces[2].icon, Some(PanelIcon::ChevronDown));
        assert_eq!(usual.size, sharp.size);
        assert_eq!(usual.pieces[3].text_area.left, sharp.pieces[3].text_area.left);
        assert!(usual.pieces[2].text_area.right < chevron.left && chevron.right < select.right);
        assert_eq!(chevron.top - select.top, (select.height() - chevron.height()) / 2);
    }

    #[test]
    fn choosing_from_a_select_changes_only_its_own_setting() {
        let mut settings = Settings::default();
        Choice::Rate.choose(&mut settings, 2);
        Choice::Quality.choose(&mut settings, 0);

        assert_eq!((settings.video_rate, settings.video_quality), (FrameRate::Sixty, VideoQuality::Light));
        assert_eq!(Choice::Rate.chosen_in(settings.recording_options()), 2);
        assert_eq!(Choice::Quality.chosen_in(settings.recording_options()), 0);
        assert_eq!(Choice::Rate.labels(&PORTUGUESE), ["15 fps", "30 fps", "60 fps"]);
    }

    #[test]
    fn a_switch_is_blue_while_on_and_a_gray_button_while_off_and_the_microphone_says_which_in_words() {
        let with = |is_on: bool| {
            let options = RecordingOptions {
                sounds: [is_on; 2],
                marks_clicks: is_on,
                ..Settings::default().recording_options()
            };

            RecordingLook { options, ..recording_look(RecordPhase::Ready, 0) }
        };

        let panels = [false, true].map(|is_on| layout().recording_panel(with(is_on)));

        let switches =
            |panel: &ScrollPanel| [5, 6, 7].map(|at| (panel.pieces[at].look, panel.pieces[at].icon.unwrap()));

        let tip = |is_on| layout().tip_text(PanelControl::Clicks, with(is_on));

        assert_eq!(
            switches(&panels[1]),
            [PanelIcon::Speaker, PanelIcon::Microphone, PanelIcon::Clicks].map(|icon| (PanelLook::Chosen, icon))
        );
        assert_eq!(
            switches(&panels[0]),
            [PanelIcon::SpeakerOff, PanelIcon::MicrophoneOff, PanelIcon::ClicksOff]
                .map(|icon| (PanelLook::Unlit, icon))
        );
        assert_eq!(panels.each_ref().map(|panel| panel.pieces[6].text.as_str()), ["Sem microfone", "Microfone"]);
        assert_eq!(panels[0].pieces[6].area, panels[1].pieces[6].area);
        assert_eq!(tip(true), Some("Mostrar meus cliques: ligado. Clique para desligar"));
        assert_eq!(tip(false), Some("Mostrar meus cliques: desligado. Clique para ligar"));
    }

    #[test]
    fn each_choice_of_a_list_says_what_a_minute_of_the_area_weighs() {
        const AREA: Size = Size { width: 1280, height: 720 };
        let rows = |choice: Choice, area| choice.rows(&PORTUGUESE, &Settings::default(), area);

        assert_eq!(
            rows(Choice::Quality, AREA),
            ["Leve\tuns 11 MB/min", "Normal\tuns 15 MB/min", "Nítido\tuns 34 MB/min"]
        );
        assert_eq!(rows(Choice::Rate, AREA)[0], "15 fps\tuns 8 MB/min");
        assert_eq!(rows(Choice::Quality, Size { width: 4, height: 4 })[1], "Normal\tuns 1 MB/min");
        assert_eq!(
            [Choice::Rate, Choice::Quality].map(|choice| choice.name(&PORTUGUESE)),
            ["Quadros por segundo", "Qualidade"]
        );
    }

    #[test]
    fn the_switches_stay_in_sight_as_signs_that_only_tell_why_they_do_not_answer() {
        let signs = |phase, first: usize| {
            let panel = layout().recording_panel(recording_look(phase, 0));

            [0, 1, 2].map(|at| {
                let sign = &panel.pieces[first + at];

                (sign.look, sign.icon.unwrap(), sign.control.unwrap())
            })
        };

        let shown = [
            (PanelLook::Sign, PanelIcon::Speaker, PanelControl::Signs),
            (PanelLook::DimSign, PanelIcon::MicrophoneOff, PanelControl::Signs),
            (PanelLook::DimSign, PanelIcon::ClicksOff, PanelControl::Signs),
        ];

        let rolling = recording_look(RecordPhase::Recording, 0);
        let panel = layout().recording_panel(rolling);

        assert_eq!(signs(RecordPhase::Starting, 2), shown);
        assert_eq!(signs(RecordPhase::Recording, 4), shown);
        assert!(!PanelControl::Signs.is_a_button() && PanelControl::Pause.is_a_button());
        assert_eq!(panel.area_of(PanelControl::Signs).unwrap().width(), 75);

        let side_of = |phase, icon| {
            let panel = layout().recording_panel(recording_look(phase, 0));
            let piece = panel.pieces.iter().find(|piece| piece.icon == Some(icon)).unwrap();

            piece.icon_area.unwrap().width()
        };

        for (_, icon, _) in shown {
            assert_eq!(side_of(RecordPhase::Recording, icon), side_of(RecordPhase::Ready, icon));
        }

        assert_eq!(
            layout().tip_text(PanelControl::Signs, rolling),
            Some("Som, microfone e cliques só mudam antes de gravar")
        );
    }

    #[test]
    fn the_count_runs_inside_the_button_as_a_ring_that_empties_beside_the_seconds_left() {
        let counting = |waited: u64| {
            let look = RecordingLook {
                waited: Duration::from_millis(waited),
                is_locked: true,
                ..recording_look(RecordPhase::Starting, 0)
            };

            layout().recording_panel(look)
        };

        let count = |waited| {
            let button = counting(waited).pieces.swap_remove(1);

            (button.text, button.time_left)
        };

        let panel = counting(0);
        let button = &panel.pieces[1];

        assert_eq!(count(0), ("Em 3 s".into(), Some(1.0)));
        assert_eq!(count(1_500), ("Em 2 s".into(), Some(0.5)));
        assert_eq!(count(3_000), ("Já vai".into(), Some(0.0)));
        assert_eq!((button.look, button.icon, button.control), (PanelLook::Counting, None, None));
        assert!(button.icon_area.unwrap().right < button.text_area.left);
        assert_eq!(controls(&panel)[6..], [Some(PanelControl::Lock), Some(PanelControl::Cancel)]);
        assert_eq!(panel.pieces[6].icon, Some(PanelIcon::Lock));
    }

    #[test]
    fn the_main_button_stays_in_place_from_record_to_the_count_to_stop() {
        let area = Rect { left: 400, top: 100, right: 1000, bottom: 500 };

        let main = |phase, area| {
            let look = RecordingLook { asks_to_discard: true, ..recording_look(phase, 0) };
            let place = layout().recording_place(look, area, SCREEN);

            layout().recording_panel(look).pieces[1].area.translated(place.origin())
        };

        let near_the_edge = Rect { left: 1700, right: 1900, ..area };

        for area in [area, near_the_edge] {
            let record = main(RecordPhase::Ready, area);

            assert_eq!(main(RecordPhase::Starting, area), record);
            assert_eq!(main(RecordPhase::Recording, area), record);
        }
    }

    #[test]
    fn the_word_and_the_icon_sit_together_in_the_middle_of_the_main_button() {
        for phase in [RecordPhase::Ready, RecordPhase::Starting, RecordPhase::Recording] {
            let panel = layout().recording_panel(recording_look(phase, 0));
            let button = &panel.pieces[1];
            let (before, after) =
                (button.icon_area.unwrap().left - button.area.left, button.area.right - button.text_area.right);

            assert!((0..=1).contains(&(after - before)), "{phase:?}: {before} before and {after} after");
            assert_eq!(button.area.width(), 84);
        }
    }

    #[test]
    fn while_recording_stop_comes_first_and_the_trash_last_with_the_clock_between_them() {
        let at = |seconds| layout().recording_panel(recording_look(RecordPhase::Recording, seconds));
        let (early, later, late) = (at(12), at(3_599), at(4_000));
        let signs = Some(PanelControl::Signs);

        assert_eq!(
            controls(&early),
            [
                None,
                Some(PanelControl::Stop),
                None,
                None,
                signs,
                signs,
                signs,
                Some(PanelControl::Pause),
                None,
                Some(PanelControl::Lock),
                Some(PanelControl::Hide),
                Some(PanelControl::Cancel)
            ]
        );
        assert_eq!((early.pieces[3].look, early.pieces[3].text.as_str()), (PanelLook::Clock, "00:12"));
        assert!([7, 9, 10, 11].iter().all(|at| early.pieces[*at].area.size() == square(28)));
        assert_eq!((early.pieces[1].look, early.pieces[1].text.as_str()), (PanelLook::Danger, "Parar"));
        assert_eq!(early.pieces[11].icon, Some(PanelIcon::Discard));
        assert_eq!(late.pieces[3].text, "1:06:40");
        assert_eq!(early.size, later.size);
    }

    #[test]
    fn the_trash_gives_its_place_to_keep_and_only_past_it_stands_the_outlined_delete() {
        let calm = recording_look(RecordPhase::Recording, 12);
        let asking = RecordingLook { asks_to_discard: true, ..calm };
        let (before, after) = (layout().recording_panel(calm), layout().recording_panel(asking));
        let (trash, keep, delete) = (&before.pieces[11], &after.pieces[5], &after.pieces[6]);

        assert_eq!(before.pieces[..4], after.pieces[..4]);
        assert_eq!(texts_of(&after)[4..], ["Apagar a gravação?", "Manter", "Apagar"]);
        assert_eq!((keep.look, keep.control), (PanelLook::Secondary, Some(PanelControl::Keep)));
        assert_eq!((delete.look, delete.control), (PanelLook::Delete, Some(PanelControl::Delete)));
        assert_eq!(delete.icon, Some(PanelIcon::Discard));
        assert!(keep.area.left <= trash.area.left && keep.area.right >= trash.area.right);
        assert!(delete.area.left >= trash.area.right);
    }

    #[test]
    fn the_recording_dot_blinks_by_dimming() {
        let dim = layout().recording_panel(RecordingLook {
            is_dot_dim: true,
            ..recording_look(RecordPhase::Recording, 12)
        });

        assert_eq!(dim.pieces[2].look, PanelLook::DimDot);
    }

    #[test]
    fn a_paused_recording_turns_the_dot_and_the_clock_amber_and_offers_to_resume() {
        let rolling = recording_look(RecordPhase::Recording, 12);

        let look = RecordingLook {
            is_paused: true,
            is_locked: true,
            is_dot_dim: true,
            ..rolling
        };
        let paused = layout().recording_panel(look);

        assert_eq!(looks(&paused)[2..4], [PanelLook::PausedDot, PanelLook::PausedClock]);
        assert_eq!(
            (paused.pieces[7].icon, paused.pieces[7].control),
            (Some(PanelIcon::Resume), Some(PanelControl::Resume))
        );
        assert_eq!(paused.pieces[9].icon, Some(PanelIcon::Lock));
        assert_eq!(paused.size, layout().recording_panel(rolling).size);
    }

    #[test]
    fn a_hidden_panel_is_a_pill_with_only_the_dot_and_the_clock() {
        let early = layout().recording_panel(recording_look(RecordPhase::Recording, 12));
        let hidden = layout().recording_panel(RecordingLook {
            is_hidden: true,
            ..recording_look(RecordPhase::Recording, 12)
        });

        assert_eq!(looks(&hidden), [PanelLook::RollingDot, PanelLook::Clock]);
        assert_eq!(controls(&hidden), [None, None]);
        assert!(hidden.size.width < early.size.width);
    }

    #[test]
    fn the_hovered_button_lights_and_the_pressed_one_shows_pressed() {
        let pointing = Pointing {
            hovered: Some(PanelControl::Pause),
            pressed: Some(PanelControl::Hide),
        };
        let panel = layout().recording_panel(RecordingLook { pointing, ..recording_look(RecordPhase::Recording, 12) });
        let states: Vec<PieceState> = panel.pieces.iter().map(|piece| piece.state).collect();

        assert_eq!(states[7], PieceState::Hovered);
        assert_eq!(states[10], PieceState::Pressed);
        assert_eq!(states.iter().filter(|state| **state == PieceState::Rest).count(), states.len() - 2);
    }

    #[test]
    fn each_icon_button_names_what_it_does() {
        let (ready, rolling) = (recording_look(RecordPhase::Ready, 0), recording_look(RecordPhase::Recording, 12));
        let locked = RecordingLook { is_locked: true, ..rolling };
        let tip = |control, look| layout().tip_text(control, look);

        assert_eq!(tip(PanelControl::Pause, rolling), Some("Pausar"));
        assert_eq!(tip(PanelControl::Resume, rolling), Some("Retomar"));
        assert_eq!(tip(PanelControl::Lock, rolling), Some("Travar a área. Agora dá para mover pela borda"));
        assert_eq!(tip(PanelControl::Lock, locked), Some("Destravar a área"));
        assert_eq!(tip(PanelControl::Hide, rolling), Some("Encolher o painel. Ele não aparece no vídeo"));
        assert_eq!(tip(PanelControl::Cancel, rolling), Some("Apagar a gravação"));
        assert_eq!(tip(PanelControl::Cancel, ready), Some("Cancelar"));
        assert_eq!(tip(PanelControl::Stop, rolling), None);
        assert_eq!(
            tip(PanelControl::Sound(Sound::Computer), ready),
            Some("Som do computador ligado. Clique para tirar")
        );
        assert_eq!(
            tip(PanelControl::Sound(Sound::Microphone), ready),
            Some("Microfone desligado. Clique para gravar sua voz")
        );
    }

    #[test]
    fn a_tip_sits_centered_below_its_button_or_above_it_at_the_bottom_of_the_screen() {
        let button = Rect { left: 400, top: 500, right: 428, bottom: 528 };
        let low = Rect { top: SCREEN.bottom - 30, bottom: SCREEN.bottom - 2, ..button };
        let below = layout().tip("Pausar", button, SCREEN);
        let above = layout().tip("Pausar", low, SCREEN);

        assert_eq!(below.area.center().x, button.center().x);
        assert_eq!(below.area.top, button.bottom + 12);
        assert_eq!(above.area.bottom, low.top - 12);
    }

    fn hearing(steps: [u8; VOICE_BARS], is_mute: bool) -> RecordingLook {
        RecordingLook {
            voice: Some(Voice { steps, is_mute }),
            options: RecordingOptions { sounds: [true; 2], ..Settings::default().recording_options() },
            ..recording_look(RecordPhase::Recording, 6)
        }
    }

    #[test]
    fn four_bars_beside_the_microphone_grow_with_the_voice_around_the_middle_of_its_icon() {
        for scale in [96, 120, 144, 192].map(Scale::from_dpi) {
            let layout = PanelLayout { scale, ..layout() };
            let panel = |steps| layout.recording_panel(hearing(steps, false));
            let (loud, flat) = (panel([LOUDEST_STEP; VOICE_BARS]), panel([0; VOICE_BARS]));
            let [loud, flat] =
                [&loud, &flat].map(|panel| panel.pieces.iter().find(|piece| !piece.voice_bars.is_empty()));
            let (loud, flat) = (loud.unwrap(), flat.unwrap());
            let (icon, width) = (loud.icon_area.unwrap(), scale.px(2));

            assert_eq!((loud.icon, loud.look), (Some(PanelIcon::Microphone), PanelLook::Sign));
            assert_eq!(loud.voice_bars[0].left - icon.right, scale.px(4));
            assert!((loud.area.right - loud.voice_bars[3].right - (icon.left - loud.area.left)).abs() <= 1);

            for (tall, short) in loud.voice_bars.iter().zip(&flat.voice_bars) {
                assert_eq!((tall.left, tall.width()), (short.left, width));
                assert!(tall.height() > short.height() && short.height() - width <= 1);
                assert_eq!(tall.top - icon.top, icon.bottom - tall.bottom);
                assert_eq!(short.top - icon.top, icon.bottom - short.bottom);
            }
        }
    }

    #[test]
    fn a_mute_microphone_is_amber_and_its_notice_goes_under_it() {
        let panel = layout().recording_panel(hearing([0; VOICE_BARS], true));
        let microphone = panel.pieces.iter().find(|piece| piece.look == PanelLook::MuteSign).unwrap();
        let notice = layout().mute_notice(microphone.area.translated(Point { x: 400, y: 300 }), SCREEN);

        assert_eq!(panel.microphone(), microphone.area);
        assert_eq!(notice.lines[0].text, "O microfone está mudo");
        assert_eq!(notice.area.top, 300 + microphone.area.bottom + 12);
        assert_eq!(notice.area.center().x, 400 + microphone.area.center().x);

        let whole = Rect::sized(Point::default(), notice.area.size());
        assert!(notice.lines.iter().all(|line| whole.intersection(line.area) == Some(line.area)));
    }

    #[test]
    fn a_shrunk_panel_points_the_notice_at_itself() {
        let panel = layout().recording_panel(RecordingLook { is_hidden: true, ..hearing([0; VOICE_BARS], true) });

        assert_eq!(panel.microphone(), Rect::sized(Point::default(), panel.size));
    }

    #[test]
    fn the_panel_sits_centered_under_the_area_then_above_then_inside() {
        let panel = Size { width: 300, height: 40 };
        let scale = Scale::from_dpi(96);
        let middle = Rect { left: 400, top: 300, right: 800, bottom: 600 };
        let low = Rect { top: 900, bottom: 1020, ..middle };
        let whole = SCREEN;

        assert_eq!(panel_place(panel, middle, SCREEN, scale), Rect { left: 450, top: 610, right: 750, bottom: 650 });
        assert_eq!(panel_place(panel, low, SCREEN, scale).bottom, 890);
        assert_eq!(panel_place(panel, whole, SCREEN, scale).bottom, 1030);
    }

    #[test]
    fn a_long_result_keeps_its_width_and_is_cut_to_half_the_screen_height_from_the_area_corner() {
        let area = Rect { left: 400, top: 300, right: 1160, bottom: 740 };
        let place = result_place(Size { width: 760, height: 5200 }, area, SCREEN);
        let wide = result_place(Size { width: 3000, height: 500 }, area, SCREEN);

        assert_eq!(place, Rect { left: 400, top: 300, right: 1160, bottom: 820 });
        assert_eq!(wide, Rect { left: 0, top: 300, right: 1920, bottom: 800 });
    }

    #[test]
    fn on_a_small_screen_a_long_result_takes_a_larger_share_of_the_height() {
        let screen = Rect { left: 0, top: 0, right: 1366, bottom: 728 };
        let large = Rect { left: 0, top: 0, right: 2560, bottom: 1400 };
        let tall = Size { width: 760, height: 5200 };
        let height =
            |screen: Rect| result_place(tall, Rect { left: 0, top: 0, right: 760, bottom: 400 }, screen).height();

        assert_eq!(height(screen), 473);
        assert_eq!(height(SCREEN), 520);
        assert_eq!(height(large), 700);
    }
}
