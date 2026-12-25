use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    thread::{self, JoinHandle},
};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use super::{
    explorer,
    kept_drawings::{DrawingsToKeep, KeptDrawings, fingerprint},
    screenshots,
};
use crate::{
    application::ports::{CaptureMemory, DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{geometry::Rect, image::Image, picture::Picture},
};

const COPIES_FOLDER: &str = "copies";

pub type RecycleBin = fn(&[PathBuf]) -> bool;

pub struct KeptCopies {
    folder: PathBuf,
    memory: Rc<dyn CaptureMemory>,
    settings: Rc<dyn SettingsStore>,
    drawings: Rc<KeptDrawings>,
    recycle_bin: RecycleBin,
    writing: RefCell<Vec<JoinHandle<()>>>,
}

impl KeptCopies {
    pub fn new(
        memory: Rc<dyn CaptureMemory>,
        settings: Rc<dyn SettingsStore>,
        drawings: Rc<KeptDrawings>,
    ) -> KeptCopies {
        KeptCopies {
            folder: screenshots::app_data_folder().join(COPIES_FOLDER),
            memory,
            settings,
            drawings,
            recycle_bin: explorer::recycle,
            writing: RefCell::new(Vec::new()),
        }
    }

    #[cfg(test)]
    pub fn in_folder(mut self, folder: PathBuf, recycle_bin: RecycleBin) -> KeptCopies {
        self.folder = folder;
        self.recycle_bin = recycle_bin;

        self
    }

    pub fn count(&self) -> usize {
        self.finished_copies().len()
    }

    pub fn send_to_the_recycle_bin(&self) -> bool {
        self.finish_writing();
        let copies = self.finished_copies();

        if copies.is_empty() {
            return true;
        }

        let marks: Vec<_> = copies.iter().filter_map(|copy| fingerprint(copy)).collect();
        let is_done = (self.recycle_bin)(&copies);
        marks.into_iter().for_each(|copy| self.drawings.forget(copy));

        is_done
    }

    fn finished_copies(&self) -> Vec<PathBuf> {
        self.files().filter(|file| file.is_file() && screenshots::finished_path_of(file).is_none()).collect()
    }

    fn files(&self) -> impl Iterator<Item = PathBuf> {
        let entries = fs::read_dir(&self.folder).into_iter().flatten();

        entries.filter_map(|entry| entry.ok().map(|entry| entry.path()))
    }

    pub fn is_copy(&self, file: &Path) -> bool {
        file.parent() == Some(self.folder.as_path())
    }

    fn delete_the_pushed_off(&self, listed_before: Vec<PathBuf>) {
        let listed = self.memory.recall_captures();
        let is_pushed_off = |file: &PathBuf| self.is_copy(file) && !listed.contains(file);

        for copy in listed_before.into_iter().filter(is_pushed_off) {
            let gone = fingerprint(&copy);
            let _ = fs::remove_file(copy);
            gone.into_iter().for_each(|copy| self.drawings.forget(copy));
        }
    }

    fn delete_the_interrupted(&self) {
        let listed = self.memory.recall_captures();
        let is_forgotten =
            |file: &PathBuf| screenshots::finished_path_of(file).is_some_and(|finished| !listed.contains(&finished));

        for unfinished in self.files().filter(is_forgotten) {
            let _ = fs::remove_file(unfinished);
        }
    }

    pub fn finish_writing(&self) {
        for writing in self.writing.take() {
            let _ = writing.join();
        }
    }

    pub fn keep(&self, picture: &Picture) {
        if !self.settings.load().keeps_copies {
            return;
        }

        let listed = self.memory.recall_captures();

        let Ok(file) = screenshots::free_png_path(&self.folder, |path| listed.iter().any(|listed| listed == path))
        else {
            return;
        };

        self.remember_capture(&file);
        let copy = Image {
            bgra_pixels: picture.image.bgra_pixels.clone(),
            ..picture.image
        };
        let drawings = self.drawings.to_keep(picture);
        let mut writing = self.writing.borrow_mut();
        writing.retain(|writing| !writing.is_finished());
        writing.push(thread::spawn(move || write_in_the_background(&copy, drawings.as_ref(), &file)));
    }
}

impl Drop for KeptCopies {
    fn drop(&mut self) {
        self.finish_writing();
    }
}

fn write_in_the_background(image: &Image, drawings: Option<&DrawingsToKeep>, file: &Path) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };

    if screenshots::write_png(image, file).is_ok() {
        drawings.into_iter().for_each(|drawings| drawings.write_for(file));
    }

    unsafe { CoUninitialize() };
}

impl CaptureMemory for KeptCopies {
    fn recall_captures(&self) -> Vec<PathBuf> {
        self.memory.recall_captures()
    }

    fn remember_capture(&self, file: &Path) {
        let listed_before = self.memory.recall_captures();
        self.memory.remember_capture(file);
        self.delete_the_pushed_off(listed_before);
        self.delete_the_interrupted();
    }
}

pub struct KeepingCopy {
    inner: Rc<dyn Destination>,
    copies: Rc<KeptCopies>,
}

impl KeepingCopy {
    pub fn new(inner: Rc<dyn Destination>, copies: Rc<KeptCopies>) -> KeepingCopy {
        KeepingCopy { inner, copies }
    }
}

impl Destination for KeepingCopy {
    fn deliver(&self, picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let delivery = self.inner.deliver(picture, place);
        self.copies.keep(picture);

        delivery
    }

    fn asks_first(&self) -> bool {
        self.inner.asks_first()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        sync::Arc,
    };

    use super::*;
    use crate::{
        application::ports::SettingsNotSaved,
        domain::{
            geometry::Point,
            picture::{Drawings, Editable},
            recent::{self, KEPT_CAPTURES},
            settings::Settings,
            shapes::{Badge, PALETTE},
        },
    };

    const BIN: &str = "bin";

    struct ListMemory(RefCell<Vec<PathBuf>>);

    impl CaptureMemory for ListMemory {
        fn recall_captures(&self) -> Vec<PathBuf> {
            self.0.borrow().clone()
        }

        fn remember_capture(&self, file: &Path) {
            let files = recent::with_newest(&self.0.borrow(), file.to_path_buf(), KEPT_CAPTURES);
            self.0.replace(files);
        }
    }

    struct Keeping(Cell<bool>);

    impl SettingsStore for Keeping {
        fn load(&self) -> Settings {
            Settings { keeps_copies: self.0.get(), ..Settings::default() }
        }

        fn save(&self, _settings: &Settings) -> Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    struct FixedClipboard(Result<Receipt, DeliveryFailure>);

    impl Destination for FixedClipboard {
        fn deliver(&self, _picture: &Picture, _place: Rect) -> Result<Receipt, DeliveryFailure> {
            match &self.0 {
                Ok(_) => Ok(Receipt::Copied),
                Err(_) => Err(DeliveryFailure::ClipboardBusy),
            }
        }
    }

    struct Bench {
        folder: PathBuf,
        memory: Rc<ListMemory>,
        settings: Rc<Keeping>,
        copies: Rc<KeptCopies>,
        drawings: Rc<KeptDrawings>,
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let folder = std::env::temp_dir().join(format!("capta-test-copies-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            let memory = Rc::new(ListMemory(RefCell::new(Vec::new())));
            let settings = Rc::new(Keeping(Cell::new(true)));

            let drawings = Rc::new(KeptDrawings::in_folder(folder.join("drawings"), memory.clone(), settings.clone()));

            let copies = Rc::new(KeptCopies {
                folder: folder.clone(),
                memory: memory.clone(),
                settings: settings.clone(),
                drawings: drawings.clone(),
                recycle_bin: into_the_bin_beside,
                writing: RefCell::new(Vec::new()),
            });

            Bench { folder, memory, settings, copies, drawings }
        }

        fn copy(&self, clipboard: Result<Receipt, DeliveryFailure>) {
            self.copy_without_waiting(clipboard);
            self.copies.finish_writing();
        }

        fn copy_without_waiting(&self, clipboard: Result<Receipt, DeliveryFailure>) {
            let destination = KeepingCopy::new(Rc::new(FixedClipboard(clipboard)), self.copies.clone());
            let _ = destination.deliver(&Picture::from(pixel()), Rect::default());
        }

        fn files(&self) -> usize {
            fs::read_dir(&self.folder).map_or(0, |entries| entries.count())
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn into_the_bin_beside(files: &[PathBuf]) -> bool {
        files.iter().all(|file| {
            let bin = file.parent().unwrap().join(BIN);

            fs::create_dir_all(&bin).is_ok() && fs::rename(file, bin.join(file.file_name().unwrap())).is_ok()
        })
    }

    fn no_bin(_files: &[PathBuf]) -> bool {
        false
    }

    fn pixel() -> Image {
        Image { width: 1, height: 1, bgra_pixels: vec![0xFF00_0000] }
    }

    #[test]
    fn a_copy_is_kept_as_a_png_and_listed_as_the_newest_capture() {
        let bench = Bench::new("kept");
        bench.copy(Ok(Receipt::Copied));
        let listed = bench.memory.recall_captures();

        assert_eq!(listed.len(), 1);
        assert!(listed[0].exists() && bench.copies.is_copy(&listed[0]));
        assert_eq!(listed[0].extension().unwrap(), "png");
    }

    #[test]
    fn copies_taken_while_the_first_is_still_being_written_each_get_their_own_file() {
        let bench = Bench::new("quick");
        bench.copy_without_waiting(Ok(Receipt::Copied));
        bench.copy_without_waiting(Ok(Receipt::Copied));
        bench.copies.finish_writing();
        let listed = bench.memory.recall_captures();

        assert_eq!(listed.len(), 2);
        assert_ne!(listed[0], listed[1]);
        assert!(listed.iter().all(|file| file.exists()));
        assert_eq!(bench.files(), 2);
    }

    #[test]
    fn tidying_spares_a_listed_copy_still_being_written_and_removes_a_forgotten_one() {
        let bench = Bench::new("unfinished");
        let listed = bench.folder.join("listed.png");
        let (writing, forgotten) = (bench.folder.join("listed.png.capta-tmp"), bench.folder.join("gone.png.capta-tmp"));
        fs::create_dir_all(&bench.folder).unwrap();
        fs::write(&writing, b"half").unwrap();
        fs::write(&forgotten, b"half").unwrap();
        bench.copies.remember_capture(&listed);

        assert!(writing.exists());
        assert!(!forgotten.exists());
    }

    #[test]
    fn a_copy_the_clipboard_refused_is_still_kept() {
        let bench = Bench::new("refused");
        bench.copy(Err(DeliveryFailure::ClipboardBusy));

        assert_eq!((bench.memory.recall_captures().len(), bench.files()), (1, 1));
    }

    #[test]
    fn a_copy_brought_back_from_the_recycle_bin_survives_the_next_one() {
        let bench = Bench::new("restored");
        bench.copy(Ok(Receipt::Copied));
        let file = bench.memory.recall_captures().remove(0);
        let picture = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        bench.copy(Ok(Receipt::Copied));
        fs::write(&file, picture).unwrap();
        bench.copy(Ok(Receipt::Copied));

        assert!(file.exists());
    }

    #[test]
    fn the_drawings_of_a_copy_are_kept_with_it_and_go_away_with_it() {
        let bench = Bench::new("drawn");
        let badge = Badge::new(Point::default(), 4, PALETTE[0], 20);
        let drawings = Drawings { shapes: vec![Rc::new(badge)], ..Drawings::default() };
        let editable = Editable { original: Arc::new(pixel()), drawings };
        let picture = Picture { image: pixel(), editable: Some(Rc::new(editable)) };
        let _ = KeepingCopy::new(Rc::new(FixedClipboard(Ok(Receipt::Copied))), bench.copies.clone())
            .deliver(&picture, Rect::default());
        bench.copies.finish_writing();
        let copy = bench.memory.recall_captures().remove(0);

        assert_eq!(bench.drawings.find(&copy).unwrap().drawings.shapes[0].number(), Some(4));

        bench.settings.0.set(false);
        bench.copies.send_to_the_recycle_bin();

        assert!(!copy.exists());
        assert_eq!(fs::read_dir(bench.folder.join("drawings")).unwrap().count(), 0);
    }

    #[test]
    fn nothing_is_kept_when_copies_are_off() {
        let bench = Bench::new("skipped");
        bench.settings.0.set(false);
        bench.copy(Ok(Receipt::Copied));

        assert!(bench.memory.recall_captures().is_empty());
        assert_eq!(bench.files(), 0);
    }

    #[test]
    fn a_copy_pushed_off_the_list_is_deleted_and_a_saved_file_never_is() {
        let bench = Bench::new("pushed");
        let saved = std::env::temp_dir().join(format!("capta-test-saved-{}.png", std::process::id()));
        fs::write(&saved, b"png").unwrap();

        for _ in 0..KEPT_CAPTURES {
            bench.copy(Ok(Receipt::Copied));
            bench.copies.remember_capture(&saved);
        }

        let listed = bench.memory.recall_captures();
        let mut kept: Vec<PathBuf> = fs::read_dir(&bench.folder).unwrap().map(|entry| entry.unwrap().path()).collect();
        let mut listed_copies: Vec<PathBuf> =
            listed.iter().filter(|file| bench.copies.is_copy(file)).cloned().collect();
        kept.sort();
        listed_copies.sort();

        assert_eq!(kept, listed_copies);
        assert_eq!(kept.len(), KEPT_CAPTURES - 1);
        assert!(saved.exists());
        fs::remove_file(saved).unwrap();
    }

    #[test]
    fn copies_stay_when_the_list_of_captures_is_gone() {
        let bench = Bench::new("list-gone");
        (0..3).for_each(|_| bench.copy(Ok(Receipt::Copied)));
        bench.memory.0.borrow_mut().clear();
        bench.copy(Ok(Receipt::Copied));

        assert_eq!((bench.memory.recall_captures().len(), bench.files()), (1, 4));
    }

    #[test]
    fn turning_copies_off_sends_the_finished_ones_to_the_recycle_bin() {
        let bench = Bench::new("off");
        bench.copy(Ok(Receipt::Copied));
        bench.copy_without_waiting(Ok(Receipt::Copied));
        bench.copies.finish_writing();
        fs::write(bench.folder.join("half.png.capta-tmp"), b"half").unwrap();
        let kept = bench.copies.count();
        bench.settings.0.set(false);
        let is_done = bench.copies.send_to_the_recycle_bin();

        assert_eq!((kept, is_done, bench.copies.count()), (2, true, 0));
        assert_eq!(fs::read_dir(bench.folder.join(BIN)).unwrap().count(), 2);
        assert!(bench.folder.join("half.png.capta-tmp").exists());
    }

    #[test]
    fn copies_the_recycle_bin_refused_are_told_and_stay() {
        let bench = Bench::new("refused-by-the-bin");
        bench.copy(Ok(Receipt::Copied));
        let copies = KeptCopies {
            folder: bench.folder.clone(),
            memory: bench.memory.clone(),
            settings: bench.settings.clone(),
            drawings: bench.drawings.clone(),
            recycle_bin: no_bin,
            writing: RefCell::default(),
        };

        assert!(!copies.send_to_the_recycle_bin());
        assert_eq!(copies.count(), 1);
    }

    #[test]
    fn only_a_file_in_the_copies_folder_is_a_copy() {
        let bench = Bench::new("which");

        assert!(bench.copies.is_copy(&bench.folder.join("Captura.png")));
        assert!(!bench.copies.is_copy(&PathBuf::from("C:\\Capturas\\Captura.png")));
        assert!(!bench.copies.is_copy(&bench.folder.join("inner").join("Captura.png")));
    }
}
