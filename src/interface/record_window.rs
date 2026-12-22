use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, DC_BRUSH, EndPaint, FillRect, GetStockObject, HBRUSH, InvalidateRect, PAINTSTRUCT,
            SetDCBrushColor, UpdateWindow,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_ESCAPE,
            },
            WindowsAndMessaging::{
                DestroyWindow, FindWindowW, GW_OWNER, GetCursorPos, GetWindow, KillTimer, PostMessageW, SW_HIDE,
                SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetTimer, SetWindowPos,
                ShowWindow, WM_APP, WM_CAPTURECHANGED, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASS_STYLES,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    RECORD_HOTKEY, app_window,
    chrome_painter::{ChromePainter, record_ring},
    floating_window::{Surface, create_layered_window, create_window, present, present_faded, register, shadow_room},
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, point_from, show_cursor},
    scroll_window::keep_only_the_edge,
    video_card::{self, Recorded},
    video_editor_window::VideoKit,
    window_state::{self, Message},
};
use crate::{
    application::{
        chrome::Label,
        ports::{AreaCamera, DeliveryFailure, Destination, Readiness, Receipt, SettingsStore, VideoRecorder},
        press::Press,
        recording::{RecordPhase, ScreenRecording, count_left},
        scroll_panel::{PanelControl, PanelLayout, Pointing, RecordingLook, ScrollPanel, panel_place, ring_width},
        scrolling::Tick,
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        input::Cursor,
        picture::Picture,
        selection::{Drag, handle_at},
        sound::Sound,
        texts::texts,
    },
    infrastructure::{
        chrome_canvas::CIRCLE, clipboard, fonts::Fonts, keys, process, screen_areas, theme::system_theme,
        window_frame::wait_for_the_next_frame,
    },
};

pub const PANEL_CLASS: PCWSTR = w!("capta.record");

const RING_CLASS: PCWSTR = w!("capta.record.ring");
const TIP_CLASS: PCWSTR = w!("capta.record.tip");
const NO_CLASS_STYLE: WNDCLASS_STYLES = WNDCLASS_STYLES(0);
const TICK_TIMER: usize = 1;
const TICK_MS: u32 = 15;
const TIP_TIMER: usize = 2;
const TIP_DELAY_MS: u32 = 500;
const BLINK: Duration = Duration::from_millis(500);
const START_OR_STOP: u32 = WM_APP + 1;
const SAVE_AND_CLOSE: u32 = WM_APP + 2;
const ESCAPE_HOTKEY: i32 = 1;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const GRIP_WIDTH: i32 = 6;
const CURSOR_SET: Option<LRESULT> = Some(LRESULT(1));
const NEAR_THE_PANEL: i32 = 40;
const FADE_AFTER: Duration = Duration::from_secs(3);
const OPAQUE: u8 = 0xFF;
const FADED: u8 = 0x5A;

pub struct RecordKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub camera: Rc<dyn AreaCamera>,
    pub recorder: Rc<dyn VideoRecorder>,
    pub video: Rc<VideoKit>,
    pub fonts: Rc<Fonts>,
}

pub struct ScreenRecordings {
    kit: Rc<RecordKit>,
}

impl ScreenRecordings {
    pub fn new(kit: RecordKit) -> ScreenRecordings {
        ScreenRecordings { kit: Rc::new(kit) }
    }
}

impl Destination for ScreenRecordings {
    fn deliver(&self, _picture: &Picture, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        open(Rc::clone(&self.kit), place).map(|_| Receipt::Recording).map_err(|_| DeliveryFailure::NotRecorded)
    }
}

pub fn register_classes() -> Result<()> {
    register(PANEL_CLASS, Some(panel_proc), NO_CLASS_STYLE)?;

    register(RING_CLASS, Some(ring_proc), NO_CLASS_STYLE)?;

    register(TIP_CLASS, Some(tip_proc), NO_CLASS_STYLE)
}

pub fn start_or_stop() -> bool {
    let open = unsafe { FindWindowW(PANEL_CLASS, PCWSTR::null()) };

    open.is_ok_and(|panel| unsafe { PostMessageW(Some(panel), START_OR_STOP, WPARAM(0), LPARAM(0)) }.is_ok())
}

pub fn save_before_quitting() {
    let panels = screen_areas::thread_windows().into_iter().filter(|window| is_a_panel(*window));

    for panel in panels {
        unsafe { SendMessageW(panel, SAVE_AND_CLOSE, None, None) };
    }
}

fn is_a_panel(window: HWND) -> bool {
    screen_areas::class_of(window) == unsafe { PANEL_CLASS.to_string() }.unwrap_or_default()
}

struct LiveRecording {
    kit: Rc<RecordKit>,
    recording: RefCell<ScreenRecording>,
    press: Press<PanelControl>,
    layout: PanelLayout,
    painter: ChromePainter,
    screen: Cell<Rect>,
    bounds: Rect,
    ring: HWND,
    tip: HWND,
    asked_at: Cell<Option<Instant>>,
    shown_count: Cell<u64>,
    sounds: Cell<[bool; 2]>,
    started: Cell<Option<Instant>>,
    paused_at: Cell<Option<Instant>>,
    paused_for: Cell<Duration>,
    shown_beat: Cell<u128>,
    hovered: Cell<Option<PanelControl>>,
    pressed: Cell<Option<PanelControl>>,
    has_panel_moved: Cell<bool>,
    drawn: Cell<Option<(RecordingLook, u8)>>,
    ring_shape: Cell<Option<(Size, i32)>>,
    dragging: Cell<Option<Drag>>,
    panel_grab: Cell<Option<Point>>,
    panel_spot: Cell<Option<Point>>,
    shown_panel: Cell<Rect>,
    is_hidden: Cell<bool>,
    is_faded: Cell<bool>,
    last_near: Cell<Instant>,
}

fn open(kit: Rc<RecordKit>, place: Rect) -> Result<()> {
    let recording = ScreenRecording::new(place, Rc::clone(&kit.camera), Rc::clone(&kit.recorder));
    let area = recording.area();
    let panel = create_layered_window(PANEL_CLASS, area)?;
    let scale = Scale::from_dpi(unsafe { GetDpiForWindow(panel) } as i32);

    let ring = create_window(RING_CLASS, area, Some(panel)).inspect_err(|_| {
        let _ = unsafe { DestroyWindow(panel) };
    })?;

    let tip = create_layered_window(TIP_CLASS, area).inspect_err(|_| {
        let _ = unsafe { DestroyWindow(panel) };
    })?;

    let live = live_recording(kit, recording, scale, [ring, tip]);
    live.place_ring();
    live.refresh(panel);
    window_state::attach(panel, live);

    unsafe {
        let _ = RegisterHotKey(Some(panel), ESCAPE_HOTKEY, MOD_NOREPEAT, VK_ESCAPE.0.into());
        let _ = ShowWindow(ring, SW_SHOWNOACTIVATE);
        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
    }

    Ok(())
}

fn live_recording(
    kit: Rc<RecordKit>,
    recording: ScreenRecording,
    scale: Scale,
    [ring, tip]: [HWND; 2],
) -> LiveRecording {
    let settings = kit.settings.load();
    let texts = texts(settings.language);
    let area = recording.area();

    LiveRecording {
        recording: RefCell::new(recording),
        press: Press::default(),
        layout: PanelLayout { scale, measure: kit.fonts.clone(), texts },
        painter: ChromePainter::new(Rc::clone(&kit.fonts), scale, system_theme()),
        screen: Cell::new(screen_areas::work_area_around(area).unwrap_or(area)),
        bounds: screen_areas::monitors().into_iter().reduce(Rect::union).unwrap_or(area),
        ring,
        tip,
        asked_at: Cell::new(None),
        shown_count: Cell::new(0),
        sounds: Cell::new(settings.sounds()),
        started: Cell::new(None),
        paused_at: Cell::new(None),
        paused_for: Cell::new(Duration::ZERO),
        shown_beat: Cell::new(0),
        hovered: Cell::new(None),
        pressed: Cell::new(None),
        has_panel_moved: Cell::new(false),
        drawn: Cell::new(None),
        ring_shape: Cell::new(None),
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

    if id == WM_PAINT {
        paint_ring(window);
        return LRESULT(0);
    }

    let owner = unsafe { GetWindow(window, GW_OWNER) }.unwrap_or_default();
    let handled = window_state::state_of::<LiveRecording>(owner).and_then(|live| live.handle_ring(message, owner));

    handled.unwrap_or_else(|| window_state::default_handling(message))
}

unsafe extern "system" fn tip_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    window_state::default_handling(Message { window, id, wparam, lparam })
}

fn paint_ring(ring: HWND) {
    let owner = unsafe { GetWindow(ring, GW_OWNER) }.unwrap_or_default();
    let phase = window_state::state_of::<LiveRecording>(owner)
        .map_or(RecordPhase::Ready, |live| live.recording.borrow().phase());
    let mut paint = PAINTSTRUCT::default();

    unsafe {
        let dc = BeginPaint(ring, &mut paint);
        SetDCBrushColor(dc, record_ring(phase));
        FillRect(dc, &paint.rcPaint, HBRUSH(GetStockObject(DC_BRUSH).0));
        let _ = EndPaint(ring, &paint);
    }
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
            WM_TIMER => self.tick(window),
            WM_HOTKEY => self.escape(window),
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
            count_left: self.shown_count.get(),
            sounds: self.sounds.get(),
            is_locked: recording.is_locked(),
            is_hidden: self.is_hidden.get(),
            is_paused: self.is_paused(),
            is_dot_dim: is_blinking && beat_of(elapsed) % 2 == 1,
            pointing: Pointing { hovered: self.hovered.get(), pressed: self.pressed.get() },
        }
    }

    fn panel(&self) -> ScrollPanel {
        self.layout.recording_panel(self.look())
    }

    fn hold(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let control = self.panel().control_at(at);
        self.press.start(control);
        self.pressed.set(control);
        self.hide_tip(window);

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
        let button = self.panel().area_of(control)?;
        let text = self.layout.tip_text(control, self.look()).map_or_else(|| self.hotkey(), String::from);
        let label = self.layout.tip(&text, button.translated(self.shown_panel.get().origin()), self.screen.get());

        let surface = Surface {
            area: label.area,
            radius: self.painter.tip_radius(),
            shadow: self.painter.floating_shadow(),
            scale: self.layout.scale,
        };

        let at_origin = Rect::sized(Point::default(), label.area.size());
        let painted =
            present(self.tip, surface, |scene| self.painter.paint_tip(scene, &Label { area: at_origin, ..label }));
        let _ = painted.map(|_| unsafe { ShowWindow(self.tip, SW_SHOWNOACTIVATE) });

        HANDLED
    }

    fn hotkey(&self) -> String {
        keys::compact_label(self.kit.settings.load().hotkeys[RECORD_HOTKEY])
    }

    fn hide_tip(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };
        let _ = unsafe { ShowWindow(self.tip, SW_HIDE) };
    }

    fn show_panel_cursor(&self) -> Option<LRESULT> {
        let at = cursor().translated(self.shown_panel.get().origin().opposite());
        let is_pointing = self.is_hidden.get() || self.panel().control_at(at).is_some();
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
        let width = self.edge_width();
        let edge = self.recording.borrow().area().inflated(width);

        if self.ring_shape.replace(Some((edge.size(), width))) == Some((edge.size(), width)) {
            move_window(self.ring, edge.origin());
            return;
        }

        let flags = SWP_NOZORDER | SWP_NOACTIVATE;

        unsafe {
            let _ = SetWindowPos(self.ring, None, edge.left, edge.top, edge.width(), edge.height(), flags);
        }

        keep_only_the_edge(self.ring, edge.size(), width);

        unsafe {
            let _ = InvalidateRect(Some(self.ring), None, false);
            let _ = UpdateWindow(self.ring);
        }
    }

    fn toggle_lock(&self, window: HWND) -> Option<LRESULT> {
        self.recording.borrow_mut().toggle_lock();
        self.place_ring();
        self.refresh(window);

        HANDLED
    }

    fn toggle_sound(&self, window: HWND, sound: Sound) -> Option<LRESULT> {
        let mut settings = self.kit.settings.load();
        let mut sounds = self.sounds.get();
        sounds[sound as usize] = !sounds[sound as usize];
        [settings.hears_computer, settings.hears_microphone] = sounds;
        let _ = self.kit.settings.save(&settings);
        self.sounds.set(sounds);
        self.refresh(window);

        HANDLED
    }

    fn show_or_hide(&self, window: HWND, is_hidden: bool) -> Option<LRESULT> {
        self.is_hidden.set(is_hidden);
        self.hovered.set(None);
        self.hide_tip(window);
        self.refresh(window);

        HANDLED
    }

    fn click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        match self.press.finish(self.panel().control_at(at))? {
            PanelControl::Start => self.start(window),
            PanelControl::Stop => self.finish(window),
            PanelControl::Cancel => self.discard(window),
            PanelControl::Lock => self.toggle_lock(window),
            PanelControl::Hide => self.show_or_hide(window, true),
            PanelControl::Pause => self.pause(window),
            PanelControl::Resume => self.resume(window),
            PanelControl::Sound(sound) => self.toggle_sound(window, sound),
            PanelControl::Manual | PanelControl::Down | PanelControl::Up => HANDLED,
        }
    }

    fn start(&self, window: HWND) -> Option<LRESULT> {
        if !self.recording.borrow_mut().start(self.sounds.get()) {
            return self.fail(window);
        }

        self.asked_at.set(Some(Instant::now()));
        self.shown_count.set(self.count_left());
        self.hovered.set(None);
        self.hide_tip(window);
        self.place_ring();
        unsafe { SetTimer(Some(window), TICK_TIMER, TICK_MS, None) };
        self.refresh(window);

        HANDLED
    }

    fn count_left(&self) -> u64 {
        count_left(self.asked_at.get().map(|asked_at| asked_at.elapsed()).unwrap_or_default())
    }

    fn count_down(&self, window: HWND) -> Option<LRESULT> {
        let left = self.count_left();

        if self.shown_count.replace(left) != left {
            self.refresh(window);
        }

        if left > 0 {
            return HANDLED;
        }

        self.settle(window)
    }

    fn settle(&self, window: HWND) -> Option<LRESULT> {
        let readiness = self.recording.borrow_mut().settle();

        match readiness {
            Readiness::Opening => HANDLED,
            Readiness::Ready => self.roll(window),
            Readiness::Failed => self.fail(window),
        }
    }

    fn roll(&self, window: HWND) -> Option<LRESULT> {
        self.started.set(Some(Instant::now()));
        self.last_near.set(Instant::now());
        self.give_escape_back(window);
        let _ = unsafe { PostMessageW(Some(self.kit.app_window), app_window::RECORDING_STARTED, WPARAM(0), LPARAM(0)) };
        self.warn_of_the_missing_microphone();
        self.refresh(window);

        HANDLED
    }

    fn warn_of_the_missing_microphone(&self) {
        if self.recording.borrow().misses_microphone() {
            app_window::announce(self.kit.app_window, &Err(DeliveryFailure::NoMicrophone), self.layout.texts);
        }
    }

    fn tick(&self, window: HWND) -> Option<LRESULT> {
        if self.recording.borrow().phase() == RecordPhase::Starting {
            return self.count_down(window);
        }

        let elapsed = self.elapsed();

        if self.shoot() == Tick::Finish {
            return self.finish(window);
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
        let phase = self.recording.borrow().phase();

        match phase {
            RecordPhase::Ready => close(window),
            RecordPhase::Starting => self.discard(window),
            RecordPhase::Recording => HANDLED,
        }
    }

    fn start_or_stop(&self, window: HWND) -> Option<LRESULT> {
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
        let (video, first_frame, area) = {
            let mut recording = self.recording.borrow_mut();
            let video = recording.finish();

            (video, recording.first_frame(), recording.area())
        };
        let (kit, texts) = (Rc::clone(&self.kit), self.layout.texts);
        close(window);
        process::release_free_heap_memory();

        let Some(path) = video else {
            app_window::announce(kit.app_window, &Err(DeliveryFailure::NotRecorded), texts);
            return HANDLED;
        };

        let _ = clipboard::copy_file(kit.app_window, &path);
        let receipt = Receipt::Recorded(path.clone());
        let recorded = Recorded { path, area, length, first_frame };

        match video_card::show(&kit, recorded, texts) {
            true => app_window::remember(kit.app_window, &receipt),
            false => app_window::announce(kit.app_window, &Ok(receipt), texts),
        }

        HANDLED
    }

    fn save_and_close(&self, window: HWND) -> Option<LRESULT> {
        if self.recording.borrow().phase() != RecordPhase::Recording {
            return self.discard(window);
        }

        self.recording.borrow_mut().finish();

        close(window)
    }

    fn discard(&self, window: HWND) -> Option<LRESULT> {
        self.recording.borrow_mut().discard();
        close(window);
        process::release_free_heap_memory();

        HANDLED
    }

    fn fail(&self, window: HWND) -> Option<LRESULT> {
        self.recording.borrow_mut().discard();
        app_window::announce(self.kit.app_window, &Err(DeliveryFailure::NotRecorded), self.layout.texts);

        close(window)
    }

    fn forget(&self, window: HWND) -> Option<LRESULT> {
        self.give_escape_back(window);

        unsafe {
            let _ = DestroyWindow(self.tip);
            let _ = PostMessageW(Some(self.kit.app_window), app_window::RECORDING_ENDED, WPARAM(0), LPARAM(0));
        }

        None
    }

    fn on_panel(&self, at: Point) -> Point {
        at.translated(shadow_room(self.layout.scale).opposite())
    }

    fn refresh(&self, window: HWND) {
        let look = self.look();
        let (area, panel) = (self.recording.borrow().area(), self.layout.recording_panel(look));
        let placed = panel_place(panel.size, area, self.screen.get(), self.layout.scale);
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

        let _ = present_faded(window, surface, opacity, |scene| self.painter.paint_scroll_panel(scene, &panel));
        let _ = unsafe { InvalidateRect(Some(self.ring), None, false) };
    }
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

fn beat_of(elapsed: Duration) -> u128 {
    elapsed.as_millis() / BLINK.as_millis()
}

fn close(window: HWND) -> Option<LRESULT> {
    window_state::close(window);

    HANDLED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::video_file::VideoFiles;
    use crate::{
        application::{
            ports::SettingsNotSaved,
            recording::tests::{CountingCamera, Reel},
        },
        domain::settings::Settings,
        infrastructure::fonts::CHROME_FACE,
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

    fn video_kit() -> Rc<VideoKit> {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        Rc::new(VideoKit {
            app_window: HWND::default(),
            settings: Rc::new(Defaults),
            studio: Rc::new(VideoFiles::new(Rc::new(Defaults))),
            plain: fonts.clone(),
            strong: fonts.clone(),
            drawn: fonts,
        })
    }

    fn end_of(is_rolling: bool, end: impl Fn(HWND)) -> Vec<&'static str> {
        let _ = register_classes();
        let reel = Rc::new(Reel::default());

        let kit = Rc::new(RecordKit {
            app_window: HWND::default(),
            settings: Rc::new(Defaults),
            camera: Rc::new(CountingCamera::default()),
            recorder: Rc::new(Rc::clone(&reel)),
            video: video_kit(),
            fonts: Rc::new(Fonts::new(CHROME_FACE).unwrap()),
        });

        let mut recording = ScreenRecording::new(AREA, Rc::clone(&kit.camera), Rc::clone(&kit.recorder));
        recording.start([false; 2]);

        if is_rolling {
            recording.settle();
        }

        let panel = create_layered_window(PANEL_CLASS, AREA).unwrap();
        window_state::attach(panel, live_recording(kit, recording, Scale::from_dpi(96), [HWND::default(); 2]));
        end(panel);
        let ended = reel.ended.borrow().clone();
        unsafe { DestroyWindow(panel) }.unwrap();

        ended
    }

    #[test]
    fn quitting_capta_saves_what_was_being_recorded() {
        assert_eq!(end_of(true, |_| save_before_quitting()), ["finished"]);
    }

    #[test]
    fn quitting_during_the_count_leaves_no_video() {
        assert_eq!(end_of(false, |_| save_before_quitting()), ["discarded"]);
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
