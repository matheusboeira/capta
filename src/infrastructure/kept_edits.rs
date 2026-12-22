use std::{
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use super::{
    kept_drawings::{NOTES, fingerprint_of_the_ends, remove_the_oldest},
    screenshots,
};
use crate::{
    application::ports::{EditMemory, EditOrder, Recollection, SettingsStore},
    domain::kept_edit::KeptEdit,
};

const EDITS_FOLDER: &str = "edits";

pub struct KeptEdits {
    folder: PathBuf,
    settings: Rc<dyn SettingsStore>,
}

impl KeptEdits {
    pub fn new(settings: Rc<dyn SettingsStore>) -> KeptEdits {
        KeptEdits::in_folder(screenshots::app_data_folder().join(EDITS_FOLDER), settings)
    }

    pub fn in_folder(folder: PathBuf, settings: Rc<dyn SettingsStore>) -> KeptEdits {
        KeptEdits { folder, settings }
    }

    fn notes_of(&self, video: &Path) -> Option<PathBuf> {
        let fingerprint = fingerprint_of_the_ends(video)?;

        Some(self.folder.join(fingerprint.name()).with_extension(NOTES))
    }

    fn found(&self, video: &Path) -> Option<KeptEdit> {
        KeptEdit::from_notes(&fs::read_to_string(self.notes_of(video)?).ok()?)
    }
}

impl EditMemory for KeptEdits {
    fn remember(&self, edited: &Path, order: &EditOrder) {
        if !self.settings.load().keeps_drawings {
            return;
        }

        let notes = bytes_of(&order.video).and_then(|bytes| {
            let kept = KeptEdit {
                video: order.video.clone(),
                bytes,
                is_silent: order.is_silent,
                montage: order.montage.clone(),
            };

            kept.notes()
        });

        let Some((file, notes)) = self.notes_of(edited).zip(notes) else {
            return;
        };

        let _ = fs::create_dir_all(&self.folder);
        let _ = fs::write(file, notes);
        remove_the_oldest(&self.folder);
    }

    fn recall(&self, file: &Path) -> Recollection {
        let Some(KeptEdit { video, bytes, is_silent, montage }) = self.found(file) else {
            return Recollection::Nothing;
        };

        if bytes_of(&video) != Some(bytes) {
            return Recollection::OriginalGone;
        }

        Recollection::Edit {
            edited: file.to_path_buf(),
            order: EditOrder { video, montage, is_silent },
        }
    }

    fn tidy(&self) {
        if !self.settings.load().keeps_drawings {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }
}

fn bytes_of(video: &Path) -> Option<u64> {
    video.metadata().ok().map(|found| found.len())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::{
        application::ports::SettingsNotSaved,
        domain::{montage::Montage, recent::KEPT_CAPTURES, settings::Settings},
    };

    const LENGTH: i64 = 8_000;
    const LARGE: usize = 5 << 20;

    struct Keeping(Cell<bool>);

    impl SettingsStore for Keeping {
        fn load(&self) -> Settings {
            Settings { keeps_drawings: self.0.get(), ..Settings::default() }
        }

        fn save(&self, _settings: &Settings) -> Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    struct Bench {
        folder: PathBuf,
        settings: Rc<Keeping>,
        edits: KeptEdits,
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let folder = std::env::temp_dir().join(format!("capta-test-edits-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("take.mp4"), b"the recording").unwrap();
            fs::write(folder.join("edited.mp4"), vec![7; LARGE]).unwrap();
            let settings = Rc::new(Keeping(Cell::new(true)));
            let edits = KeptEdits::in_folder(folder.join("kept"), settings.clone());

            Bench { folder, settings, edits }
        }

        fn file(&self, name: &str) -> PathBuf {
            self.folder.join(name)
        }

        fn remember(&self, edited: &str) {
            let order = EditOrder {
                video: self.file("take.mp4"),
                montage: Montage::whole(LENGTH),
                is_silent: true,
            };

            self.edits.remember(&self.file(edited), &order);
        }

        fn recalled(&self, name: &str) -> &'static str {
            match self.edits.recall(&self.file(name)) {
                Recollection::Nothing => "nothing",
                Recollection::Edit { .. } => "edit",
                Recollection::OriginalGone => "original gone",
            }
        }

        fn kept_files(&self) -> usize {
            fs::read_dir(self.folder.join("kept")).map_or(0, |files| files.count())
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn an_edited_video_brings_its_edit_back_even_after_it_is_renamed() {
        let bench = Bench::new("renamed");
        bench.remember("edited.mp4");
        let renamed = bench.file("sent to Ana.mp4");
        fs::rename(bench.file("edited.mp4"), &renamed).unwrap();

        let Recollection::Edit { edited, order } = bench.edits.recall(&renamed) else {
            panic!("the edit was not found");
        };

        assert_eq!((edited, order.video, order.is_silent), (renamed, bench.file("take.mp4"), true));
        assert!(order.montage.is_same_as(&Montage::whole(LENGTH)));
    }

    #[test]
    fn a_video_changed_at_either_end_or_in_length_and_the_recording_itself_have_no_edit() {
        let bench = Bench::new("changed");
        bench.remember("edited.mp4");
        assert_eq!(bench.recalled("take.mp4"), "nothing");

        for place in [0, LARGE - 1] {
            let mut content = vec![7; LARGE];
            content[place] = 8;
            fs::write(bench.file("edited.mp4"), content).unwrap();
            assert_eq!(bench.recalled("edited.mp4"), "nothing", "{place}");
        }

        fs::write(bench.file("edited.mp4"), vec![7; LARGE + 1]).unwrap();
        assert_eq!(bench.recalled("edited.mp4"), "nothing");
    }

    #[test]
    fn an_edit_whose_recording_changed_or_is_gone_says_so() {
        let bench = Bench::new("original");
        bench.remember("edited.mp4");
        fs::write(bench.file("take.mp4"), b"another recording").unwrap();
        assert_eq!(bench.recalled("edited.mp4"), "original gone");

        fs::remove_file(bench.file("take.mp4")).unwrap();
        assert_eq!(bench.recalled("edited.mp4"), "original gone");
    }

    #[test]
    fn turned_off_it_keeps_nothing_and_removes_what_it_had() {
        let bench = Bench::new("off");
        bench.remember("edited.mp4");
        bench.edits.tidy();
        assert_eq!(bench.kept_files(), 1);

        bench.settings.0.set(false);
        bench.edits.tidy();
        assert_eq!(bench.kept_files(), 0);

        bench.remember("edited.mp4");
        assert_eq!(bench.kept_files(), 0);
    }

    #[test]
    fn only_the_newest_are_kept() {
        let bench = Bench::new("limit");

        for index in 0..KEPT_CAPTURES + 3 {
            fs::write(bench.file("small.mp4"), index.to_string()).unwrap();
            bench.remember("small.mp4");
        }

        assert_eq!(bench.kept_files(), KEPT_CAPTURES);
        assert_eq!(bench.recalled("small.mp4"), "edit");
    }
}
