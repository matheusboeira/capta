use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use windows::core::Result;

use super::{fragments, frame::shrunk, saved_captures::written_at, screenshots};
use crate::{
    application::ports::RecordingMemory,
    domain::{geometry::Size, image::Image, settings::Moment},
};

const COVERS_FOLDER: &str = "recordings";
const COVER_EXTENSION: &str = ".png";
const COVER: Size = Size { width: 320, height: 320 };

pub struct RecentRecordings {
    memory: Rc<dyn RecordingMemory>,
    covers: PathBuf,
}

pub struct SavedRecording {
    pub file: PathBuf,
    pub size: Size,
    pub length: Duration,
    pub bytes: u64,
    pub saved_at: Moment,
}

impl RecentRecordings {
    pub fn new(memory: Rc<dyn RecordingMemory>) -> RecentRecordings {
        RecentRecordings {
            memory,
            covers: screenshots::app_data_folder().join(COVERS_FOLDER),
        }
    }

    pub fn remember(&self, video: &Path, first_frame: Option<&Image>) {
        self.memory.remember_recording(video);
        self.tidy();

        if let Some(first_frame) = first_frame {
            let _ = self.keep_cover(video, first_frame);
        }
    }

    pub fn tidy(&self) {
        let recordings = self.memory.recall_recordings();
        let kept: Vec<OsString> =
            recordings.iter().filter(|video| video.exists()).map(|video| cover_name(video)).collect();
        let covers = fs::read_dir(&self.covers).into_iter().flatten().flatten();

        for old in covers.filter(|cover| !kept.contains(&cover.file_name())) {
            let _ = fs::remove_file(old.path());
        }
    }

    pub fn saved(&self) -> impl Iterator<Item = SavedRecording> {
        self.memory.recall_recordings().into_iter().filter_map(details)
    }

    pub fn cover_of(&self, video: &Path) -> PathBuf {
        self.covers.join(cover_name(video))
    }

    fn keep_cover(&self, video: &Path, first_frame: &Image) -> Result<()> {
        let size = Size { width: first_frame.width, height: first_frame.height };
        fs::create_dir_all(&self.covers)?;

        screenshots::write_png(&shrunk(first_frame, size.shrunk_to_fit(COVER))?, &self.cover_of(video))
    }
}

fn cover_name(video: &Path) -> OsString {
    let mut name = video.file_name().unwrap_or(OsStr::new(COVERS_FOLDER)).to_os_string();
    name.push(COVER_EXTENSION);

    name
}

fn details(file: PathBuf) -> Option<SavedRecording> {
    let (size, length) = fragments::facts_of(&file)?;

    Some(SavedRecording {
        size,
        length,
        bytes: file.metadata().ok()?.len(),
        saved_at: written_at(&file)?,
        file,
    })
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::{domain::recent::with_newest, infrastructure::saved_captures};

    #[derive(Default)]
    struct Remembered(RefCell<Vec<PathBuf>>);

    impl RecordingMemory for Remembered {
        fn recall_recordings(&self) -> Vec<PathBuf> {
            self.0.borrow().clone()
        }

        fn remember_recording(&self, file: &Path) {
            let files = with_newest(&self.recall_recordings(), file.to_path_buf(), 2);
            self.0.replace(files);
        }
    }

    pub fn no_recordings() -> RecentRecordings {
        RecentRecordings {
            memory: Rc::new(Remembered::default()),
            covers: std::env::temp_dir().join("capta-test-no-recordings"),
        }
    }

    #[test]
    fn each_recording_keeps_a_small_cover_until_it_leaves_the_list_or_is_deleted() {
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
        };
        let folder = std::env::temp_dir().join(format!("capta-covers-{}", std::process::id()));
        let recordings = RecentRecordings {
            memory: Rc::new(Remembered::default()),
            covers: folder.join("covers"),
        };
        let picture = Image {
            width: 1280,
            height: 720,
            bgra_pixels: vec![0xFF20_4060; 1280 * 720],
        };
        let videos = ["1.mp4", "2.mp4", "3.mp4"].map(|name| folder.join(name));
        let covers = || videos.each_ref().map(|video| recordings.cover_of(video).exists());
        fs::create_dir_all(&folder).unwrap();

        for video in &videos {
            fs::write(video, b"not a video").unwrap();
            recordings.remember(video, Some(&picture));
        }

        let kept = covers();
        let size = saved_captures::details(&recordings.cover_of(&videos[2])).unwrap().size;
        let listed = recordings.saved().count();
        fs::remove_file(&videos[1]).unwrap();
        recordings.tidy();
        let left = covers();
        fs::remove_dir_all(&folder).unwrap();

        assert_eq!(kept, [false, true, true]);
        assert_eq!(size, Size { width: 320, height: 180 });
        assert_eq!(listed, 0);
        assert_eq!(left, [false, false, true]);
    }
}
