use std::{cell::RefCell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
                GetWindowLongPtrW, MB_ICONERROR, MB_ICONWARNING, MSG, MessageBoxW, PostQuitMessage, RegisterClassExW,
                RegisterWindowMessageW, SetWindowLongPtrW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
                WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_LBUTTONUP, WM_NCDESTROY, WM_RBUTTONUP,
                WM_SETTINGCHANGE, WNDCLASSEXW,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use super::{AREA_HOTKEY, CaptureKit, PLACEHOLDER, messages::low_word, overlay, settings_window};
use crate::{
    domain::{
        geometry::Rect,
        settings::{DEFAULT_HOTKEYS, Hotkey},
    },
    infrastructure::{app_icon::AppIcon, keys, screen_areas, tray},
};

pub const PAUSE_HOTKEYS: u32 = WM_APP + 2;
pub const RESUME_HOTKEYS: u32 = WM_APP + 3;

const CLASS_NAME: PCWSTR = w!("capta.app");
const TITLE: PCWSTR = w!("capta");
const AREA_HOTKEY_ID: i32 = 1;
const SCREEN_HOTKEY_ID: i32 = 2;
const WINDOW_HOTKEY_ID: i32 = 3;
const HOTKEY_IDS: [i32; 3] = [AREA_HOTKEY_ID, SCREEN_HOTKEY_ID, WINDOW_HOTKEY_ID];

struct App {
    taskbar_created: u32,
    kit: Rc<CaptureKit>,
    tray_icon: RefCell<Option<AppIcon>>,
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
    tray::add(window, icon, &kit.tray_tooltip())?;
    let settings = kit.settings.load();
    let texts = kit.texts();
    let app = Box::new(App {
        taskbar_created,
        kit: Rc::new(kit),
        tray_icon: RefCell::new(tray_icon),
    });
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(app) as isize) };
    let failures = register_hotkeys(window, &settings.hotkeys);

    if has_failed(failures, AREA_HOTKEY) {
        let area = settings.hotkeys[AREA_HOTKEY];

        let warning = match area == DEFAULT_HOTKEYS[AREA_HOTKEY] {
            true => texts.hotkey_taken.into(),
            false => texts.hotkey_in_use.replace(PLACEHOLDER, &keys::label(area)),
        };

        unsafe { MessageBoxW(None, &HSTRING::from(warning), TITLE, MB_ICONWARNING) };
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

    let handled = unsafe { (*app).handle(window, message, wparam, lparam) };

    handled.unwrap_or_else(|| unsafe { DefWindowProcW(window, message, wparam, lparam) })
}

impl App {
    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_HOTKEY => self.capture(window, preset_for(wparam.0 as i32)),
            tray::TRAY_MESSAGE => self.on_tray(window, lparam.0 as u32),
            WM_DPICHANGED => self.fit_tray_icon(window, low_word(wparam.0)),
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => self.fit_tray_icon(window, unsafe { GetDpiForWindow(window) }),
            PAUSE_HOTKEYS => unregister_hotkeys(window),
            RESUME_HOTKEYS => return Some(LRESULT(self.resume_hotkeys(window) as isize)),
            WM_DESTROY => quit(window),
            _ if message == self.taskbar_created => {
                let icon = self.tray_icon.borrow().as_ref().map(AppIcon::handle);
                let _ = tray::add(window, icon, &self.kit.tray_tooltip());
            }
            _ => return None,
        }

        Some(LRESULT(0))
    }

    fn resume_hotkeys(&self, window: HWND) -> usize {
        unregister_hotkeys(window);
        let failures = register_hotkeys(window, &self.kit.settings.load().hotkeys);
        tray::retitle(window, &self.kit.tray_tooltip());

        failures
    }

    fn capture(&self, window: HWND, preset: Option<Rect>) {
        if overlay::open(window, Rc::clone(&self.kit), preset).is_err() {
            tray::announce_capture_failure(window, self.kit.texts());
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
        match tray::show_menu(window, self.kit.texts(), &self.kit.capture_shortcut()) {
            Ok(tray::CAPTURE_COMMAND) => self.capture(window, None),
            Ok(tray::SETTINGS_COMMAND) => self.open_settings(window),
            Ok(tray::EXIT_COMMAND) => {
                let _ = unsafe { DestroyWindow(window) };
            }
            _ => {}
        }
    }

    fn open_settings(&self, window: HWND) {
        if let Err(error) = settings_window::open(window, Rc::clone(&self.kit)) {
            show_error(&error);
        }
    }

    fn fit_tray_icon(&self, window: HWND, dpi: u32) {
        if self.tray_icon.borrow().as_ref().is_some_and(|icon| icon.fits(dpi)) {
            return;
        }

        let Ok(icon) = AppIcon::for_dpi(dpi) else {
            return;
        };

        tray::change_icon(window, icon.handle());
        self.tray_icon.replace(Some(icon));
    }
}

fn preset_for(hotkey: i32) -> Option<Rect> {
    match hotkey {
        SCREEN_HOTKEY_ID => screen_areas::monitor_under_cursor(),
        WINDOW_HOTKEY_ID => screen_areas::active_window(),
        _ => None,
    }
}

fn register_hotkeys(window: HWND, hotkeys: &[Hotkey; 3]) -> usize {
    let pairs = HOTKEY_IDS.into_iter().zip(hotkeys).enumerate();
    let failed = pairs.filter(|(_, (id, hotkey))| register(window, *id, **hotkey).is_err());

    failed.fold(0, |failures, (index, _)| failures | 1 << index)
}

fn register(window: HWND, id: i32, hotkey: Hotkey) -> Result<()> {
    unsafe { RegisterHotKey(Some(window), id, keys::modifiers_of(hotkey), hotkey.key.into()) }
}

fn unregister_hotkeys(window: HWND) {
    for id in HOTKEY_IDS {
        let _ = unsafe { UnregisterHotKey(Some(window), id) };
    }
}

pub fn has_failed(failures: usize, index: usize) -> bool {
    failures & 1 << index != 0
}

fn quit(window: HWND) {
    tray::remove(window);
    unsafe { PostQuitMessage(0) };
}
