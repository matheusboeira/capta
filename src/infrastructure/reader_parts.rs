use std::{
    cell::{Cell, RefCell},
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
};

use super::{
    release_feed::Download,
    screenshots,
    signature::{SHA256_BYTES, Sha256},
};
use crate::{
    application::ports::ReaderInstaller,
    domain::reader_parts::{PartStatus, READER, READER_PARTS, ReaderPart},
};

const READER_FOLDER: &str = "reader";
const RELEASE_URL: &str = "https://github.com/matheusboeira/capta/releases/download/reader-1";
const LOCAL_PARTS_FOLDER: &str = "reader-parts";
const UNFINISHED_SUFFIX: &str = ".part";
const CHUNK_BYTES: usize = 64 * 1024;

type Source = Arc<dyn Fn(&str) -> Option<Box<dyn Read>> + Send + Sync>;

pub struct ReaderParts {
    folder: PathBuf,
    parts: &'static [ReaderPart],
    source: Source,
    job: RefCell<Option<Job>>,
    failure: Cell<Option<(usize, PartStatus)>>,
}

struct Job {
    part: usize,
    progress: Arc<Progress>,
    thread: JoinHandle<bool>,
}

#[derive(Default)]
struct Progress {
    received: AtomicU64,
    is_cancelled: AtomicBool,
}

impl Progress {
    fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }
}

impl ReaderParts {
    pub fn new() -> ReaderParts {
        ReaderParts::in_folder(screenshots::app_data_folder().join(READER_FOLDER), READER_PARTS, Arc::new(open_part))
    }

    fn in_folder(folder: PathBuf, parts: &'static [ReaderPart], source: Source) -> ReaderParts {
        ReaderParts {
            folder,
            parts,
            source,
            job: RefCell::default(),
            failure: Cell::default(),
        }
    }

    pub fn installed_reader(&self) -> Option<PathBuf> {
        self.parts.get(READER).and_then(|reader| self.installed(reader))
    }

    pub fn installed_extras(&self) -> Vec<PathBuf> {
        self.parts.iter().skip(READER + 1).filter_map(|extra| self.installed(extra)).collect()
    }

    fn installed(&self, part: &ReaderPart) -> Option<PathBuf> {
        let file = self.folder.join(part.file);
        let is_whole = fs::metadata(&file).is_ok_and(|facts| facts.is_file() && facts.len() == part.bytes);

        is_whole.then_some(file)
    }

    fn settle(&self) {
        let finished = self.job.borrow_mut().take_if(|job| job.thread.is_finished());

        let Some(Job { part, progress, thread }) = finished else {
            return;
        };

        let is_in_place = thread.join().unwrap_or(false);

        if !is_in_place && !progress.is_cancelled() {
            self.failure.set(Some((part, PartStatus::NotDownloaded)));
        }
    }

    fn downloading(&self) -> Option<(usize, PartStatus)> {
        let job = self.job.borrow();
        let Job { part, progress, .. } = job.as_ref().filter(|job| !job.progress.is_cancelled())?;
        let percent = self.parts[*part].percent_of(progress.received.load(Ordering::Relaxed));

        Some((*part, PartStatus::Downloading(percent)))
    }
}

impl ReaderInstaller for ReaderParts {
    fn statuses(&self) -> Vec<PartStatus> {
        self.settle();
        let installed: Vec<PathBuf> = self.installed_reader().into_iter().chain(self.installed_extras()).collect();
        let is_installed = |part: &ReaderPart| installed.contains(&self.folder.join(part.file));
        let on_disk = |part| [PartStatus::Missing, PartStatus::Installed][usize::from(is_installed(part))];
        let mut statuses: Vec<PartStatus> = self.parts.iter().map(on_disk).collect();

        for (part, status) in self.failure.get().into_iter().chain(self.downloading()) {
            statuses[part] = status;
        }

        statuses
    }

    fn download(&self, part: usize) {
        self.settle();

        let Some(wanted) = self.parts.get(part).filter(|_| self.downloading().is_none()) else {
            return;
        };

        self.failure.set(None);
        let cancelled = self.job.take().map(|job| job.thread);
        let (source, progress) = (Arc::clone(&self.source), Arc::new(Progress::default()));

        let installation = Installation {
            folder: self.folder.clone(),
            part: wanted,
            progress: Arc::clone(&progress),
        };

        let thread = thread::spawn(move || {
            let _ = cancelled.map(JoinHandle::join);

            installation.run(&source)
        });

        self.job.replace(Some(Job { part, progress, thread }));
    }

    fn cancel(&self) {
        if let Some(job) = self.job.borrow().as_ref() {
            job.progress.is_cancelled.store(true, Ordering::Relaxed);
        }
    }

    fn remove(&self, part: usize) {
        let Some(unwanted) = self.parts.get(part) else {
            return;
        };

        let removed = delete_files(&self.folder, |file| unwanted.is_version_of_it(file))
            .and_then(|()| delete_files(&self.folder, |_| part == READER));

        self.failure.set(removed.err().map(|_| (part, PartStatus::NotRemoved)));
    }
}

struct Installation {
    folder: PathBuf,
    part: &'static ReaderPart,
    progress: Arc<Progress>,
}

impl Installation {
    fn run(&self, source: &Source) -> bool {
        let _ = fs::create_dir_all(&self.folder);
        let _ = delete_files(&self.folder, |file| file.ends_with(UNFINISHED_SUFFIX));
        let unfinished = self.folder.join(format!("{}{UNFINISHED_SUFFIX}", self.part.file));
        let is_in_place = self.receive(source, &unfinished).is_some() && self.put_in_place(&unfinished).is_ok();

        if !is_in_place {
            let _ = fs::remove_file(&unfinished);
        }

        is_in_place
    }

    fn receive(&self, source: &Source, unfinished: &Path) -> Option<()> {
        let mut source = source(self.part.file)?;
        let mut file = File::create(unfinished).ok()?;
        let digest = self.copy(&mut *source, &mut file)?;
        file.sync_all().ok()?;

        (self.part.has_digest(&digest) && !self.progress.is_cancelled()).then_some(())
    }

    fn copy(&self, source: &mut dyn Read, file: &mut File) -> Option<[u8; SHA256_BYTES]> {
        let mut digest = Sha256::new()?;
        let mut chunk = vec![0; CHUNK_BYTES];
        let mut received = 0;

        loop {
            let read = source.read(&mut chunk).ok()?;
            received += read as u64;

            if received > self.part.bytes || self.progress.is_cancelled() {
                return None;
            }

            if read == 0 {
                break;
            }

            file.write_all(&chunk[..read]).ok()?;
            digest.add(&chunk[..read])?;
            self.progress.received.store(received, Ordering::Relaxed);
        }

        (received == self.part.bytes).then(|| digest.finish())?
    }

    fn put_in_place(&self, unfinished: &Path) -> io::Result<()> {
        fs::rename(unfinished, self.folder.join(self.part.file))?;
        let _ = delete_files(&self.folder, |file| file != self.part.file && self.part.is_version_of_it(file));

        Ok(())
    }
}

fn delete_files(folder: &Path, is_unwanted: impl Fn(&str) -> bool) -> io::Result<()> {
    for entry in fs::read_dir(folder)?.flatten() {
        if entry.file_name().to_str().is_some_and(&is_unwanted) {
            fs::remove_file(entry.path())?;
        }
    }

    Ok(())
}

fn open_part(file: &str) -> Option<Box<dyn Read>> {
    let Some(folder) = local_parts() else {
        return Some(Box::new(Download::open(&format!("{RELEASE_URL}/{file}"))?));
    };

    Some(Box::new(File::open(folder.join(file)).ok()?))
}

fn local_parts() -> Option<PathBuf> {
    let executable = env::current_exe().ok().filter(|_| cfg!(feature = "test-build"))?;

    Some(executable.with_file_name(LOCAL_PARTS_FOLDER)).filter(|folder| folder.is_dir())
}

#[cfg(test)]
mod tests {
    use std::{
        process,
        sync::mpsc::{self, Receiver, Sender},
        time::{Duration, Instant},
    };

    use super::*;

    const EXTRA: usize = 1;
    const PATIENCE: Duration = Duration::from_secs(10);
    const READER_BYTES: &[u8] = b"abc";
    const EXTRA_BYTES: &[u8] = b"";
    const PARTS: &[ReaderPart] = &[
        ReaderPart {
            file: "capta-reader-2.exe",
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            names: ["", ""],
        },
        ReaderPart {
            file: "reader-greek-2.pack",
            bytes: 0,
            sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            names: ["", ""],
        },
    ];

    struct Bench {
        folder: PathBuf,
        reader: ReaderParts,
    }

    impl Bench {
        fn new(name: &str, source: Source) -> Bench {
            let folder = env::temp_dir().join(format!("capta-test-reader-{name}-{}", process::id()));
            let _ = fs::remove_dir_all(&folder);

            Bench {
                reader: ReaderParts::in_folder(folder.clone(), PARTS, source),
                folder,
            }
        }

        fn sending(name: &str, bytes: &'static [u8]) -> Bench {
            Bench::new(name, Arc::new(move |_: &str| Some(Box::new(bytes) as Box<dyn Read>)))
        }

        fn arriving(name: &str) -> (Bench, Sender<Vec<u8>>) {
            let (sender, receiver) = mpsc::channel();
            let receiver = std::sync::Mutex::new(Some(receiver));

            let source = move |_: &str| {
                let first = receiver.lock().unwrap().take();

                Some(first.map_or(Box::new(READER_BYTES) as Box<dyn Read>, |pieces| Box::new(Arriving(pieces))))
            };

            (Bench::new(name, Arc::new(source)), sender)
        }

        fn keep(&self, file: &str, bytes: &[u8]) {
            fs::create_dir_all(&self.folder).unwrap();
            fs::write(self.folder.join(file), bytes).unwrap();
        }

        fn files(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.folder).into_iter().flatten().flatten();
            let mut names: Vec<String> = entries.map(|entry| entry.file_name().into_string().unwrap()).collect();
            names.sort();

            names
        }

        fn wait_until(&self, is_expected: impl Fn(&[PartStatus]) -> bool) -> Vec<PartStatus> {
            let started = Instant::now();

            loop {
                let statuses = self.reader.statuses();

                if is_expected(&statuses) {
                    return statuses;
                }

                assert!(started.elapsed() < PATIENCE, "{statuses:?}");
                thread::sleep(Duration::from_millis(1));
            }
        }

        fn finish(&self) -> Vec<PartStatus> {
            self.wait_until(|statuses| !statuses.iter().any(|status| status.is_downloading()))
        }

        fn download(&self, part: usize) -> Vec<PartStatus> {
            self.reader.download(part);

            self.finish()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    struct Arriving(Receiver<Vec<u8>>);

    impl Read for Arriving {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let piece = self.0.recv().unwrap_or_default();
            buffer[..piece.len()].copy_from_slice(&piece);

            Ok(piece.len())
        }
    }

    #[test]
    fn a_whole_part_is_put_in_place_and_counts_as_installed() {
        let bench = Bench::sending("whole", READER_BYTES);
        let before = bench.reader.statuses();
        let after = bench.download(READER);

        assert_eq!(before, [PartStatus::Missing, PartStatus::Missing]);
        assert_eq!(after, [PartStatus::Installed, PartStatus::Missing]);
        assert_eq!(bench.files(), ["capta-reader-2.exe"]);
        assert_eq!(bench.reader.installed_reader(), Some(bench.folder.join("capta-reader-2.exe")));
        assert_eq!(fs::read(bench.folder.join("capta-reader-2.exe")).unwrap(), READER_BYTES);
        assert!(bench.reader.installed_extras().is_empty());
    }

    #[test]
    fn a_part_with_other_bytes_or_another_length_leaves_nothing_behind() {
        for (name, bytes) in [("wrong", &b"abd"[..]), ("short", b"ab"), ("long", b"abcd"), ("empty", b"")] {
            let bench = Bench::sending(name, bytes);

            assert_eq!(bench.download(READER), [PartStatus::NotDownloaded, PartStatus::Missing], "{name}");
            assert!(bench.files().is_empty(), "{name}");
        }
    }

    #[test]
    fn a_source_that_does_not_open_is_a_failure_that_the_next_try_clears() {
        let (bench, sender) = Bench::arriving("retry");
        drop(sender);
        let failed = bench.download(READER);
        let retried = bench.download(READER);

        assert_eq!(failed[READER], PartStatus::NotDownloaded);
        assert_eq!(retried[READER], PartStatus::Installed);
        assert_eq!(Bench::new("closed", Arc::new(|_: &str| None)).download(READER)[READER], PartStatus::NotDownloaded);
    }

    #[test]
    fn the_percentage_follows_the_bytes_and_a_second_download_waits_for_its_turn() {
        let (bench, sender) = Bench::arriving("percent");
        bench.reader.download(READER);
        sender.send(b"ab".to_vec()).unwrap();
        bench.wait_until(|statuses| statuses[READER] == PartStatus::Downloading(66));
        bench.reader.download(EXTRA);
        let while_busy = bench.reader.statuses();
        sender.send(b"c".to_vec()).unwrap();
        drop(sender);

        assert_eq!(while_busy, [PartStatus::Downloading(66), PartStatus::Missing]);
        assert_eq!(bench.finish(), [PartStatus::Installed, PartStatus::Missing]);
    }

    #[test]
    fn a_cancelled_download_shows_no_failure_and_can_start_again_at_once() {
        let (bench, sender) = Bench::arriving("cancel");
        bench.reader.download(READER);
        sender.send(b"ab".to_vec()).unwrap();
        bench.wait_until(|statuses| statuses[READER] == PartStatus::Downloading(66));
        bench.reader.cancel();
        let cancelled = bench.reader.statuses();
        bench.reader.download(READER);
        let again = bench.reader.statuses();
        sender.send(b"c".to_vec()).unwrap();

        assert_eq!(cancelled, [PartStatus::Missing, PartStatus::Missing]);
        assert_eq!(again[READER], PartStatus::Downloading(0));
        assert_eq!(bench.finish()[READER], PartStatus::Installed);
        assert_eq!(bench.files(), ["capta-reader-2.exe"]);
    }

    #[test]
    fn a_cancelled_download_deletes_what_had_arrived() {
        let (bench, sender) = Bench::arriving("cleanup");
        bench.reader.download(READER);
        sender.send(b"ab".to_vec()).unwrap();
        bench.wait_until(|statuses| statuses[READER] == PartStatus::Downloading(66));
        bench.reader.cancel();
        sender.send(b"c".to_vec()).unwrap();
        bench.wait_until(|_| bench.reader.job.borrow().is_none());

        assert!(bench.files().is_empty());
        assert_eq!(bench.reader.statuses(), [PartStatus::Missing, PartStatus::Missing]);
    }

    #[test]
    fn a_new_version_takes_the_place_of_the_old_one_and_of_leftovers() {
        let bench = Bench::sending("versions", READER_BYTES);

        for file in ["capta-reader-1.exe", "capta-reader-1.exe.part", "capta-reader-2.exe.part", "reader-greek-1.pack"]
        {
            bench.keep(file, b"old");
        }

        let before = bench.reader.statuses();
        bench.download(READER);

        assert_eq!(before[READER], PartStatus::Missing);
        assert_eq!(bench.files(), ["capta-reader-2.exe", "reader-greek-1.pack"]);
    }

    #[test]
    fn a_failed_new_version_keeps_the_old_one() {
        let bench = Bench::sending("kept", b"abd");
        bench.keep("capta-reader-1.exe", b"old");
        bench.download(READER);

        assert_eq!(bench.files(), ["capta-reader-1.exe"]);
    }

    #[test]
    fn a_file_of_another_length_is_not_installed() {
        let bench = Bench::sending("length", READER_BYTES);
        bench.keep("capta-reader-2.exe", b"ab");

        assert_eq!(bench.reader.statuses()[READER], PartStatus::Missing);
        assert_eq!(bench.download(READER)[READER], PartStatus::Installed);
    }

    #[test]
    fn removing_an_extra_keeps_the_reader_and_removing_the_reader_takes_the_extras() {
        let bench = Bench::sending("remove", READER_BYTES);
        bench.keep("capta-reader-2.exe", READER_BYTES);
        bench.keep("reader-greek-2.pack", EXTRA_BYTES);
        let both = bench.reader.installed_extras();
        bench.reader.remove(EXTRA);
        let without_extra = bench.reader.statuses();
        bench.keep("reader-greek-2.pack", EXTRA_BYTES);
        bench.keep("reader-no-longer-offered-1.pack", EXTRA_BYTES);
        bench.reader.remove(READER);

        assert_eq!(both, [bench.folder.join("reader-greek-2.pack")]);
        assert_eq!(without_extra, [PartStatus::Installed, PartStatus::Missing]);
        assert_eq!(bench.reader.statuses(), [PartStatus::Missing, PartStatus::Missing]);
        assert!(bench.files().is_empty());
    }

    #[test]
    fn a_reader_in_use_stays_with_its_extras_and_says_so_until_the_next_try() {
        use std::os::windows::fs::OpenOptionsExt;

        const SHARED_ONLY_TO_READ: u32 = 1;

        let bench = Bench::sending("in-use", READER_BYTES);
        bench.keep("capta-reader-2.exe", READER_BYTES);
        bench.keep("reader-greek-2.pack", EXTRA_BYTES);
        let mut options = File::options();
        let held = options.read(true).share_mode(SHARED_ONLY_TO_READ).open(bench.folder.join("capta-reader-2.exe"));
        bench.reader.remove(READER);
        let refused = bench.reader.statuses();
        drop(held.unwrap());
        bench.reader.remove(READER);

        assert_eq!(refused, [PartStatus::NotRemoved, PartStatus::Installed]);
        assert_eq!(bench.reader.statuses(), [PartStatus::Missing, PartStatus::Missing]);
    }

    #[test]
    fn only_a_test_build_reads_the_parts_beside_the_executable() {
        let folder = env::current_exe().unwrap().with_file_name(LOCAL_PARTS_FOLDER);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("capta-reader-2.exe"), READER_BYTES).unwrap();
        let found = local_parts();
        let mut bytes = Vec::new();

        if found.is_some() {
            open_part("capta-reader-2.exe").unwrap().read_to_end(&mut bytes).unwrap();
        }

        let _ = fs::remove_dir_all(&folder);

        assert_eq!(found.is_some(), cfg!(feature = "test-build"));
        assert_eq!(bytes, [&b""[..], READER_BYTES][usize::from(cfg!(feature = "test-build"))]);
    }
}
