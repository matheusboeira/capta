use std::{
    rc::Rc,
    sync::mpsc::{self, Receiver},
    thread,
};

use super::{
    process::release_free_heap_memory,
    text_reader::{read_words, read_words_apart},
};
use crate::{
    application::ports::{Lines, SettingsStore, WordReader},
    domain::{image::Image, settings::Language},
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
    fn read(&self, picture: Image) -> Receiver<Vec<Lines>> {
        let language = self.settings.load().language;
        let (found, coming) = mpsc::channel();

        thread::spawn(move || {
            let _ = found.send(read_by_both(&picture, language));
            drop(picture);
            release_free_heap_memory();
        });

        coming
    }
}

fn read_by_both(picture: &Image, language: Language) -> Vec<Lines> {
    let readings = thread::scope(|scope| {
        let by_windows = scope.spawn(|| read_words(picture, language).ok());
        let by_the_reader = read_words_apart(picture);

        [by_the_reader, by_windows.join().ok().flatten()]
    });

    readings.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::{super::text_reader::tests::written, *};
    use crate::domain::private_data::private_data;

    #[test]
    #[ignore = "needs the reader, or a Windows language with text recognition"]
    fn private_data_on_the_screen_is_found_once_however_many_read_it() {
        let picture = written(&["CPF 123.456.789-00", "ana7@exemplo.com", "Pedido 4521"], 24);

        assert_eq!(private_data(&read_by_both(&picture, Language::Portuguese)).len(), 2);
    }
}
