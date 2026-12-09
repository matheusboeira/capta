use std::rc::Rc;

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                HOT_KEY_MODIFIERS, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, VK_SNAPSHOT,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
                GetWindowLongPtrW, MB_ICONERROR, MB_ICONWARNING, MSG, MessageBoxW, PostQuitMessage, RegisterClassExW,
                RegisterWindowMessageW, SetWindowLongPtrW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROY,
                WM_HOTKEY, WM_LBUTTONUP, WM_NCDESTROY, WM_RBUTTONUP, WNDCLASSEXW,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use super::{CaptureKit, overlay, settings_window};
use crate::{
    domain::geometry::Rect,
    infrastructure::{app_icon::AppIcon, screen_areas, tray},
};

const CLASS_NAME: PCWSTR = w!("capta.app");
const TITLE: PCWSTR = w!("capta");
const CAPTURE_HOTKEY: i32 = 1;
const SCREEN_HOTKEY: i32 = 2;
const WINDOW_HOTKEY: i32 = 3;
const PRESET_HOTKEYS: [(i32, HOT_KEY_MODIFIERS); 2] = [(SCREEN_HOTKEY, MOD_SHIFT), (WINDOW_HOTKEY, MOD_ALT)];

const HOTKEY_TAKEN: PCWSTR = w!(
    "A tecla Print Screen já está em uso por outro programa.\n\nNo Windows, desligue Configurações > Acessibilidade > Teclado > \"Usar a tecla Print Screen para abrir a captura de tela\" e abra o capta de novo.\n\nAté lá, clique no ícone dele na bandeja para capturar."
);

struct App {
    taskbar_created: u32,
    kit: Rc<CaptureKit>,
    tray_icon: Option<AppIcon>,
}

pub fn create() -> Result<HWND> {
    let instance = unsafe { GetModuleHandleW(None)?.into() };

    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(app_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };

    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(Error::from_thread());
    }

    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            TITLE,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

pub fn start(window: HWND, kit: CaptureKit) -> Result<()> {
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let tray_icon = AppIcon::for_window(window).ok();
    let icon = tray_icon.as_ref().map(AppIcon::handle);
    let app = Box::new(App { taskbar_created, kit: Rc::new(kit), tray_icon });
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(app) as isize) };
    tray::add(window, icon)?;
    let is_hotkey_free = unsafe { RegisterHotKey(Some(window), CAPTURE_HOTKEY, MOD_NOREPEAT, VK_SNAPSHOT.0.into()) };

    if is_hotkey_free.is_err() {
        unsafe { MessageBoxW(None, HOTKEY_TAKEN, TITLE, MB_ICONWARNING) };
    }

    for (hotkey, modifiers) in PRESET_HOTKEYS {
        let _ = unsafe { RegisterHotKey(Some(window), hotkey, MOD_NOREPEAT | modifiers, VK_SNAPSHOT.0.into()) };
    }

    Ok(())
}

pub fn pump_messages() {
    let mut message = MSG::default();

    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        if settings_window::forward_key(&message) {
            continue;
        }

        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub fn show_error(error: &Error) {
    unsafe { MessageBoxW(None, &HSTRING::from(error.message()), TITLE, MB_ICONERROR) };
}

unsafe extern "system" fn app_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let app = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut App;

    if app.is_null() {
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }

    if message == WM_NCDESTROY {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            drop(Box::from_raw(app));
            return DefWindowProcW(window, message, wparam, lparam);
        }
    }

    let is_handled = unsafe { (*app).handle(window, message, wparam, lparam) };

    match is_handled {
        true => LRESULT(0),
        false => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

impl App {
    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        match message {
            WM_HOTKEY => self.capture(window, preset_for(wparam.0 as i32)),
            tray::TRAY_MESSAGE => self.on_tray(window, lparam.0 as u32),
            WM_DESTROY => quit(window),
            _ if message == self.taskbar_created => {
                let _ = tray::add(window, self.tray_icon.as_ref().map(AppIcon::handle));
            }
            _ => return false,
        }

        true
    }

    fn capture(&self, window: HWND, preset: Option<Rect>) {
        if overlay::open(window, Rc::clone(&self.kit), preset).is_err() {
            tray::announce_capture_failure(window);
        }
    }

    fn on_tray(&self, window: HWND, event: u32) {
        match event {
            WM_LBUTTONUP => self.capture(window, None),
            WM_RBUTTONUP => self.show_menu(window),
            _ => {}
        }
    }

    fn show_menu(&self, window: HWND) {
        match tray::show_menu(window) {
            Ok(tray::CAPTURE_COMMAND) => self.capture(window, None),
            Ok(tray::SETTINGS_COMMAND) => self.open_settings(window),
            Ok(tray::EXIT_COMMAND) => {
                let _ = unsafe { DestroyWindow(window) };
            }
            _ => {}
        }
    }

    fn open_settings(&self, window: HWND) {
        let icon = self.tray_icon.as_ref().map(AppIcon::handle);

        if let Err(error) = settings_window::open(window, Rc::clone(&self.kit), icon) {
            show_error(&error);
        }
    }
}

fn preset_for(hotkey: i32) -> Option<Rect> {
    match hotkey {
        SCREEN_HOTKEY => screen_areas::monitor_under_cursor(),
        WINDOW_HOTKEY => screen_areas::active_window(),
        _ => None,
    }
}

fn quit(window: HWND) {
    tray::remove(window);
    unsafe { PostQuitMessage(0) };
}
