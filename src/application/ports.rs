use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};

use crate::domain::{
    elements::Element,
    geometry::{Point, Rect, Size},
    graphics_card::GraphicsCard,
    image::Image,
    montage::{Millis, Montage, Stay},
    picture::Picture,
    private_data::Word,
    qr::QrCode,
    reader_parts::PartStatus,
    release::Release,
    settings::{FrameRate, Settings},
    toolbar::LastChoices,
};

pub trait TextMeasure {
    fn measure(&self, text: &str, height: i32) -> Size;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Receipt {
    Copied,
    Saved(PathBuf),
    Pinned,
    Scrolling,
    Recording,
    Recorded(PathBuf),
    Recovered(PathBuf),
    Dropped,
    Opened,
}

impl Receipt {
    pub fn file(&self) -> Option<&Path> {
        match self {
            Receipt::Saved(path) => Some(path),
            Receipt::Copied
            | Receipt::Pinned
            | Receipt::Scrolling
            | Receipt::Recording
            | Receipt::Recorded(_)
            | Receipt::Recovered(_)
            | Receipt::Dropped
            | Receipt::Opened => None,
        }
    }

    pub fn shown_file(&self) -> Option<&Path> {
        match self {
            Receipt::Recorded(path) | Receipt::Recovered(path) => Some(path),
            _ => self.file(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadText {
    pub text: String,
    pub is_code: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeliveryFailure {
    ClipboardBusy,
    NotSaved,
    NotSavedWhereAsked,
    NotPinned,
    NotStarted,
    NotRecorded,
    NoMicrophone,
    NotRead,
    TooWideToRead(i32),
    NoText,
    LinkNotOpened,
    Cancelled,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SettingsNotSaved;

pub trait SettingsStore {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> Result<(), SettingsNotSaved>;
}

pub trait AreaMemory {
    fn recall(&self) -> Vec<Rect>;
    fn remember(&self, area: Rect);
}

pub trait CaptureMemory {
    fn recall_captures(&self) -> Vec<PathBuf>;
    fn remember_capture(&self, file: &Path);
}

pub trait RecordingMemory {
    fn recall_recordings(&self) -> Vec<PathBuf>;
    fn remember_recording(&self, file: &Path);
}

pub trait ChoiceMemory {
    fn recall_choices(&self) -> LastChoices;
    fn remember_choices(&self, choices: LastChoices);
}

pub trait AreaCamera {
    fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image>;
    fn rest(&self);
}

pub trait FilmCamera: AreaCamera {
    fn get_ready(&self, area: Rect) -> FrameRate;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundElement {
    pub at: Point,
    pub window: Rect,
    pub elements: Vec<Element>,
}

pub trait ElementFinder {
    fn start(&self, screen: &[u32], area: Rect);
    fn look_for(&self, at: Point, window: Rect);
    fn found(&self) -> Option<FoundElement>;
    fn touching(&self, area: Rect) -> Vec<Rect>;
}

pub type Lines = Vec<Vec<Word>>;

pub trait WordReader {
    fn read(&self, picture: Image) -> Receiver<Vec<Lines>>;
}

pub trait CodeReader {
    fn read(&self, picture: Image) -> Receiver<Vec<QrCode>>;
}

pub trait CodeOutlet {
    fn take(&self, text: &str) -> Result<Receipt, DeliveryFailure>;
}

pub trait VideoRecorder {
    fn start(&self, size: Size, sounds: [bool; 2], fastest: FrameRate) -> Option<Box<dyn VideoTake>>;
    fn shrink(&self, video: &Path, size: Size, length: Duration) -> Box<dyn ShrinkJob>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shrinking {
    Working(f32),
    Done(PathBuf),
    Failed,
}

pub trait ShrinkJob {
    fn state(&mut self) -> Shrinking;
}

pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct EditOrder {
    pub video: PathBuf,
    pub montage: Montage,
    pub is_silent: bool,
}

pub enum Recollection {
    Nothing,
    Edit { edited: PathBuf, order: EditOrder },
    OriginalGone,
}

pub trait EditMemory {
    fn remember(&self, edited: &Path, order: &EditOrder);
    fn recall(&self, file: &Path) -> Recollection;
    fn tidy(&self);
}

pub trait VideoStudio {
    fn facts_of(&self, video: &Path) -> Option<FilmFacts>;
    fn cover_of(&self, video: &Path) -> Option<(FilmFacts, Image)>;
    fn open(&self, video: &Path, wake: Wake) -> Box<dyn Film>;
    fn smaller_bytes(&self, video: &Path) -> u64;
    fn render(&self, order: EditOrder) -> Box<dyn ShrinkJob>;
    fn render_smaller(&self, order: EditOrder) -> Box<dyn ShrinkJob>;
    fn render_gif(&self, order: EditOrder) -> Box<dyn ShrinkJob>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilmFacts {
    pub size: Size,
    pub length: Millis,
    pub has_sound: bool,
}

pub enum FilmNews {
    Opened(FilmFacts),
    Shown { picture: Image, at: Millis },
    Ended,
    StripPicture { index: usize, picture: Image },
    Loudness(Vec<f32>),
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neighbor {
    Previous,
    Next,
}

pub trait Film {
    fn news(&self) -> Vec<FilmNews>;
    fn show(&self, at: Millis);
    fn step(&self, to: Neighbor);
    fn play(&self, pieces: Vec<Stay>);
    fn pause(&self);
    fn silence(&self, is_silent: bool);
    fn look_over(&self, pictures: usize, height: i32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    Opening,
    Ready,
    Failed,
}

pub trait VideoTake {
    fn readiness(&mut self) -> Readiness;
    fn size(&self) -> Size;
    fn frames_per_second(&self) -> u64;
    fn film(&mut self) -> Vec<u32>;
    fn add(&mut self, frame: Image, at: Duration) -> bool;
    fn pause(&mut self);
    fn resume(&mut self);
    fn misses_microphone(&self) -> bool;
    fn take_the_loudest_voice(&self) -> u16;
    fn finish(self: Box<Self>) -> Option<PathBuf>;
    fn discard(self: Box<Self>);
}

pub trait Wheel {
    fn turn(&self, at: Point, delta: i32);
}

pub trait WheelHold {
    fn hold(&self, area: Rect);
    fn let_go(&self);
    fn take(&self) -> i32;
}

pub trait ReleaseFeed: Send + Sync {
    fn manifest(&self) -> Option<String>;
    fn download(&self, url: &str) -> Option<Vec<u8>>;
}

pub trait SignatureCheck: Send + Sync {
    fn is_authentic(&self, content: &[u8], signature: &[u8]) -> bool;
}

pub trait ExecutableSwap: Send + Sync {
    fn replace(&self, executable: &[u8]) -> bool;
    fn restart(&self) -> bool;
}

pub trait ReaderInstaller {
    fn statuses(&self) -> Vec<PartStatus>;
    fn download(&self, part: usize);
    fn cancel(&self);
    fn remove(&self, part: usize);
}

pub trait CardSurvey {
    fn look(&self, wake: Wake);
    fn found(&self) -> Option<GraphicsCard>;
}

pub trait UpdateMemory: Send + Sync {
    fn remember_update(&self, release: &Release);
}

pub trait Destination {
    fn deliver(&self, picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure>;

    fn asks_first(&self) -> bool {
        false
    }
}

pub trait Overwrite {
    fn write_over(&self, picture: &Picture, file: &Path) -> Result<Receipt, DeliveryFailure>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_saved_capture_names_a_file() {
        let saved = Receipt::Saved(PathBuf::from("C:\\Capturas\\captura.png"));

        assert_eq!(saved.file(), Some(Path::new("C:\\Capturas\\captura.png")));
        assert_eq!(Receipt::Copied.file(), None);
        assert_eq!(Receipt::Pinned.file(), None);
    }
}
