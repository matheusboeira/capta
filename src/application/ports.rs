use std::path::PathBuf;

use crate::domain::{
    geometry::{Rect, Size},
    image::Image,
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
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeliveryFailure {
    ClipboardBusy,
    NotSaved,
    NotPinned,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SettingsNotSaved;

pub trait SettingsStore {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> Result<(), SettingsNotSaved>;
}

pub trait AreaMemory {
    fn recall(&self) -> Option<Rect>;
    fn remember(&self, area: Rect);
}

pub trait ChoiceMemory {
    fn recall_choices(&self) -> LastChoices;
    fn remember_choices(&self, choices: LastChoices);
}

pub trait Destination {
    fn deliver(&self, image: &Image, place: Rect) -> Result<Receipt, DeliveryFailure>;
}
