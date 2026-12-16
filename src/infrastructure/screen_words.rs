use std::{
    rc::Rc,
    sync::mpsc::{self, Receiver},
    thread,
};

use super::text_reader::read_words;
use crate::{
    application::ports::{Lines, SettingsStore, WordReader},
    domain::image::Image,
};

pub struct ScreenWords {
    settings: Rc<dyn SettingsStore>,
}

impl ScreenWords {
    pub fn new(settings: Rc<dyn SettingsStore>) -> ScreenWords {
        ScreenWords { settings }
    }
}

impl WordReader for ScreenWords {
    fn read(&self, picture: Image) -> Receiver<Lines> {
        let language = self.settings.load().language;
        let (found, coming) = mpsc::channel();

        thread::spawn(move || {
            let _ = found.send(read_words(&picture, language).unwrap_or_default());
        });

        coming
    }
}
