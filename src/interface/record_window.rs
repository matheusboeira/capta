use std::{
    cell::{Cell, RefCell},
    iter,
    rc::Rc,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_ESCAPE,
            },
            WindowsAndMessaging::{
                DestroyWindow, FindWindowExW, GW_OWNER, GetCursorPos, GetForegroundWindow, GetWindow, KillTimer, MSG,
                PM_REMOVE, PeekMessageW, PostMessageW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
                SWP_NOZORDER, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, WM_APP, WM_CAPTURECHANGED,
                WM_DESTROY, WM_DRAWITEM, WM_ENDSESSION, WM_ENTERIDLE, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MEASUREITEM, WM_MOUSEMOVE, WM_SETCURSOR, WM_TIMER, WNDCLASS_STYLES,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    PAUSE_HOTKEY, RECORD_HOTKEY,
    chrome_painter::{ChromePainter, record_ring},
    floating_window::{
        KeptShadow, Surface, create_layered_window, create_layered_window_of, present, register, shadow_room,
    },
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, point_from, show_cursor},
    video_card::{self, Recorded},
    video_editor_window::VideoKit,
    window_state::{self, Message},
};
use crate::{
    application::{
        chrome::Label,
        ports::{FilmCamera, Readiness, SettingsStore, VideoRecorder},
        press::Press,
        recording::{COUNTDOWN, RecordPhase, ScreenRecording},
        scroll_panel::{Choice, PanelControl, PanelLayout, Pointing, RecordingLook, ScrollPanel, ring_width},
        scrolling::Tick,
        video_card::Standing,
    },
    domain::{
        geometry::{Point, Rect, Scale},
        input::Cursor,
        selection::{Drag, handle_at},
        settings::{Hotkey, NO_HOTKEY, RecordingOptions, Settings, Switch},
        sound::Sound,
        texts::texts,
        voice::Voice,
    },
    infrastructure::{
        chrome_canvas::CIRCLE,
        clipboard,
        fonts::Fonts,
        frame::Frame,
        frame_clock::FrameClock,
        keys,
        popup_menu::{self, Menu},
        recent_recordings::RecentRecordings,
        recorder::{self, MICROPHONE_MISSING, RECORDING_ENDED, RECORDING_FAILED, RECORDING_STARTED},
        screen_areas,
        theme::system_theme,
        window_frame::{show_layered, wait_for_the_next_frame},
    },
};

pub const PANEL_CLASS: PCWSTR = w!("capta.record");

const RING_CLASS: PCWSTR = w!("capta.record.ring");
const RING_SIDES: usize = 4;
const TIP_CLASS: PCWSTR = w!("capta.record.tip");
const NO_CLASS_STYLE: WNDCLASS_STYLES = WNDCLASS_STYLES(0);
const TICK_TIMER: usize = 1;
const TICK_MS: u32 = 15;
const COUNT_STEP: Duration = Duration::from_millis(40);
const TIP_TIMER: usize = 2;
const TIP_DELAY_MS: u32 = 500;
const NOTICE_TIMER: usize = 3;
const NOTICE_MS: u32 = 6_000;
const BLINK: Duration = Duration::from_millis(500);
const START_OR_STOP: u32 = WM_APP + 1;
const SAVE_AND_CLOSE: u32 = WM_APP + 2;
const FRAME_DUE: u32 = WM_APP + 3;
const ESCAPE_HOTKEY: i32 = 1;
const PAUSE_HOTKEY_ID: i32 = 2;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const GRIP_WIDTH: i32 = 6;
const CURSOR_SET: Option<LRESULT> = Some(LRESULT(1));
const NEAR_THE_PANEL: i32 = 40;
const SELECT_GAP: i32 = 4;
const SOUND_SWITCHES: [Switch; 2] = [Switch::HearsComputer, Switch::HearsMicrophone];
const FADE_AFTER: Duration = Duration::from_secs(3);
const DISCARD_QUESTION: Duration = Duration::from_secs(5);
const DOUBLE_PRESS: Duration = Duration::from_millis(500);
const OPAQUE: u8 = 0xFF;
const FADED: u8 = 0x5A;

pub struct RecordKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub recorder: Rc<dyn VideoRecorder>,
    pub recent: Rc<RecentRecordings>,
    pub video: Rc<VideoKit>,
    pub fonts: Rc<Fonts>,
}

pub fn register_classes() -> Result<()> {
    register(PANEL_CLASS, Some(panel_proc), NO_CLASS_STYLE)?;

    register(RING_CLASS, Some(ring_proc), NO_CLASS_STYLE)?;

    register(TIP_CLASS, Some(tip_proc), NO_CLASS_STYLE)
}

pub fn start_or_stop() -> bool {
    open_panels().next().is_some_and(|panel| ask(panel, START_OR_STOP))
}

pub fn save_before_quitting() {
    let panels: Vec<HWND> = open_panels().collect();

    for panel in panels {
        ask(panel, SAVE_AND_CLOSE);
    }
}

pub fn is_open() -> bool {
    open_panels().next().is_some()
}

fn open_panels() -> impl Iterator<Item = HWND> {
    let below = |panel: Option<HWND>| unsafe { FindWindowExW(None, panel, PANEL_CLASS, PCWSTR::null()) }.ok();

    iter::successors(below(None), move |panel| below(Some(*panel)))
}

fn ask(panel: HWND, request: u32) -> bool {
    unsafe { PostMessageW(Some(panel), request, WPARAM(0), LPARAM(0)) }.is_ok()
}

struct LiveRecording {
    kit: Rc<RecordKit>,
    recording: RefCell<ScreenRecording>,
    clock: RefCell<Option<FrameClock>>,
    press: Press<PanelControl>,
    layout: PanelLayout,
    painter: ChromePainter,
    shadow: KeptShadow,
    screen: Cell<Rect>,
    bounds: Rect,
    ring: [RingSide; RING_SIDES],
    tip: HWND,
    asked_at: Cell<Option<Instant>>,
    discard_asked_at: Cell<Option<Instant>>,
    options: Cell<RecordingOptions>,
    open_select: Cell<Option<PanelControl>>,
    started: Cell<Option<Instant>>,
    paused_at: Cell<Option<Instant>>,
    paused_for: Cell<Duration>,
    shown_beat: Cell<u128>,
    hovered: Cell<Option<PanelControl>>,
    pressed: Cell<Option<PanelControl>>,
    has_panel_moved: Cell<bool>,
    has_warned: Cell<bool>,
    pause_hotkey: Cell<Option<Hotkey>>,
    is_warning: Cell<bool>,
    drawn: Cell<Option<(RecordingLook, u8)>>,
    dragging: Cell<Option<Drag>>,
    panel_grab: Cell<Option<Point>>,
    panel_spot: Cell<Option<Point>>,
    shown_panel: Cell<Rect>,
    is_hidden: Cell<bool>,
    is_faded: Cell<bool>,
    last_near: Cell<Instant>,
}

struct RingSide {
    window: HWND,
    shown: Cell<(Rect, u32)>,
}

impl RingSide {
    fn new(window: HWND) -> RingSide {
        RingSide { window, shown: Cell::default() }
    }

    fn show(&self, area: Rect, color: u32) {
        let (before, old_color) = self.shown.replace((area, color));

        if (before, old_color) == (area, color) {
            return;
        }

        if (before.size(), old_color) == (area.size(), color) {
            return move_window(self.window, area.origin());
        }

        if let Ok(mut scene) = Frame::blank(area.size()) {
            scene.fill(scene.bounds(), Point::default(), color);
            let _ = show_layered(self.window, &scene, area.origin());
        }
    }
}

pub fn open(kit: Rc<RecordKit>, camera: Rc<dyn FilmCamera>, place: Rect) -> Result<()> {
    let recording = ScreenRecording::new(place, camera, Rc::clone(&kit.recorder));
    let area = recording.area();
    let panel = create_layered_window(PANEL_CLASS, area)?;
    let scale = Scale::from_dpi(unsafe { GetDpiForWindow(panel) } as i32);

    let (ring, tip) = windows_beside(panel, area).inspect_err(|_| {
        let _ = unsafe { DestroyWindow(panel) };
    })?;

    let live = live_recording(kit, recording, scale, (ring, tip));
    live.place_ring();
    live.refresh(panel);
    window_state::attach(panel, live);

    unsafe {
        let _ = RegisterHotKey(Some(panel), ESCAPE_HOTKEY, MOD_NOREPEAT, VK_ESCAPE.0.into());
        let _ = ring.map(|side| ShowWindow(side, SW_SHOWNOACTIVATE));
        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
    }

    Ok(())
}

fn windows_beside(panel: HWND, area: Rect) -> Result<([HWND; RING_SIDES], HWND)> {
    let side = || create_layered_window_of(panel, RING_CLASS);
    let ring = [side()?, side()?, side()?, side()?];

    Ok((ring, create_layered_window(TIP_CLASS, area)?))
}

fn live_recording(
    kit: Rc<RecordKit>,
    recording: ScreenRecording,
    scale: Scale,
    (ring, tip): ([HWND; RING_SIDES], HWND),
) -> LiveRecording {
    let settings = kit.settings.load();
    let texts = texts(settings.language);
    let area = recording.area();

    LiveRecording {
        recording: RefCell::new(recording),
        clock: RefCell::default(),
        press: Press::default(),
        layout: PanelLayout { scale, measure: kit.fonts.clone(), texts },
        painter: ChromePainter::new(Rc::clone(&kit.fonts), scale, system_theme()),
        shadow: KeptShadow::default(),
        screen: Cell::new(screen_areas::work_area_around(area).unwrap_or(area)),
        bounds: screen_areas::monitors().into_iter().map(|monitor| monitor.area).reduce(Rect::union).unwrap_or(area),
        ring: ring.map(RingSide::new),
        tip,
        asked_at: Cell::new(None),
        discard_asked_at: Cell::new(None),
        options: Cell::new(settings.recording_options()),
        open_select: Cell::new(None),
        started: Cell::new(None),
        paused_at: Cell::new(None),
        paused_for: Cell::new(Duration::ZERO),
        shown_beat: Cell::new(0),
        hovered: Cell::new(None),
        pressed: Cell::new(None),
        has_panel_moved: Cell::new(false),
        has_warned: Cell::new(false),
        pause_hotkey: Cell::new(None),
        is_warning: Cell::new(false),
        drawn: Cell::new(None),
        dragging: Cell::new(None),
        panel_grab: Cell::new(None),
        panel_spot: Cell::new(None),
        shown_panel: Cell::new(area),
        is_hidden: Cell::new(false),
        is_faded: Cell::new(false),
        last_near: Cell::new(Instant::now()),
        kit,
    }
}

unsafe extern "system" fn panel_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    window_state::dispatch::<LiveRecording>(message, |live| live.handle(message))
}

unsafe extern "system" fn ring_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    let owner = unsafe { GetWindow(window, GW_OWNER) }.unwrap_or_default();
    let handled = window_state::state_of::<LiveRecording>(owner).and_then(|live| live.handle_ring(message, owner));

    handled.unwrap_or_else(|| window_state::default_handling(message))
}

unsafe extern "system" fn tip_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    window_state::default_handling(Message { window, id, wparam, lparam })
}

impl LiveRecording {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let window = message.window;

        match message.id {
            WM_LBUTTONDOWN => self.hold(window, self.on_panel(point_from(message.lparam))),
            WM_MOUSEMOVE => {
                self.follow(window).or_else(|| self.hover(window, self.on_panel(point_from(message.lparam))))
            }
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONUP => self.let_go(window, self.on_panel(point_from(message.lparam))),
            WM_CAPTURECHANGED => self.drop_what_is_held(),
            WM_SETCURSOR => self.show_panel_cursor(),
            WM_TIMER if message.wparam.0 == TIP_TIMER => self.show_tip(window),
            WM_TIMER if message.wparam.0 == NOTICE_TIMER => self.take_the_notice_away(window),
            WM_TIMER => self.tick(window),
            WM_HOTKEY if message.wparam.0 as i32 == PAUSE_HOTKEY_ID => self.pause_or_resume(window),
            WM_HOTKEY => self.escape(window),
            WM_MEASUREITEM => popup_menu::measure(message.lparam),
            WM_DRAWITEM => popup_menu::draw(message.lparam),
            WM_ENTERIDLE => popup_menu::frame_open_menus(),
            FRAME_DUE => self.take_the_frame_due(window),
            START_OR_STOP => self.start_or_stop(window),
            SAVE_AND_CLOSE => self.save_and_close(window),
            WM_ENDSESSION if message.wparam.0 != 0 => self.save_and_close(window),
            WM_DESTROY => self.forget(window),
            _ => None,
        }
    }

    fn handle_ring(&self, message: Message, panel: HWND) -> Option<LRESULT> {
        match message.id {
            WM_LBUTTONDOWN => self.grab_the_edge(message.window),
            WM_MOUSEMOVE => self.follow(panel),
            WM_LBUTTONUP => self.release(),
            WM_CAPTURECHANGED => self.drop_what_is_held(),
            WM_SETCURSOR => self.show_edge_cursor(),
            _ => None,
        }
    }

    fn elapsed(&self) -> Duration {
        let Some(started) = self.started.get() else {
            return Duration::ZERO;
        };

        let pausing = self.paused_at.get().map(|paused_at| paused_at.elapsed()).unwrap_or_default();

        started.elapsed().saturating_sub(self.paused_for.get() + pausing)
    }

    fn is_paused(&self) -> bool {
        self.paused_at.get().is_some()
    }

    fn pause_or_resume(&self, window: HWND) -> Option<LRESULT> {
        self.last_near.set(Instant::now());

        if self.hovered.get().is_some() {
            self.hide_tip(window);
        }

        match self.is_paused() {
            true => self.resume(window),
            false => self.pause(window),
        }
    }

    fn pause(&self, window: HWND) -> Option<LRESULT> {
        self.paused_at.set(Some(Instant::now()));
        self.recording.borrow_mut().pause();
        self.refresh(window);

        HANDLED
    }

    fn resume(&self, window: HWND) -> Option<LRESULT> {
        let pausing = self.paused_at.take().map(|paused_at| paused_at.elapsed()).unwrap_or_default();
        self.paused_for.set(self.paused_for.get() + pausing);
        self.recording.borrow_mut().resume();
        self.wait_for_the_next_frame();
        self.refresh(window);

        HANDLED
    }

    fn look(&self) -> RecordingLook {
        let recording = self.recording.borrow();
        let (phase, elapsed) = (recording.phase(), self.elapsed());
        let is_blinking = phase == RecordPhase::Recording && !self.is_paused();

        RecordingLook {
            phase,
            elapsed,
            waited: in_count_steps(self.waited()),
            options: self.options.get(),
            is_locked: recording.is_locked(),
            is_hidden: self.is_hidden.get(),
            is_paused: self.is_paused(),
            is_dot_dim: is_blinking && beat_of(elapsed) % 2 == 1,
            asks_to_discard: self.discard_asked_at.get().is_some(),
            voice: self.voice_in(&recording),
            pointing: Pointing {
                hovered: self.hovered.get(),
                pressed: self.pressed.get().or(self.open_select.get()),
            },
        }
    }

    fn voice_in(&self, recording: &ScreenRecording) -> Option<Voice> {
        let voice = recording.voice();
        let steps = [voice.steps, Default::default()][usize::from(self.is_paused())];
        let hears =
            recording.phase() == RecordPhase::Recording && self.options.get().sounds[Sound::Microphone as usize];

        hears.then_some(Voice { steps, ..voice })
    }

    fn panel(&self) -> ScrollPanel {
        self.layout.recording_panel(self.look())
    }

    fn button_at(&self, at: Point) -> Option<PanelControl> {
        self.panel().control_at(at).filter(|control| control.is_a_button())
    }

    fn hold(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let control = self.button_at(at);
        self.press.start(control);
        self.pressed.set(control);
        self.hide_tip(window);

        if ![Some(PanelControl::Keep), Some(PanelControl::Delete)].contains(&control) {
            self.discard_asked_at.set(None);
        }

        if control.is_none() {
            let corner = self.shown_panel.get().origin();
            let grab = cursor();
            self.panel_grab.set(Some(Point { x: grab.x - corner.x, y: grab.y - corner.y }));
            self.has_panel_moved.set(false);
            unsafe { SetCapture(window) };
        }

        self.refresh(window);

        HANDLED
    }

    fn let_go(&self, window: HWND, at: Point) -> Option<LRESULT> {
        self.pressed.set(None);

        if self.panel_grab.get().is_some() {
            return self.drop_the_panel(window);
        }

        let clicked = self.click(window, at);

        if clicked.is_none() {
            self.refresh(window);
        }

        HANDLED
    }

    fn drop_the_panel(&self, window: HWND) -> Option<LRESULT> {
        let is_a_click_on_the_pill = self.is_hidden.get() && !self.has_panel_moved.get();
        self.release();

        if !is_a_click_on_the_pill {
            return HANDLED;
        }

        self.show_or_hide(window, false)
    }

    fn hover(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let _ = ask_for_leave_notice(window);
        let control = self.panel().control_at(at);

        if control == self.hovered.get() {
            return HANDLED;
        }

        self.hovered.set(control);
        self.hide_tip(window);

        if self.recording.borrow().phase() == RecordPhase::Ready {
            self.options.set(self.kit.settings.load().recording_options());
        }

        if control.is_some() {
            unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };
        }

        self.refresh(window);

        HANDLED
    }

    fn leave(&self, window: HWND) -> Option<LRESULT> {
        self.hovered.set(None);
        self.pressed.set(None);
        self.press.cancel();
        self.hide_tip(window);
        self.refresh(window);

        HANDLED
    }

    fn show_tip(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };
        let control = self.hovered.get()?;

        if control == PanelControl::Signs && self.is_mute() {
            return self.show_the_mute_notice();
        }

        let button = self.panel().area_of(control)?;
        let text = self.tip_of(control);
        let label = self.layout.tip(&text, button.translated(self.shown_panel.get().origin()), self.screen.get());

        let at_origin = Rect::sized(Point::default(), label.area.size());

        self.show_beside(label.area, |scene| self.painter.paint_tip(scene, &Label { area: at_origin, ..label }))
    }

    fn show_beside(&self, area: Rect, paint: impl FnOnce(&mut Frame)) -> Option<LRESULT> {
        let surface = Surface {
            area,
            radius: self.painter.tip_radius(),
            shadow: self.painter.floating_shadow(),
            scale: self.layout.scale,
        };

        let painted = present(self.tip, surface, paint);
        let _ = painted.map(|_| unsafe { ShowWindow(self.tip, SW_SHOWNOACTIVATE) });

        HANDLED
    }

    fn is_mute(&self) -> bool {
        self.look().voice.is_some_and(|voice| voice.is_mute)
    }

    fn show_the_mute_notice(&self) -> Option<LRESULT> {
        let microphone = self.panel().microphone().translated(self.shown_panel.get().origin());
        let notice = self.layout.mute_notice(microphone, self.screen.get());
        self.is_warning.set(true);

        self.show_beside(notice.area, |scene| self.painter.paint_panel_notice(scene, &notice))
    }

    fn show_the_voice(&self, window: HWND) {
        if self.look().voice != self.drawn.get().and_then(|(look, _)| look.voice) {
            self.refresh(window);
        }

        match (self.is_mute(), self.is_warning.get(), self.has_warned.get()) {
            (true, false, false) => self.warn_of_the_mute(window),
            (false, true, _) => self.hide_tip(window),
            _ => {}
        }
    }

    fn warn_of_the_mute(&self, window: HWND) {
        self.has_warned.set(true);
        self.last_near.set(Instant::now());
        self.hide_tip(window);
        self.show_the_mute_notice();
        unsafe { SetTimer(Some(window), NOTICE_TIMER, NOTICE_MS, None) };
    }

    fn take_the_notice_away(&self, window: HWND) -> Option<LRESULT> {
        self.hide_tip(window);

        HANDLED
    }

    fn tip_of(&self, control: PanelControl) -> String {
        let Some(text) = self.layout.tip_text(control, self.look()) else {
            return keys::compact_label(self.kit.settings.load().hotkeys[RECORD_HOTKEY]);
        };

        let hotkey = self.pause_hotkey.get().filter(|_| [PanelControl::Pause, PanelControl::Resume].contains(&control));

        hotkey.map_or_else(|| text.into(), |hotkey| format!("{text} ({})", keys::compact_label(hotkey)))
    }

    fn take_the_pause_hotkey(&self, window: HWND) {
        let hotkey = self.kit.settings.load().hotkeys[PAUSE_HOTKEY];
        let (modifiers, key) = (keys::modifiers_of(hotkey), hotkey.key.into());

        let is_ours =
            hotkey != NO_HOTKEY && unsafe { RegisterHotKey(Some(window), PAUSE_HOTKEY_ID, modifiers, key) }.is_ok();

        self.pause_hotkey.set(is_ours.then_some(hotkey));
    }

    fn hide_tip(&self, window: HWND) {
        self.is_warning.set(false);

        for timer in [TIP_TIMER, NOTICE_TIMER] {
            let _ = unsafe { KillTimer(Some(window), timer) };
        }

        let _ = unsafe { ShowWindow(self.tip, SW_HIDE) };
    }

    fn show_panel_cursor(&self) -> Option<LRESULT> {
        let at = cursor().translated(self.shown_panel.get().origin().opposite());
        let is_pointing = self.is_hidden.get() || self.button_at(at).is_some();
        show_cursor([Cursor::Arrow, Cursor::Hand][usize::from(is_pointing)]);

        CURSOR_SET
    }

    fn grab_the_edge(&self, ring: HWND) -> Option<LRESULT> {
        let drag = self.recording.borrow().grab(cursor(), self.edge_width());
        self.dragging.set(drag);

        if drag.is_some() {
            unsafe { SetCapture(ring) };
        }

        HANDLED
    }

    fn follow(&self, panel: HWND) -> Option<LRESULT> {
        if let Some(grab) = self.panel_grab.get() {
            let at = cursor();
            let spot = Point { x: at.x - grab.x, y: at.y - grab.y };
            self.has_panel_moved.set(self.has_panel_moved.get() || spot != self.shown_panel.get().origin());
            self.panel_spot.set(Some(spot));
            self.refresh(panel);
            return self.keep_rolling(panel, self.shoot());
        }

        let drag = self.dragging.get()?;
        let tick = self.recording.borrow_mut().drag(drag, cursor(), self.bounds, self.rolling_time());
        let area = self.recording.borrow().area();
        self.screen.set(screen_areas::work_area_around(area).unwrap_or(self.screen.get()));
        wait_for_the_next_frame();
        self.place_ring();
        self.refresh(panel);

        self.keep_rolling(panel, tick)
    }

    fn rolling_time(&self) -> Duration {
        [self.elapsed(), Duration::ZERO][usize::from(self.is_paused())]
    }

    fn shoot(&self) -> Tick {
        if self.is_paused() {
            return Tick::Continue;
        }

        self.recording.borrow_mut().tick(self.elapsed())
    }

    fn take_the_frame_due(&self, panel: HWND) -> Option<LRESULT> {
        let tick = self.shoot();
        self.wait_for_the_next_frame();
        self.show_the_voice(panel);

        self.keep_rolling(panel, tick)
    }

    fn wait_for_the_next_frame(&self) {
        let wait = self.recording.borrow().next_frame_in(self.elapsed()).filter(|_| !self.is_paused());

        if let (Some(clock), Some(wait)) = (&*self.clock.borrow(), wait) {
            clock.ring_in(wait);
        }
    }

    fn keep_rolling(&self, panel: HWND, tick: Tick) -> Option<LRESULT> {
        if tick == Tick::Finish {
            return self.finish(panel);
        }

        HANDLED
    }

    fn release(&self) -> Option<LRESULT> {
        self.drop_what_is_held();
        let _ = unsafe { ReleaseCapture() };

        HANDLED
    }

    fn drop_what_is_held(&self) -> Option<LRESULT> {
        self.dragging.set(None);
        self.panel_grab.set(None);
        self.pressed.set(None);

        None
    }

    fn show_edge_cursor(&self) -> Option<LRESULT> {
        let recording = self.recording.borrow();
        let handle = handle_at(recording.area(), cursor(), self.edge_width()).filter(|_| !recording.is_locked());
        let resizes = recording.phase() == RecordPhase::Ready;
        let shown = handle.map(|handle| [Cursor::Move, handle.cursor()][usize::from(resizes && handle.is_corner())]);
        show_cursor(shown.unwrap_or(Cursor::Arrow));

        CURSOR_SET
    }

    fn edge_width(&self) -> i32 {
        let locked = self.recording.borrow().is_locked();

        [self.layout.scale.px(GRIP_WIDTH), ring_width(self.layout.scale)][usize::from(locked)]
    }

    fn place_ring(&self) {
        let (area, phase) = {
            let recording = self.recording.borrow();

            (recording.area(), recording.phase())
        };

        let sides = area.inflated(self.edge_width()).around_hole(area);

        for (side, place) in self.ring.iter().zip(sides) {
            side.show(place, record_ring(phase));
        }
    }

    fn toggle_lock(&self, window: HWND) -> Option<LRESULT> {
        self.recording.borrow_mut().toggle_lock();
        self.place_ring();
        self.refresh(window);

        HANDLED
    }

    fn toggle(&self, window: HWND, switch: Switch) -> Option<LRESULT> {
        self.change(window, |settings| {
            let is_on = settings.switched(switch);
            *is_on = !*is_on;
        })
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut Settings)) -> Option<LRESULT> {
        let mut settings = self.kit.settings.load();
        change(&mut settings);
        let _ = self.kit.settings.save(&settings);
        self.options.set(settings.recording_options());
        self.refresh(window);

        HANDLED
    }

    fn open_select(&self, window: HWND, choice: Choice) -> Option<LRESULT> {
        let control = PanelControl::Select(choice);
        let select = self.panel().area_of(control)?;
        let chosen = choice.chosen_in(self.options.get());
        let texts = self.layout.texts;
        let rows = choice.rows(texts, &self.kit.settings.load(), self.recording.borrow().area().size());
        let menu = Menu::of_choices(window, choice.name(texts), &rows, chosen).ok()?;
        self.open_select.set(Some(control));
        self.refresh(window);
        let picked = pick_keeping_the_front_window(window, &menu, self.clear_of_the_panel(select));
        let on_screen = select.translated(self.shown_panel.get().origin());

        if picked.is_none() && on_screen.contains(cursor()) {
            forget_the_press_that_closed_it(window);
        }

        window_state::state_of::<LiveRecording>(window)
            .map_or(HANDLED, |live| live.close_select(window, choice, picked))
    }

    fn clear_of_the_panel(&self, select: Rect) -> Rect {
        let (panel, gap) = (self.shown_panel.get(), self.layout.scale.px(SELECT_GAP));

        Rect {
            top: panel.top - gap,
            bottom: panel.bottom + gap,
            ..select.translated(panel.origin())
        }
    }

    fn close_select(&self, window: HWND, choice: Choice, picked: Option<usize>) -> Option<LRESULT> {
        self.open_select.set(None);

        let Some(index) = picked else {
            self.refresh(window);
            return HANDLED;
        };

        self.change(window, |settings| choice.choose(settings, index))
    }

    fn show_or_hide(&self, window: HWND, is_hidden: bool) -> Option<LRESULT> {
        self.is_hidden.set(is_hidden);
        self.hovered.set(None);
        self.hide_tip(window);
        self.refresh(window);

        HANDLED
    }

    fn click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        match self.press.finish(self.button_at(at))? {
            PanelControl::Start => self.start(window),
            PanelControl::Stop => self.finish(window),
            PanelControl::Cancel => self.cancel(window),
            PanelControl::Keep => self.take_the_question_back(window),
            PanelControl::Delete => self.delete(window),
            PanelControl::Lock => self.toggle_lock(window),
            PanelControl::Hide => self.show_or_hide(window, true),
            PanelControl::Pause => self.pause(window),
            PanelControl::Resume => self.resume(window),
            PanelControl::Sound(sound) => self.toggle(window, SOUND_SWITCHES[sound as usize]),
            PanelControl::Clicks => self.toggle(window, Switch::MarksClicks),
            PanelControl::Select(choice) => self.open_select(window, choice),
            PanelControl::Signs | PanelControl::Way(_) => HANDLED,
        }
    }

    fn start(&self, window: HWND) -> Option<LRESULT> {
        if self.asked_at.get().is_some() {
            return HANDLED;
        }

        self.options.set(self.kit.settings.load().recording_options());

        if !self.recording.borrow_mut().start(self.options.get().sounds) {
            return self.fail(window);
        }

        self.asked_at.set(Some(Instant::now()));
        self.hovered.set(None);
        self.hide_tip(window);
        self.place_ring();
        unsafe { SetTimer(Some(window), TICK_TIMER, TICK_MS, None) };
        self.refresh(window);

        HANDLED
    }

    fn waited(&self) -> Duration {
        self.asked_at.get().map(|asked_at| asked_at.elapsed()).unwrap_or_default().min(COUNTDOWN)
    }

    fn count_down(&self, window: HWND) -> Option<LRESULT> {
        if self.waited() < COUNTDOWN {
            self.refresh(window);
            return HANDLED;
        }

        self.settle(window)
    }

    fn settle(&self, window: HWND) -> Option<LRESULT> {
        let readiness = self.recording.borrow_mut().settle();

        match readiness {
            Readiness::Opening => {
                self.refresh(window);
                HANDLED
            }
            Readiness::Ready => self.roll(window),
            Readiness::Failed => self.fail(window),
        }
    }

    fn roll(&self, window: HWND) -> Option<LRESULT> {
        self.started.set(Some(Instant::now()));
        self.last_near.set(Instant::now());
        self.clock.replace(FrameClock::start(ring_on(window)).ok());
        self.wait_for_the_next_frame();
        self.give_escape_back(window);
        self.take_the_pause_hotkey(window);
        recorder::tell(self.kit.app_window, RECORDING_STARTED);
        self.warn_of_the_missing_microphone();
        self.refresh(window);

        HANDLED
    }

    fn warn_of_the_missing_microphone(&self) {
        if !self.recording.borrow().misses_microphone() {
            return;
        }

        let mut options = self.options.get();
        options.sounds[Sound::Microphone as usize] = false;
        self.options.set(options);
        recorder::tell(self.kit.app_window, MICROPHONE_MISSING);
    }

    fn tick(&self, window: HWND) -> Option<LRESULT> {
        if self.recording.borrow().phase() == RecordPhase::Starting {
            return self.count_down(window);
        }

        let elapsed = self.elapsed();

        if self.shoot() == Tick::Finish {
            return self.finish(window);
        }

        if self.discard_asked_at.get().is_some_and(|asked_at| asked_at.elapsed() >= DISCARD_QUESTION) {
            self.take_the_question_back(window);
        }

        let is_faded = self.fades();
        let shows_another_beat = beat_of(elapsed) != self.shown_beat.get();

        if shows_another_beat || is_faded != self.is_faded.get() {
            self.shown_beat.set(beat_of(elapsed));
            self.is_faded.set(is_faded);
            self.refresh(window);
        }

        HANDLED
    }

    fn fades(&self) -> bool {
        let near = self.shown_panel.get().inflated(self.layout.scale.px(NEAR_THE_PANEL));
        let is_near = near.contains(cursor()) || self.panel_grab.get().is_some();

        if is_near {
            self.last_near.set(Instant::now());
        }

        self.last_near.get().elapsed() >= FADE_AFTER
    }

    fn escape(&self, window: HWND) -> Option<LRESULT> {
        if self.open_select.get().is_some() {
            popup_menu::dismiss();
            return HANDLED;
        }

        let phase = self.recording.borrow().phase();

        match phase {
            RecordPhase::Ready => close(window),
            RecordPhase::Starting => self.discard(window),
            RecordPhase::Recording => HANDLED,
        }
    }

    fn start_or_stop(&self, window: HWND) -> Option<LRESULT> {
        popup_menu::dismiss();
        let phase = self.recording.borrow().phase();

        match phase {
            RecordPhase::Ready => self.start(window),
            RecordPhase::Starting => self.discard(window),
            RecordPhase::Recording => self.finish(window),
        }
    }

    fn give_escape_back(&self, window: HWND) {
        let _ = unsafe { UnregisterHotKey(Some(window), ESCAPE_HOTKEY) };
    }

    fn finish(&self, window: HWND) -> Option<LRESULT> {
        let length = self.elapsed();
        let (video, first_frame, area, size) = {
            let mut recording = self.recording.borrow_mut();
            let size = recording.video_size();
            let video = recording.finish();

            (video, recording.first_frame(), recording.area(), size)
        };
        let (kit, texts) = (Rc::clone(&self.kit), self.layout.texts);
        close(window);

        let Some(path) = video else {
            recorder::tell(kit.app_window, RECORDING_FAILED);
            return HANDLED;
        };

        kit.recent.remember(&path, first_frame.as_ref());
        let standing = Standing::after_copying(clipboard::copy_file(window, &path).is_ok());
        let recorded = Recorded {
            path: path.clone(),
            area,
            size,
            length,
            first_frame,
            standing,
        };

        if !video_card::show(&kit, recorded, texts) {
            recorder::tell_of_the_video(kit.app_window, &path);
        }

        HANDLED
    }

    fn save_and_close(&self, window: HWND) -> Option<LRESULT> {
        if self.recording.borrow().phase() != RecordPhase::Recording {
            return self.discard(window);
        }

        let mut recording = self.recording.borrow_mut();

        if let Some(path) = recording.finish() {
            self.kit.recent.remember(&path, recording.first_frame().as_ref());
        }

        drop(recording);

        close(window)
    }

    fn cancel(&self, window: HWND) -> Option<LRESULT> {
        if self.recording.borrow().phase() != RecordPhase::Recording {
            return self.discard(window);
        }

        self.discard_asked_at.set(Some(Instant::now()));
        self.refresh(window);

        HANDLED
    }

    fn take_the_question_back(&self, window: HWND) -> Option<LRESULT> {
        self.discard_asked_at.set(None);
        self.refresh(window);

        HANDLED
    }

    fn delete(&self, window: HWND) -> Option<LRESULT> {
        if self.discard_asked_at.get().is_none_or(|asked_at| asked_at.elapsed() < DOUBLE_PRESS) {
            self.refresh(window);
            return HANDLED;
        }

        self.discard(window)
    }

    fn discard(&self, window: HWND) -> Option<LRESULT> {
        self.recording.borrow_mut().discard();

        close(window)
    }

    fn fail(&self, window: HWND) -> Option<LRESULT> {
        self.recording.borrow_mut().discard();
        recorder::tell(self.kit.app_window, RECORDING_FAILED);

        close(window)
    }

    fn forget(&self, window: HWND) -> Option<LRESULT> {
        self.give_escape_back(window);

        let _ = unsafe { UnregisterHotKey(Some(window), PAUSE_HOTKEY_ID) };
        let _ = unsafe { DestroyWindow(self.tip) };
        recorder::tell(self.kit.app_window, RECORDING_ENDED);

        None
    }

    fn on_panel(&self, at: Point) -> Point {
        at.translated(shadow_room(self.layout.scale).opposite())
    }

    fn refresh(&self, window: HWND) {
        let look = self.look();
        let (area, panel) = (self.recording.borrow().area(), self.layout.recording_panel(look));
        let placed = self.layout.recording_place(look, area, self.screen.get());
        let chosen = self.panel_spot.get().map(|spot| Rect::sized(spot, panel.size).moved_inside(self.bounds));
        let shown = chosen.unwrap_or(placed);
        self.shown_panel.set(shown);
        let opacity = [OPAQUE, FADED][usize::from(self.is_faded.get())];
        let drawn = (RecordingLook { elapsed: Duration::from_secs(look.elapsed.as_secs()), ..look }, opacity);

        if self.drawn.replace(Some(drawn)) == Some(drawn) {
            move_window(window, shown.inflated(shadow_room(self.layout.scale).x).origin());
            return;
        }

        let surface = Surface {
            area: shown,
            radius: CIRCLE,
            shadow: self.painter.floating_shadow(),
            scale: self.layout.scale,
        };

        let paint = |scene: &mut Frame| self.painter.paint_scroll_panel(scene, &panel);
        let _ = self.shadow.present_faded(window, surface, opacity, paint);
        self.place_ring();
    }
}

fn ring_on(panel: HWND) -> impl Fn() + Send {
    let panel = panel.0 as isize;

    move || _ = unsafe { PostMessageW(Some(HWND(panel as _)), FRAME_DUE, WPARAM(0), LPARAM(0)) }
}

fn forget_the_press_that_closed_it(panel: HWND) {
    let mut press = MSG::default();
    let _ = unsafe { PeekMessageW(&mut press, Some(panel), WM_LBUTTONDOWN, WM_LBUTTONDOWN, PM_REMOVE) };
}

fn pick_keeping_the_front_window(panel: HWND, menu: &Menu, select: Rect) -> Option<usize> {
    let front = unsafe { GetForegroundWindow() };
    let picked = popup_menu::index_of(menu.pick_under(select));

    if unsafe { GetForegroundWindow() } == panel {
        let _ = unsafe { SetForegroundWindow(front) };
    }

    picked
}

fn move_window(window: HWND, corner: Point) {
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = unsafe { SetWindowPos(window, None, corner.x, corner.y, 0, 0, flags) };
}

fn cursor() -> Point {
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };

    Point { x: point.x, y: point.y }
}

fn in_count_steps(waited: Duration) -> Duration {
    COUNT_STEP * waited.div_duration_f64(COUNT_STEP) as u32
}

fn beat_of(elapsed: Duration) -> u128 {
    elapsed.as_millis() / BLINK.as_millis()
}

fn close(window: HWND) -> Option<LRESULT> {
    window_state::close(window);

    HANDLED
}

#[cfg(test)]
mod tests {
    use windows::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, GetWindowRect, SendMessageW},
    };

    use super::*;
    use crate::{
        application::{
            ports::{AreaCamera, SettingsNotSaved},
            recording::tests::{CountingCamera, Reel},
        },
        domain::{
            image::Image,
            settings::{DEFAULT_HOTKEYS, FrameRate},
        },
        infrastructure::{
            fonts::CHROME_FACE, recent_recordings::tests::no_recordings, recording_camera::RecordingCamera,
            video_file::VideoFiles,
        },
        interface::video_editor_window::tests::kit_keeping_edits_in,
    };

    const AREA: Rect = Rect { left: 0, top: 0, right: 320, bottom: 240 };

    struct Defaults;

    impl SettingsStore for Defaults {
        fn load(&self) -> Settings {
            Settings::default()
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    struct SixtyFrames;

    impl SettingsStore for SixtyFrames {
        fn load(&self) -> Settings {
            Settings {
                video_rate: FrameRate::Sixty,
                video_folder: Some(std::env::temp_dir()),
                ..Settings::default()
            }
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    struct TimedCamera {
        camera: RecordingCamera,
        shots: RefCell<Vec<(Instant, Duration)>>,
    }

    impl AreaCamera for TimedCamera {
        fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image> {
            let began = Instant::now();
            let shot = self.camera.shoot(area, film);
            self.shots.borrow_mut().push((began, began.elapsed()));

            shot
        }

        fn rest(&self) {
            self.camera.rest();
        }
    }

    impl FilmCamera for TimedCamera {
        fn get_ready(&self, area: Rect) -> FrameRate {
            let began = Instant::now();
            let fastest = self.camera.get_ready(area);
            println!("the camera got ready for {fastest:?} in {:?}", began.elapsed());

            fastest
        }
    }

    const ROLLING: Duration = Duration::from_secs(6);

    fn shots_of_a_recording_of(area: Rect) -> Vec<(Instant, Duration)> {
        let _ = register_classes();
        let camera = Rc::new(TimedCamera {
            camera: RecordingCamera::opening_the_card(Rc::new(SixtyFrames), area),
            shots: RefCell::default(),
        });

        let kit = Rc::new(RecordKit {
            app_window: HWND::default(),
            settings: Rc::new(SixtyFrames),
            recorder: Rc::new(VideoFiles::new(Rc::new(SixtyFrames))),
            recent: Rc::new(no_recordings()),
            video: kit_keeping_edits_in(std::env::temp_dir().join("capta-test-no-edits")),
            fonts: Rc::new(Fonts::new(CHROME_FACE).unwrap()),
        });

        let recording = ScreenRecording::new(area, camera.clone(), Rc::clone(&kit.recorder));
        let panel = create_layered_window(PANEL_CLASS, area).unwrap();
        window_state::attach(panel, live_recording(kit, recording, Scale::from_dpi(96), Default::default()));
        let live = window_state::state_of::<LiveRecording>(panel).unwrap();
        live.start(panel);

        while live.elapsed() < ROLLING {
            let mut message = MSG::default();

            unsafe {
                let _ = GetMessageW(&mut message, None, 0, 0);
                DispatchMessageW(&message);
            }
        }

        let video = live.recording.borrow_mut().finish().unwrap();
        unsafe { DestroyWindow(panel) }.unwrap();
        std::fs::remove_file(video).unwrap();

        camera.shots.take()
    }

    #[test]
    #[ignore]
    fn the_card_gives_sixty_steady_frames_a_second() {
        let _ = crate::infrastructure::process::use_physical_pixels_and_com();

        for (right, bottom) in [(1280, 720), (1920, 1080)] {
            let shots = shots_of_a_recording_of(Rect { left: 0, top: 0, right, bottom });
            let mut gaps: Vec<Duration> = shots.windows(2).map(|pair| pair[1].0 - pair[0].0).collect();
            let mut costs: Vec<Duration> = shots.iter().map(|(_, cost)| *cost).collect();
            gaps.sort();
            costs.sort();
            let [middle, most] = [2, 100].map(|part| gaps.len() - gaps.len() / part - 1);

            println!("{right}x{bottom}: {} shots in {ROLLING:?}", shots.len());
            println!("  gaps: middle {:?}, 99% {:?}, worst {:?}", gaps[middle], gaps[most], gaps[gaps.len() - 1]);
            println!("  copies: middle {:?}, 99% {:?}", costs[middle], costs[most]);

            assert!(shots.len() >= 356);
        }
    }

    fn end_of(is_rolling: bool, end: impl Fn(HWND)) -> Vec<&'static str> {
        let start = |recording: &mut ScreenRecording| {
            recording.start([false; 2]);

            if is_rolling {
                recording.settle();
            }
        };

        in_a_hidden_panel(start, end)
    }

    fn in_a_hidden_panel(prepare: impl Fn(&mut ScreenRecording), act: impl Fn(HWND)) -> Vec<&'static str> {
        let _ = register_classes();
        let reel = Rc::new(Reel::default());

        let kit = Rc::new(RecordKit {
            app_window: HWND::default(),
            settings: Rc::new(Defaults),
            recorder: Rc::new(Rc::clone(&reel)),
            recent: Rc::new(no_recordings()),
            video: kit_keeping_edits_in(std::env::temp_dir().join("capta-test-no-edits")),
            fonts: Rc::new(Fonts::new(CHROME_FACE).unwrap()),
        });

        let mut recording = ScreenRecording::new(AREA, Rc::new(CountingCamera::default()), Rc::clone(&kit.recorder));
        prepare(&mut recording);

        let panel = create_layered_window(PANEL_CLASS, AREA).unwrap();
        let beside = windows_beside(panel, AREA).unwrap();
        window_state::attach(panel, live_recording(kit, recording, Scale::from_dpi(96), beside));
        act(panel);
        let ended = reel.ended.borrow().clone();
        unsafe { DestroyWindow(panel) }.unwrap();

        ended
    }

    #[test]
    fn the_ring_stays_around_the_area_while_a_corner_is_pulled() {
        let ready = |_: &mut ScreenRecording| {};

        in_a_hidden_panel(ready, |panel| {
            let live = window_state::state_of::<LiveRecording>(panel).unwrap();
            let corner = Point { x: AREA.right, y: AREA.bottom };
            let drag = live.recording.borrow().grab(corner, live.edge_width()).unwrap();

            for pull in [0, 40, -30] {
                let to = Point { x: corner.x + pull, y: corner.y + pull };
                live.recording.borrow_mut().drag(drag, to, AREA.inflated(100), Duration::ZERO);
                live.place_ring();
                let area = live.recording.borrow().area();
                let sides: Vec<Rect> = live.ring.iter().map(|side| place_on_screen(side.window)).collect();

                assert_eq!(area.right, corner.x + pull);
                assert_eq!(sides, area.inflated(live.edge_width()).around_hole(area));
            }
        });
    }

    fn place_on_screen(window: HWND) -> Rect {
        let mut place = RECT::default();
        unsafe { GetWindowRect(window, &mut place) }.unwrap();

        Rect {
            left: place.left,
            top: place.top,
            right: place.right,
            bottom: place.bottom,
        }
    }

    #[test]
    fn escape_with_a_select_open_closes_the_select_and_not_the_recording() {
        let escape = |is_open: bool| {
            move |panel: HWND| {
                let live = window_state::state_of::<LiveRecording>(panel).unwrap();
                live.open_select.set(is_open.then_some(PanelControl::Select(Choice::Rate)));
                unsafe { SendMessageW(panel, WM_HOTKEY, None, None) };
            }
        };

        assert!(end_of(false, escape(true)).is_empty());
        assert_eq!(end_of(false, escape(false)), ["discarded"]);
    }

    #[test]
    fn the_pause_hotkey_pauses_and_resumes_and_its_tip_says_the_key_only_while_it_is_held() {
        let press = |panel: HWND| {
            let live = window_state::state_of::<LiveRecording>(panel).unwrap();
            let press = || unsafe { SendMessageW(panel, WM_HOTKEY, Some(WPARAM(PAUSE_HOTKEY_ID as usize)), None) };
            assert_eq!(live.tip_of(PanelControl::Pause), "Pausar");

            live.pause_hotkey.set(Some(DEFAULT_HOTKEYS[PAUSE_HOTKEY]));
            assert_eq!(live.tip_of(PanelControl::Pause), "Pausar (Ctrl+Alt+G)");
            assert_eq!(live.tip_of(PanelControl::Resume), "Retomar (Ctrl+Alt+G)");

            press();
            assert!(live.is_paused());
            press();
            assert!(!live.is_paused());
        };

        assert_eq!(end_of(true, press), ["paused", "resumed"]);
    }

    #[test]
    fn a_panel_that_is_already_closing_never_starts_another_recording() {
        let press_three_times = |panel: HWND| {
            for _ in 0..3 {
                unsafe { SendMessageW(panel, START_OR_STOP, None, None) };
            }

            let live = window_state::state_of::<LiveRecording>(panel).unwrap();
            assert_eq!(live.recording.borrow().phase(), RecordPhase::Ready);
        };

        assert_eq!(in_a_hidden_panel(|_| {}, press_three_times), ["discarded"]);
    }

    #[test]
    fn what_is_picked_in_a_select_shows_on_it_and_closing_it_without_picking_changes_nothing() {
        end_of(false, |panel| {
            let live = window_state::state_of::<LiveRecording>(panel).unwrap();
            live.open_select.set(Some(PanelControl::Select(Choice::Rate)));
            live.close_select(panel, Choice::Rate, None);
            let kept = live.look();
            live.close_select(panel, Choice::Rate, Some(2));

            assert_eq!((kept.options, kept.pointing.pressed), (Settings::default().recording_options(), None));
            assert_eq!(live.look().options.rate, FrameRate::Sixty);
        });
    }

    fn place_of(panel: HWND, control: PanelControl) -> LPARAM {
        let live = window_state::state_of::<LiveRecording>(panel).unwrap();
        let at = live.panel().area_of(control).unwrap().center().translated(shadow_room(live.layout.scale));

        LPARAM(((at.y << 16) | at.x) as isize)
    }

    fn click(panel: HWND, place: LPARAM) {
        for press in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
            unsafe { SendMessageW(panel, press, None, Some(place)) };
        }
    }

    fn click_the_trash(panel: HWND) {
        click(panel, place_of(panel, PanelControl::Cancel));
    }

    fn is_asking(panel: HWND) -> bool {
        window_state::state_of::<LiveRecording>(panel).unwrap().look().asks_to_discard
    }

    #[test]
    fn only_delete_ends_a_recording_and_a_double_click_on_the_trash_keeps_it() {
        let double_click = |panel: HWND| {
            let trash = place_of(panel, PanelControl::Cancel);
            click(panel, trash);
            assert!(is_asking(panel));
            click(panel, trash);
            assert!(!is_asking(panel));
        };

        let trash_then_delete = |panel: HWND| {
            let live = window_state::state_of::<LiveRecording>(panel).unwrap();
            click_the_trash(panel);
            live.discard_asked_at.set(Some(Instant::now() + DISCARD_QUESTION));
            click(panel, place_of(panel, PanelControl::Delete));
            assert!(is_asking(panel));

            live.discard_asked_at.set(Instant::now().checked_sub(DOUBLE_PRESS));
            click(panel, place_of(panel, PanelControl::Delete));
        };

        assert!(end_of(true, double_click).is_empty());
        assert_eq!(end_of(true, trash_then_delete), ["discarded"]);
        assert_eq!(end_of(false, click_the_trash), ["discarded"]);
    }

    #[test]
    fn the_question_of_the_trash_goes_away_by_itself_or_with_a_press_elsewhere() {
        let ended = end_of(true, |panel| {
            let live = window_state::state_of::<LiveRecording>(panel).unwrap();
            let tick = || unsafe { SendMessageW(panel, WM_TIMER, Some(WPARAM(TICK_TIMER)), None) };
            click_the_trash(panel);
            tick();
            assert!(is_asking(panel));

            live.discard_asked_at.set(Instant::now().checked_sub(DISCARD_QUESTION));
            tick();
            assert!(!is_asking(panel));

            click_the_trash(panel);
            live.hold(panel, live.panel().pieces[2].area.center());
            assert!(!is_asking(panel));
        });

        assert!(ended.is_empty());
    }

    #[test]
    fn the_count_is_drawn_25_times_a_second_up_to_its_very_end() {
        let mut drawn: Vec<Duration> = (0..=3_000).map(|ms| in_count_steps(Duration::from_millis(ms))).collect();
        drawn.dedup();

        assert_eq!((drawn.len(), drawn.last()), (76, Some(&COUNTDOWN)));
    }

    fn save_and_close(panel: HWND) {
        unsafe { SendMessageW(panel, SAVE_AND_CLOSE, None, None) };
    }

    #[test]
    fn quitting_capta_saves_what_was_being_recorded() {
        assert_eq!(end_of(true, save_and_close), ["finished"]);
    }

    #[test]
    fn quitting_during_the_count_leaves_no_video() {
        assert_eq!(end_of(false, save_and_close), ["discarded"]);
    }

    #[test]
    fn windows_shutting_down_saves_the_recording_and_a_shutdown_given_up_leaves_it_rolling() {
        let end_session = |is_ending: usize| {
            move |panel: HWND| _ = unsafe { SendMessageW(panel, WM_ENDSESSION, Some(WPARAM(is_ending)), None) }
        };

        assert_eq!(end_of(true, end_session(1)), ["finished"]);
        assert!(end_of(true, end_session(0)).is_empty());
    }
}
