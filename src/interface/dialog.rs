use std::{cell::RefCell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_COLOR_DEFAULT, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmFlush,
                DwmSetWindowAttribute,
            },
            Gdi::{BeginPaint, BitBlt, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY},
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
            Input::KeyboardAndMouse::{
                GetKeyState, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB,
                VK_UP,
            },
            WindowsAndMessaging::{
                CS_DBLCLKS, CreateWindowExW, DestroyWindow, FindWindowW, GWL_STYLE, GetWindowLongPtrW, IDC_ARROW,
                IsIconic, LoadCursorW, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow,
                SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETTINGCHANGE, WNDCLASSEXW, WS_CAPTION,
                WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
            },
        },
    },
    core::{BOOL, HSTRING, PCWSTR, Result},
};

use super::{
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, is_held_down, is_theme_change, low_word, point_from},
    settings_painter::{Highlight, SettingsPainter, palette_for},
    window_state::{self, Message},
};
use crate::{
    application::{
        page::{Control, Piece, control_at, controls},
        ports::TextMeasure,
        press::Press,
        settings_input::{Pointer, PointerChange, next_focus},
    },
    domain::{
        geometry::{Point, Scale, Size},
        image::Image,
    },
    infrastructure::{
        app_icon::executable_icon,
        fonts::{Fonts, HEADING_FACE},
        frame::Frame,
        gdi::colorref,
        screen_areas,
        theme::{self, Theme},
        window_frame::color_title_bar,
    },
};

pub const DIALOG_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);

const FOCUS_STEPS: [isize; 2] = [1, -1];
const STEP_DOWN: i32 = -1;
const STEP_UP: i32 = 1;

pub type Thumbnails = Rc<RefCell<Vec<Option<Image>>>>;

pub trait Content {
    const STYLE: WINDOW_STYLE = DIALOG_STYLE;

    fn size(&self, scale: Scale) -> Size;
    fn pieces(&self, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece>;
    fn activate(&self, window: HWND, control: Control);
    fn handle(&self, message: Message) -> Option<LRESULT>;

    fn opened(&self, _window: HWND) {}

    fn focused(&self, _window: HWND, _control: Control) {}

    fn nudge(&self, _window: HWND, _control: Control, _steps: i32) {}

    fn typing(&self) -> Option<Control> {
        None
    }

    fn thumbnails(&self) -> Thumbnails {
        Thumbnails::default()
    }
}

struct Dialog<C> {
    content: C,
    fonts: Rc<Fonts>,
    heading_fonts: Fonts,
    press: Press<Control>,
    view: RefCell<View>,
}

struct View {
    scale: Scale,
    theme: Theme,
    pointer: Pointer,
    focused: Option<Control>,
}

pub fn register_class<C: Content + 'static>(name: PCWSTR) -> Result<()> {
    window_state::register_class(WNDCLASSEXW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(dialog_proc::<C>),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        hIcon: executable_icon().unwrap_or_default(),
        lpszClassName: name,
        ..Default::default()
    })
}

pub fn open<C: Content + 'static>(name: PCWSTR, title: &str, content: C, fonts: Rc<Fonts>) -> Result<()> {
    create(name, title, content, fonts).map(show)
}

pub fn create<C: Content + 'static>(name: PCWSTR, title: &str, content: C, fonts: Rc<Fonts>) -> Result<HWND> {
    let window = create_window(C::STYLE, name, title)?;

    let view = View {
        scale: scale_of(window),
        theme: theme::system_theme(),
        pointer: Pointer::default(),
        focused: None,
    };

    paint_title_bar(window, view.theme);
    fit(window, content.size(view.scale));

    let dialog = Dialog {
        content,
        fonts,
        heading_fonts: Fonts::new(HEADING_FACE)?,
        press: Press::default(),
        view: RefCell::new(view),
    };

    window_state::attach(window, dialog);

    if let Some(content) = content_of::<C>(window) {
        content.opened(window);
    }

    Ok(window)
}

pub fn content_of<'a, C: Content + 'static>(window: HWND) -> Option<&'a C> {
    window_state::state_of::<Dialog<C>>(window).map(|dialog| &dialog.content)
}

pub fn scale_of(window: HWND) -> Scale {
    Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32)
}

pub fn bring_forward(name: PCWSTR) -> bool {
    let Ok(existing) = (unsafe { FindWindowW(name, PCWSTR::null()) }) else {
        return false;
    };

    if unsafe { IsIconic(existing) }.as_bool() {
        let _ = unsafe { ShowWindow(existing, SW_RESTORE) };
    }

    let _ = unsafe { SetForegroundWindow(existing) };

    true
}

fn create_window(style: WINDOW_STYLE, name: PCWSTR, title: &str) -> Result<HWND> {
    let center = screen_areas::work_area_under_cursor().unwrap_or_default().center();

    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            name,
            &HSTRING::from(title),
            style,
            center.x,
            center.y,
            0,
            0,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

pub fn vanish(window: HWND) {
    let has_no_fading = BOOL::from(true);
    let size = size_of::<BOOL>() as u32;
    let value = (&raw const has_no_fading).cast();

    unsafe {
        let _ = DwmSetWindowAttribute(window, DWMWA_TRANSITIONS_FORCEDISABLED, value, size);
        if DestroyWindow(window).is_err() {
            window_state::close(window);
        }

        let _ = DwmFlush();
    }
}

pub fn outer_size(window: HWND, client: Size) -> Size {
    let mut outer = RECT { left: 0, top: 0, right: client.width, bottom: client.height };
    let dpi = unsafe { GetDpiForWindow(window) };
    let style = WINDOW_STYLE(unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32);
    let _ = unsafe { AdjustWindowRectExForDpi(&mut outer, style, false, WINDOW_EX_STYLE::default(), dpi) };

    Size {
        width: outer.right - outer.left,
        height: outer.bottom - outer.top,
    }
}

fn fit(window: HWND, client: Size) {
    let Size { width, height } = outer_size(window, client);
    let work = screen_areas::work_area_under_cursor().unwrap_or_default();

    let corner = Point {
        x: work.left + (work.width() - width) / 2,
        y: work.top + ((work.height() - height) / 2).max(0),
    };

    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = unsafe { SetWindowPos(window, None, corner.x, corner.y, width, height, flags) };
}

fn take_suggested_place(window: HWND, lparam: LPARAM) {
    let Some(suggested) = (unsafe { (lparam.0 as *const RECT).as_ref() }) else {
        return;
    };

    let (width, height) = (suggested.right - suggested.left, suggested.bottom - suggested.top);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = unsafe { SetWindowPos(window, None, suggested.left, suggested.top, width, height, flags) };
}

fn paint_title_bar(window: HWND, theme: Theme) {
    let is_dark = BOOL::from(theme == Theme::Dark);
    let size = size_of::<BOOL>() as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const is_dark).cast(), size) };
    let colors = [colorref(palette_for(theme).background), COLORREF(DWMWA_COLOR_DEFAULT)];
    color_title_bar(window, colors[theme as usize]);
}

fn show(window: HWND) {
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }
}

fn paint(window: HWND, painter: &SettingsPainter, pieces: &[Piece], highlight: &Highlight, size: Size) {
    let mut paint = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(window, &mut paint) };

    if let Ok(mut frame) = Frame::blank(size) {
        painter.paint(&mut frame, pieces, highlight);
        let _ = unsafe { BitBlt(dc, 0, 0, size.width, size.height, Some(frame.dc()), 0, 0, SRCCOPY) };
    }

    let _ = unsafe { EndPaint(window, &paint) };
}

pub fn invalidate(window: HWND) {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

fn focus_step() -> isize {
    let is_shift_held = unsafe { GetKeyState(VK_SHIFT.0.into()) } < 0;

    FOCUS_STEPS[usize::from(is_shift_held)]
}

unsafe extern "system" fn dialog_proc<C: Content + 'static>(
    window: HWND,
    id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    window_state::dispatch(message, |dialog: &Dialog<C>| dialog.handle(message))
}

impl<C: Content> Dialog<C> {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let Message { window, id, wparam, lparam } = message;

        if let Some(answer) = self.content.handle(message) {
            return Some(answer);
        }

        match id {
            WM_PAINT => self.paint(window),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => self.hover(window, point_from(lparam)),
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONDOWN => self.press.start(control_at(&self.pieces(), point_from(lparam))),
            WM_LBUTTONUP => self.click(window, point_from(lparam)),
            WM_KEYDOWN => self.key(window, VIRTUAL_KEY(wparam.0 as u16), lparam),
            WM_DPICHANGED => self.rescale(window, low_word(wparam.0), lparam),
            WM_SETTINGCHANGE if is_theme_change(lparam) => self.follow_theme(window),
            _ => return None,
        }

        Some(LRESULT(0))
    }

    fn pieces(&self) -> Vec<Piece> {
        self.content.pieces(self.view.borrow().scale, self.fonts.as_ref())
    }

    fn paint(&self, window: HWND) {
        let pieces = self.pieces();
        let view = self.view.borrow();
        let thumbnails = self.content.thumbnails();

        let painter = SettingsPainter {
            fonts: &self.fonts,
            heading_fonts: &self.heading_fonts,
            scale: view.scale,
            thumbnails: &thumbnails.borrow(),
            palette: palette_for(view.theme),
        };

        let highlight = Highlight {
            hovered: view.pointer.hovered(),
            focused: self.content.typing().or(view.focused),
        };

        paint(window, &painter, &pieces, &highlight, self.content.size(view.scale));
    }

    fn hover(&self, window: HWND, at: Point) {
        let over = control_at(&self.pieces(), at);
        let change = self.view.borrow_mut().pointer.moved_over(over);
        self.follow_pointer(window, change);
    }

    fn leave(&self, window: HWND) {
        self.press.cancel();
        let change = self.view.borrow_mut().pointer.left();
        self.follow_pointer(window, change);
    }

    fn follow_pointer(&self, window: HWND, change: PointerChange) {
        if change.asks_for_leave_notice && ask_for_leave_notice(window).is_err() {
            self.view.borrow_mut().pointer.missed_leave_notice();
        }

        if change.repaints {
            invalidate(window);
        }
    }

    fn click(&self, window: HWND, at: Point) {
        self.view.borrow_mut().focused = None;

        if let Some(control) = self.press.finish(control_at(&self.pieces(), at)) {
            self.content.activate(window, control);
        }
    }

    fn key(&self, window: HWND, key: VIRTUAL_KEY, lparam: LPARAM) {
        match key {
            VK_ESCAPE => {
                let _ = unsafe { DestroyWindow(window) };
            }
            VK_TAB => self.move_focus(window),
            VK_RETURN | VK_SPACE if !is_held_down(lparam) => self.activate_focused(window),
            VK_LEFT | VK_DOWN => self.nudge(window, STEP_DOWN),
            VK_RIGHT | VK_UP => self.nudge(window, STEP_UP),
            _ => {}
        }
    }

    fn move_focus(&self, window: HWND) {
        let order = controls(&self.pieces());

        let Some(control) = next_focus(&order, self.focused(), focus_step()) else {
            return;
        };

        self.view.borrow_mut().focused = Some(control);
        self.content.focused(window, control);
        invalidate(window);
    }

    fn activate_focused(&self, window: HWND) {
        let Some(control) = self.focused() else {
            return;
        };

        if control.is_reset() {
            self.view.borrow_mut().focused = next_focus(&controls(&self.pieces()), Some(control), 1);
        }

        self.content.activate(window, control);
    }

    fn nudge(&self, window: HWND, steps: i32) {
        if let Some(control) = self.focused() {
            self.content.nudge(window, control, steps);
        }
    }

    fn focused(&self) -> Option<Control> {
        self.content.typing().or(self.view.borrow().focused)
    }

    fn rescale(&self, window: HWND, dpi: u32, lparam: LPARAM) {
        self.view.borrow_mut().scale = Scale::from_dpi(dpi as i32);
        take_suggested_place(window, lparam);
        invalidate(window);
    }

    fn follow_theme(&self, window: HWND) {
        let theme = theme::system_theme();
        self.view.borrow_mut().theme = theme;
        paint_title_bar(window, theme);
        invalidate(window);
    }
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::WindowsAndMessaging::{GCL_STYLE, GetClassLongPtrW, IsWindow, SendMessageW, WM_LBUTTONDBLCLK},
        core::w,
    };

    use super::*;
    use crate::{
        application::{
            page::area_of,
            welcome_page::{self, WelcomeState},
        },
        domain::{
            settings::{Moment, Settings, Startup},
            texts::PORTUGUESE,
        },
        infrastructure::fonts::CHROME_FACE,
    };

    struct Recording(Rc<RefCell<Vec<Control>>>);

    impl Content for Recording {
        fn size(&self, scale: Scale) -> Size {
            welcome_page::client_size(scale)
        }

        fn pieces(&self, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
            let state = WelcomeState {
                settings: &Settings::default(),
                keycaps: &[],
                shortcut: "",
                startup: Startup::On,
                is_waiting_for_print_screen: false,
                now: Moment::default(),
            };

            welcome_page::pieces(&state, &PORTUGUESE, scale, measure)
        }

        fn activate(&self, _window: HWND, control: Control) {
            self.0.borrow_mut().push(control);
        }

        fn handle(&self, _message: Message) -> Option<LRESULT> {
            None
        }
    }

    #[test]
    fn a_click_and_the_keyboard_press_the_controls_and_escape_closes_the_window() {
        const CLASS: PCWSTR = w!("capta.test-dialog");
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());
        register_class::<Recording>(CLASS).unwrap();
        let window = create(CLASS, "capta", Recording(Rc::clone(&pressed)), fonts).unwrap();
        let dialog = window_state::state_of::<Dialog<Recording>>(window).unwrap();
        let startup = area_of(&dialog.pieces(), Control::Startup).unwrap().center();
        let at = LPARAM((startup.y << 16 | startup.x) as isize);
        let key = |key: VIRTUAL_KEY| unsafe { SendMessageW(window, WM_KEYDOWN, Some(WPARAM(key.0 as usize)), None) };

        unsafe { SendMessageW(window, WM_LBUTTONDOWN, None, Some(at)) };
        unsafe { SendMessageW(window, WM_LBUTTONUP, None, Some(at)) };

        for pressed in [VK_TAB, VK_TAB, VK_TAB, VK_RETURN, VK_ESCAPE] {
            key(pressed);
        }

        let is_open = unsafe { IsWindow(Some(window)) }.as_bool();

        assert_eq!(*pressed.borrow(), [Control::Startup, Control::Language(Default::default())]);
        assert!(!is_open);
    }

    #[test]
    fn a_double_click_and_a_key_held_down_press_a_control_only_once() {
        const CLASS: PCWSTR = w!("capta.test-double-click");
        const HELD_DOWN: LPARAM = LPARAM(1 << 30);
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());
        register_class::<Recording>(CLASS).unwrap();
        let window = create(CLASS, "capta", Recording(Rc::clone(&pressed)), fonts).unwrap();
        let dialog = window_state::state_of::<Dialog<Recording>>(window).unwrap();
        let startup = area_of(&dialog.pieces(), Control::Startup).unwrap().center();
        let at = LPARAM((startup.y << 16 | startup.x) as isize);
        let send = |id: u32, key: VIRTUAL_KEY, lparam: LPARAM| unsafe {
            SendMessageW(window, id, Some(WPARAM(key.0 as usize)), Some(lparam))
        };

        for id in [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP] {
            send(id, VIRTUAL_KEY(0), at);
        }

        let clicked = pressed.take();
        send(WM_KEYDOWN, VK_TAB, LPARAM(0));

        for lparam in [LPARAM(0), HELD_DOWN, HELD_DOWN] {
            send(WM_KEYDOWN, VK_RETURN, lparam);
        }

        let tells_double_clicks_apart = unsafe { GetClassLongPtrW(window, GCL_STYLE) } as u32 & CS_DBLCLKS.0 != 0;
        unsafe { DestroyWindow(window).unwrap() };

        assert!(tells_double_clicks_apart);
        assert_eq!(clicked, [Control::Startup]);
        assert_eq!(pressed.borrow().len(), 1);
    }

    #[test]
    fn the_release_of_a_press_that_closed_another_window_presses_nothing() {
        const CLASS: PCWSTR = w!("capta.test-release");
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());
        register_class::<Recording>(CLASS).unwrap();
        let window = create(CLASS, "capta", Recording(Rc::clone(&pressed)), fonts).unwrap();
        let dialog = window_state::state_of::<Dialog<Recording>>(window).unwrap();
        let startup = area_of(&dialog.pieces(), Control::Startup).unwrap().center();
        let at = LPARAM((startup.y << 16 | startup.x) as isize);

        unsafe { SendMessageW(window, WM_LBUTTONUP, None, Some(at)) };
        unsafe { DestroyWindow(window).unwrap() };

        assert_eq!(*pressed.borrow(), []);
    }
}
