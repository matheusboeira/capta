use std::path::PathBuf;

use crate::domain::{geometry::Size, image::Image};

pub trait TextMeasure {
    fn measure(&self, text: &str, height: i32) -> Size;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Receipt {
    Copied,
    Saved(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeliveryFailure {
    ClipboardBusy,
    NotSaved,
}

pub trait Destination {
    fn deliver(&self, image: &Image) -> Result<Receipt, DeliveryFailure>;
}
