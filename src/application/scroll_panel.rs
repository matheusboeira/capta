use std::{
    iter,
    rc::Rc,
    time::{Duration, Instant},
};

use super::{
    chrome::{LABEL_TEXT_HEIGHT, Label, label_size},
    ports::TextMeasure,
    recording::{RecordPhase, clock, count_left, share_left},
    scrolling::{Direction, LONGEST_CAPTURE, Phase},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    settings::{FRAME_RATES, FrameRate, RecordingOptions, Settings, VIDEO_QUALITIES},
    sound::Sound,
    texts::{PLACEHOLDER, Texts},
};

const PADDING: i32 = 3;
const TEXT_EDGE: i32 = 12;
const GAP: i32 = 8;
const GROUP_GAP: i32 = 4;
const DIVIDER: Size = Size { width: 1, height: 16 };
const SIGN: i32 = 24;
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_PADDING_X: i32 = 14;
const TEXT_HEIGHT: i32 = 13;
const DOT: i32 = 10;
const GRIP: i32 = 10;
const ICON: i32 = 16;
const ICON_LEAD: i32 = 11;
const ICON_GAP: i32 = 6;
const CHEVRON_GAP: i32 = 2;
const CHEVRON_EDGE: i32 = 8;
const TIP_GAP: i32 = 6;
const DISTANCE: i32 = 8;
const RING: i32 = 2;
const PREVIEW_WIDTH: i32 = 104;
const PREVIEW_PADDING: i32 = 6;
const PREVIEW_EVERY: Duration = Duration::from_millis(33);
const RESULT_HEIGHT_PERCENT: i32 = 50;
const SMALL_SCREEN_RESULT_PERCENT: i32 = 65;
const COMFORTABLE_RESULT_HEIGHT: i32 = 520;
const PERCENT: i32 = 100;
const LONGEST_CLOCK: Duration = Duration::from_secs(36_000 - 1);
const LOCK_ICONS: [PanelIcon; 2] = [PanelIcon::Unlock, PanelIcon::Lock];
const BLINKING_DOTS: [PanelLook; 2] = [PanelLook::RollingDot, PanelLook::DimDot];
const PAUSE_BUTTONS: [(PanelIcon, PanelControl); 2] =
    [(PanelIcon::Pause, PanelControl::Pause), (PanelIcon::Resume, PanelControl::Resume)];
const SWITCHES: [(PanelControl, [PanelIcon; 2]); 3] = [
    (PanelControl::Sound(Sound::Computer), [PanelIcon::SpeakerOff, PanelIcon::Speaker]),
    (PanelControl::Sound(Sound::Microphone), [PanelIcon::MicrophoneOff, PanelIcon::Microphone]),
    (PanelControl::Clicks, [PanelIcon::ClicksOff, PanelIcon::Clicks]),
];
const DIRECTIONS: [(Direction, PanelIcon, PanelControl); 2] = [
    (Direction::Down, PanelIcon::ChevronDown, PanelControl::Down),
    (Direction::Up, PanelIcon::ChevronUp, PanelControl::Up),
];
const LIT_LOOKS: [PanelLook; 2] = [PanelLook::Quiet, PanelLook::Chosen];
const SWITCH_LOOKS: [PanelLook; 2] = [PanelLook::Unlit, PanelLook::Chosen];
const SIGN_LOOKS: [PanelLook; 2] = [PanelLook::Unlit, PanelLook::Sign];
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

    fn name(self, texts: &Texts) -> &'static str {
        [texts.video_rate, texts.video_quality][self as usize]
    }
}

fn rate_label(rate: FrameRate) -> String {
    format!("{} fps", rate.per_second())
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
    Manual,
    Down,
    Up,
    Sound(Sound),
    Select(Choice),
    Clicks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelLook {
    Primary,
    Secondary,
    Hint,
    Rolling,
    ByHand,
    Size,
    RollingDot,
    ByHandDot,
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
    Check,
    Pause,
    Resume,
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
    pub text_area: Rect,
    pub state: PieceState,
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
    pub pointing: Pointing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollLook {
    pub phase: Phase,
    pub captured: Size,
    pub direction: Direction,
    pub is_lost: bool,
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

struct Content {
    look: PanelLook,
    text: String,
    icon: Option<PanelIcon>,
    time_left: Option<f32>,
    control: Option<PanelControl>,
    width: i32,
    gap: i32,
}

impl ScrollPanel {
    pub fn control_at(&self, at: Point) -> Option<PanelControl> {
        self.pieces.iter().filter(|piece| piece.area.contains(at)).find_map(|piece| piece.control)
    }

    pub fn area_of(&self, control: PanelControl) -> Option<Rect> {
        self.pieces.iter().find(|piece| piece.control == Some(control)).map(|piece| piece.area)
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
            PanelControl::Keep => Some(texts.record_keep),
            PanelControl::Delete => Some(texts.record_delete),
            PanelControl::Cancel => {
                Some([texts.record_cancel, texts.record_discard][usize::from(look.phase == RecordPhase::Recording)])
            }
            PanelControl::Start | PanelControl::Stop | PanelControl::Manual | PanelControl::Down | PanelControl::Up => {
                None
            }
        }
    }

    pub fn scroll_tip_text(&self, control: PanelControl) -> Option<&'static str> {
        let texts = self.texts;

        match control {
            PanelControl::Manual => Some(texts.scroll_manual_tip),
            PanelControl::Down => Some(texts.scroll_directions[Direction::Down as usize]),
            PanelControl::Up => Some(texts.scroll_directions[Direction::Up as usize]),
            _ => None,
        }
    }

    pub fn tip(&self, text: &str, button: Rect, screen: Rect) -> Label {
        let size = label_size(text, self.measure.as_ref(), self.scale);
        let gap = self.scale.px(TIP_GAP);
        let left = button.center().x - size.width / 2;
        let above = button.top - gap - size.height;
        let top = [above, button.bottom + gap][usize::from(above < screen.top)];

        Label {
            text: text.to_string(),
            area: Rect::sized(Point { x: left, y: top }, size).moved_inside(screen),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        }
    }

    fn row(&self, contents: Vec<Content>, pointing: Pointing) -> ScrollPanel {
        let padding = self.scale.px(PADDING);
        let height = self.scale.px(BUTTON_HEIGHT) + 2 * padding;
        let edges = [self.scale.px(TEXT_EDGE), padding];
        let starts_with_a_button = contents.first().is_some_and(|content| content.control.is_some());
        let ends_with_a_button = contents.last().is_some_and(|content| content.control.is_some());
        let mut left = edges[usize::from(starts_with_a_button)];
        let mut pieces = Vec::new();

        for content in contents {
            let top = (height - self.height_of(content.look)) / 2;
            let area = Rect::sized(Point { x: left, y: top }, Size { width: content.width, height: height - 2 * top });
            let (icon_area, text_area) = self.parts(&content, area);
            left = area.right + content.gap;

            pieces.push(PanelPiece {
                area,
                look: content.look,
                text: content.text,
                icon: content.icon,
                time_left: content.time_left,
                control: content.control,
                icon_area,
                text_area,
                state: pointing.state_of(content.control),
            });
        }

        let end = pieces.last().map_or(left, |piece| piece.area.right);
        let width = end + edges[usize::from(ends_with_a_button)];

        ScrollPanel {
            size: Size { width, height },
            pieces,
            text_height: self.scale.px(TEXT_HEIGHT),
        }
    }

    fn parts(&self, content: &Content, area: Rect) -> (Option<Rect>, Rect) {
        let side = self.scale.px(ICON);
        let middle = area.center();

        if content.icon.is_none() && content.time_left.is_none() {
            return (None, area);
        }

        if content.look == PanelLook::Select {
            return self.select_parts(area, &content.text);
        }

        if content.text.is_empty() {
            let corner = Point { x: middle.x - side / 2, y: middle.y - side / 2 };
            return (Some(Rect::sized(corner, Size { width: side, height: side })), area);
        }

        let slack = area.width() - self.labeled_width(&content.text);

        let corner = Point {
            x: area.left + self.scale.px(ICON_LEAD) + slack / 2,
            y: middle.y - side / 2,
        };

        let icon = Rect::sized(corner, Size { width: side, height: side });
        let left = icon.right + self.scale.px(ICON_GAP);
        let text = Rect { left, right: left + self.text_width(&content.text), ..area };

        (Some(icon), text)
    }

    fn select_parts(&self, area: Rect, text: &str) -> (Option<Rect>, Rect) {
        let side = self.scale.px(ICON);
        let corner = Point {
            x: area.right - self.scale.px(CHEVRON_EDGE) - side,
            y: area.center().y - side / 2,
        };
        let left = area.left + self.scale.px(BUTTON_PADDING_X);
        let text = Rect { left, right: left + self.text_width(text), ..area };

        (Some(Rect::sized(corner, Size { width: side, height: side })), text)
    }

    fn contents(&self, look: ScrollLook) -> Vec<Content> {
        let texts = self.texts;
        let stop = self.button(PanelLook::Primary, texts.scroll_stop, PanelControl::Stop);
        let cancel = self.button(PanelLook::Secondary, texts.scroll_cancel, PanelControl::Cancel);
        let size = self.size_label(look.captured);

        match look.phase {
            Phase::Ready => self.ready_contents(look.direction, cancel),
            Phase::Rolling => vec![
                self.dot(PanelLook::RollingDot),
                self.text(PanelLook::Rolling, texts.scroll_rolling[look.direction as usize]),
                size,
                stop,
                cancel,
            ],
            Phase::Still => {
                vec![self.dot(PanelLook::DimDot), self.text(PanelLook::Rolling, texts.scroll_still), size, stop, cancel]
            }
            Phase::ByHand => vec![
                self.dot(PanelLook::ByHandDot),
                self.text(PanelLook::ByHand, [texts.scroll_by_hand, texts.scroll_lost][usize::from(look.is_lost)]),
                size,
                stop,
                cancel,
            ],
        }
    }

    fn ready_contents(&self, chosen: Direction, cancel: Content) -> Vec<Content> {
        let texts = self.texts;
        let start = self.button(PanelLook::Primary, texts.scroll_start, PanelControl::Start);
        let manual = self.button(PanelLook::Secondary, texts.scroll_manual, PanelControl::Manual);

        let directions = DIRECTIONS.map(|(direction, icon, control)| Content {
            look: LIT_LOOKS[usize::from(direction == chosen)],
            ..self.icon_button(icon, control)
        });

        [start]
            .into_iter()
            .chain(directions)
            .chain([self.text(PanelLook::Hint, texts.scroll_hint), manual, cancel])
            .collect()
    }

    fn recording_contents(&self, look: RecordingLook) -> Vec<Content> {
        if look.is_hidden {
            return vec![self.dot(recording_dot(look)), self.clock_label(look)];
        }

        let groups = match look.phase {
            RecordPhase::Ready => self.ready_groups(look),
            RecordPhase::Starting => self.counting_groups(look),
            RecordPhase::Recording => self.rolling_groups(look),
        };

        iter::once(self.grip()).chain(groups.into_iter().flatten()).collect()
    }

    fn ready_groups(&self, look: RecordingLook) -> Vec<Vec<Content>> {
        let start = Content {
            icon: Some(PanelIcon::Record),
            ..self.main_button(PanelLook::Danger, self.texts.record_start, Some(PanelControl::Start))
        };

        vec![
            vec![start],
            self.group([self.select(Choice::Rate, look), self.select(Choice::Quality, look)]),
            vec![self.divider()],
            self.group(SWITCHES.map(|(control, icons)| {
                let is_on = usize::from(is_switched_on(control, look.options));

                Content {
                    look: SWITCH_LOOKS[is_on],
                    ..self.icon_button(icons[is_on], control)
                }
            })),
            vec![self.divider()],
            self.group([self.lock_button(look), self.icon_button(PanelIcon::Cancel, PanelControl::Cancel)]),
        ]
    }

    fn counting_groups(&self, look: RecordingLook) -> Vec<Vec<Content>> {
        let count = Content {
            time_left: Some(share_left(look.waited)),
            ..self.main_button(PanelLook::Counting, &self.starting_text(look.waited), None)
        };

        vec![
            vec![count],
            self.signs(look),
            vec![self.divider()],
            self.group([self.lock_button(look), self.icon_button(PanelIcon::Cancel, PanelControl::Cancel)]),
        ]
    }

    fn rolling_groups(&self, look: RecordingLook) -> Vec<Vec<Content>> {
        let (pause_icon, pause_control) = PAUSE_BUTTONS[usize::from(look.is_paused)];

        let stop = Content {
            icon: Some(PanelIcon::Stop),
            ..self.main_button(PanelLook::Danger, self.texts.record_stop, Some(PanelControl::Stop))
        };

        vec![
            vec![stop, self.dot(recording_dot(look))],
            self.group([self.clock_label(look), self.icon_button(pause_icon, pause_control)]),
            vec![self.divider()],
            self.signs(look),
            vec![self.divider()],
            self.window_buttons(look),
        ]
    }

    fn group<const COUNT: usize>(&self, contents: [Content; COUNT]) -> Vec<Content> {
        let gaps = iter::repeat_n(GROUP_GAP, COUNT - 1).chain([GAP]).map(|gap| self.scale.px(gap));

        contents.into_iter().zip(gaps).map(|(content, gap)| Content { gap, ..content }).collect()
    }

    fn signs(&self, look: RecordingLook) -> Vec<Content> {
        self.group(SWITCHES.map(|(control, icons)| {
            let is_on = usize::from(is_switched_on(control, look.options));

            Content {
                icon: Some(icons[is_on]),
                ..self.content(SIGN_LOOKS[is_on], self.scale.px(SIGN))
            }
        }))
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
        let widest = words.map(|word| self.labeled_width(word)).into_iter().max().unwrap_or_default();

        Content {
            text: text.to_string(),
            control,
            ..self.content(look, widest)
        }
    }

    fn lock_button(&self, look: RecordingLook) -> Content {
        self.icon_button(LOCK_ICONS[usize::from(look.is_locked)], PanelControl::Lock)
    }

    fn window_buttons(&self, look: RecordingLook) -> Vec<Content> {
        let (lock, hide) = (self.lock_button(look), self.icon_button(PanelIcon::Hide, PanelControl::Hide));

        if !look.asks_to_discard {
            return self.group([lock, hide, self.icon_button(PanelIcon::Discard, PanelControl::Cancel)]);
        }

        let delete = Content {
            look: PanelLook::Danger,
            ..self.icon_button(PanelIcon::Check, PanelControl::Delete)
        };

        self.group([lock, hide, self.icon_button(PanelIcon::Cancel, PanelControl::Keep), delete])
    }

    fn icon_button(&self, icon: PanelIcon, control: PanelControl) -> Content {
        Content {
            icon: Some(icon),
            control: Some(control),
            ..self.content(PanelLook::Quiet, self.scale.px(BUTTON_HEIGHT))
        }
    }

    fn select(&self, choice: Choice, look: RecordingLook) -> Content {
        let labels = choice.labels(self.texts);
        let widest = labels.iter().map(|label| self.text_width(label)).max().unwrap_or_default();
        let around = [BUTTON_PADDING_X, CHEVRON_GAP, ICON, CHEVRON_EDGE].map(|length| self.scale.px(length));

        Content {
            text: labels[choice.chosen_in(look.options)].clone(),
            icon: Some(PanelIcon::ChevronDown),
            control: Some(PanelControl::Select(choice)),
            ..self.content(PanelLook::Select, widest + around.iter().sum::<i32>())
        }
    }

    fn labeled_width(&self, text: &str) -> i32 {
        let around = [ICON_LEAD, ICON, ICON_GAP, BUTTON_PADDING_X].map(|length| self.scale.px(length));

        around.iter().sum::<i32>() + self.text_width(text)
    }

    fn grip(&self) -> Content {
        self.content(PanelLook::Grip, self.scale.px(GRIP))
    }

    fn divider(&self) -> Content {
        self.content(PanelLook::Divider, self.scale.px(DIVIDER.width).max(1))
    }

    fn clock_label(&self, look: RecordingLook) -> Content {
        Content {
            text: clock(look.elapsed),
            ..self.content(CLOCK_LOOKS[usize::from(look.is_paused)], self.text_width(&clock(LONGEST_CLOCK)))
        }
    }

    fn button(&self, look: PanelLook, text: &str, control: PanelControl) -> Content {
        Content {
            text: text.to_string(),
            control: Some(control),
            ..self.content(look, self.text_width(text) + 2 * self.scale.px(BUTTON_PADDING_X))
        }
    }

    fn text(&self, look: PanelLook, text: &str) -> Content {
        Content {
            text: text.to_string(),
            ..self.content(look, self.text_width(text))
        }
    }

    fn dot(&self, look: PanelLook) -> Content {
        self.content(look, self.scale.px(DOT))
    }

    fn size_label(&self, captured: Size) -> Content {
        let widest = size_text(Size { width: captured.width, height: LONGEST_CAPTURE });

        Content {
            text: size_text(captured),
            ..self.content(PanelLook::Size, self.text_width(&widest))
        }
    }

    fn content(&self, look: PanelLook, width: i32) -> Content {
        Content {
            look,
            text: String::new(),
            icon: None,
            time_left: None,
            control: None,
            width,
            gap: self.scale.px(GAP),
        }
    }

    fn height_of(&self, look: PanelLook) -> i32 {
        let height = match look {
            PanelLook::RollingDot | PanelLook::ByHandDot | PanelLook::DimDot => DOT,
            PanelLook::Divider => DIVIDER.height,
            _ => BUTTON_HEIGHT,
        };

        self.scale.px(height)
    }

    fn text_width(&self, text: &str) -> i32 {
        self.measure.measure(text, self.scale.px(TEXT_HEIGHT)).width
    }
}

fn recording_dot(look: RecordingLook) -> PanelLook {
    [BLINKING_DOTS[usize::from(look.is_dot_dim)], PanelLook::ByHandDot][usize::from(look.is_paused)]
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
            direction: Direction::Down,
            is_lost: false,
            pointing: Pointing::default(),
        }
    }

    #[test]
    fn the_ready_panel_offers_automatic_the_directions_a_hint_manual_and_cancel_in_one_row() {
        let panel = layout().panel(scroll_look(Phase::Ready, 440));
        let start = &panel.pieces[0];

        assert_eq!(
            looks(&panel),
            [
                PanelLook::Primary,
                PanelLook::Chosen,
                PanelLook::Quiet,
                PanelLook::Hint,
                PanelLook::Secondary,
                PanelLook::Secondary
            ]
        );
        assert_eq!(start.text, "Automático");
        assert_eq!(start.area, Rect { left: 3, top: 3, right: 3 + 10 * 7 + 28, bottom: 31 });
        assert_eq!(panel.size, Size { width: panel.pieces[5].area.right + 3, height: 34 });
        assert_eq!(panel.control_at(Point { x: 10, y: 20 }), Some(PanelControl::Start));
        assert_eq!(panel.control_at(panel.pieces[3].area.center()), None);
        assert_eq!(panel.pieces[4].control, Some(PanelControl::Manual));
    }

    #[test]
    fn the_chosen_direction_lights_its_arrow_and_each_arrow_names_its_way() {
        let up = ScrollLook { direction: Direction::Up, ..scroll_look(Phase::Ready, 440) };
        let panel = layout().panel(up);

        assert_eq!(looks(&panel)[1..3], [PanelLook::Quiet, PanelLook::Chosen]);
        assert_eq!(icons(&panel)[1..3], [Some(PanelIcon::ChevronDown), Some(PanelIcon::ChevronUp)]);
        assert_eq!(controls(&panel)[1..3], [Some(PanelControl::Down), Some(PanelControl::Up)]);
        assert_eq!(layout().scroll_tip_text(PanelControl::Up), Some("Automático rola para cima"));
        assert_eq!(
            layout().scroll_tip_text(PanelControl::Manual),
            Some("Você rola com a roda do mouse, para cima ou para baixo")
        );
        assert_eq!(layout().scroll_tip_text(PanelControl::Stop), None);
    }

    #[test]
    fn while_rolling_the_size_keeps_room_for_the_longest_capture() {
        let short = layout().panel(scroll_look(Phase::Rolling, 440));
        let long = layout().panel(scroll_look(Phase::Rolling, 12_345));
        let dot = short.pieces[0].area;

        assert_eq!(looks(&short)[..3], [PanelLook::RollingDot, PanelLook::Rolling, PanelLook::Size]);
        assert_eq!(short.pieces[1].text, "Rolando para baixo");
        assert_eq!(short.pieces[2].text, "760 × 440");
        assert_eq!(long.pieces[2].text, "760 × 12345");
        assert_eq!(short.size, long.size);
        assert_eq!((dot.height(), dot.top + dot.bottom, dot.left), (10, 34, 12));
        assert_eq!(short.pieces[3].control, Some(PanelControl::Stop));
    }

    #[test]
    fn rolling_up_says_so() {
        let up = ScrollLook { direction: Direction::Up, ..scroll_look(Phase::Rolling, 440) };

        assert_eq!(layout().panel(up).pieces[1].text, "Rolando para cima");
    }

    #[test]
    fn when_the_page_stops_the_dot_dims_and_stop_stays_the_way_out() {
        let panel = layout().panel(scroll_look(Phase::Still, 900));

        assert_eq!(looks(&panel)[..2], [PanelLook::DimDot, PanelLook::Rolling]);
        assert_eq!(panel.pieces[1].text, "A página parou de rolar");
        assert_eq!(panel.pieces[3].control, Some(PanelControl::Stop));
    }

    #[test]
    fn by_hand_the_panel_asks_for_the_mouse_wheel() {
        let panel = layout().panel(scroll_look(Phase::ByHand, 440));

        assert_eq!(panel.pieces[1].text, "Role com a roda do mouse");
        assert_eq!(looks(&panel)[..2], [PanelLook::ByHandDot, PanelLook::ByHand]);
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
    fn pieces_of_a_group_stand_closer_than_the_groups_and_a_thin_line_parts_them() {
        let ready = layout().recording_panel(recording_look(RecordPhase::Ready, 0));
        let gap = |at: usize| ready.pieces[at + 1].area.left - ready.pieces[at].area.right;
        let line = ready.pieces[4].area;

        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8, 9].map(gap), [8, 4, 8, 8, 4, 4, 8, 8, 4]);
        assert_eq!((line.size(), line.top + line.bottom), (Size { width: 1, height: 16 }, ready.size.height));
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
        assert_eq!(chevron.center().y, select.center().y);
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
    fn a_switch_is_blue_while_on_and_gray_and_slashed_while_off() {
        let with = |is_on: bool| {
            let options = RecordingOptions {
                sounds: [is_on; 2],
                marks_clicks: is_on,
                ..Settings::default().recording_options()
            };

            RecordingLook { options, ..recording_look(RecordPhase::Ready, 0) }
        };

        let switches = |is_on| {
            let panel = layout().recording_panel(with(is_on));

            [5, 6, 7].map(|at| (panel.pieces[at].look, panel.pieces[at].icon.unwrap()))
        };

        let tip = |is_on| layout().tip_text(PanelControl::Clicks, with(is_on));

        assert_eq!(
            switches(true),
            [PanelIcon::Speaker, PanelIcon::Microphone, PanelIcon::Clicks].map(|icon| (PanelLook::Chosen, icon))
        );
        assert_eq!(
            switches(false),
            [PanelIcon::SpeakerOff, PanelIcon::MicrophoneOff, PanelIcon::ClicksOff]
                .map(|icon| (PanelLook::Unlit, icon))
        );
        assert_eq!(tip(true), Some("Mostrar meus cliques no vídeo: ligado"));
        assert_eq!(tip(false), Some("Mostrar meus cliques no vídeo: desligado"));
    }

    #[test]
    fn the_switches_stay_in_sight_as_signs_through_the_count_and_the_recording() {
        let signs = |phase, first: usize| {
            let panel = layout().recording_panel(recording_look(phase, 0));

            [0, 1, 2].map(|at| {
                let sign = &panel.pieces[first + at];

                (sign.look, sign.icon.unwrap(), sign.control)
            })
        };

        let shown = [
            (PanelLook::Sign, PanelIcon::Speaker, None),
            (PanelLook::Unlit, PanelIcon::MicrophoneOff, None),
            (PanelLook::Unlit, PanelIcon::ClicksOff, None),
        ];

        assert_eq!(signs(RecordPhase::Starting, 2), shown);
        assert_eq!(signs(RecordPhase::Recording, 6), shown);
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

            assert!((3..=4).contains(&(after - before)), "{phase:?}: {before} before and {after} after");
        }
    }

    #[test]
    fn while_recording_stop_comes_first_and_the_trash_last_with_the_clock_between_them() {
        let early = layout().recording_panel(recording_look(RecordPhase::Recording, 12));
        let late = layout().recording_panel(recording_look(RecordPhase::Recording, 4_000));
        let square = Size { width: 28, height: 28 };

        assert_eq!(
            controls(&early),
            [
                None,
                Some(PanelControl::Stop),
                None,
                None,
                Some(PanelControl::Pause),
                None,
                None,
                None,
                None,
                None,
                Some(PanelControl::Lock),
                Some(PanelControl::Hide),
                Some(PanelControl::Cancel)
            ]
        );
        assert_eq!((early.pieces[3].look, early.pieces[3].text.as_str()), (PanelLook::Clock, "00:12"));
        assert!([4, 10, 11, 12].iter().all(|at| early.pieces[*at].area.size() == square));
        assert_eq!((early.pieces[1].look, early.pieces[1].text.as_str()), (PanelLook::Danger, "Parar"));
        assert_eq!(early.pieces[12].icon, Some(PanelIcon::Discard));
        assert_eq!(late.pieces[3].text, "1:06:40");
        assert_eq!(early.size, late.size);
    }

    #[test]
    fn the_trash_gives_its_place_to_an_x_that_keeps_the_recording_with_a_red_check_beside_it() {
        let calm = recording_look(RecordPhase::Recording, 12);
        let asking = RecordingLook { asks_to_discard: true, ..calm };
        let (before, after) = (layout().recording_panel(calm), layout().recording_panel(asking));
        let (keep, delete) = (&after.pieces[12], &after.pieces[13]);

        assert_eq!(before.pieces[..12], after.pieces[..12]);
        assert_eq!((keep.icon, keep.control), (Some(PanelIcon::Cancel), Some(PanelControl::Keep)));
        assert_eq!(keep.area, before.pieces[12].area);
        assert_eq!((delete.icon, delete.control), (Some(PanelIcon::Check), Some(PanelControl::Delete)));
        assert_eq!((delete.look, delete.area.size()), (PanelLook::Danger, keep.area.size()));
        assert_eq!(delete.area.left, keep.area.right + 4);
        assert_eq!(
            [PanelControl::Keep, PanelControl::Delete].map(|control| layout().tip_text(control, asking)),
            [Some("Não apagar"), Some("Apagar a gravação")]
        );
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

        assert_eq!(looks(&paused)[2..4], [PanelLook::ByHandDot, PanelLook::PausedClock]);
        assert_eq!(
            (paused.pieces[4].icon, paused.pieces[4].control),
            (Some(PanelIcon::Resume), Some(PanelControl::Resume))
        );
        assert_eq!(paused.pieces[10].icon, Some(PanelIcon::Lock));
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

        assert_eq!(states[4], PieceState::Hovered);
        assert_eq!(states[11], PieceState::Pressed);
        assert_eq!(states.iter().filter(|state| **state == PieceState::Rest).count(), states.len() - 2);
    }

    #[test]
    fn each_icon_button_names_what_it_does() {
        let (ready, rolling) = (recording_look(RecordPhase::Ready, 0), recording_look(RecordPhase::Recording, 12));
        let locked = RecordingLook { is_locked: true, ..rolling };
        let tip = |control, look| layout().tip_text(control, look);

        assert_eq!(tip(PanelControl::Pause, rolling), Some("Pausar"));
        assert_eq!(tip(PanelControl::Resume, rolling), Some("Retomar"));
        assert_eq!(tip(PanelControl::Lock, rolling), Some("Travar a área"));
        assert_eq!(tip(PanelControl::Lock, locked), Some("Destravar a área"));
        assert_eq!(tip(PanelControl::Hide, rolling), Some("Esconder o painel"));
        assert_eq!(tip(PanelControl::Cancel, rolling), Some("Descartar"));
        assert_eq!(tip(PanelControl::Cancel, ready), Some("Cancelar"));
        assert_eq!(tip(PanelControl::Stop, rolling), None);
        assert_eq!(tip(PanelControl::Sound(Sound::Computer), ready), Some("Som do computador ligado"));
        assert_eq!(tip(PanelControl::Sound(Sound::Microphone), ready), Some("Microfone desligado"));
    }

    #[test]
    fn a_tip_sits_centered_above_its_button_or_below_it_at_the_top_of_the_screen() {
        let button = Rect { left: 400, top: 500, right: 428, bottom: 528 };
        let above = layout().tip("Pausar", button, SCREEN);
        let below = layout().tip("Pausar", Rect { top: 2, bottom: 30, ..button }, SCREEN);

        assert_eq!(above.area.center().x, button.center().x);
        assert_eq!(above.area.bottom, button.top - 6);
        assert_eq!(below.area.top, 30 + 6);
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
