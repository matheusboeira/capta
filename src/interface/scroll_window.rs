use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CombineRgn, CreateRectRgn, DC_BRUSH, DeleteObject, EndPaint, FillRect, GetStockObject, HBRUSH,
            InvalidateRect, PAINTSTRUCT, RGN_DIFF, SetDCBrushColor, SetWindowRgn,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_ESCAPE},
            WindowsAndMessaging::{
                DestroyWindow, GW_OWNER, GetWindow, KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, ShowWindow,
                WM_DESTROY, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WNDCLASS_STYLES,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    app_window,
    chrome_painter::{ChromePainter, scroll_ring},
    floating_window::{Surface, create_layered_window, create_window, present, register, shadow_room},
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, point_from},
    window_state::{self, Message},
};
use crate::{
    application::{
        chrome::Label,
        ports::{AreaCamera, DeliveryFailure, Destination, Receipt, SettingsStore, Wheel, WheelHold},
        press::Press,
        scroll_panel::{
            PanelControl, PanelLayout, Pointing, PreviewLook, PreviewPace, ScrollLook, ScrollPanel, ScrollWay,
            picture_spot, preview_place, preview_room, result_place, ring_width,
        },
        scrolling::{Phase, ScrollingCapture, Tick},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        picture::Picture,
        texts::texts,
    },
    infrastructure::{chrome_canvas::CIRCLE, fonts::Fonts, screen_areas, theme::system_theme},
};

pub const PANEL_CLASS: PCWSTR = w!("capta.scroll");

const RING_CLASS: PCWSTR = w!("capta.scroll.ring");
const TIP_CLASS: PCWSTR = w!("capta.scroll.tip");
const PREVIEW_CLASS: PCWSTR = w!("capta.scroll.preview");
const NO_CLASS_STYLE: WNDCLASS_STYLES = WNDCLASS_STYLES(0);
const TICK_TIMER: usize = 1;
const TICK_MS: u32 = 16;
const TIP_TIMER: usize = 2;
const TIP_DELAY_MS: u32 = 500;
const ESCAPE_HOTKEY: i32 = 1;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const DISCARD_QUESTION: Duration = Duration::from_secs(5);
const DOUBLE_PRESS: Duration = Duration::from_millis(500);

pub struct ScrollKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub camera: Rc<dyn AreaCamera>,
    pub wheel: Rc<dyn Wheel>,
    pub hold: Rc<dyn WheelHold>,
    pub pins: Rc<dyn Destination>,
    pub fonts: Rc<Fonts>,
}

pub struct ScrollingCaptures {
    kit: Rc<ScrollKit>,
}

impl ScrollingCaptures {
    pub fn new(kit: ScrollKit) -> ScrollingCaptures {
        ScrollingCaptures { kit: Rc::new(kit) }
    }
}

impl Destination for ScrollingCaptures {
    fn deliver(&self, _picture: &Picture, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        open(Rc::clone(&self.kit), place).map(|_| Receipt::Scrolling).map_err(|_| DeliveryFailure::NotStarted)
    }
}

pub fn register_classes() -> Result<()> {
    register(PANEL_CLASS, Some(panel_proc), NO_CLASS_STYLE)?;

    register(RING_CLASS, Some(ring_proc), NO_CLASS_STYLE)?;

    register(TIP_CLASS, Some(plain_proc), NO_CLASS_STYLE)?;

    register(PREVIEW_CLASS, Some(plain_proc), NO_CLASS_STYLE)
}

struct LiveScroll {
    kit: Rc<ScrollKit>,
    capture: RefCell<ScrollingCapture>,
    press: Press<PanelControl>,
    layout: PanelLayout,
    painter: ChromePainter,
    screen: Rect,
    ring: HWND,
    tip: HWND,
    preview: HWND,
    way: Cell<ScrollWay>,
    discard_asked_at: Cell<Option<Instant>>,
    hovered: Cell<Option<PanelControl>>,
    pressed: Cell<Option<PanelControl>>,
    pace: RefCell<PreviewPace>,
}

fn open(kit: Rc<ScrollKit>, area: Rect) -> Result<()> {
    let panel = create_layered_window(PANEL_CLASS, area)?;
    let scale = Scale::from_dpi(unsafe { GetDpiForWindow(panel) } as i32);
    let edge = area.inflated(ring_width(scale));

    let ring = create_window(RING_CLASS, edge, Some(panel)).inspect_err(|_| {
        let _ = unsafe { DestroyWindow(panel) };
    })?;

    let tip = create_layered_window(TIP_CLASS, area).inspect_err(|_| destroy(&[panel]))?;
    let preview = create_layered_window(PREVIEW_CLASS, area).inspect_err(|_| destroy(&[panel, tip]))?;

    keep_only_the_edge(ring, edge.size(), ring_width(scale));
    let live = live_scroll(kit, area, scale, [ring, tip, preview]);
    live.refresh(panel);
    window_state::attach(panel, live);

    unsafe {
        let _ = RegisterHotKey(Some(panel), ESCAPE_HOTKEY, MOD_NOREPEAT, VK_ESCAPE.0.into());
        let _ = ShowWindow(ring, SW_SHOWNOACTIVATE);
        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
    }

    Ok(())
}

fn live_scroll(kit: Rc<ScrollKit>, area: Rect, scale: Scale, [ring, tip, preview]: [HWND; 3]) -> LiveScroll {
    let capture = ScrollingCapture::new(area, Rc::clone(&kit.camera), Rc::clone(&kit.wheel), Rc::clone(&kit.hold));
    let texts = texts(kit.settings.load().language);

    LiveScroll {
        capture: RefCell::new(capture),
        press: Press::default(),
        layout: PanelLayout { scale, measure: kit.fonts.clone(), texts },
        painter: ChromePainter::new(Rc::clone(&kit.fonts), scale, system_theme()),
        screen: screen_areas::work_area_around(area).unwrap_or(area),
        ring,
        tip,
        preview,
        way: Cell::new(ScrollWay::default()),
        discard_asked_at: Cell::new(None),
        hovered: Cell::new(None),
        pressed: Cell::new(None),
        pace: RefCell::new(PreviewPace::default()),
        kit,
    }
}

fn destroy(windows: &[HWND]) {
    for window in windows {
        let _ = unsafe { DestroyWindow(*window) };
    }
}

pub fn keep_only_the_edge(window: HWND, size: Size, width: i32) {
    unsafe {
        let edge = CreateRectRgn(0, 0, size.width, size.height);
        let hole = CreateRectRgn(width, width, size.width - width, size.height - width);
        CombineRgn(Some(edge), Some(edge), Some(hole), RGN_DIFF);
        let _ = DeleteObject(hole.into());
        SetWindowRgn(window, Some(edge), false);
    }
}

unsafe extern "system" fn panel_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    window_state::dispatch::<LiveScroll>(message, |live| live.handle(message))
}

unsafe extern "system" fn ring_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    if id != WM_PAINT {
        return window_state::default_handling(message);
    }

    paint_ring(window);

    LRESULT(0)
}

unsafe extern "system" fn plain_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    window_state::default_handling(Message { window, id, wparam, lparam })
}

fn paint_ring(ring: HWND) {
    let owner = unsafe { GetWindow(ring, GW_OWNER) }.unwrap_or_default();
    let phase = window_state::state_of::<LiveScroll>(owner).map_or(Phase::Ready, |live| live.capture.borrow().phase());
    let mut paint = PAINTSTRUCT::default();

    unsafe {
        let dc = BeginPaint(ring, &mut paint);
        SetDCBrushColor(dc, scroll_ring(phase));
        FillRect(dc, &paint.rcPaint, HBRUSH(GetStockObject(DC_BRUSH).0));
        let _ = EndPaint(ring, &paint);
    }
}

impl LiveScroll {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let window = message.window;

        match message.id {
            WM_LBUTTONDOWN => self.hold(window, self.on_panel(point_from(message.lparam))),
            WM_LBUTTONUP => self.click(window, self.on_panel(point_from(message.lparam))),
            WM_MOUSEMOVE => self.hover(window, self.on_panel(point_from(message.lparam))),
            WM_MOUSELEAVE => self.leave(window),
            WM_TIMER if message.wparam.0 == TIP_TIMER => self.show_tip(window),
            WM_TIMER => self.tick(window),
            WM_HOTKEY => self.escape(window),
            WM_DESTROY => self.forget(window),
            _ => None,
        }
    }

    fn panel(&self) -> ScrollPanel {
        self.layout.panel(self.look())
    }

    fn look(&self) -> ScrollLook {
        let capture = self.capture.borrow();

        ScrollLook {
            phase: capture.phase(),
            captured: capture.captured(),
            way: self.way.get(),
            is_lost: capture.is_lost(),
            asks_to_discard: self.discard_asked_at.get().is_some(),
            pointing: Pointing { hovered: self.hovered.get(), pressed: self.pressed.get() },
        }
    }

    fn hold(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let control = self.panel().control_at(at);
        self.press.start(control);
        self.pressed.set(control);
        self.hide_tip(window);
        self.refresh(window);

        HANDLED
    }

    fn click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        self.pressed.set(None);

        let Some(control) = self.press.finish(self.panel().control_at(at)) else {
            self.refresh(window);
            return HANDLED;
        };

        match control {
            PanelControl::Start => self.start(window),
            PanelControl::Way(way) => self.go(window, way),
            PanelControl::Stop => self.finish(window),
            PanelControl::Cancel => self.cancel(window),
            PanelControl::Keep => self.take_the_question_back(window),
            PanelControl::Delete => self.delete(window),
            PanelControl::Lock
            | PanelControl::Hide
            | PanelControl::Pause
            | PanelControl::Resume
            | PanelControl::Sound(_)
            | PanelControl::Select(_)
            | PanelControl::Clicks
            | PanelControl::Signs => HANDLED,
        }
    }

    fn hover(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let _ = ask_for_leave_notice(window);
        let control = self.panel().control_at(at);

        if control == self.hovered.get() {
            return HANDLED;
        }

        self.hovered.set(control);
        self.hide_tip(window);

        if control.is_some_and(|control| self.layout.scroll_tip_text(control, self.look()).is_some()) {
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
        let panel = self.panel();
        let (button, text) = (panel.area_of(control)?, self.layout.scroll_tip_text(control, self.look())?);
        let shown = self.panel_area();
        let label = self.layout.tip(text, button.translated(shown.origin()), self.screen);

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

    fn hide_tip(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };
        let _ = unsafe { ShowWindow(self.tip, SW_HIDE) };
    }

    fn go(&self, window: HWND, way: ScrollWay) -> Option<LRESULT> {
        self.way.set(way);
        self.refresh(window);

        HANDLED
    }

    fn start(&self, window: HWND) -> Option<LRESULT> {
        self.hovered.set(None);
        self.hide_tip(window);
        let way = self.way.get();

        if !self.capture.borrow_mut().start(way.direction(), way.mode()) {
            return self.fail(window);
        }

        unsafe { SetTimer(Some(window), TICK_TIMER, TICK_MS, None) };
        self.refresh(window);

        HANDLED
    }

    fn tick(&self, window: HWND) -> Option<LRESULT> {
        let before = self.look();

        if self.discard_asked_at.get().is_some_and(|asked_at| asked_at.elapsed() >= DISCARD_QUESTION) {
            self.discard_asked_at.set(None);
        }

        if self.capture.borrow_mut().tick() == Tick::Finish {
            return self.finish(window);
        }

        if self.look() != before {
            self.refresh(window);
        } else {
            self.refresh_preview();
        }

        HANDLED
    }

    fn escape(&self, window: HWND) -> Option<LRESULT> {
        if self.discard_asked_at.get().is_some() {
            return self.take_the_question_back(window);
        }

        self.cancel(window)
    }

    fn cancel(&self, window: HWND) -> Option<LRESULT> {
        if !self.capture.borrow().has_more_than_the_area() {
            return close(window);
        }

        self.discard_asked_at.set(Some(Instant::now()));
        self.hide_tip(window);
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

        close(window)
    }

    fn finish(&self, window: HWND) -> Option<LRESULT> {
        let image = self.capture.borrow_mut().finish();
        let area = self.capture.borrow().area();
        let (kit, screen) = (Rc::clone(&self.kit), self.screen);
        close(window);

        if let Some(image) = image {
            let place = result_place(Size { width: image.width, height: image.height }, area, screen);
            show_result(&kit, &Picture::from(image), place);
        }

        HANDLED
    }

    fn fail(&self, window: HWND) -> Option<LRESULT> {
        app_window::announce(self.kit.app_window, &Err(DeliveryFailure::NotStarted), self.layout.texts);

        close(window)
    }

    fn forget(&self, window: HWND) -> Option<LRESULT> {
        unsafe {
            let _ = UnregisterHotKey(Some(window), ESCAPE_HOTKEY);
            let _ = DestroyWindow(self.tip);
            let _ = DestroyWindow(self.preview);
        }

        None
    }

    fn on_panel(&self, at: Point) -> Point {
        at.translated(shadow_room(self.layout.scale).opposite())
    }

    fn panel_area(&self) -> Rect {
        self.layout.scroll_place(self.look(), self.capture.borrow().area(), self.screen)
    }

    fn refresh(&self, window: HWND) {
        let panel = self.panel();

        let surface = Surface {
            area: self.panel_area(),
            radius: CIRCLE,
            shadow: self.painter.floating_shadow(),
            scale: self.layout.scale,
        };

        let _ = present(window, surface, |scene| self.painter.paint_scroll_panel(scene, &panel));
        let _ = unsafe { InvalidateRect(Some(self.ring), None, false) };
        self.refresh_preview();
    }

    fn refresh_preview(&self) {
        let capture = self.capture.borrow();
        let scale = self.layout.scale;
        let place = preview_place(capture.area(), self.screen, scale).filter(|_| capture.phase() != Phase::Ready);

        let Some(place) = place else {
            self.pace.borrow_mut().forget();
            let _ = unsafe { ShowWindow(self.preview, SW_HIDE) };
            return;
        };

        let look = PreviewLook {
            height: capture.captured().height,
            newest: capture.newest_top(),
        };

        if !self.pace.borrow_mut().asks_to_draw(look, Instant::now()) {
            return;
        }

        let Some(preview) = capture.preview(preview_room(place.size(), scale)) else {
            return;
        };

        let surface = Surface {
            area: place,
            radius: self.painter.preview_radius(),
            shadow: self.painter.floating_shadow(),
            scale,
        };

        let picture = Size { width: preview.picture.width, height: preview.picture.height };
        let spot = picture_spot(place.size(), picture, scale);
        let painted = present(self.preview, surface, |scene| self.painter.paint_scroll_preview(scene, &preview, spot));
        let _ = painted.map(|_| unsafe { ShowWindow(self.preview, SW_SHOWNOACTIVATE) });
    }
}

fn show_result(kit: &ScrollKit, picture: &Picture, place: Rect) {
    let delivery = kit.pins.deliver(picture, place);

    if delivery.is_err() {
        app_window::announce(kit.app_window, &delivery, texts(kit.settings.load().language));
    }
}

fn close(window: HWND) -> Option<LRESULT> {
    window_state::close(window);

    HANDLED
}
