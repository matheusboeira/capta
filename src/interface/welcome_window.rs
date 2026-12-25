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
        settings::{DEFAULT_HOTKEYS, Hotkeys, PRINT_SCREEN_HOTKEYS, Settings, Startup},
        texts::texts,
    },
    infrastructure::{explorer, keys, screenshots, startup},
};

const CLASS_NAME: PCWSTR = w!("capta.welcome");
const TITLE: &str = "capta";

struct Welcome {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    settings: RefCell<Settings>,
    startup: Cell<Startup>,
    is_waiting_for_print_screen: Cell<bool>,
}

pub fn register_class() -> Result<()> {
    dialog::register_class::<Welcome>(CLASS_NAME)
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>) -> Result<()> {
    let fonts = Rc::clone(&kit.chrome_fonts);

    dialog::open(CLASS_NAME, TITLE, Welcome::new(app_window, kit), fonts)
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
            shortcut: &keys::label(settings.hotkeys[AREA_HOTKEY]),
            startup: self.startup.get(),
            is_waiting_for_print_screen: self.is_waiting_for_print_screen.get(),
            now: screenshots::now(),
        };

        welcome_page::pieces(&state, texts(settings.language), scale, measure)
    }

    fn activate(&self, window: HWND, control: Control) {
        match control {
            Control::PrintScreen => self.toggle_print_screen(window),
            Control::Startup => self.toggle_startup(window),
            Control::OpenStartupSetting => explorer::open_startup_setting(),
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
        if message.id == WM_ACTIVATE && low_word(message.wparam.0) != WA_INACTIVE {
            self.see_what_windows_changed(message.window);
        }

        None
    }
}

impl Welcome {
    fn new(app_window: HWND, kit: Rc<CaptureKit>) -> Welcome {
        Welcome {
            app_window,
            settings: RefCell::new(kit.settings.load()),
            kit,
            startup: Cell::new(startup::state()),
            is_waiting_for_print_screen: Cell::new(false),
        }
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.kit.settings.load();
        change(&mut settings);
        self.settings.replace(settings);

        if self.kit.settings.save(&self.settings.borrow()).is_err() {
            let texts = self.kit.texts();
            app_window::announce_failure(self.app_window, texts.settings_not_saved, texts);
        }

        dialog::invalidate(window);
    }

    fn see_what_windows_changed(&self, window: HWND) {
        self.startup.set(startup::state());
        dialog::invalidate(window);

        if self.is_waiting_for_print_screen.get() {
            self.take_print_screen(window);
        }
    }

    fn toggle_print_screen(&self, window: HWND) {
        dialog::invalidate(window);

        if self.is_waiting_for_print_screen.replace(false) {
            return;
        }

        if uses_print_screen(&self.settings.borrow()) {
            self.use_hotkeys(window, DEFAULT_HOTKEYS);
            return;
        }

        self.take_print_screen(window);

        if self.is_waiting_for_print_screen.get() {
            explorer::open_print_screen_setting();
        }
    }

    fn take_print_screen(&self, window: HWND) {
        let former = self.kit.settings.load().hotkeys;
        let is_taken = has_failed(self.use_hotkeys(window, PRINT_SCREEN_HOTKEYS), AREA_HOTKEY);

        if is_taken {
            self.use_hotkeys(window, former);
        }

        self.is_waiting_for_print_screen.set(is_taken);
    }

    fn use_hotkeys(&self, window: HWND, hotkeys: Hotkeys) -> usize {
        self.change(window, |settings| settings.hotkeys = hotkeys);

        unsafe { SendMessageW(self.app_window, RESUME_HOTKEYS, None, None) }.0 as usize
    }

    fn toggle_startup(&self, window: HWND) {
        if startup::toggle().is_err() {
            let texts = self.kit.texts();
            app_window::announce_failure(self.app_window, texts.startup_failed, texts);
        }

        self.startup.set(startup::state());
        dialog::invalidate(window);
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::DefWindowProcW,
    };

    use super::*;
    use crate::{
        application::ports::SettingsStore,
        domain::settings::Language,
        interface::settings_window::tests::{SharedSettings, app_window_with, kit},
    };

    #[test]
    fn choosing_the_language_keeps_what_another_window_changed() {
        register_class().unwrap();
        let store = Rc::new(SharedSettings(RefCell::new(Settings::default())));
        let kit = Rc::new(CaptureKit { settings: store.clone(), ..kit() });
        let fonts = Rc::clone(&kit.chrome_fonts);
        let window = dialog::create(CLASS_NAME, TITLE, Welcome::new(HWND::default(), kit), fonts).unwrap();
        let welcome = dialog::content_of::<Welcome>(window).unwrap();
        store.0.borrow_mut().notifies = false;
        welcome.activate(window, Control::Language(Language::English));
        let saved = store.0.borrow().clone();
        unsafe { DestroyWindow(window).unwrap() };

        assert_eq!((saved.language, saved.notifies), (Language::English, false));
    }

    unsafe extern "system" fn with_print_screen_taken(
        window: HWND,
        id: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match id {
            RESUME_HOTKEYS => LRESULT(1 << AREA_HOTKEY),
            _ => unsafe { DefWindowProcW(window, id, wparam, lparam) },
        }
    }

    #[test]
    fn the_old_keys_stay_until_windows_lets_print_screen_go() {
        let store = Rc::new(SharedSettings::default());
        let kit = Rc::new(CaptureKit { settings: store.clone(), ..kit() });
        let app_window = app_window_with(with_print_screen_taken);
        let mut welcome = Welcome::new(app_window, kit);
        welcome.take_print_screen(HWND::default());
        let while_taken = (welcome.is_waiting_for_print_screen.get(), store.load().hotkeys);
        unsafe { DestroyWindow(app_window).unwrap() };
        welcome.app_window = HWND::default();
        welcome.see_what_windows_changed(HWND::default());

        assert_eq!(while_taken, (true, DEFAULT_HOTKEYS));
        assert_eq!((welcome.is_waiting_for_print_screen.get(), store.load().hotkeys), (false, PRINT_SCREEN_HOTKEYS));
    }

    #[test]
    fn a_second_press_while_waiting_gives_up_on_print_screen() {
        let store = Rc::new(SharedSettings::default());
        let kit = Rc::new(CaptureKit { settings: store.clone(), ..kit() });
        let welcome = Welcome::new(HWND::default(), kit);
        welcome.is_waiting_for_print_screen.set(true);
        welcome.toggle_print_screen(HWND::default());

        assert_eq!((welcome.is_waiting_for_print_screen.get(), store.load().hotkeys), (false, DEFAULT_HOTKEYS));
    }
}
