use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};

use super::CaptureKit;
use crate::{
    domain::{
        geometry::Size,
        image::Image,
        recent::{CAPTURES_IN_THE_MENU, day_and_time_label, size_label},
        settings::Moment,
    },
    infrastructure::{
        captures_reader::{Arriving, read_thumbnails, received},
        popup_menu::Menu,
        saved_captures::SavedCapture,
        tray::{self, RecentEntry},
    },
};

#[derive(Default)]
pub struct RecentMenu {
    files: Vec<PathBuf>,
    entries: Vec<RecentEntry>,
    arriving: RefCell<Option<Arriving<Option<Image>>>>,
}

impl RecentMenu {
    pub fn of(kit: &CaptureKit, today: Moment) -> RecentMenu {
        let newest = kit.saved_captures().take(CAPTURES_IN_THE_MENU);

        let (files, entries) = newest
            .map(|(file, found)| {
                let entry = entry_of(kit, &file, &found, today);

                (file, entry)
            })
            .unzip();

        RecentMenu { files, entries, arriving: RefCell::default() }
    }

    pub fn entries(&self) -> &[RecentEntry] {
        &self.entries
    }

    pub fn file(&self, index: usize) -> Option<&Path> {
        self.files.get(index).map(PathBuf::as_path)
    }

    pub fn read_pictures(&self, frame: Size) {
        self.arriving.borrow_mut().get_or_insert_with(|| read_thumbnails(self.files.clone(), frame));
    }

    pub fn show_what_arrived(&self, menu: &Menu) -> bool {
        let (pictures, has_all) = received(self.arriving.borrow().as_ref());

        for (file, picture) in pictures {
            let index = self.files.iter().position(|shown| *shown == file);

            if let (Some(index), Some(picture)) = (index, picture) {
                tray::show_picture(menu, index, &self.entries[index], picture);
            }
        }

        has_all
    }
}

fn entry_of(kit: &CaptureKit, file: &Path, found: &SavedCapture, today: Moment) -> RecentEntry {
    let texts = kit.texts();
    let kind = texts.capture_kinds[usize::from(kit.kept_copies.is_copy(file))];

    RecentEntry {
        title: day_and_time_label(found.saved_at, today, texts),
        detail: format!("{}, {}", size_label(found.size), kind.to_lowercase()),
    }
}
