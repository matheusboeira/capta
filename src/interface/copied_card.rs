use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{BeginPaint, BitBlt, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY},
        System::SystemInformation::GetTickCount64,
        UI::{
            Input::KeyboardAndMouse::DragDetect,
            WindowsAndMessaging::{
                CS_DROPSHADOW, FindWindowW, KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
                SetTimer, SetWindowPos, ShowWindow, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR,
                WM_TIMER,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    CaptureKit, app_window,
    chrome_painter::ChromePainter,
    dialog::{scale_of, vanish},
    floating_window::{create_window, register},
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, client_origin, cursor_position, point_from, show_cursor},
    window_state::{self, Message},
};
use crate::{
    application::{
        copied_card::{CardAction, CopiedCard},
        ports::Destination,
        press::Press,
    },
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
    },
    infrastructure::{
        frame::Frame,
        gdi::win_rect,
        screen_areas::work_area_around,
        theme,
        window_frame::{color_border, round_corners},
    },
};

const CARD_CLASS: PCWSTR = w!("capta.copied");
const COUNT_TIMER: usize = 1;
const COUNT_MS: u32 = 33;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));

struct CardWindow {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    image: Rc<Image>,
    place: Rect,
    preview: Image,
    painter: ChromePainter,
    card: RefCell<CopiedCard>,
    press: Press<CardAction>,
    counted_at: Cell<u64>,
}

pub fn register_class() -> Result<()> {
    register(CARD_CLASS, Some(card_proc), CS_DROPSHADOW)
}

pub fn show(app_window: HWND, image: Image, place: Rect) {
    let kit = app_window::capture_kit(app_window).filter(|kit| kit.settings.load().shows_copy);

    if let Some(kit) = kit {
        leave();
        let _ = open(app_window, kit, image, place);
    }
}

pub fn leave() {
    if let Ok(card) = unsafe { FindWindowW(CARD_CLASS, PCWSTR::null()) } {
        vanish(card);
    }
}

fn open(app_window: HWND, kit: Rc<CaptureKit>, image: Image, place: Rect) -> Result<()> {
    let work = work_area_around(place).unwrap_or(place);
    let window = create_window(CARD_CLASS, Rect::sized(work.center(), Size::default()), None)?;
    let (scale, size) = (scale_of(window), Size { width: image.width, height: image.height });
    let card = CopiedCard::new(size, scale, kit.texts());
    let area = card.place_in(work);
    let painter = ChromePainter::new(Rc::clone(&kit.chrome_fonts), scale, theme::system_theme());
    round_corners(window);
    color_border(window, painter.edge());

    let state = CardWindow {
        app_window,
        kit,
        preview: preview_of(&image, card.picture().size())?,
        image: Rc::new(image),
        place,
        painter,
        card: RefCell::new(card),
        press: Press::default(),
        counted_at: Cell::new(0),
    };

    window_state::attach(window, state);

    unsafe {
        let _ =
            SetWindowPos(window, None, area.left, area.top, area.width(), area.height(), SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    }

    count(window);

    Ok(())
}

pub fn preview_of(image: &Image, size: Size) -> Result<Image> {
    let picture = Frame::from_image(image)?;
    let mut preview = Frame::blank(size)?;
    preview.stretch(&picture, picture.bounds(), preview.bounds());
    preview.make_opaque(preview.bounds());

    Ok(preview.image())
}

fn count(window: HWND) {
    let Some(card) = window_state::state_of::<CardWindow>(window) else {
        return;
    };

    card.counted_at.set(unsafe { GetTickCount64() });
    unsafe { SetTimer(Some(window), COUNT_TIMER, COUNT_MS, None) };
}

unsafe extern "system" fn card_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    if id == WM_LBUTTONDOWN {
        hold(window, point_from(lparam));
        drag_out(window, point_from(lparam));
        return LRESULT(0);
    }

    window_state::dispatch::<CardWindow>(message, |card| card.handle(message))
}

fn hold(window: HWND, at: Point) {
    if let Some(card) = window_state::state_of::<CardWindow>(window) {
        card.press.start(card.card.borrow().action_at(at));
    }
}

fn drag_out(window: HWND, at: Point) {
    let state = window_state::state_of::<CardWindow>(window);

    let Some(card) = state.filter(|card| card.card.borrow().is_dragged_from(at)) else {
        return;
    };

    let grabbed = at.translated(client_origin(window));

    if !unsafe { DragDetect(window, POINT { x: grabbed.x, y: grabbed.y }) }.as_bool() {
        return;
    }

    let (app_window, kit, image, place) = (card.app_window, Rc::clone(&card.kit), Rc::clone(&card.image), card.place);
    let _ = unsafe { KillTimer(Some(window), COUNT_TIMER) };
    let delivery = kit.file_drag.deliver(&image, place);

    match delivery.is_ok() {
        true => window_state::close(window),
        false => count(window),
    }

    app_window::announce(app_window, &delivery, kit.texts());
}

impl CardWindow {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let window = message.window;

        match message.id {
            WM_PAINT => self.paint(window),
            WM_TIMER => self.tick(window),
            WM_MOUSEMOVE => self.point_at(window, Some(point_from(message.lparam))),
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONUP => self.click(window, point_from(message.lparam)),
            WM_SETCURSOR => self.set_cursor(window),
            _ => None,
        }
    }

    fn tick(&self, window: HWND) -> Option<LRESULT> {
        let now = unsafe { GetTickCount64() };
        let elapsed = now.saturating_sub(self.counted_at.replace(now));

        if self.card.borrow_mut().pass(elapsed as u32) {
            window_state::close(window);
            return HANDLED;
        }

        let line = win_rect(self.card.borrow().line());
        let _ = unsafe { InvalidateRect(Some(window), Some(&line), false) };

        HANDLED
    }

    fn point_at(&self, window: HWND, at: Option<Point>) -> Option<LRESULT> {
        if at.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        if self.card.borrow_mut().point_at(at) {
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }

        HANDLED
    }

    fn leave(&self, window: HWND) -> Option<LRESULT> {
        self.press.cancel();

        self.point_at(window, None)
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        let cursor = self.card.borrow().cursor_at(cursor_position(window));
        show_cursor(cursor);

        CURSOR_WAS_SET
    }

    fn click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let action = self.press.finish(self.card.borrow().action_at(at))?;
        let (app_window, kit, image, place) =
            (self.app_window, Rc::clone(&self.kit), Rc::clone(&self.image), self.place);
        put_away(window);

        if let Some(destination) = destination_of(action, &kit) {
            app_window::announce(app_window, &destination.deliver(&image, place), kit.texts());
        }

        window_state::close(window);

        HANDLED
    }

    fn paint(&self, window: HWND) -> Option<LRESULT> {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let card = self.card.borrow();
        let size = card.size();

        if let Ok(mut scene) = Frame::blank(size) {
            self.painter.paint_copied_card(&mut scene, &card, &self.preview);
            let _ = unsafe { BitBlt(dc, 0, 0, size.width, size.height, Some(scene.dc()), 0, 0, SRCCOPY) };
        }

        let _ = unsafe { EndPaint(window, &paint) };

        HANDLED
    }
}

fn put_away(window: HWND) {
    unsafe {
        let _ = KillTimer(Some(window), COUNT_TIMER);
        let _ = ShowWindow(window, SW_HIDE);
    }
}

fn destination_of(action: CardAction, kit: &CaptureKit) -> Option<Rc<dyn Destination>> {
    match action {
        CardAction::Draw => Some(Rc::clone(&kit.drawings)),
        CardAction::Pin => Some(Rc::clone(&kit.destinations.pins)),
        CardAction::Save => Some(Rc::clone(&kit.destinations.file)),
        CardAction::Close => None,
    }
}
