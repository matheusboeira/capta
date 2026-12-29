#![windows_subsystem = "windows"]

mod application;
mod domain;
mod infrastructure;
mod interface;

use std::{process::ExitCode, rc::Rc};

use windows::{Win32::Foundation::HWND, core::Result};

use application::{
    delivery::Destinations,
    ports::{Destination, ReleaseFeed},
    same_file::SameFile,
    update::Updates,
};
use domain::release::Version;
use infrastructure::{
    blueprint::Blueprint,
    clipboard::{Clipboard, ColorClipboard, SeeThroughClipboard},
    executable_swap::{self, RunningExecutable},
    explorer::Browser,
    file_drag::{self, FileDrag},
    fonts::{BUTTON_FACE, CHROME_FACE, CODE_FACE, Fonts, HEADING_FACE, TEXT_FACE},
    framing::Framed,
    graphics_cards::RecordingCard,
    installed_app,
    kept_copies::{KeepingCopy, KeptCopies},
    kept_drawings::{KeepingDrawings, KeptDrawings},
    kept_edits::KeptEdits,
    last_update::LastUpdate,
    logical_size::LogicalSize,
    other_copies,
    process::{self, SingleInstance},
    reader_parts::ReaderParts,
    recent_recordings::RecentRecordings,
    recorder::{Errand, RecorderProcess, RecordingOrder},
    recording_camera::RecordingCamera,
    release_feed::PublishedReleases,
    screen_camera::ScreenCamera,
    screen_codes::ScreenCodes,
    screen_words::ScreenWords,
    screenshots::ScreenshotsFolder,
    settings_store::RegistrySettings,
    signature::PublishedKey,
    text_reader::TextCopy,
    theme,
    video_file::VideoFiles,
    wheel::{HookedWheel, PostedWheel},
};
use interface::{
    CaptureKit, CardFonts,
    app_window::{self, MakingWay},
    captures_window, copied_card, editor_window, overlay,
    page_editor::PageEditor,
    pin_pill,
    pin_window::{PinKit, ScreenPins},
    record_window::{self, RecordKit},
    scroll_window::{self, ScrollKit, ScrollingCaptures},
    settings_window, video_card,
    video_editor_window::VideoKit,
    welcome_window,
};

const TAKE_OVER_TRIES: u32 = 50;

fn main() -> ExitCode {
    if let Some(order) = RecordingOrder::of_this_process() {
        return record(order).map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }

    if let Err(error) = run() {
        app_window::show_error(&error);
    }

    ExitCode::SUCCESS
}

fn record(order: RecordingOrder) -> Result<()> {
    process::use_physical_pixels_and_com()?;
    theme::use_for_menus(theme::system_theme());
    editor_window::register_class()?;
    record_window::register_classes()?;
    video_card::register_class()?;
    let settings = Rc::new(RegistrySettings::new());
    let kit = Rc::new(record_kit(order.app_window, settings.clone())?);

    match order.errand {
        Errand::Record(area) => {
            record_window::open(kit, Rc::new(RecordingCamera::opening_the_card(settings, area)), area)?
        }
        Errand::Recover => video_card::recover(&kit)?,
        Errand::ShowCard(video) => video_card::bring_back(&kit, video),
    }

    app_window::pump_messages_while(app_window::shows_a_window);

    Ok(())
}

fn run() -> Result<()> {
    let has_just_been_replaced = executable_swap::finish_replacing();

    if app_window::GOES_ONLINE_BY_ITSELF && !has_just_been_replaced && updates_from(LastUpdate).catch_up() {
        return Ok(());
    }

    let Some(_instance) = claim_or_take_over()? else {
        return Ok(());
    };

    other_copies::remember_this_copy();
    installed_app::show_this_version();
    file_drag::forget_dragged_files();
    process::use_physical_pixels_and_com()?;
    theme::use_for_menus(theme::system_theme());
    overlay::register_class()?;
    editor_window::register_class()?;
    scroll_window::register_classes()?;
    copied_card::register_class()?;
    pin_pill::register_class()?;
    settings_window::register_class()?;
    welcome_window::register_class()?;
    captures_window::register_class()?;
    app_window::register_class()?;
    let window = app_window::create()?;
    let is_first_run = RegistrySettings::new().is_first_run();
    app_window::start(window, capture_kit(window)?, updates_from(PublishedReleases), has_just_been_replaced);

    if is_first_run {
        app_window::welcome(window);
    }

    app_window::pump_messages();

    Ok(())
}

fn claim_or_take_over() -> Result<Option<SingleInstance>> {
    if let Some(instance) = SingleInstance::claim()? {
        return Ok(Some(instance));
    }

    match app_window::ask_running_to_make_way() {
        MakingWay::Left => SingleInstance::claim_within(TAKE_OVER_TRIES),
        MakingWay::Stayed => Ok(None),
        MakingWay::NotAsked => {
            app_window::ask_running_to_capture();
            Ok(None)
        }
    }
}

fn updates_from(feed: impl ReleaseFeed + 'static) -> Updates {
    Updates::new(
        Box::new(feed),
        Box::new(PublishedKey),
        Box::new(RunningExecutable),
        Box::new(LastUpdate),
        Version::of_this_build(),
    )
}

type Files = Rc<dyn Fn() -> Rc<dyn Destination>>;

fn same_files(folder: Rc<KeepingDrawings<ScreenshotsFolder>>) -> Files {
    Rc::new(move || -> Rc<dyn Destination> { Rc::new(SameFile::new(folder.clone(), folder.clone())) })
}

fn logical_files(files: Files, settings: Rc<RegistrySettings>) -> Files {
    Rc::new(move || -> Rc<dyn Destination> { Rc::new(LogicalSize::new(files(), settings.clone())) })
}

fn video_kit(settings: Rc<RegistrySettings>, fonts: Rc<Fonts>) -> Result<VideoKit> {
    Ok(VideoKit {
        settings: settings.clone(),
        studio: Rc::new(VideoFiles::new(settings.clone())),
        choices: settings.clone(),
        edits: Rc::new(KeptEdits::new(settings)),
        plain: fonts,
        strong: Rc::new(Fonts::new(HEADING_FACE)?),
        drawn: Rc::new(Fonts::new(TEXT_FACE)?),
    })
}

fn record_kit(app_window: HWND, settings: Rc<RegistrySettings>) -> Result<RecordKit> {
    let fonts = Rc::new(Fonts::new(CHROME_FACE)?);

    Ok(RecordKit {
        app_window,
        settings: settings.clone(),
        recorder: Rc::new(VideoFiles::new(settings.clone())),
        recent: Rc::new(RecentRecordings::new(settings.clone())),
        video: Rc::new(video_kit(settings, fonts.clone())?),
        fonts,
    })
}

fn capture_kit(window: HWND) -> Result<CaptureKit> {
    let settings = Rc::new(RegistrySettings::new());
    let chrome_fonts = Rc::new(Fonts::new(CHROME_FACE)?);
    let text_fonts = Rc::new(Fonts::new(TEXT_FACE)?);
    let clipboard_as_is = Rc::new(Clipboard::new(window));
    let kept_drawings = Rc::new(KeptDrawings::new(settings.clone(), settings.clone()));
    kept_drawings.tidy();
    let kept_copies = Rc::new(KeptCopies::new(settings.clone(), settings.clone(), kept_drawings.clone()));
    let keeping_copy = Rc::new(KeepingCopy::new(clipboard_as_is.clone(), kept_copies.clone()));
    let clipboard: Rc<dyn Destination> = Rc::new(LogicalSize::new(keeping_copy, settings.clone()));
    let framed_as_is: Rc<dyn Destination> =
        Rc::new(KeepingCopy::new(Rc::new(Framed::new(Rc::new(SeeThroughClipboard::new(window)))), kept_copies.clone()));
    let framed_clipboard: Rc<dyn Destination> = Rc::new(LogicalSize::new(framed_as_is.clone(), settings.clone()));
    let folder = Rc::new(ScreenshotsFolder::new(settings.clone()));
    let screenshots = Rc::new(KeepingDrawings::new(folder, kept_drawings.clone()));
    let file: Rc<dyn Destination> = Rc::new(LogicalSize::new(screenshots.clone(), settings.clone()));
    let files_as_is = same_files(screenshots.clone());
    let files = logical_files(files_as_is.clone(), settings.clone());
    let file_drag = Rc::new(LogicalSize::new(Rc::new(FileDrag), settings.clone()));
    let text = Rc::new(TextCopy::new(window, settings.clone()));

    let pin_kit = Rc::new(PinKit {
        app_window: window,
        settings: settings.clone(),
        clipboard: clipboard.clone(),
        framed_clipboard,
        text: text.clone(),
        file: files(),
        new_file: files,
        fonts: chrome_fonts.clone(),
        text_fonts: text_fonts.clone(),
    });

    let pins_as_is: Rc<dyn Destination> = Rc::new(ScreenPins::new(pin_kit.clone()));
    let pins = Rc::new(KeepingCopy::new(pins_as_is.clone(), kept_copies.clone()));
    let drawings = Rc::new(ScreenPins::new(pin_kit.clone()).with_the_pencil());

    let saved_as_is = Rc::new(PinKit {
        app_window: window,
        settings: settings.clone(),
        clipboard: clipboard_as_is.clone(),
        framed_clipboard: framed_as_is,
        text: text.clone(),
        file: files_as_is(),
        new_file: files_as_is,
        fonts: chrome_fonts.clone(),
        text_fonts: text_fonts.clone(),
    });

    let scrolling = ScrollingCaptures::new(ScrollKit {
        app_window: window,
        settings: settings.clone(),
        camera: Rc::new(ScreenCamera::default()),
        wheel: Rc::new(PostedWheel),
        hold: Rc::new(HookedWheel),
        pins: Rc::new(PageEditor::new(pin_kit)),
        fonts: chrome_fonts.clone(),
    });

    let video_kit = Rc::new(video_kit(settings.clone(), chrome_fonts.clone())?);
    video_kit.edits.tidy();
    let recent_recordings = Rc::new(RecentRecordings::new(settings.clone()));
    recent_recordings.tidy();

    let destinations = Destinations {
        clipboard,
        text: text.clone(),
        file,
        color: Rc::new(ColorClipboard::new(window, settings.clone())),
        pins,
        scrolling: Rc::new(scrolling),
        recording: Rc::new(RecorderProcess::new(window)),
        code_copy: clipboard_as_is.clone(),
        browser: Rc::new(Browser),
    };

    Ok(CaptureKit {
        recent_areas: settings.clone(),
        recent_captures: kept_copies.clone(),
        recent_recordings,
        kept_copies,
        kept_drawings,
        video: video_kit,
        last_choices: settings.clone(),
        elements: Rc::new(Blueprint::default()),
        words: Rc::new(ScreenWords::new(settings.clone())),
        codes: Rc::new(ScreenCodes),
        reader: Rc::new(ReaderParts::new()),
        card: Rc::new(RecordingCard::default()),
        text,
        settings,
        destinations,
        clipboard_as_is,
        pins_as_is,
        previews: Rc::new(ScreenPins::previews(saved_as_is.clone())),
        previews_to_draw: Rc::new(ScreenPins::previews(saved_as_is).with_the_pencil()),
        drawings,
        file_drag,
        text_fonts,
        chrome_fonts,
        card_fonts: CardFonts {
            code: Rc::new(Fonts::new(CODE_FACE)?),
            strong: Rc::new(Fonts::new(BUTTON_FACE)?),
        },
    })
}
