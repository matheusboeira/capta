use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::SystemInformation::GetTickCount64,
        UI::{
            Input::KeyboardAndMouse::{DragDetect, GetKeyState, VK_LBUTTON},
            WindowsAndMessaging::{
                FindWindowW, KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, ShowWindow, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MOUSEMOVE, WM_SETCURSOR, WM_TIMER, WNDCLASS_STYLES,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    CaptureKit, app_window,
    chrome_painter::ChromePainter,
    dialog::{scale_of, vanish},
    floating_window::{Surface, create_layered_window, present, register, shadow_room},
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
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        picture::Picture,
    },
    infrastructure::{frame::Frame, screen_areas::work_area_around, theme},
};

const CARD_CLASS: PCWSTR = w!("capta.copied");
const COUNT_TIMER: usize = 1;
const COUNT_MS: u32 = 33;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));
const NO_CLASS_STYLE: WNDCLASS_STYLES = WNDCLASS_STYLES(0);

struct CardWindow {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    picture: Rc<Picture>,
    place: Rect,
    area: Rect,
    scale: Scale,
    preview: Image,
    painter: ChromePainter,
    card: RefCell<CopiedCard>,
    press: Press<CardAction>,
    counted_at: Cell<u64>,
}

pub fn register_class() -> Result<()> {
    register(CARD_CLASS, Some(card_proc), NO_CLASS_STYLE)
}

pub fn show(app_window: HWND, picture: Picture, place: Rect) {
    let kit = app_window::capture_kit(app_window).filter(|kit| kit.settings.load().shows_copy);

    if let Some(kit) = kit {
        leave();
        let _ = open(app_window, kit, picture, place);
    }
}

pub fn leave() {
    if let Ok(card) = unsafe { FindWindowW(CARD_CLASS, PCWSTR::null()) } {
        vanish(card);
    }
}

fn open(app_window: HWND, kit: Rc<CaptureKit>, picture: Picture, place: Rect) -> Result<()> {
    let work = work_area_around(place).unwrap_or(place);
    let window = create_layered_window(CARD_CLASS, Rect::sized(work.center(), Size::default()))?;
    let (scale, size) = (scale_of(window), Size { width: picture.image.width, height: picture.image.height });
    let card = CopiedCard::new(size, scale, kit.texts());
    let area = card.place_in(work);
    let painter = ChromePainter::new(Rc::clone(&kit.chrome_fonts), scale, theme::system_theme());

    let state = CardWindow {
        app_window,
        kit,
        preview: preview_of(&picture.image, card.picture().size())?,
        picture: Rc::new(picture),
        place,
        area,
        scale,
        painter,
        card: RefCell::new(card),
        press: Press::default(),
        counted_at: Cell::new(0),
    };

    state.show(window);
    window_state::attach(window, state);
    let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };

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
        take_the_picture(window, point_from(lparam));
        return LRESULT(0);
    }

    window_state::dispatch::<CardWindow>(message, |card| card.handle(message))
}

fn hold(window: HWND, at: Point) {
    if let Some(card) = window_state::state_of::<CardWindow>(window) {
        card.press.start(card.card.borrow().action_at(card.on_card(at)));
    }
}

fn take_the_picture(window: HWND, at: Point) {
    let card = || window_state::state_of::<CardWindow>(window);

    if !card().is_some_and(|card| card.card.borrow().is_dragged_from(card.on_card(at))) {
        return;
    }

    let grabbed = at.translated(client_origin(window));
    let is_dragged = unsafe { DragDetect(window, POINT { x: grabbed.x, y: grabbed.y }) }.as_bool();

    let Some(card) = card() else {
        return;
    };

    if is_dragged {
        drag_out(window, card);
        return;
    }

    if unsafe { GetKeyState(VK_LBUTTON.0.into()) } >= 0 {
        card.act(window, CardAction::Draw);
    }
}

fn drag_out(window: HWND, card: &CardWindow) {
    let (app_window, kit, picture, place) =
        (card.app_window, Rc::clone(&card.kit), Rc::clone(&card.picture), card.place);
    let _ = unsafe { KillTimer(Some(window), COUNT_TIMER) };
    let delivery = kit.file_drag.deliver(&picture, place);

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
            WM_TIMER => self.tick(window),
            WM_MOUSEMOVE => self.point_at(window, Some(self.on_card(point_from(message.lparam)))),
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONUP => self.click(window, self.on_card(point_from(message.lparam))),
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

        self.show(window);

        HANDLED
    }

    fn point_at(&self, window: HWND, at: Option<Point>) -> Option<LRESULT> {
        if at.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        if self.card.borrow_mut().point_at(at) {
            self.show(window);
        }

        HANDLED
    }

    fn leave(&self, window: HWND) -> Option<LRESULT> {
        self.press.cancel();

        self.point_at(window, None)
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        let cursor = self.card.borrow().cursor_at(self.on_card(cursor_position(window)));
        show_cursor(cursor);

        CURSOR_WAS_SET
    }

    fn click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let action = self.press.finish(self.card.borrow().action_at(at))?;
        self.act(window, action);

        HANDLED
    }

    fn act(&self, window: HWND, action: CardAction) {
        let (app_window, kit, picture, place) =
            (self.app_window, Rc::clone(&self.kit), Rc::clone(&self.picture), self.place);
        put_away(window);

        if let Some(destination) = destination_of(action, &kit) {
            app_window::announce(app_window, &destination.deliver(&picture, place), kit.texts());
        }

        window_state::close(window);
    }

    fn on_card(&self, at: Point) -> Point {
        at.translated(shadow_room(self.scale).opposite())
    }

    fn show(&self, window: HWND) {
        let card = self.card.borrow();

        let surface = Surface {
            area: self.area,
            radius: self.painter.card_radius(),
            shadow: self.painter.floating_shadow(),
            scale: self.scale,
        };

        let _ = present(window, surface, |scene| self.painter.paint_copied_card(scene, &card, &self.preview));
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
        CardAction::Pin => Some(Rc::clone(&kit.pins_as_is)),
        CardAction::Save => Some(Rc::clone(&kit.destinations.file)),
        CardAction::Close => None,
    }
}
