use std::{cell::RefCell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmFlush, DwmSetWindowAttribute},
            Gdi::{BeginPaint, BitBlt, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY},
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
            Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, FindWindowW, IDC_ARROW, LoadCursorW, RegisterClassExW, SW_RESTORE,
                SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
                WM_SETTINGCHANGE, WNDCLASSEXW, WS_CAPTION, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
            },
        },
    },
    core::{BOOL, Error, HSTRING, PCWSTR, Result},
};

use super::{
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, is_theme_change, low_word, point_from},
    settings_painter::{Highlight, SettingsPainter, palette_for},
    window_state::{self, Message, Procedure},
};
use crate::{
    application::{
        page::{Control, Piece, control_at, controls},
        ports::TextMeasure,
        settings_input::{Pointer, PointerChange, next_focus},
    },
    domain::geometry::{Point, Scale, Size},
    infrastructure::{
        app_icon::executable_icon,
        fonts::{Fonts, HEADING_FACE},
        frame::Frame,
        screen_areas,
        theme::{self, Theme},
    },
};

pub const DIALOG_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);
const FOCUS_STEPS: [isize; 2] = [1, -1];

pub trait Content {
    fn size(&self, scale: Scale) -> Size;
    fn pieces(&self, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece>;
    fn activate(&self, window: HWND, control: Control);
    fn handle(&self, message: Message) -> Option<LRESULT>;
}

struct Dialog<C> {
    content: C,
    fonts: Rc<Fonts>,
    heading_fonts: Fonts,
    view: RefCell<View>,
}

struct View {
    scale: Scale,
    theme: Theme,
    pointer: Pointer,
    focused: Option<Control>,
}

pub fn register_class<C: Content + 'static>(name: PCWSTR) -> Result<()> {
    register_procedure(name, dialog_proc::<C>)
}

pub fn register_procedure(name: PCWSTR, procedure: Procedure) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(procedure),
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        hIcon: executable_icon().unwrap_or_default(),
        lpszClassName: name,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn open<C: Content + 'static>(name: PCWSTR, title: &str, content: C, fonts: Rc<Fonts>) -> Result<()> {
    create(name, title, content, fonts).map(show)
}

fn create<C: Content + 'static>(name: PCWSTR, title: &str, content: C, fonts: Rc<Fonts>) -> Result<HWND> {
    let window = create_window(name, title)?;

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
        view: RefCell::new(view),
    };

    window_state::attach(window, dialog);

    Ok(window)
}

pub fn scale_of(window: HWND) -> Scale {
    Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32)
}

pub fn bring_forward(name: PCWSTR) -> bool {
    let Ok(existing) = (unsafe { FindWindowW(name, PCWSTR::null()) }) else {
        return false;
    };

    unsafe {
        let _ = ShowWindow(existing, SW_RESTORE);
        let _ = SetForegroundWindow(existing);
    }

    true
}

pub fn create_window(name: PCWSTR, title: &str) -> Result<HWND> {
    let center = screen_areas::work_area_under_cursor().unwrap_or_default().center();

    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            name,
            &HSTRING::from(title),
            DIALOG_STYLE,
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
        let _ = DestroyWindow(window);
        let _ = DwmFlush();
    }
}

pub fn fit(window: HWND, client: Size) {
    let mut outer = RECT { left: 0, top: 0, right: client.width, bottom: client.height };
    let dpi = unsafe { GetDpiForWindow(window) };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut outer, DIALOG_STYLE, false, WINDOW_EX_STYLE::default(), dpi) };
    let (width, height) = (outer.right - outer.left, outer.bottom - outer.top);
    let work = screen_areas::work_area_under_cursor().unwrap_or_default();

    let corner = Point {
        x: work.left + (work.width() - width) / 2,
        y: work.top + (work.height() - height) / 2,
    };

    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = unsafe { SetWindowPos(window, None, corner.x, corner.y, width, height, flags) };
}

pub fn take_suggested_place(window: HWND, lparam: LPARAM) {
    let Some(suggested) = (unsafe { (lparam.0 as *const RECT).as_ref() }) else {
        return;
    };

    let (width, height) = (suggested.right - suggested.left, suggested.bottom - suggested.top);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = unsafe { SetWindowPos(window, None, suggested.left, suggested.top, width, height, flags) };
}

pub fn paint_title_bar(window: HWND, theme: Theme) {
    let is_dark = BOOL::from(theme == Theme::Dark);
    let size = size_of::<BOOL>() as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const is_dark).cast(), size) };
}

pub fn show(window: HWND) {
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }
}

pub fn paint(window: HWND, painter: &SettingsPainter, pieces: &[Piece], highlight: &Highlight, size: Size) {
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

pub fn focus_step() -> isize {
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

        match id {
            WM_PAINT => self.paint(window),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => self.hover(window, point_from(lparam)),
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONUP => self.click(window, point_from(lparam)),
            WM_KEYDOWN => self.key(window, VIRTUAL_KEY(wparam.0 as u16)),
            WM_DPICHANGED => self.rescale(window, low_word(wparam.0), lparam),
            WM_SETTINGCHANGE if is_theme_change(lparam) => self.follow_theme(window),
            _ => return self.content.handle(message),
        }

        Some(LRESULT(0))
    }

    fn pieces(&self) -> Vec<Piece> {
        self.content.pieces(self.view.borrow().scale, self.fonts.as_ref())
    }

    fn paint(&self, window: HWND) {
        let pieces = self.pieces();
        let view = self.view.borrow();

        let painter = SettingsPainter {
            fonts: &self.fonts,
            heading_fonts: &self.heading_fonts,
            scale: view.scale,
            thumbnails: &[],
            palette: palette_for(view.theme),
        };

        let highlight = Highlight { hovered: view.pointer.hovered(), focused: view.focused };
        paint(window, &painter, &pieces, &highlight, self.content.size(view.scale));
    }

    fn hover(&self, window: HWND, at: Point) {
        let over = control_at(&self.pieces(), at);
        let change = self.view.borrow_mut().pointer.moved_over(over);
        self.follow_pointer(window, change);
    }

    fn leave(&self, window: HWND) {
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

        if let Some(control) = control_at(&self.pieces(), at) {
            self.content.activate(window, control);
        }
    }

    fn key(&self, window: HWND, key: VIRTUAL_KEY) {
        match key {
            VK_ESCAPE => {
                let _ = unsafe { DestroyWindow(window) };
            }
            VK_TAB => self.move_focus(window),
            VK_RETURN | VK_SPACE => self.activate_focused(window),
            _ => {}
        }
    }

    fn move_focus(&self, window: HWND) {
        let order = controls(&self.pieces());
        let focused = self.view.borrow().focused;
        self.view.borrow_mut().focused = next_focus(&order, focused, focus_step());
        invalidate(window);
    }

    fn activate_focused(&self, window: HWND) {
        let focused = self.view.borrow().focused;

        if let Some(control) = focused {
            self.content.activate(window, control);
        }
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
        Win32::UI::WindowsAndMessaging::{IsWindow, SendMessageW},
        core::w,
    };

    use super::*;
    use crate::{
        application::{
            page::area_of,
            welcome_page::{self, WelcomeState},
        },
        domain::{settings::Settings, texts::PORTUGUESE},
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
                starts_with_windows: true,
                is_print_screen_taken: false,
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

        unsafe { SendMessageW(window, WM_LBUTTONUP, None, Some(at)) };

        for pressed in [VK_TAB, VK_TAB, VK_TAB, VK_RETURN, VK_ESCAPE] {
            key(pressed);
        }

        let is_open = unsafe { IsWindow(Some(window)) }.as_bool();

        assert_eq!(*pressed.borrow(), [Control::Startup, Control::Language(Default::default())]);
        assert!(!is_open);
    }
}
