use std::{cell::RefCell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CombineRgn, CreateRectRgn, DC_BRUSH, DeleteObject, EndPaint, FillRect, GetStockObject,
            HBRUSH, InvalidateRect, PAINTSTRUCT, RGN_DIFF, SRCCOPY, SetDCBrushColor, SetWindowRgn,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_ESCAPE},
            WindowsAndMessaging::{
                CS_DROPSHADOW, CreateWindowExW, DestroyWindow, GW_OWNER, GetWindow, IDC_ARROW, LoadCursorW,
                RegisterClassExW, SET_WINDOW_POS_FLAGS, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetTimer,
                SetWindowDisplayAffinity, SetWindowPos, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE,
                WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_PAINT, WM_TIMER, WNDCLASS_STYLES, WNDCLASSEXW, WNDPROC,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    app_window,
    chrome_painter::{ChromePainter, scroll_ring},
    messages::point_from,
    pin_window::round_corners,
    window_state::{self, Message},
};
use crate::{
    application::{
        ports::{AreaCamera, DeliveryFailure, Destination, Receipt, SettingsStore, Wheel},
        scroll_panel::{PanelControl, PanelLayout, ScrollPanel, panel_place, result_place, ring_width},
        scrolling::{Phase, ScrollingCapture, Tick},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        texts::texts,
    },
    infrastructure::{fonts::Fonts, frame::Frame, screen_areas, theme::Theme},
};

const PANEL_CLASS: PCWSTR = w!("capta.scroll");
const RING_CLASS: PCWSTR = w!("capta.scroll.ring");
const FLOATING: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0);
const PLACE_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOACTIVATE.0);
const NO_CLASS_STYLE: WNDCLASS_STYLES = WNDCLASS_STYLES(0);
const TICK_TIMER: usize = 1;
const TICK_MS: u32 = 16;
const ESCAPE_HOTKEY: i32 = 1;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));

pub struct ScrollKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub camera: Rc<dyn AreaCamera>,
    pub wheel: Rc<dyn Wheel>,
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
    fn deliver(&self, _image: &Image, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        open(Rc::clone(&self.kit), place).map(|_| Receipt::Scrolling).map_err(|_| DeliveryFailure::NotStarted)
    }
}

pub fn register_classes() -> Result<()> {
    register(PANEL_CLASS, Some(panel_proc), CS_DROPSHADOW)?;

    register(RING_CLASS, Some(ring_proc), NO_CLASS_STYLE)
}

fn register(name: PCWSTR, procedure: WNDPROC, style: WNDCLASS_STYLES) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style,
        lpfnWndProc: procedure,
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: name,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

struct LiveScroll {
    kit: Rc<ScrollKit>,
    capture: RefCell<ScrollingCapture>,
    layout: PanelLayout,
    painter: ChromePainter,
    screen: Rect,
    ring: HWND,
}

fn open(kit: Rc<ScrollKit>, area: Rect) -> Result<()> {
    let panel = create_window(PANEL_CLASS, area, None)?;
    let scale = Scale::from_dpi(unsafe { GetDpiForWindow(panel) } as i32);
    let edge = area.inflated(ring_width(scale));

    let ring = create_window(RING_CLASS, edge, Some(panel)).inspect_err(|_| {
        let _ = unsafe { DestroyWindow(panel) };
    })?;

    keep_only_the_edge(ring, edge.size(), ring_width(scale));
    let live = live_scroll(kit, area, scale, ring);
    live.refresh(panel);
    window_state::attach(panel, live);
    round_corners(panel);

    unsafe {
        let _ = RegisterHotKey(Some(panel), ESCAPE_HOTKEY, MOD_NOREPEAT, VK_ESCAPE.0.into());
        let _ = ShowWindow(ring, SW_SHOWNOACTIVATE);
        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
    }

    Ok(())
}

fn live_scroll(kit: Rc<ScrollKit>, area: Rect, scale: Scale, ring: HWND) -> LiveScroll {
    let capture = ScrollingCapture::new(area, Rc::clone(&kit.camera), Rc::clone(&kit.wheel));
    let texts = texts(kit.settings.load().language);

    LiveScroll {
        capture: RefCell::new(capture),
        layout: PanelLayout { scale, measure: kit.fonts.clone(), texts },
        painter: ChromePainter::new(Rc::clone(&kit.fonts), scale, Theme::Dark),
        screen: screen_areas::work_area_around(area).unwrap_or(area),
        ring,
        kit,
    }
}

fn create_window(class: PCWSTR, area: Rect, owner: Option<HWND>) -> Result<HWND> {
    let window = unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            FLOATING,
            class,
            w!(""),
            WS_POPUP,
            area.left,
            area.top,
            area.width(),
            area.height(),
            owner,
            None,
            Some(instance.into()),
            None,
        )?
    };

    let _ = unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) };

    Ok(window)
}

fn keep_only_the_edge(window: HWND, size: Size, width: i32) {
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
            WM_PAINT => self.paint(window),
            WM_LBUTTONUP => self.press(window, point_from(message.lparam)),
            WM_TIMER => self.tick(window),
            WM_HOTKEY => self.escape(window),
            WM_DESTROY => forget_escape(window),
            _ => None,
        }
    }

    fn panel(&self) -> ScrollPanel {
        let capture = self.capture.borrow();

        self.layout.panel(capture.phase(), capture.captured())
    }

    fn look(&self) -> (Phase, Size) {
        let capture = self.capture.borrow();

        (capture.phase(), capture.captured())
    }

    fn press(&self, window: HWND, at: Point) -> Option<LRESULT> {
        match self.panel().control_at(at)? {
            PanelControl::Start => self.start(window),
            PanelControl::Stop => self.finish(window),
            PanelControl::Cancel => close(window),
        }
    }

    fn start(&self, window: HWND) -> Option<LRESULT> {
        if !self.capture.borrow_mut().start() {
            return self.fail(window);
        }

        unsafe { SetTimer(Some(window), TICK_TIMER, TICK_MS, None) };
        self.refresh(window);

        HANDLED
    }

    fn tick(&self, window: HWND) -> Option<LRESULT> {
        let before = self.look();

        if self.capture.borrow_mut().tick() == Tick::Finish {
            return self.finish(window);
        }

        if self.look() != before {
            self.refresh(window);
        }

        HANDLED
    }

    fn escape(&self, window: HWND) -> Option<LRESULT> {
        if self.capture.borrow().phase() == Phase::Ready {
            return close(window);
        }

        self.finish(window)
    }

    fn finish(&self, window: HWND) -> Option<LRESULT> {
        let image = self.capture.borrow_mut().finish();
        let area = self.capture.borrow().area();
        let (kit, screen) = (Rc::clone(&self.kit), self.screen);
        close(window);

        if let Some(image) = image {
            let place = result_place(Size { width: image.width, height: image.height }, area, screen);
            show_result(&kit, &image, place);
        }

        HANDLED
    }

    fn fail(&self, window: HWND) -> Option<LRESULT> {
        app_window::announce(self.kit.app_window, &Err(DeliveryFailure::NotStarted), self.layout.texts);

        close(window)
    }

    fn refresh(&self, window: HWND) {
        let area = self.capture.borrow().area();
        let place = panel_place(self.panel().size, area, self.screen, self.layout.scale);

        unsafe {
            let _ = SetWindowPos(window, None, place.left, place.top, place.width(), place.height(), PLACE_ONLY);
            let _ = InvalidateRect(Some(window), None, false);
            let _ = InvalidateRect(Some(self.ring), None, false);
        }
    }

    fn paint(&self, window: HWND) -> Option<LRESULT> {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let panel = self.panel();

        if let Ok(mut scene) = Frame::blank(panel.size) {
            self.painter.paint_scroll_panel(&mut scene, &panel);
            let _ = unsafe { BitBlt(dc, 0, 0, panel.size.width, panel.size.height, Some(scene.dc()), 0, 0, SRCCOPY) };
        }

        let _ = unsafe { EndPaint(window, &paint) };

        HANDLED
    }
}

fn show_result(kit: &ScrollKit, image: &Image, place: Rect) {
    let delivery = kit.pins.deliver(image, place);

    if delivery.is_err() {
        app_window::announce(kit.app_window, &delivery, texts(kit.settings.load().language));
    }
}

fn forget_escape(window: HWND) -> Option<LRESULT> {
    let _ = unsafe { UnregisterHotKey(Some(window), ESCAPE_HOTKEY) };

    None
}

fn close(window: HWND) -> Option<LRESULT> {
    let _ = unsafe { DestroyWindow(window) };

    HANDLED
}
