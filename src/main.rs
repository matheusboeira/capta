#![windows_subsystem = "windows"]

mod application;
mod domain;
mod infrastructure;
mod interface;

use std::rc::Rc;

use windows::{Win32::Foundation::HWND, core::Result};

use application::delivery::Destinations;
use infrastructure::{
    clipboard::{Clipboard, ColorClipboard},
    fonts::{CHROME_FACE, Fonts, TEXT_FACE},
    process::{self, SingleInstance},
    screenshots::ScreenshotsFolder,
    settings_store::RegistrySettings,
};
use interface::{CaptureKit, app_window, overlay, settings_window};

fn main() {
    if let Err(error) = run() {
        app_window::show_error(&error);
    }
}

fn run() -> Result<()> {
    let Some(_instance) = SingleInstance::claim()? else {
        app_window::ask_running_to_capture();
        return Ok(());
    };

    process::use_physical_pixels_and_com()?;
    overlay::register_class()?;
    settings_window::register_class()?;
    let window = app_window::create()?;
    app_window::start(window, capture_kit(window)?);
    app_window::pump_messages();

    Ok(())
}

fn capture_kit(window: HWND) -> Result<CaptureKit> {
    let settings = Rc::new(RegistrySettings::new());

    let destinations = Destinations {
        clipboard: Rc::new(Clipboard::new(window)),
        file: Rc::new(ScreenshotsFolder::new(settings.clone())),
        color: Rc::new(ColorClipboard::new(window)),
    };

    Ok(CaptureKit {
        last_area: settings.clone(),
        settings,
        destinations,
        text_fonts: Rc::new(Fonts::new(TEXT_FACE)?),
        chrome_fonts: Rc::new(Fonts::new(CHROME_FACE)?),
    })
}
