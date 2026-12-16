#![windows_subsystem = "windows"]

mod application;
mod domain;
mod infrastructure;
mod interface;

use std::rc::Rc;

use windows::{Win32::Foundation::HWND, core::Result};

use application::{delivery::Destinations, pin::PinKind, ports::Destination, update::Updates};
use domain::release::Version;
use infrastructure::{
    blueprint::Blueprint,
    clipboard::{Clipboard, ColorClipboard},
    executable_swap::{self, RunningExecutable},
    fonts::{CHROME_FACE, Fonts, TEXT_FACE},
    kept_copies::{KeepingCopy, KeptCopies},
    logical_size::LogicalSize,
    process::{self, SingleInstance},
    release_feed::PublishedReleases,
    screen_camera::ScreenCamera,
    screenshots::ScreenshotsFolder,
    settings_store::RegistrySettings,
    signature::PublishedKey,
    text_reader::TextCopy,
    theme,
    wheel::PostedWheel,
};
use interface::{
    CaptureKit, app_window, editor_window, overlay,
    pin_window::{self, PinEditor, PinKit, ScreenPins},
    scroll_window::{self, ScrollKit, ScrollingCaptures},
    settings_window,
};

fn main() {
    if let Err(error) = run() {
        app_window::show_error(&error);
    }
}

fn run() -> Result<()> {
    executable_swap::finish_replacing();

    let Some(_instance) = SingleInstance::claim()? else {
        app_window::ask_running_to_capture();
        return Ok(());
    };

    process::use_physical_pixels_and_com()?;
    theme::use_for_menus(theme::system_theme());
    overlay::register_class()?;
    editor_window::register_class()?;
    pin_window::register_class()?;
    scroll_window::register_classes()?;
    settings_window::register_class()?;
    let window = app_window::create()?;
    app_window::start(window, capture_kit(window)?, updates());
    app_window::pump_messages();

    Ok(())
}

fn updates() -> Updates {
    Updates::new(
        Box::new(PublishedReleases),
        Box::new(PublishedKey),
        Box::new(RunningExecutable),
        Version::of_this_build(),
    )
}

fn capture_kit(window: HWND) -> Result<CaptureKit> {
    let settings = Rc::new(RegistrySettings::new());
    let chrome_fonts = Rc::new(Fonts::new(CHROME_FACE)?);
    let clipboard_as_is = Rc::new(Clipboard::new(window));
    let kept_copies = Rc::new(KeptCopies::new(settings.clone(), settings.clone()));
    let keeping_copy = Rc::new(KeepingCopy::new(clipboard_as_is.clone(), kept_copies.clone()));
    let clipboard: Rc<dyn Destination> = Rc::new(LogicalSize::new(keeping_copy, settings.clone()));
    let screenshots = Rc::new(ScreenshotsFolder::new(settings.clone()));
    let file: Rc<dyn Destination> = Rc::new(LogicalSize::new(screenshots.clone(), settings.clone()));
    let text = Rc::new(TextCopy::new(window, settings.clone()));

    let pin_kit = Rc::new(PinKit {
        app_window: window,
        settings: settings.clone(),
        clipboard: clipboard.clone(),
        text: text.clone(),
        file: file.clone(),
        fonts: chrome_fonts.clone(),
    });

    let pins = Rc::new(ScreenPins::new(pin_kit.clone(), PinKind::Capture));

    let saved_as_is = Rc::new(PinKit {
        app_window: window,
        settings: settings.clone(),
        clipboard: clipboard_as_is.clone(),
        text: text.clone(),
        file: screenshots,
        fonts: chrome_fonts.clone(),
    });

    let scrolling = ScrollingCaptures::new(ScrollKit {
        app_window: window,
        settings: settings.clone(),
        camera: Rc::new(ScreenCamera),
        wheel: Rc::new(PostedWheel),
        pins: Rc::new(PinEditor::new(pin_kit, PinKind::Scrolling)),
        fonts: chrome_fonts.clone(),
    });

    let destinations = Destinations {
        clipboard,
        text,
        file,
        color: Rc::new(ColorClipboard::new(window, settings.clone())),
        pins,
        scrolling: Rc::new(scrolling),
    };

    Ok(CaptureKit {
        recent_areas: settings.clone(),
        recent_captures: kept_copies.clone(),
        kept_copies,
        last_choices: settings.clone(),
        elements: Rc::new(Blueprint::default()),
        settings,
        destinations,
        clipboard_as_is,
        previews: Rc::new(ScreenPins::previews(saved_as_is)),
        text_fonts: Rc::new(Fonts::new(TEXT_FACE)?),
        chrome_fonts,
    })
}
