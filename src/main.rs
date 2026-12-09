#![windows_subsystem = "windows"]

mod application;
mod domain;
mod infrastructure;
mod interface;

use std::rc::Rc;

use windows::{Win32::Foundation::HWND, core::Result};

use application::delivery::Destinations;
use infrastructure::{
    clipboard::Clipboard,
    fonts::{CHROME_FACE, Fonts, TEXT_FACE},
    process::{self, SingleInstance},
    screenshots::ScreenshotsFolder,
};
use interface::{CaptureKit, app_window, overlay};

fn main() {
    if let Err(error) = run() {
        app_window::show_error(&error);
    }
}

fn run() -> Result<()> {
    let Some(_instance) = SingleInstance::claim()? else {
        return Ok(());
    };

    process::use_physical_pixels_and_com()?;
    overlay::register_class()?;
    let window = app_window::create()?;
    app_window::start(window, capture_kit(window)?)?;
    app_window::pump_messages();

    Ok(())
}

fn capture_kit(window: HWND) -> Result<CaptureKit> {
    let destinations = Destinations {
        clipboard: Rc::new(Clipboard::new(window)),
        file: Rc::new(ScreenshotsFolder),
    };

    Ok(CaptureKit {
        destinations,
        text_fonts: Rc::new(Fonts::new(TEXT_FACE)?),
        chrome_fonts: Rc::new(Fonts::new(CHROME_FACE)?),
    })
}
