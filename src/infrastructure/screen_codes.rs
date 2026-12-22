use std::{
    sync::mpsc::{self, Receiver},
    thread,
};

use super::process::release_free_heap_memory;
use crate::{
    application::ports::CodeReader,
    domain::{
        image::Image,
        qr::{QrCode, read_codes},
    },
};

pub struct ScreenCodes;

impl CodeReader for ScreenCodes {
    fn read(&self, picture: Image) -> Receiver<Vec<QrCode>> {
        let (found, coming) = mpsc::channel();

        thread::spawn(move || {
            let _ = found.send(read_codes(&picture));
            drop(picture);
            release_free_heap_memory();
        });

        coming
    }
}
