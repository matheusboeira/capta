use std::{
    cell::RefCell,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    thread::{self, JoinHandle},
    time::SystemTime,
};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use super::{saved_captures, screenshots};
use crate::{
    application::ports::{CaptureMemory, DeliveryFailure, Destination, Overwrite, Receipt, SettingsStore},
    domain::{
        geometry::Rect,
        image::Image,
        picture::{Drawings, Editable, Picture},
        recent::KEPT_CAPTURES,
    },
};

pub const NOTES: &str = "txt";

const DRAWINGS_FOLDER: &str = "drawings";
const ORIGINAL: &str = "png";
const HASH_START: u64 = 0xCBF2_9CE4_8422_2325;
const HASH_PRIME: u64 = 0x0000_0100_0000_01B3;
const END_READ: u64 = 1 << 20;

pub struct KeptDrawings {
    folder: PathBuf,
    memory: Rc<dyn CaptureMemory>,
    settings: Rc<dyn SettingsStore>,
    writing: RefCell<Vec<JoinHandle<()>>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    hash: u64,
    length: u64,
}

pub struct DrawingsToKeep {
    folder: PathBuf,
    original: Arc<Image>,
    notes: String,
}

impl KeptDrawings {
    pub fn new(memory: Rc<dyn CaptureMemory>, settings: Rc<dyn SettingsStore>) -> KeptDrawings {
        KeptDrawings::in_folder(screenshots::app_data_folder().join(DRAWINGS_FOLDER), memory, settings)
    }

    pub fn in_folder(folder: PathBuf, memory: Rc<dyn CaptureMemory>, settings: Rc<dyn SettingsStore>) -> KeptDrawings {
        KeptDrawings { folder, memory, settings, writing: RefCell::new(Vec::new()) }
    }

    pub fn to_keep(&self, picture: &Picture) -> Option<DrawingsToKeep> {
        let editable = picture.editable.as_ref().filter(|_| self.settings.load().keeps_drawings)?;

        Some(DrawingsToKeep {
            folder: self.folder.clone(),
            original: Arc::clone(&editable.original),
            notes: editable.drawings.notes()?,
        })
    }

    pub fn find(&self, file: &Path) -> Option<Editable> {
        self.finish_writing();
        let kept = self.folder.join(fingerprint(file)?.name());
        let drawings = Drawings::from_notes(&fs::read_to_string(kept.with_extension(NOTES)).ok()?)?;
        let original = saved_captures::read(&kept.with_extension(ORIGINAL)).ok()?;

        Some(Editable { original: Arc::new(original), drawings })
    }

    pub fn forget(&self, gone: Fingerprint) {
        self.finish_writing();

        let is_a_twin = |file: &PathBuf| {
            let has_its_length = file.metadata().is_ok_and(|found| found.len() == gone.length);

            has_its_length && fingerprint(file) == Some(gone)
        };

        if !self.memory.recall_captures().iter().any(is_a_twin) {
            remove(&self.folder.join(gone.name()));
        }
    }

    pub fn tidy(&self) {
        self.finish_writing();

        match self.settings.load().keeps_drawings {
            true => remove_leftovers(&self.folder),
            false => _ = fs::remove_dir_all(&self.folder),
        }
    }

    pub fn finish_writing(&self) {
        for writing in self.writing.take() {
            let _ = writing.join();
        }
    }

    fn keep(&self, picture: &Picture, file: &Path) {
        let Some((drawings, fingerprint)) = self.to_keep(picture).zip(fingerprint(file)) else {
            return;
        };

        let mut writing = self.writing.borrow_mut();
        writing.retain(|writing| !writing.is_finished());
        writing.push(thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            drawings.write_as(fingerprint);
            unsafe { CoUninitialize() };
        }));
    }
}

impl Drop for KeptDrawings {
    fn drop(&mut self) {
        self.finish_writing();
    }
}

impl DrawingsToKeep {
    pub fn write_for(&self, file: &Path) {
        if let Some(fingerprint) = fingerprint(file) {
            self.write_as(fingerprint);
        }
    }

    fn write_as(&self, fingerprint: Fingerprint) {
        let kept = self.folder.join(fingerprint.name());
        let notes = kept.with_extension(NOTES);

        if notes.exists() || fs::create_dir_all(&self.folder).is_err() {
            return;
        }

        if screenshots::write_png(&self.original, &kept.with_extension(ORIGINAL)).is_ok() {
            let _ = fs::write(notes, &self.notes);
        }

        remove_the_oldest(&self.folder);
    }
}

impl Fingerprint {
    pub fn name(self) -> String {
        format!("{:016x}-{:x}", self.hash, self.length)
    }
}

pub fn fingerprint(file: &Path) -> Option<Fingerprint> {
    let content = fs::read(file).ok()?;

    Some(Fingerprint { hash: hash_of(&content), length: content.len() as u64 })
}

pub fn fingerprint_of_the_ends(file: &Path) -> Option<Fingerprint> {
    let mut opened = File::open(file).ok()?;
    let length = opened.metadata().ok()?.len();
    let mut ends = Vec::new();
    opened.by_ref().take(END_READ).read_to_end(&mut ends).ok()?;
    opened.seek(SeekFrom::Start(length.saturating_sub(END_READ))).ok()?;
    opened.take(END_READ).read_to_end(&mut ends).ok()?;

    Some(Fingerprint { hash: hash_of(&ends), length })
}

fn hash_of(content: &[u8]) -> u64 {
    content.iter().fold(HASH_START, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(HASH_PRIME))
}

fn remove(kept: &Path) {
    for extension in [NOTES, ORIGINAL] {
        let _ = fs::remove_file(kept.with_extension(extension));
    }
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten();

    entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect()
}

pub fn remove_the_oldest(folder: &Path) {
    let written_at = |file: &PathBuf| -> io::Result<SystemTime> { file.metadata()?.modified() };
    let notes = files_in(folder).into_iter().filter(|file| file.extension().is_some_and(|kind| kind == NOTES));
    let mut kept: Vec<(SystemTime, PathBuf)> =
        notes.filter_map(|file| written_at(&file).ok().map(|written| (written, file))).collect();
    kept.sort_by_key(|(written, _)| std::cmp::Reverse(*written));
    kept.iter().skip(KEPT_CAPTURES).for_each(|(_, file)| remove(file));
}

fn remove_leftovers(folder: &Path) {
    for stray in files_in(folder).iter().filter(|file| !file.with_extension(NOTES).exists()) {
        let _ = fs::remove_file(stray);
    }
}

pub struct KeepingDrawings<F> {
    folder: Rc<F>,
    drawings: Rc<KeptDrawings>,
}

impl<F> KeepingDrawings<F> {
    pub fn new(folder: Rc<F>, drawings: Rc<KeptDrawings>) -> KeepingDrawings<F> {
        KeepingDrawings { folder, drawings }
    }

    fn keep_what_was_saved(&self, picture: &Picture, delivery: &Result<Receipt, DeliveryFailure>) {
        if let Some(file) = delivery.as_ref().ok().and_then(Receipt::file) {
            self.drawings.keep(picture, file);
        }
    }
}

impl<F: Destination> Destination for KeepingDrawings<F> {
    fn deliver(&self, picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let delivery = self.folder.deliver(picture, place);
        self.keep_what_was_saved(picture, &delivery);

        delivery
    }

    fn asks_first(&self) -> bool {
        self.folder.asks_first()
    }
}

impl<F: Overwrite> Overwrite for KeepingDrawings<F> {
    fn write_over(&self, picture: &Picture, file: &Path) -> Result<Receipt, DeliveryFailure> {
        self.drawings.finish_writing();
        let before = fingerprint(file);
        let delivery = self.folder.write_over(picture, file);
        before
            .filter(|before| fingerprint(file) != Some(*before))
            .into_iter()
            .for_each(|before| self.drawings.forget(before));
        self.keep_what_was_saved(picture, &delivery);

        delivery
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::{
        application::ports::SettingsNotSaved,
        domain::{
            backdrop::Backdrop,
            geometry::Point,
            settings::Settings,
            shapes::{Badge, PALETTE},
        },
    };

    struct Listed(RefCell<Vec<PathBuf>>);

    impl CaptureMemory for Listed {
        fn recall_captures(&self) -> Vec<PathBuf> {
            self.0.borrow().clone()
        }

        fn remember_capture(&self, file: &Path) {
            self.0.borrow_mut().push(file.to_path_buf());
        }
    }

    struct Keeping(Cell<bool>);

    impl SettingsStore for Keeping {
        fn load(&self) -> Settings {
            Settings { keeps_drawings: self.0.get(), ..Settings::default() }
        }

        fn save(&self, _settings: &Settings) -> Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    struct OneFile(PathBuf);

    impl Destination for OneFile {
        fn deliver(&self, picture: &Picture, _place: Rect) -> Result<Receipt, DeliveryFailure> {
            self.write_over(picture, &self.0)
        }
    }

    impl Overwrite for OneFile {
        fn write_over(&self, picture: &Picture, file: &Path) -> Result<Receipt, DeliveryFailure> {
            screenshots::write_png(&picture.image, file).unwrap();

            Ok(Receipt::Saved(file.to_path_buf()))
        }
    }

    struct Bench {
        folder: PathBuf,
        file: PathBuf,
        memory: Rc<Listed>,
        settings: Rc<Keeping>,
        drawings: Rc<KeptDrawings>,
        destination: KeepingDrawings<OneFile>,
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let folder = std::env::temp_dir().join(format!("capta-test-drawings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let file = folder.join("saved.png");
            let memory = Rc::new(Listed(RefCell::new(Vec::new())));
            let settings = Rc::new(Keeping(Cell::new(true)));
            let kept = KeptDrawings::in_folder(folder.join("kept"), memory.clone(), settings.clone());
            let drawings = Rc::new(kept);
            let destination = KeepingDrawings::new(Rc::new(OneFile(file.clone())), drawings.clone());

            Bench { folder, file, memory, settings, drawings, destination }
        }

        fn save(&self, picture: &Picture) {
            self.destination.deliver(picture, Rect::default()).unwrap();
            self.drawings.finish_writing();
        }

        fn kept_files(&self) -> usize {
            files_in(&self.folder.join("kept")).len()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn painted(color: u32) -> Image {
        Image { width: 2, height: 1, bgra_pixels: vec![color, 0xFF00_0000] }
    }

    fn picture(color: u32, number: usize) -> Picture {
        let badge = Badge::new(Point::default(), number, PALETTE[0], 20);

        let editable = Editable {
            original: Arc::new(painted(0xFF12_3456)),
            drawings: Drawings {
                shapes: vec![Rc::new(badge)],
                grows: true,
                backdrop: Some(Backdrop::default().with_swatch(4)),
                ..Drawings::default()
            },
        };

        Picture { image: painted(color), editable: Some(Rc::new(editable)) }
    }

    fn number_in(editable: Option<Editable>) -> Option<usize> {
        editable.and_then(|editable| editable.drawings.shapes[0].number())
    }

    #[test]
    fn the_drawings_of_a_saved_file_are_found_even_after_it_is_renamed() {
        let bench = Bench::new("renamed");
        bench.save(&picture(0xFFFF_0000, 7));
        let renamed = bench.folder.join("renamed.png");
        fs::rename(&bench.file, &renamed).unwrap();
        let found = bench.drawings.find(&renamed).unwrap();

        assert_eq!(found.original.bgra_pixels, painted(0xFF12_3456).bgra_pixels);
        assert_eq!(found.drawings.backdrop, Some(Backdrop::default().with_swatch(4)));
        assert_eq!(number_in(Some(found)), Some(7));
    }

    #[test]
    fn a_file_changed_by_another_program_opens_without_drawings() {
        let bench = Bench::new("changed");
        bench.save(&picture(0xFFFF_0000, 7));
        screenshots::write_png(&painted(0xFF00_FF00), &bench.file).unwrap();

        assert!(bench.drawings.find(&bench.file).is_none());
    }

    #[test]
    fn saving_over_a_file_forgets_what_it_had_before() {
        let bench = Bench::new("over");
        bench.save(&picture(0xFFFF_0000, 1));
        bench.destination.write_over(&picture(0xFF00_FF00, 2), &bench.file).unwrap();

        assert_eq!(number_in(bench.drawings.find(&bench.file)), Some(2));
        assert_eq!(bench.kept_files(), 2);

        bench.destination.write_over(&Picture::from(painted(0xFF00_00FF)), &bench.file).unwrap();

        assert!(bench.drawings.find(&bench.file).is_none());
        assert_eq!(bench.kept_files(), 0);
    }

    #[test]
    fn a_deleted_capture_is_forgotten_unless_another_one_listed_is_the_same() {
        let bench = Bench::new("twins");
        bench.save(&picture(0xFFFF_0000, 1));
        let twin = bench.folder.join("twin.png");
        fs::copy(&bench.file, &twin).unwrap();
        bench.memory.remember_capture(&bench.file);
        bench.memory.remember_capture(&twin);
        let gone = fingerprint(&bench.file).unwrap();
        fs::remove_file(&bench.file).unwrap();
        bench.drawings.forget(gone);

        assert_eq!(number_in(bench.drawings.find(&twin)), Some(1));

        fs::remove_file(&twin).unwrap();
        bench.drawings.forget(gone);

        assert_eq!(bench.kept_files(), 0);
    }

    #[test]
    fn turned_off_it_keeps_nothing_and_removes_what_it_had() {
        let bench = Bench::new("off");
        bench.save(&picture(0xFFFF_0000, 1));
        bench.settings.0.set(false);
        bench.drawings.tidy();

        assert_eq!(bench.kept_files(), 0);

        bench.save(&picture(0xFF00_FF00, 2));

        assert_eq!(bench.kept_files(), 0);
    }

    #[test]
    fn only_the_newest_are_kept_and_an_original_with_no_drawings_is_swept_away() {
        let bench = Bench::new("limit");

        for index in 0..KEPT_CAPTURES + 3 {
            bench.save(&picture(0xFF00_0000 | (index as u32 + 1), index));
        }

        let stray = bench.folder.join("kept").join("stray.png");
        fs::write(&stray, b"half").unwrap();
        bench.drawings.tidy();

        assert!(!stray.exists());
        assert_eq!(bench.kept_files(), 2 * KEPT_CAPTURES);
        assert_eq!(number_in(bench.drawings.find(&bench.file)), Some(KEPT_CAPTURES + 2));
    }
}
