pub mod app_window;
mod chrome_painter;
mod messages;
pub mod overlay;
mod settings_painter;
pub mod settings_window;

use std::rc::Rc;

use crate::{
    application::{delivery::Destinations, ports::SettingsStore},
    domain::texts::{Texts, texts},
    infrastructure::fonts::Fonts,
};

pub struct CaptureKit {
    pub settings: Rc<dyn SettingsStore>,
    pub destinations: Destinations,
    pub text_fonts: Rc<Fonts>,
    pub chrome_fonts: Rc<Fonts>,
}

impl CaptureKit {
    pub fn texts(&self) -> &'static Texts {
        texts(self.settings.load().language)
    }
}
