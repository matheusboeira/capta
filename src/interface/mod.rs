pub mod app_window;
mod chrome_painter;
mod messages;
pub mod overlay;
pub mod pin_window;
mod settings_painter;
pub mod settings_window;
mod window_state;

use std::rc::Rc;

use crate::{
    application::{
        delivery::Destinations,
        ports::{AreaMemory, CaptureMemory, ChoiceMemory, SettingsStore},
    },
    domain::texts::{Texts, texts},
    infrastructure::{fonts::Fonts, keys},
};

pub const AREA_HOTKEY: usize = 0;
pub use crate::domain::texts::PLACEHOLDER;

pub struct CaptureKit {
    pub settings: Rc<dyn SettingsStore>,
    pub recent_areas: Rc<dyn AreaMemory>,
    pub recent_captures: Rc<dyn CaptureMemory>,
    pub last_choices: Rc<dyn ChoiceMemory>,
    pub destinations: Destinations,
    pub text_fonts: Rc<Fonts>,
    pub chrome_fonts: Rc<Fonts>,
}

impl CaptureKit {
    pub fn texts(&self) -> &'static Texts {
        texts(self.settings.load().language)
    }

    pub fn capture_shortcut(&self) -> String {
        keys::label(self.settings.load().hotkeys[AREA_HOTKEY])
    }

    pub fn compact_capture_shortcut(&self) -> String {
        keys::compact_label(self.settings.load().hotkeys[AREA_HOTKEY])
    }

    pub fn tray_tooltip(&self) -> String {
        self.texts().tray_tooltip.replace(PLACEHOLDER, &self.capture_shortcut())
    }
}
