use std::{
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
    time::Duration,
};

use crate::domain::{
    elements::Element,
    geometry::{Point, Rect, Size},
    image::Image,
    private_data::Word,
    release::Release,
    settings::Settings,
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
    Dropped,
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
            | Receipt::Dropped => None,
        }
    }

    pub fn shown_file(&self) -> Option<&Path> {
        match self {
            Receipt::Recorded(path) => Some(path),
            _ => self.file(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeliveryFailure {
    ClipboardBusy,
    NotSaved,
    NotSavedWhereAsked,
    NotPinned,
    NotStarted,
    NotRecorded,
    NotRead,
    TooWideToRead(i32),
    NoText,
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

pub trait ChoiceMemory {
    fn recall_choices(&self) -> LastChoices;
    fn remember_choices(&self, choices: LastChoices);
}

pub trait AreaCamera {
    fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image>;
    fn rest(&self);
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
    fn read(&self, picture: Image) -> Receiver<Lines>;
}

pub trait VideoRecorder {
    fn start(&self, size: Size) -> Option<Box<dyn VideoTake>>;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    Opening,
    Ready,
    Failed,
}

pub trait VideoTake {
    fn readiness(&mut self) -> Readiness;
    fn frames_per_second(&self) -> u64;
    fn add(&mut self, frame: Image, at: Duration) -> bool;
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
    fn replace_and_restart(&self, executable: &[u8]) -> bool;
}

pub trait UpdateMemory: Send + Sync {
    fn remember_update(&self, release: &Release);
}

pub trait Destination {
    fn deliver(&self, image: &Image, place: Rect) -> Result<Receipt, DeliveryFailure>;

    fn asks_first(&self) -> bool {
        false
    }
}

pub trait Overwrite {
    fn write_over(&self, image: &Image, file: &Path) -> Result<Receipt, DeliveryFailure>;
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
