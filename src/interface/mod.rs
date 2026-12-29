pub mod app_window;
mod area_light;
mod area_search;
mod area_text;
pub mod captures_window;
mod chrome_painter;
mod composition;
pub mod copied_card;
pub mod dialog;
pub mod editor_window;
mod flattening;
mod floating_window;
mod join_shelf;
mod map_rail;
mod messages;
pub mod overlay;
pub mod page_editor;
mod picture_scene;
pub mod pin_pill;
pub mod pin_window;
mod recent_menu;
pub mod record_window;
pub mod scroll_window;
mod settings_painter;
pub mod settings_window;
mod shimmering_reading;
mod side_panel;
mod text_field;
pub mod video_card;
pub mod video_editor_window;
pub mod video_painter;
pub mod video_preview;
pub mod welcome_window;
mod window_state;

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use windows::core::Result;

pub use self::chrome_painter::CardFonts;
use self::video_editor_window::VideoKit;
use crate::{
    application::{
        delivery::Destinations,
        ports::{
            AreaMemory, CaptureMemory, CardSurvey, ChoiceMemory, CodeReader, Destination, ElementFinder,
            ReaderInstaller, SettingsStore, WordReader,
        },
    },
    domain::{
        picture::Picture,
        settings::HOTKEY_COUNT,
        texts::{Texts, texts},
    },
    infrastructure::{
        fonts::Fonts,
        kept_copies::KeptCopies,
        kept_drawings::KeptDrawings,
        keys,
        recent_recordings::RecentRecordings,
        saved_captures::{self, SavedCapture},
        text_reader::TextCopy,
    },
};

pub const AREA_HOTKEY: usize = 0;
pub const RECORD_HOTKEY: usize = 3;
pub const PAUSE_HOTKEY: usize = 4;
pub use crate::domain::texts::PLACEHOLDER;

pub struct CaptureKit {
    pub settings: Rc<dyn SettingsStore>,
    pub recent_areas: Rc<dyn AreaMemory>,
    pub recent_captures: Rc<dyn CaptureMemory>,
    pub recent_recordings: Rc<RecentRecordings>,
    pub kept_copies: Rc<KeptCopies>,
    pub kept_drawings: Rc<KeptDrawings>,
    pub video: Rc<VideoKit>,
    pub last_choices: Rc<dyn ChoiceMemory>,
    pub elements: Rc<dyn ElementFinder>,
    pub words: Rc<dyn WordReader>,
    pub codes: Rc<dyn CodeReader>,
    pub reader: Rc<dyn ReaderInstaller>,
    pub card: Rc<dyn CardSurvey>,
    pub text: Rc<TextCopy>,
    pub destinations: Destinations,
    pub clipboard_as_is: Rc<dyn Destination>,
    pub pins_as_is: Rc<dyn Destination>,
    pub previews: Rc<dyn Destination>,
    pub previews_to_draw: Rc<dyn Destination>,
    pub drawings: Rc<dyn Destination>,
    pub file_drag: Rc<dyn Destination>,
    pub text_fonts: Rc<Fonts>,
    pub chrome_fonts: Rc<Fonts>,
    pub card_fonts: CardFonts,
}

impl CaptureKit {
    pub fn texts(&self) -> &'static Texts {
        texts(self.settings.load().language)
    }

    pub fn capture_shortcut(&self) -> String {
        keys::label(self.settings.load().hotkeys[AREA_HOTKEY])
    }

    pub fn compact_shortcuts(&self) -> [String; HOTKEY_COUNT] {
        self.settings.load().hotkeys.map(keys::compact_label)
    }

    pub fn saved_captures(&self) -> impl Iterator<Item = (PathBuf, SavedCapture)> {
        let files = self.recent_captures.recall_captures().into_iter();

        files.filter_map(|file| saved_captures::details(&file).map(|found| (file, found)))
    }

    pub fn capture_in(&self, file: &Path) -> Result<Picture> {
        let image = saved_captures::read(file)?;
        self.kept_copies.finish_writing();

        Ok(Picture { image, editable: self.kept_drawings.find(file).map(Rc::new) })
    }

    pub fn tray_tooltip(&self) -> String {
        let shortcut = self.capture_shortcut();
        let texts = self.texts();
        let tooltip = [texts.tray_tooltip, texts.tray_tooltip_without_hotkey][usize::from(shortcut.is_empty())];

        tooltip.replace(PLACEHOLDER, &shortcut)
    }
}
