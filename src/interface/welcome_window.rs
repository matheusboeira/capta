use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LRESULT},
        UI::WindowsAndMessaging::{DestroyWindow, SendMessageW, WA_INACTIVE, WM_ACTIVATE},
    },
    core::{PCWSTR, Result, w},
};

use super::{
    AREA_HOTKEY, CaptureKit,
    app_window::{self, RESUME_HOTKEYS},
    dialog::{self, Content},
    messages::low_word,
    window_state::Message,
};
use crate::{
    application::{
        hotkey_recording::has_failed,
        page::{Control, Piece},
        ports::TextMeasure,
        welcome_page::{self, WelcomeState, uses_print_screen},
    },
    domain::{
        geometry::{Scale, Size},
        settings::{DEFAULT_HOTKEYS, PRINT_SCREEN_HOTKEYS, Settings},
        texts::texts,
    },
    infrastructure::{explorer, keys, startup},
};

const CLASS_NAME: PCWSTR = w!("capta.welcome");
const TITLE: &str = "capta";

struct Welcome {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    settings: RefCell<Settings>,
    starts_with_windows: Cell<bool>,
    is_print_screen_taken: Cell<bool>,
}

pub fn register_class() -> Result<()> {
    dialog::register_class::<Welcome>(CLASS_NAME)
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>) -> Result<()> {
    let fonts = Rc::clone(&kit.chrome_fonts);

    let welcome = Welcome {
        app_window,
        settings: RefCell::new(kit.settings.load()),
        kit,
        starts_with_windows: Cell::new(startup::is_on()),
        is_print_screen_taken: Cell::new(false),
    };

    dialog::open(CLASS_NAME, TITLE, welcome, fonts)
}

impl Content for Welcome {
    fn size(&self, scale: Scale) -> Size {
        welcome_page::client_size(scale)
    }

    fn pieces(&self, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
        let settings = self.settings.borrow();

        let state = WelcomeState {
            settings: &settings,
            keycaps: &keys::keycaps(settings.hotkeys[AREA_HOTKEY]),
            starts_with_windows: self.starts_with_windows.get(),
            is_print_screen_taken: self.is_print_screen_taken.get(),
        };

        welcome_page::pieces(&state, texts(settings.language), scale, measure)
    }

    fn activate(&self, window: HWND, control: Control) {
        match control {
            Control::PrintScreen => self.toggle_print_screen(window),
            Control::Startup => self.toggle_startup(window),
            Control::Language(language) => self.change(window, |settings| settings.language = language),
            Control::CloseWindow => {
                let _ = unsafe { DestroyWindow(window) };
            }
            Control::CaptureNow => {
                dialog::vanish(window);
                app_window::ask_running_to_capture();
            }
            _ => {}
        }
    }

    fn handle(&self, message: Message) -> Option<LRESULT> {
        if message.id == WM_ACTIVATE && low_word(message.wparam.0) != WA_INACTIVE && self.is_print_screen_taken.get() {
            self.try_print_screen_again(message.window);
        }

        None
    }
}

impl Welcome {
    fn change(&self, window: HWND, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings.borrow_mut());

        if self.kit.settings.save(&self.settings.borrow()).is_err() {
            let texts = self.kit.texts();
            app_window::announce_failure(self.app_window, texts.settings_not_saved, texts);
        }

        dialog::invalidate(window);
    }

    fn toggle_print_screen(&self, window: HWND) {
        let was_on = uses_print_screen(&self.settings.borrow());
        let hotkeys = [PRINT_SCREEN_HOTKEYS, DEFAULT_HOTKEYS][usize::from(was_on)];
        self.change(window, |settings| settings.hotkeys = hotkeys);
        self.try_print_screen_again(window);

        if self.is_print_screen_taken.get() {
            explorer::open_print_screen_setting();
        }
    }

    fn try_print_screen_again(&self, window: HWND) {
        let failures = unsafe { SendMessageW(self.app_window, RESUME_HOTKEYS, None, None) }.0 as usize;
        let is_taken = uses_print_screen(&self.settings.borrow()) && has_failed(failures, AREA_HOTKEY);
        self.is_print_screen_taken.set(is_taken);
        dialog::invalidate(window);
    }

    fn toggle_startup(&self, window: HWND) {
        if startup::toggle().is_err() {
            let texts = self.kit.texts();
            app_window::announce_failure(self.app_window, texts.startup_failed, texts);
        }

        self.starts_with_windows.set(startup::is_on());
        dialog::invalidate(window);
    }
}
