use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};

use super::CaptureKit;
use crate::{
    application::{recording::clock, video_card::megabytes},
    domain::{
        geometry::Size,
        image::Image,
        recent::{CAPTURES_IN_THE_MENU, RECORDINGS_IN_THE_MENU, day_and_time_label, size_label},
        settings::Moment,
        texts::Texts,
    },
    infrastructure::{
        captures_reader::{Arriving, read_thumbnails, received},
        popup_menu::{Menu, PictureWords},
        recent_recordings::SavedRecording,
        saved_captures::SavedCapture,
        tray::{self, Recent},
    },
};

#[derive(Default)]
struct RecentList {
    files: Vec<PathBuf>,
    pictures: Vec<PathBuf>,
    words: Vec<PictureWords>,
}

impl RecentList {
    fn add(&mut self, file: PathBuf, picture: PathBuf, words: PictureWords) {
        self.files.push(file);
        self.pictures.push(picture);
        self.words.push(words);
    }

    fn place_of(&self, picture: &Path) -> Option<usize> {
        self.pictures.iter().position(|shown| shown == picture)
    }
}

#[derive(Default)]
pub struct RecentMenu {
    captures: RecentList,
    recordings: RecentList,
    arriving: RefCell<Option<Arriving<Option<Image>>>>,
}

impl RecentMenu {
    pub fn of(kit: &CaptureKit, today: Moment) -> RecentMenu {
        let mut menu = RecentMenu::default();

        for (file, found) in kit.saved_captures().take(CAPTURES_IN_THE_MENU) {
            let words = words_of_a_capture(kit, &file, &found, today);
            menu.captures.add(file.clone(), file, words);
        }

        for recording in kit.recent_recordings.saved().take(RECORDINGS_IN_THE_MENU) {
            let words = words_of_a_recording(&recording, today, kit.texts());
            let cover = kit.recent_recordings.cover_of(&recording.file);
            menu.recordings.add(recording.file, cover, words);
        }

        menu
    }

    pub fn captures(&self) -> &[PictureWords] {
        &self.captures.words
    }

    pub fn recordings(&self) -> &[PictureWords] {
        &self.recordings.words
    }

    pub fn file(&self, picked: Recent) -> Option<&Path> {
        let file = match picked {
            Recent::Capture(index) => self.captures.files.get(index),
            Recent::Recording(index) => self.recordings.files.get(index),
        };

        file.map(PathBuf::as_path)
    }

    pub fn read_pictures(&self, frame: Size) {
        let pictures = || [self.captures.pictures.as_slice(), &self.recordings.pictures].concat();

        self.arriving.borrow_mut().get_or_insert_with(|| read_thumbnails(pictures(), frame));
    }

    pub fn show_what_arrived(&self, menu: &Menu) -> bool {
        let (pictures, has_all) = received(self.arriving.borrow().as_ref());

        for (file, picture) in pictures {
            if let (Some((place, words)), Some(picture)) = (self.row_of(&file), picture) {
                tray::show_picture(menu, place, words, picture);
            }
        }

        has_all
    }

    fn row_of(&self, picture: &Path) -> Option<(Recent, &PictureWords)> {
        let capture = self.captures.place_of(picture).map(|at| (Recent::Capture(at), &self.captures.words[at]));

        capture
            .or_else(|| self.recordings.place_of(picture).map(|at| (Recent::Recording(at), &self.recordings.words[at])))
    }
}

fn words_of_a_capture(kit: &CaptureKit, file: &Path, found: &SavedCapture, today: Moment) -> PictureWords {
    let texts = kit.texts();
    let kind = texts.capture_kinds[usize::from(kit.kept_copies.is_copy(file))];

    PictureWords {
        title: day_and_time_label(found.saved_at, today, texts),
        detail: format!("{}, {}", size_label(found.size), kind.to_lowercase()),
        badge: None,
    }
}

fn words_of_a_recording(recording: &SavedRecording, today: Moment, texts: &Texts) -> PictureWords {
    PictureWords {
        title: day_and_time_label(recording.saved_at, today, texts),
        detail: format!("{}, {}", size_label(recording.size), megabytes(recording.bytes, texts)),
        badge: Some(clock(recording.length)),
    }
}
