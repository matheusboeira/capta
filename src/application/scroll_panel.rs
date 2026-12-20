use std::{rc::Rc, time::Duration};

use super::{
    chrome::{LABEL_TEXT_HEIGHT, Label, label_size},
    ports::TextMeasure,
    recording::{RecordPhase, clock},
    scrolling::{LONGEST_CAPTURE, Phase},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    texts::Texts,
};

const PADDING: i32 = 3;
const TEXT_EDGE: i32 = 12;
const GAP: i32 = 8;
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_PADDING_X: i32 = 14;
const TEXT_HEIGHT: i32 = 13;
const DOT: i32 = 10;
const GRIP: i32 = 10;
const ICON: i32 = 16;
const ICON_LEAD: i32 = 11;
const ICON_GAP: i32 = 6;
const TIP_GAP: i32 = 6;
const DISTANCE: i32 = 8;
const RING: i32 = 2;
const RESULT_HEIGHT_PERCENT: i32 = 50;
const SMALL_SCREEN_RESULT_PERCENT: i32 = 65;
const COMFORTABLE_RESULT_HEIGHT: i32 = 520;
const PERCENT: i32 = 100;
const LONGEST_CLOCK: Duration = Duration::from_secs(36_000 - 1);
const LOCK_ICONS: [PanelIcon; 2] = [PanelIcon::Unlock, PanelIcon::Lock];
const BLINKING_DOTS: [PanelLook; 2] = [PanelLook::RollingDot, PanelLook::DimDot];
const PAUSE_BUTTONS: [(PanelIcon, PanelControl); 2] =
    [(PanelIcon::Pause, PanelControl::Pause), (PanelIcon::Resume, PanelControl::Resume)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelControl {
    Start,
    Stop,
    Cancel,
    Lock,
    Hide,
    Pause,
    Resume,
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
    DangerOff,
    StartingDot,
    DimDot,
    Clock,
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
    pub is_locked: bool,
    pub is_hidden: bool,
    pub is_paused: bool,
    pub is_dot_dim: bool,
    pub pointing: Pointing,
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
    control: Option<PanelControl>,
    width: i32,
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
    pub fn panel(&self, phase: Phase, captured: Size) -> ScrollPanel {
        self.row(self.contents(phase, captured), Pointing::default())
    }

    pub fn recording_panel(&self, look: RecordingLook) -> ScrollPanel {
        self.row(self.recording_contents(look), look.pointing)
    }

    pub fn tip_text(&self, control: PanelControl, look: RecordingLook) -> Option<&'static str> {
        let texts = self.texts;

        match control {
            PanelControl::Pause => Some(texts.record_pause),
            PanelControl::Resume => Some(texts.record_resume),
            PanelControl::Lock => Some([texts.record_lock, texts.record_unlock][usize::from(look.is_locked)]),
            PanelControl::Hide => Some(texts.record_hide),
            PanelControl::Cancel => {
                Some([texts.record_cancel, texts.record_discard][usize::from(look.phase == RecordPhase::Recording)])
            }
            PanelControl::Start | PanelControl::Stop => None,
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
            left = area.right + self.scale.px(GAP);

            pieces.push(PanelPiece {
                area,
                look: content.look,
                text: content.text,
                icon: content.icon,
                control: content.control,
                icon_area,
                text_area,
                state: pointing.state_of(content.control),
            });
        }

        let width = left - self.scale.px(GAP) + edges[usize::from(ends_with_a_button)];

        ScrollPanel {
            size: Size { width, height },
            pieces,
            text_height: self.scale.px(TEXT_HEIGHT),
        }
    }

    fn parts(&self, content: &Content, area: Rect) -> (Option<Rect>, Rect) {
        let side = self.scale.px(ICON);
        let middle = area.center();

        if content.icon.is_none() {
            return (None, area);
        }

        if content.text.is_empty() {
            let corner = Point { x: middle.x - side / 2, y: middle.y - side / 2 };
            return (Some(Rect::sized(corner, Size { width: side, height: side })), area);
        }

        let corner = Point {
            x: area.left + self.scale.px(ICON_LEAD),
            y: middle.y - side / 2,
        };
        let icon = Rect::sized(corner, Size { width: side, height: side });
        let text = Rect {
            left: icon.right + self.scale.px(ICON_GAP),
            right: area.right - self.scale.px(BUTTON_PADDING_X),
            ..area
        };

        (Some(icon), text)
    }

    fn contents(&self, phase: Phase, captured: Size) -> Vec<Content> {
        let texts = self.texts;
        let start = self.button(PanelLook::Primary, texts.scroll_start, PanelControl::Start);
        let stop = self.button(PanelLook::Primary, texts.scroll_stop, PanelControl::Stop);
        let cancel = self.button(PanelLook::Secondary, texts.scroll_cancel, PanelControl::Cancel);

        match phase {
            Phase::Ready => vec![start, self.text(PanelLook::Hint, texts.scroll_hint), cancel],
            Phase::Rolling => vec![
                self.dot(PanelLook::RollingDot),
                self.text(PanelLook::Rolling, texts.scroll_rolling),
                self.size_label(captured),
                stop,
                cancel,
            ],
            Phase::ByHand => vec![
                self.dot(PanelLook::ByHandDot),
                self.text(PanelLook::ByHand, texts.scroll_by_hand),
                self.size_label(captured),
                stop,
                cancel,
            ],
        }
    }

    fn recording_contents(&self, look: RecordingLook) -> Vec<Content> {
        let texts = self.texts;

        if look.is_hidden {
            return vec![self.dot(recording_dot(look)), self.clock_label(look.elapsed)];
        }

        let lock = self.icon_button(LOCK_ICONS[usize::from(look.is_locked)], PanelControl::Lock);
        let cancel = self.icon_button(PanelIcon::Cancel, PanelControl::Cancel);

        match look.phase {
            RecordPhase::Ready => vec![
                self.grip(),
                self.labeled(PanelLook::Danger, PanelIcon::Record, texts.record_start, Some(PanelControl::Start)),
                self.text(PanelLook::Hint, texts.record_hint),
                lock,
                cancel,
            ],
            RecordPhase::Starting => vec![
                self.grip(),
                self.labeled(PanelLook::DangerOff, PanelIcon::Record, texts.record_start, None),
                self.dot(PanelLook::StartingDot),
                self.text(PanelLook::Rolling, texts.record_starting),
                lock,
                cancel,
            ],
            RecordPhase::Recording => self.rolling_contents(look, lock),
        }
    }

    fn rolling_contents(&self, look: RecordingLook, lock: Content) -> Vec<Content> {
        let texts = self.texts;
        let (pause_icon, pause_control) = PAUSE_BUTTONS[usize::from(look.is_paused)];
        let paused = look.is_paused.then(|| self.text(PanelLook::Hint, texts.record_paused));
        let start = [self.grip(), self.dot(recording_dot(look)), self.clock_label(look.elapsed)];

        let end = [
            self.icon_button(pause_icon, pause_control),
            lock,
            self.icon_button(PanelIcon::Hide, PanelControl::Hide),
            self.labeled(PanelLook::Danger, PanelIcon::Stop, texts.record_stop, Some(PanelControl::Stop)),
            self.icon_button(PanelIcon::Discard, PanelControl::Cancel),
        ];

        start.into_iter().chain(paused).chain(end).collect()
    }

    fn icon_button(&self, icon: PanelIcon, control: PanelControl) -> Content {
        Content {
            look: PanelLook::Quiet,
            text: String::new(),
            icon: Some(icon),
            control: Some(control),
            width: self.scale.px(BUTTON_HEIGHT),
        }
    }

    fn labeled(&self, look: PanelLook, icon: PanelIcon, text: &str, control: Option<PanelControl>) -> Content {
        let room = self.scale.px(ICON_LEAD) + self.scale.px(ICON) + self.scale.px(ICON_GAP);

        Content {
            look,
            text: text.to_string(),
            icon: Some(icon),
            control,
            width: room + self.text_width(text) + self.scale.px(BUTTON_PADDING_X),
        }
    }

    fn grip(&self) -> Content {
        Content {
            look: PanelLook::Grip,
            text: String::new(),
            icon: None,
            control: None,
            width: self.scale.px(GRIP),
        }
    }

    fn clock_label(&self, elapsed: Duration) -> Content {
        Content {
            look: PanelLook::Clock,
            text: clock(elapsed),
            icon: None,
            control: None,
            width: self.text_width(&clock(LONGEST_CLOCK)),
        }
    }

    fn button(&self, look: PanelLook, text: &str, control: PanelControl) -> Content {
        let width = self.text_width(text) + 2 * self.scale.px(BUTTON_PADDING_X);

        Content {
            look,
            text: text.to_string(),
            icon: None,
            control: Some(control),
            width,
        }
    }

    fn text(&self, look: PanelLook, text: &str) -> Content {
        Content {
            look,
            text: text.to_string(),
            icon: None,
            control: None,
            width: self.text_width(text),
        }
    }

    fn dot(&self, look: PanelLook) -> Content {
        Content {
            look,
            text: String::new(),
            icon: None,
            control: None,
            width: self.scale.px(DOT),
        }
    }

    fn size_label(&self, captured: Size) -> Content {
        let widest = size_text(Size { width: captured.width, height: LONGEST_CAPTURE });
        let width = self.text_width(&widest);

        Content {
            look: PanelLook::Size,
            text: size_text(captured),
            icon: None,
            control: None,
            width,
        }
    }

    fn height_of(&self, look: PanelLook) -> i32 {
        let dot = self.scale.px(DOT);
        let button = self.scale.px(BUTTON_HEIGHT);
        let heights = [
            button, button, button, button, button, button, dot, dot, button, button, button, button, dot, dot, button,
        ];

        heights[look as usize]
    }

    fn text_width(&self, text: &str) -> i32 {
        self.measure.measure(text, self.scale.px(TEXT_HEIGHT)).width
    }
}

fn recording_dot(look: RecordingLook) -> PanelLook {
    [BLINKING_DOTS[usize::from(look.is_dot_dim)], PanelLook::ByHandDot][usize::from(look.is_paused)]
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
    use crate::domain::texts::PORTUGUESE;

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

    #[test]
    fn the_ready_panel_offers_start_a_hint_and_cancel_in_one_row() {
        let panel = layout().panel(Phase::Ready, Size { width: 760, height: 440 });
        let start = &panel.pieces[0];

        assert_eq!(looks(&panel), [PanelLook::Primary, PanelLook::Hint, PanelLook::Secondary]);
        assert_eq!(start.area, Rect { left: 3, top: 3, right: 3 + 7 * 7 + 28, bottom: 31 });
        assert_eq!(panel.size, Size { width: panel.pieces[2].area.right + 3, height: 34 });
        assert_eq!(panel.control_at(Point { x: 10, y: 20 }), Some(PanelControl::Start));
        assert_eq!(panel.control_at(panel.pieces[1].area.center()), None);
    }

    #[test]
    fn while_rolling_the_size_keeps_room_for_the_longest_capture() {
        let short = layout().panel(Phase::Rolling, Size { width: 760, height: 440 });
        let long = layout().panel(Phase::Rolling, Size { width: 760, height: 12_345 });
        let dot = short.pieces[0].area;

        assert_eq!(looks(&short)[..3], [PanelLook::RollingDot, PanelLook::Rolling, PanelLook::Size]);
        assert_eq!(short.pieces[2].text, "760 × 440");
        assert_eq!(long.pieces[2].text, "760 × 12345");
        assert_eq!(short.size, long.size);
        assert_eq!((dot.height(), dot.top + dot.bottom, dot.left), (10, 34, 12));
        assert_eq!(short.pieces[3].control, Some(PanelControl::Stop));
    }

    #[test]
    fn by_hand_the_panel_asks_for_the_mouse_wheel() {
        let panel = layout().panel(Phase::ByHand, Size { width: 760, height: 440 });

        assert_eq!(panel.pieces[1].text, "Role com a roda do mouse");
        assert_eq!(looks(&panel)[..2], [PanelLook::ByHandDot, PanelLook::ByHand]);
    }

    fn recording_look(phase: RecordPhase, seconds: u64) -> RecordingLook {
        RecordingLook {
            phase,
            elapsed: Duration::from_secs(seconds),
            is_locked: false,
            is_hidden: false,
            is_paused: false,
            is_dot_dim: false,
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
    fn before_recording_the_panel_offers_a_red_record_button_with_its_word() {
        let ready = layout().recording_panel(recording_look(RecordPhase::Ready, 0));
        let record = &ready.pieces[1];
        let (icon, text) = (record.icon_area.unwrap(), record.text_area);

        assert_eq!(looks(&ready)[..3], [PanelLook::Grip, PanelLook::Danger, PanelLook::Hint]);
        assert_eq!((record.icon, record.text.as_str()), (Some(PanelIcon::Record), "Gravar"));
        assert_eq!(
            controls(&ready),
            [None, Some(PanelControl::Start), None, Some(PanelControl::Lock), Some(PanelControl::Cancel)]
        );
        assert_eq!(icons(&ready)[3..], [Some(PanelIcon::Unlock), Some(PanelIcon::Cancel)]);
        assert!(record.area.left < icon.left && icon.right < text.left && text.right < record.area.right);
        assert_eq!(icon.center().y, record.area.center().y);
    }

    #[test]
    fn while_the_file_opens_record_is_off_the_dot_gray_and_the_area_locked() {
        let starting =
            layout().recording_panel(RecordingLook { is_locked: true, ..recording_look(RecordPhase::Starting, 0) });

        assert_eq!(looks(&starting)[1..4], [PanelLook::DangerOff, PanelLook::StartingDot, PanelLook::Rolling]);
        assert_eq!(starting.pieces[1].control, None);
        assert_eq!(starting.pieces[3].text, "Iniciando…");
        assert_eq!(icons(&starting)[4..], [Some(PanelIcon::Lock), Some(PanelIcon::Cancel)]);
    }

    #[test]
    fn while_recording_the_panel_shows_the_clock_icon_buttons_and_a_red_stop_with_its_word() {
        let early = layout().recording_panel(recording_look(RecordPhase::Recording, 12));
        let late = layout().recording_panel(recording_look(RecordPhase::Recording, 4_000));
        let square = Size { width: 28, height: 28 };

        assert_eq!(
            icons(&early),
            [
                None,
                None,
                None,
                Some(PanelIcon::Pause),
                Some(PanelIcon::Unlock),
                Some(PanelIcon::Hide),
                Some(PanelIcon::Stop),
                Some(PanelIcon::Discard)
            ]
        );
        assert_eq!((early.pieces[2].look, early.pieces[2].text.as_str()), (PanelLook::Clock, "00:12"));
        assert!(
            [3, 4, 5, 7].iter().all(|at| early.pieces[*at].text.is_empty() && early.pieces[*at].area.size() == square)
        );
        assert_eq!((early.pieces[6].look, early.pieces[6].text.as_str()), (PanelLook::Danger, "Parar"));
        assert_eq!(early.pieces[7].control, Some(PanelControl::Cancel));
        assert_eq!(late.pieces[2].text, "1:06:40");
        assert_eq!(early.size, late.size);
    }

    #[test]
    fn the_recording_dot_blinks_by_dimming() {
        let dim = layout().recording_panel(RecordingLook {
            is_dot_dim: true,
            ..recording_look(RecordPhase::Recording, 12)
        });

        assert_eq!(dim.pieces[1].look, PanelLook::DimDot);
    }

    #[test]
    fn a_paused_recording_keeps_an_amber_dot_says_so_and_offers_to_resume() {
        let look = RecordingLook {
            is_paused: true,
            is_locked: true,
            is_dot_dim: true,
            ..recording_look(RecordPhase::Recording, 12)
        };
        let paused = layout().recording_panel(look);

        assert_eq!(looks(&paused)[1..4], [PanelLook::ByHandDot, PanelLook::Clock, PanelLook::Hint]);
        assert_eq!(paused.pieces[3].text, "Pausado");
        assert_eq!(
            (paused.pieces[4].icon, paused.pieces[4].control),
            (Some(PanelIcon::Resume), Some(PanelControl::Resume))
        );
        assert_eq!(paused.pieces[5].icon, Some(PanelIcon::Lock));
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

        assert_eq!(states[3], PieceState::Hovered);
        assert_eq!(states[5], PieceState::Pressed);
        assert!([0, 1, 2, 4, 6, 7].iter().all(|at| states[*at] == PieceState::Rest));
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
