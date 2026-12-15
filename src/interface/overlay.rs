use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{BeginPaint, BitBlt, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, SRCCOPY, UpdateWindow},
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                CS_DBLCLKS, CreateWindowExW, DestroyWindow, FindWindowW, GW_OWNER, GetWindow, IDC_CROSS, KillTimer,
                LoadCursorW, PostMessageW, RegisterClassExW, SW_SHOW, SetCursor, SetForegroundWindow, SetTimer,
                ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR,
                WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    CaptureKit, app_window,
    chrome_painter::ChromePainter,
    messages::{
        client_origin, cursor_position, cursor_resource, held_modifiers, is_modifier_key, key_from, low_word,
        point_from, pointer_modifiers, wheel_delta, whole_notches,
    },
    window_state::{self, Message},
};
use crate::{
    application::{
        chrome::{Chrome, ChromeText, Loupe},
        ports::{DeliveryFailure, Destination, Receipt},
        session::{CaptureSession, Ending, Reaction},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        input::Modifiers,
        shapes::Shape,
        texts::Texts,
    },
    infrastructure::{
        cursor,
        frame::{Frame, dim},
        gdi::{from_win_rect, update_areas, win_rect},
        process,
        renderer::FrameCanvas,
        screen_areas, theme,
    },
};

const CLASS_NAME: PCWSTR = w!("capta.overlay");
const CURSOR_WAS_SET: LRESULT = LRESULT(1);
const TIP_TIMER: usize = 1;
const TIP_DELAY_MS: u32 = 500;
const ELEMENT_TIMER: usize = 2;
const ELEMENT_POLL_MS: u32 = 10;

fn start_polling_element(window: HWND) {
    unsafe { SetTimer(Some(window), ELEMENT_TIMER, ELEMENT_POLL_MS, None) };
}

fn stop_polling_element(window: HWND) {
    let _ = unsafe { KillTimer(Some(window), ELEMENT_TIMER) };
}

pub fn register_class() -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(overlay_proc),
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_CROSS)? },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>, preset: Option<Rect>) -> Result<()> {
    if unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) }.is_ok() {
        return Ok(());
    }

    let (mut screen, origin) = Frame::capture_screen()?;

    if kit.settings.load().captures_cursor {
        cursor::draw_pointer(&mut screen, origin);
    }

    let window = create_window(origin, screen.size())?;
    let overlay = Overlay::new(app_window, kit, screen, Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32));
    overlay.start_on(preset, Point { x: -origin.x, y: -origin.y });
    overlay.change(window, |session| session.move_to(cursor_position(window), held_modifiers()));
    window_state::attach(window, overlay);

    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = UpdateWindow(window);
        let _ = SetForegroundWindow(window);
    }

    Ok(())
}

fn create_window(origin: Point, size: Size) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS_NAME,
            w!(""),
            WS_POPUP,
            origin.x,
            origin.y,
            size.width,
            size.height,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

enum Outcome {
    Handled,
    Value(LRESULT),
    Default,
    Finish(Ending),
}

struct Overlay {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    screen: Frame,
    painter: ChromePainter,
    session: RefCell<CaptureSession>,
    wheel_rest: Cell<i32>,
    is_polling_element: Cell<bool>,
}

struct Handover {
    app_window: HWND,
    texts: &'static Texts,
    destination: Rc<dyn Destination>,
    image: Result<Image>,
    place: Rect,
}

unsafe extern "system" fn overlay_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };
    window_state::release_on_destroy::<Overlay>(message);

    let Some(overlay) = window_state::state_of::<Overlay>(window) else {
        return window_state::default_handling(message);
    };

    match overlay.handle(window, id, wparam, lparam) {
        Outcome::Handled => LRESULT(0),
        Outcome::Value(value) => value,
        Outcome::Default => window_state::default_handling(message),
        Outcome::Finish(ending) => finish(window, ending),
    }
}

fn finish(window: HWND, ending: Ending) -> LRESULT {
    end_capture(window, ending);
    process::release_free_heap_memory();

    LRESULT(0)
}

fn end_capture(window: HWND, ending: Ending) {
    let overlay = window_state::state_of::<Overlay>(window);
    overlay.iter().for_each(|overlay| overlay.kit.last_choices.remember_choices(overlay.session.borrow().choices()));

    let Some(handover) = overlay.and_then(|overlay| overlay.hand_over(window, ending)) else {
        close(window);
        return;
    };

    if handover.destination.asks_first() {
        deliver_before_closing(window, &handover);
        return;
    }

    close(window);
    handover.announce(handover.deliver());
}

fn deliver_before_closing(window: HWND, handover: &Handover) {
    let delivery = handover.deliver();
    let keeps_the_capture =
        matches!(delivery, Some(Err(DeliveryFailure::Cancelled | DeliveryFailure::NotSavedWhereAsked)));

    if !keeps_the_capture {
        close(window);
    }

    handover.announce(delivery);
}

fn close(window: HWND) {
    let _ = unsafe { DestroyWindow(window) };
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.kit.text_fonts.forget();
    }
}

impl Handover {
    fn deliver(&self) -> Option<std::result::Result<Receipt, DeliveryFailure>> {
        self.image.as_ref().ok().map(|image| self.destination.deliver(image, self.place))
    }

    fn announce(&self, delivery: Option<std::result::Result<Receipt, DeliveryFailure>>) {
        let Some(delivery) = delivery else {
            app_window::announce_failure(self.app_window, self.texts.capture_failed, self.texts);
            return;
        };

        app_window::announce(self.app_window, &delivery, self.texts);
    }
}

impl Overlay {
    fn new(app_window: HWND, kit: Rc<CaptureKit>, screen: Frame, scale: Scale) -> Overlay {
        let color_format = kit.settings.load().color_format;
        let painter = ChromePainter::new(Rc::clone(&kit.chrome_fonts), scale, theme::system_theme());
        let painter = painter.writing_colors_as(color_format);
        let chrome = ChromeText { measure: kit.chrome_fonts.clone(), texts: kit.texts() };
        let session = CaptureSession::new(screen.bounds(), scale, kit.text_fonts.clone(), chrome);

        Overlay {
            app_window,
            kit,
            screen,
            painter,
            session: RefCell::new(session),
            wheel_rest: Cell::new(0),
            is_polling_element: Cell::new(false),
        }
    }

    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Outcome {
        match message {
            WM_PAINT => self.paint(window),
            WM_LBUTTONDOWN => self.press(window, point_from(lparam), pointer_modifiers(wparam)),
            WM_LBUTTONDBLCLK => self.double_press(window, point_from(lparam), pointer_modifiers(wparam)),
            WM_MOUSEMOVE => self.move_pointer(window, point_from(lparam), pointer_modifiers(wparam)),
            WM_TIMER if wparam.0 == ELEMENT_TIMER => self.change(window, CaptureSession::receive_element),
            WM_TIMER => self.show_tip(window),
            WM_LBUTTONUP => self.release(window),
            WM_KEYDOWN | WM_KEYUP if is_modifier_key(wparam) => self.follow_modifiers(window),
            WM_KEYDOWN => self.react(window, |session| session.key(key_from(wparam), held_modifiers())),
            WM_CHAR => self.change(window, |session| session.type_unit(wparam.0 as u16)),
            WM_MOUSEWHEEL => self.turn_wheel(window, wheel_delta(wparam)),
            WM_SETCURSOR => self.set_cursor(window),
            WM_ACTIVATE => close_when_inactive(window, wparam, lparam),
            WM_RBUTTONUP => self.react(window, CaptureSession::step_back),
            WM_CLOSE => Outcome::Finish(Ending::Cancel),
            _ => Outcome::Default,
        }
    }

    fn press(&self, window: HWND, at: Point, modifiers: Modifiers) -> Outcome {
        unsafe { SetCapture(window) };

        self.react(window, |session| session.press(at, modifiers))
    }

    fn double_press(&self, window: HWND, at: Point, modifiers: Modifiers) -> Outcome {
        unsafe { SetCapture(window) };

        self.react(window, |session| session.double_press(at, modifiers))
    }

    fn follow_modifiers(&self, window: HWND) -> Outcome {
        let at = cursor_position(window);
        let outcome = self.change(window, |session| session.move_to(at, held_modifiers()));
        self.set_cursor(window);

        outcome
    }

    fn move_pointer(&self, window: HWND, at: Point, modifiers: Modifiers) -> Outcome {
        unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };

        self.change(window, |session| session.move_to(at, modifiers))
    }

    fn show_tip(&self, window: HWND) -> Outcome {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };

        self.change(window, CaptureSession::show_tip)
    }

    fn release(&self, window: HWND) -> Outcome {
        let outcome = self.change(window, CaptureSession::release);
        let _ = unsafe { ReleaseCapture() };

        outcome
    }

    fn turn_wheel(&self, window: HWND, delta: i32) -> Outcome {
        let (steps, rest) = whole_notches(self.wheel_rest.get() + delta);
        self.wheel_rest.set(rest);

        if steps == 0 {
            return Outcome::Handled;
        }

        self.change(window, |session| session.wheel(steps))
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut CaptureSession)) -> Outcome {
        self.react(window, |session| {
            change(session);

            Reaction::Continue
        })
    }

    fn react(&self, window: HWND, act: impl FnOnce(&mut CaptureSession) -> Reaction) -> Outcome {
        let (reaction, dirty, is_looking) = {
            let mut session = self.session.borrow_mut();
            let reaction = act(&mut session);

            (reaction, session.take_dirty(), session.is_looking_for_element())
        };

        for area in dirty {
            let _ = unsafe { InvalidateRect(Some(window), Some(&win_rect(area)), false) };
        }

        self.poll_element(window, is_looking);

        match reaction {
            Reaction::Continue => Outcome::Handled,
            Reaction::Finish(ending) => Outcome::Finish(ending),
        }
    }

    fn poll_element(&self, window: HWND, is_looking: bool) {
        if self.is_polling_element.replace(is_looking) == is_looking {
            return;
        }

        let changes: [fn(HWND); 2] = [stop_polling_element, start_polling_element];
        changes[usize::from(is_looking)](window);
    }

    fn set_cursor(&self, window: HWND) -> Outcome {
        let cursor = self.session.borrow().cursor_at(cursor_position(window), held_modifiers());

        if let Ok(loaded) = unsafe { LoadCursorW(None, cursor_resource(cursor)) } {
            unsafe { SetCursor(Some(loaded)) };
        }

        Outcome::Value(CURSOR_WAS_SET)
    }

    fn paint(&self, window: HWND) -> Outcome {
        let pieces = Rect::joined_when_compact(&update_areas(window));
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let whole = from_win_rect(paint.rcPaint);
        let areas = Some(pieces).filter(|pieces| !pieces.is_empty()).unwrap_or_else(|| vec![whole]);
        self.paint_areas(dc, &areas);
        let _ = unsafe { EndPaint(window, &paint) };
        wait_for_the_next_frame();

        Outcome::Handled
    }

    fn paint_areas(&self, dc: HDC, areas: &[Rect]) {
        let session = self.session.borrow();
        let (chrome, loupe) = (session.chrome(), session.loupe());

        for area in areas {
            if let Ok(scene) = self.compose(*area, &session, chrome.as_ref(), loupe.as_ref()) {
                show(dc, &scene, *area);
            }
        }
    }

    fn compose(
        &self,
        dirty: Rect,
        session: &CaptureSession,
        chrome: Option<&Chrome>,
        loupe: Option<&Loupe>,
    ) -> Result<Frame> {
        let mut scene = Frame::blank(dirty.size())?;
        let nothing = Rect::sized(dirty.origin(), Size::default());
        let hole = session.lit_area().and_then(|area| area.intersection(dirty)).unwrap_or(nothing);
        scene.copy_area(&self.screen, hole, dirty.origin(), std::convert::identity);
        self.veil(&mut scene, dirty.origin(), hole, session);
        self.draw_shapes(&mut scene, dirty.origin(), hole, session.shapes());

        for band in dirty.around_hole(hole) {
            scene.copy_area(&self.screen, band, dirty.origin(), dim);
        }

        if let Some(chrome) = chrome {
            self.painter.paint(&mut scene, dirty.origin(), chrome);
        }

        let loupe = loupe.filter(|loupe| loupe.panel.intersection(dirty).is_some());

        if let Some(loupe) = loupe {
            self.painter.paint_loupe(&mut scene, dirty.origin(), loupe, &self.screen);
        }

        Ok(scene)
    }

    fn veil(&self, frame: &mut Frame, origin: Point, area: Rect, session: &CaptureSession) {
        for band in session.veiled(area) {
            frame.copy_area(&self.screen, band, origin, dim);
        }
    }

    fn draw_shapes<'a>(
        &self,
        frame: &mut Frame,
        origin: Point,
        area: Rect,
        shapes: impl Iterator<Item = &'a (dyn Shape + 'static)>,
    ) {
        let mut canvas = FrameCanvas::new(frame, origin, &self.screen, &self.kit.text_fonts);
        let touching = shapes.filter(|shape| shape.bounds().intersection(area).is_some());

        for shape in touching {
            shape.draw(&mut canvas);
        }
    }

    fn start_on(&self, preset: Option<Rect>, to_window: Point) {
        let mut session = self.session.borrow_mut();
        let areas = screen_areas::visible_windows().into_iter().chain(screen_areas::monitors());
        session.keep_windows(areas.map(|area| area.translated(to_window)));

        let recent_areas = self.kit.recent_areas.recall().into_iter().map(|area| area.translated(to_window));
        session.keep_recent_areas(recent_areas.collect());
        session.keep_choices(self.kit.last_choices.recall_choices());
        let settings = self.kit.settings.load();

        if settings.detects_elements {
            let finder = self.kit.elements.clone();
            finder.start(self.screen.pixels(), self.screen.bounds().translated(to_window.opposite()));
            session.find_elements_with(finder, to_window.opposite());
        }

        if settings.remembers_area {
            session.select_newest_area();
        }

        if !settings.shows_loupe {
            session.turn_off_loupe();
        }

        if let Some(area) = preset {
            session.preselect(area.translated(to_window));
        }
    }

    fn hand_over(&self, window: HWND, ending: Ending) -> Option<Handover> {
        let destination = self.kit.destinations.for_ending(ending)?;
        let place = self.session.borrow().exported_area(ending)?.translated(client_origin(window));
        self.remember_area(window);

        Some(Handover {
            app_window: self.app_window,
            texts: self.kit.texts(),
            destination,
            image: self.export(ending),
            place,
        })
    }

    fn remember_area(&self, window: HWND) {
        let Some(area) = self.session.borrow().selection() else {
            return;
        };

        self.kit.recent_areas.remember(area.translated(client_origin(window)));
    }

    fn export(&self, ending: Ending) -> Result<Image> {
        let session = self.session.borrow();
        let area = session.exported_area(ending).ok_or_else(Error::empty)?;
        let mut region = self.screen.region(area)?;

        if !ending.shows_drawings() {
            return Ok(region.image());
        }

        self.veil(&mut region, area.origin(), area, &session);
        self.draw_shapes(&mut region, area.origin(), area, session.shapes());

        Ok(region.image())
    }
}

fn close_when_inactive(window: HWND, wparam: WPARAM, lparam: LPARAM) -> Outcome {
    let activated = HWND(lparam.0 as _);
    let is_own_dialog = unsafe { GetWindow(activated, GW_OWNER) }.is_ok_and(|owner| owner == window);

    if low_word(wparam.0) == WA_INACTIVE && !is_own_dialog {
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    Outcome::Default
}

fn wait_for_the_next_frame() {
    let _ = unsafe { DwmFlush() };
}

fn show(dc: HDC, scene: &Frame, area: Rect) {
    let _ = unsafe { BitBlt(dc, area.left, area.top, area.width(), area.height(), Some(scene.dc()), 0, 0, SRCCOPY) };
}
