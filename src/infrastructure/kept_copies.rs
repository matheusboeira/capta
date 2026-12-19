use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    thread::{self, JoinHandle},
};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use super::screenshots;
use crate::{
    application::ports::{CaptureMemory, DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{geometry::Rect, image::Image},
};

const COPIES_FOLDER: &str = "copies";

pub struct KeptCopies {
    folder: PathBuf,
    memory: Rc<dyn CaptureMemory>,
    settings: Rc<dyn SettingsStore>,
    writing: RefCell<Vec<JoinHandle<()>>>,
}

impl KeptCopies {
    pub fn new(memory: Rc<dyn CaptureMemory>, settings: Rc<dyn SettingsStore>) -> KeptCopies {
        KeptCopies {
            folder: screenshots::app_data_folder().join(COPIES_FOLDER),
            memory,
            settings,
            writing: RefCell::new(Vec::new()),
        }
    }

    pub fn is_copy(&self, file: &Path) -> bool {
        file.parent() == Some(self.folder.as_path())
    }

    pub fn tidy(&self) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };

        let listed = self.listed_copies();
        let files = entries.filter_map(|entry| entry.ok().map(|entry| entry.path()));
        let is_kept = |file: &PathBuf| {
            listed.contains(file) || screenshots::finished_path_of(file).is_some_and(|done| listed.contains(&done))
        };

        for stale in files.filter(|file| !is_kept(file)) {
            let _ = fs::remove_file(stale);
        }
    }

    fn listed_copies(&self) -> Vec<PathBuf> {
        match self.settings.load().keeps_copies {
            true => self.memory.recall_captures(),
            false => Vec::new(),
        }
    }

    pub fn finish_writing(&self) {
        for writing in self.writing.take() {
            let _ = writing.join();
        }
    }

    fn keep(&self, image: &Image) {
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
            width: image.width,
            height: image.height,
            bgra_pixels: image.bgra_pixels.clone(),
        };
        let mut writing = self.writing.borrow_mut();
        writing.retain(|writing| !writing.is_finished());
        writing.push(thread::spawn(move || write_in_the_background(&copy, &file)));
    }
}

impl Drop for KeptCopies {
    fn drop(&mut self) {
        self.finish_writing();
    }
}

fn write_in_the_background(image: &Image, file: &Path) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _ = screenshots::write_png(image, file);
    unsafe { CoUninitialize() };
}

impl CaptureMemory for KeptCopies {
    fn recall_captures(&self) -> Vec<PathBuf> {
        self.memory.recall_captures()
    }

    fn remember_capture(&self, file: &Path) {
        self.memory.remember_capture(file);
        self.tidy();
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
    fn deliver(&self, image: &Image, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let delivery = self.inner.deliver(image, place);
        self.copies.keep(image);

        delivery
    }

    fn asks_first(&self) -> bool {
        self.inner.asks_first()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::{
        application::ports::SettingsNotSaved,
        domain::{
            recent::{self, KEPT_CAPTURES},
            settings::Settings,
        },
    };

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
        fn deliver(&self, _image: &Image, _place: Rect) -> Result<Receipt, DeliveryFailure> {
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
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let folder = std::env::temp_dir().join(format!("capta-test-copies-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            let memory = Rc::new(ListMemory(RefCell::new(Vec::new())));
            let settings = Rc::new(Keeping(Cell::new(true)));

            let copies = Rc::new(KeptCopies {
                folder: folder.clone(),
                memory: memory.clone(),
                settings: settings.clone(),
                writing: RefCell::new(Vec::new()),
            });

            Bench { folder, memory, settings, copies }
        }

        fn copy(&self, clipboard: Result<Receipt, DeliveryFailure>) {
            self.copy_without_waiting(clipboard);
            self.copies.finish_writing();
        }

        fn copy_without_waiting(&self, clipboard: Result<Receipt, DeliveryFailure>) {
            let destination = KeepingCopy::new(Rc::new(FixedClipboard(clipboard)), self.copies.clone());
            let _ = destination.deliver(&pixel(), Rect::default());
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
    fn turning_copies_off_deletes_the_kept_ones() {
        let bench = Bench::new("off");
        bench.copy(Ok(Receipt::Copied));
        bench.copy(Ok(Receipt::Copied));
        bench.settings.0.set(false);
        bench.copies.tidy();

        assert_eq!(bench.files(), 0);
    }

    #[test]
    fn only_a_file_in_the_copies_folder_is_a_copy() {
        let bench = Bench::new("which");

        assert!(bench.copies.is_copy(&bench.folder.join("Captura.png")));
        assert!(!bench.copies.is_copy(&PathBuf::from("C:\\Capturas\\Captura.png")));
        assert!(!bench.copies.is_copy(&bench.folder.join("inner").join("Captura.png")));
    }
}
