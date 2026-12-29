use std::path::{Path, PathBuf};

use windows::{
    Win32::Globalization::GetUserDefaultUILanguage,
    core::{PCWSTR, w},
};

use super::registry;
use crate::{
    application::ports::{AreaMemory, CaptureMemory, ChoiceMemory, RecordingMemory, SettingsNotSaved, SettingsStore},
    domain::{
        backdrop::Backdrop,
        geometry::Rect,
        recent::{self, KEPT_AREAS, KEPT_CAPTURES, KEPT_RECORDINGS},
        settings::{
            COLOR_FORMATS, DEFAULT_HOTKEYS, FRAME_RATES, FrameRate, HOTKEY_COUNT, Hotkey, Hotkeys, IMAGE_FORMATS,
            Language, PRINT_SCREEN_HOTKEYS, Settings, Slider, Switch, VIDEO_ENCODERS, VIDEO_FORMATS, VIDEO_QUALITIES,
            jpeg_quality,
        },
        shapes::Color,
        styles::{StyleNumbers, ToolStyles},
        toolbar::LastChoices,
    },
};

const SETTINGS_KEY: PCWSTR = w!("Software\\capta");
const LANGUAGE: PCWSTR = w!("Language");
const FOLDER: PCWSTR = w!("Folder");
const FILE_NAME: PCWSTR = w!("FileName");
const IMAGE_FORMAT: PCWSTR = w!("ImageFormat");
const JPEG_QUALITY: PCWSTR = w!("JpegQuality");
const COLOR_FORMAT: PCWSTR = w!("ColorFormat");
const VIDEO_QUALITY: PCWSTR = w!("VideoQuality");
const VIDEO_RATE: PCWSTR = w!("VideoRate");
const VIDEO_FORMAT: PCWSTR = w!("VideoFormat");
const VIDEO_ENCODER: PCWSTR = w!("VideoEncoder");
const VIDEO_FOLDER: PCWSTR = w!("VideoFolder");
const SMALLER_SHARE: PCWSTR = w!("SmallerShare");
const HOTKEYS: [PCWSTR; HOTKEY_COUNT] =
    [w!("AreaHotkey"), w!("ScreenHotkey"), w!("WindowHotkey"), w!("RecordHotkey"), w!("PauseHotkey")];
const SWITCHES: [(Switch, PCWSTR); 15] = [
    (Switch::ShowsCopy, w!("ShowsCopy")),
    (Switch::Notifies, w!("Notifies")),
    (Switch::ChecksUpdates, w!("ChecksUpdates")),
    (Switch::InstallsUpdates, w!("InstallsUpdatesByItself")),
    (Switch::RemembersArea, w!("RemembersArea")),
    (Switch::ShowsLoupe, w!("ShowsLoupe")),
    (Switch::AsksWhereToSave, w!("AsksWhereToSave")),
    (Switch::CapturesCursor, w!("CapturesCursor")),
    (Switch::DetectsElements, w!("DetectsElementsBlueprint")),
    (Switch::KeepsCopies, w!("KeepsCopies")),
    (Switch::KeepsDrawings, w!("KeepsDrawings")),
    (Switch::ShrinksZoomed, w!("ShrinksZoomed")),
    (Switch::HearsComputer, w!("HearsComputer")),
    (Switch::HearsMicrophone, w!("HearsMicrophone")),
    (Switch::MarksClicks, w!("MarksClicks")),
];
const ACCESSIBLE_DETECTS_ELEMENTS: PCWSTR = w!("DetectsElements");
const INSTALLS_UPDATES_WHEN_OFF_BY_DEFAULT: PCWSTR = w!("InstallsUpdates");
const LAST_AREA: [PCWSTR; 4] = [w!("LastAreaLeft"), w!("LastAreaTop"), w!("LastAreaRight"), w!("LastAreaBottom")];
const RECENT_AREAS: PCWSTR = w!("RecentAreas");
const RECENT_CAPTURES: PCWSTR = w!("RecentCaptures");
const RECENT_RECORDINGS: PCWSTR = w!("RecentRecordings");
const FILE_SEPARATOR: &str = "|";
const AREA_SEPARATOR: &str = ";";
const SIDE_SEPARATOR: &str = ",";
const LAST_CHOICES: [PCWSTR; 3] = [w!("LastLineTool"), w!("LastBoxTool"), w!("LastEffect")];
const LAST_TOOL: PCWSTR = w!("LastTool");
const TOOL_STYLES: PCWSTR = w!("ToolStyles");
const OWN_COLOR: PCWSTR = w!("OwnColor");
const BACKDROP: PCWSTR = w!("CaptureBackdrop");
const STYLE_SEPARATOR: &str = ";";
const NUMBER_SEPARATOR: char = ',';
const LANGUAGES: [Language; 2] = [Language::Portuguese, Language::English];
const PRIMARY_LANGUAGE_BITS: u16 = 0x3FF;
const PORTUGUESE: u16 = 0x16;
const KEY_BITS: u32 = 0xFFFF;
const CONTROL_BIT: u32 = 1 << 16;
const ALT_BIT: u32 = 1 << 17;
const SHIFT_BIT: u32 = 1 << 18;

pub struct RegistrySettings {
    key: PCWSTR,
    windows_language: Language,
}

impl RegistrySettings {
    pub fn new() -> RegistrySettings {
        let windows_language = language_of(unsafe { GetUserDefaultUILanguage() });

        RegistrySettings { key: SETTINGS_KEY, windows_language }
    }

    fn write(&self, settings: &Settings) -> windows::core::Result<()> {
        registry::write_number(self.key, LANGUAGE, settings.language as u32)?;
        self.write_switches(&mut settings.clone())?;
        let _ = registry::delete(self.key, ACCESSIBLE_DETECTS_ELEMENTS);
        let _ = registry::delete(self.key, INSTALLS_UPDATES_WHEN_OFF_BY_DEFAULT);
        registry::write_text(self.key, FILE_NAME, &settings.file_name)?;
        registry::write_number(self.key, IMAGE_FORMAT, settings.format as u32)?;
        registry::write_number(self.key, JPEG_QUALITY, u32::from(settings.jpeg_quality))?;
        registry::write_number(self.key, COLOR_FORMAT, settings.color_format as u32)?;
        registry::write_number(self.key, VIDEO_QUALITY, settings.video_quality as u32)?;
        registry::write_number(self.key, VIDEO_RATE, settings.video_rate as u32)?;
        registry::write_number(self.key, VIDEO_FORMAT, settings.video_format as u32)?;
        registry::write_number(self.key, VIDEO_ENCODER, settings.video_encoder as u32)?;
        self.write_folder(VIDEO_FOLDER, settings.video_folder.as_deref())?;
        registry::write_number(self.key, SMALLER_SHARE, u32::from(settings.smaller_share))?;

        for (name, hotkey) in HOTKEYS.into_iter().zip(settings.hotkeys) {
            registry::write_number(self.key, name, packed(hotkey))?;
        }

        self.write_folder(FOLDER, settings.folder.as_deref())
    }

    fn write_folder(&self, name: PCWSTR, folder: Option<&Path>) -> windows::core::Result<()> {
        match folder {
            Some(folder) => registry::write_text(self.key, name, &folder.to_string_lossy()),
            None => registry::delete(self.key, name),
        }
    }

    fn chosen<T: Copy>(&self, name: PCWSTR, choices: &[T]) -> Option<T> {
        registry::read_number(self.key, name).and_then(|index| choices.get(index as usize)).copied()
    }
}

impl RegistrySettings {
    fn write_switches(&self, settings: &mut Settings) -> windows::core::Result<()> {
        for (switch, name) in SWITCHES {
            registry::write_number(self.key, name, u32::from(*settings.switched(switch)))?;
        }

        Ok(())
    }

    fn read_switches(&self, settings: &mut Settings) {
        for (switch, name) in SWITCHES {
            if let Some(number) = registry::read_number(self.key, name) {
                *settings.switched(switch) = number != 0;
            }
        }
    }

    fn hotkeys(&self) -> Hotkeys {
        let stored = HOTKEYS.map(|name| registry::read_number(self.key, name).map(unpacked));

        if let [Some(area), Some(screen), Some(window), Some(record), Some(pause)] = stored {
            return [area, screen, window, record, pause];
        }

        let first = self.first_hotkeys();
        let hotkeys = std::array::from_fn(|index| stored[index].unwrap_or(first[index]));

        for (name, hotkey) in HOTKEYS.into_iter().zip(hotkeys) {
            let _ = registry::write_number(self.key, name, packed(hotkey));
        }

        hotkeys
    }

    fn first_hotkeys(&self) -> Hotkeys {
        [DEFAULT_HOTKEYS, PRINT_SCREEN_HOTKEYS][usize::from(self.has_captured())]
    }

    fn has_captured(&self) -> bool {
        LAST_CHOICES.into_iter().any(|name| registry::read_number(self.key, name).is_some())
    }

    pub fn is_first_run(&self) -> bool {
        !self.has_captured() && HOTKEYS.into_iter().all(|name| registry::read_number(self.key, name).is_none())
    }
}

fn language_of(windows_language: u16) -> Language {
    match windows_language & PRIMARY_LANGUAGE_BITS {
        PORTUGUESE => Language::Portuguese,
        _ => Language::English,
    }
}

fn packed(hotkey: Hotkey) -> u32 {
    let flags = [(hotkey.is_control, CONTROL_BIT), (hotkey.is_alt, ALT_BIT), (hotkey.is_shift, SHIFT_BIT)];

    flags.into_iter().filter(|(is_held, _)| *is_held).fold(u32::from(hotkey.key), |packed, (_, bit)| packed | bit)
}

fn unpacked(number: u32) -> Hotkey {
    Hotkey {
        key: (number & KEY_BITS) as u16,
        is_control: number & CONTROL_BIT != 0,
        is_alt: number & ALT_BIT != 0,
        is_shift: number & SHIFT_BIT != 0,
    }
}

impl SettingsStore for RegistrySettings {
    fn load(&self) -> Settings {
        let defaults = Settings::default();
        let language = registry::read_number(self.key, LANGUAGE).and_then(|index| LANGUAGES.get(index as usize));
        let format = registry::read_number(self.key, IMAGE_FORMAT).and_then(|index| IMAGE_FORMATS.get(index as usize));

        let color_format =
            registry::read_number(self.key, COLOR_FORMAT).and_then(|index| COLOR_FORMATS.get(index as usize));

        let video_quality = self.chosen(VIDEO_QUALITY, &VIDEO_QUALITIES).unwrap_or(defaults.video_quality);
        let rate_so_far = FrameRate::from_before_the_choice(video_quality);

        let mut settings = Settings {
            language: language.copied().unwrap_or(self.windows_language),
            folder: registry::read_text(self.key, FOLDER).map(PathBuf::from),
            file_name: registry::read_text(self.key, FILE_NAME).unwrap_or(defaults.file_name),
            format: format.copied().unwrap_or(defaults.format),
            jpeg_quality: registry::read_number(self.key, JPEG_QUALITY)
                .map_or(defaults.jpeg_quality, |number| jpeg_quality(i32::try_from(number).unwrap_or(i32::MAX))),
            color_format: color_format.copied().unwrap_or(defaults.color_format),
            hotkeys: self.hotkeys(),
            video_quality,
            video_rate: self.chosen(VIDEO_RATE, &FRAME_RATES).unwrap_or(rate_so_far),
            video_format: self.chosen(VIDEO_FORMAT, &VIDEO_FORMATS).unwrap_or(defaults.video_format),
            video_encoder: self.chosen(VIDEO_ENCODER, &VIDEO_ENCODERS).unwrap_or(defaults.video_encoder),
            video_folder: registry::read_text(self.key, VIDEO_FOLDER).map(PathBuf::from),
            smaller_share: registry::read_number(self.key, SMALLER_SHARE).map_or(defaults.smaller_share, |number| {
                Slider::SmallerShare.clamped(i32::try_from(number).unwrap_or(i32::MAX))
            }),
            ..defaults
        };

        self.read_switches(&mut settings);

        settings
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsNotSaved> {
        self.write(settings).map_err(|_| SettingsNotSaved)
    }
}

impl RegistrySettings {
    fn recall_single_area(&self) -> Option<Rect> {
        let [left, top, right, bottom] = LAST_AREA.map(|name| registry::read_number(self.key, name));

        Some(Rect {
            left: left? as i32,
            top: top? as i32,
            right: right? as i32,
            bottom: bottom? as i32,
        })
    }
}

impl RegistrySettings {
    fn recall_files(&self, name: PCWSTR) -> Vec<PathBuf> {
        let text = registry::read_text(self.key, name).unwrap_or_default();

        text.split(FILE_SEPARATOR).filter(|file| !file.is_empty()).map(PathBuf::from).collect()
    }

    fn remember_file(&self, name: PCWSTR, file: &Path, kept: usize) {
        let files = recent::with_newest(&self.recall_files(name), file.to_path_buf(), kept);
        let text: Vec<String> = files.iter().map(|file| file.to_string_lossy().into_owned()).collect();
        let _ = registry::write_text(self.key, name, &text.join(FILE_SEPARATOR));
    }
}

impl AreaMemory for RegistrySettings {
    fn recall(&self) -> Vec<Rect> {
        let Some(text) = registry::read_text(self.key, RECENT_AREAS) else {
            return self.recall_single_area().into_iter().collect();
        };

        text.split(AREA_SEPARATOR).filter_map(parsed_area).collect()
    }

    fn remember(&self, area: Rect) {
        let areas = recent::with_newest(&self.recall(), area, KEPT_AREAS);
        let text: Vec<String> = areas.iter().map(|area| written_area(*area)).collect();
        let _ = registry::write_text(self.key, RECENT_AREAS, &text.join(AREA_SEPARATOR));
    }
}

impl CaptureMemory for RegistrySettings {
    fn recall_captures(&self) -> Vec<PathBuf> {
        self.recall_files(RECENT_CAPTURES)
    }

    fn remember_capture(&self, file: &Path) {
        self.remember_file(RECENT_CAPTURES, file, KEPT_CAPTURES);
    }
}

impl RecordingMemory for RegistrySettings {
    fn recall_recordings(&self) -> Vec<PathBuf> {
        self.recall_files(RECENT_RECORDINGS)
    }

    fn remember_recording(&self, file: &Path) {
        self.remember_file(RECENT_RECORDINGS, file, KEPT_RECORDINGS);
    }
}

fn written_area(area: Rect) -> String {
    [area.left, area.top, area.right, area.bottom].map(|side| side.to_string()).join(SIDE_SEPARATOR)
}

fn parsed_area(text: &str) -> Option<Rect> {
    let sides: Vec<i32> = text.split(SIDE_SEPARATOR).map(|side| side.parse().ok()).collect::<Option<_>>()?;
    let [left, top, right, bottom] = <[i32; 4]>::try_from(sides).ok()?;

    Some(Rect { left, top, right, bottom })
}

impl ChoiceMemory for RegistrySettings {
    fn recall_choices(&self) -> LastChoices {
        let positions = LAST_CHOICES.map(|name| registry::read_number(self.key, name).unwrap_or_default() as usize);
        let tool = registry::read_number(self.key, LAST_TOOL).unwrap_or_default() as usize;

        let styles = registry::read_text(self.key, TOOL_STYLES).and_then(|text| parsed_styles(&text));

        let choices = LastChoices::from_positions(positions).with_tool_at(tool).with_styles(styles.unwrap_or_default());
        let own_color = registry::read_number(self.key, OWN_COLOR).map(Color::from_bgra);
        let backdrop = registry::read_text(self.key, BACKDROP).and_then(|text| Backdrop::read(&text));

        choices
            .with_own_color(own_color.unwrap_or(choices.own_color()))
            .with_backdrop(backdrop.unwrap_or(choices.backdrop()))
    }

    fn remember_choices(&self, choices: LastChoices) {
        for (name, position) in LAST_CHOICES.into_iter().zip(choices.positions()) {
            let _ = registry::write_number(self.key, name, position as u32);
        }

        let _ = registry::write_number(self.key, LAST_TOOL, choices.tool_position() as u32);
        let _ = registry::write_number(self.key, OWN_COLOR, choices.own_color().number());
        let _ = registry::write_text(self.key, BACKDROP, &choices.backdrop().written());
        let _ = registry::write_text(self.key, TOOL_STYLES, &written_styles(choices.styles()));
    }
}

fn written_styles(styles: ToolStyles) -> String {
    let written = |StyleNumbers { color, thickness, backing, extras }| {
        format!("{color}{NUMBER_SEPARATOR}{thickness}{NUMBER_SEPARATOR}{backing}{NUMBER_SEPARATOR}{extras}")
    };

    styles.numbers().map(written).join(STYLE_SEPARATOR)
}

fn parsed_styles(text: &str) -> Option<ToolStyles> {
    let parsed_style = |style: &str| {
        let mut numbers = style.split(NUMBER_SEPARATOR);

        Some(StyleNumbers {
            color: numbers.next()?.parse().ok()?,
            thickness: numbers.next()?.parse().ok()?,
            backing: numbers.next().and_then(|number| number.parse().ok()).unwrap_or_default(),
            extras: numbers.next().and_then(|number| number.parse().ok()).unwrap_or_default(),
        })
    };

    let numbers: Vec<StyleNumbers> = text.split(STYLE_SEPARATOR).map(parsed_style).collect::<Option<_>>()?;

    Some(ToolStyles::from_numbers(&numbers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            settings::{ColorFormat, FrameRate, ImageFormat, VideoEncoder, VideoFormat, VideoQuality},
            shapes::{Backing, Extra, Extras, PALETTE, Tool},
            styles::StyleChange,
        },
        infrastructure::registry::tests::clean_up,
    };

    #[test]
    fn nothing_saved_loads_the_defaults_and_saved_settings_come_back() {
        let key = w!("Software\\capta-tests\\settings");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let first = store.load();

        let changed = Settings {
            language: Language::English,
            shows_copy: false,
            notifies: false,
            checks_updates: false,
            installs_updates: false,
            remembers_area: true,
            shows_loupe: true,
            asks_where_to_save: false,
            captures_cursor: true,
            detects_elements: false,
            keeps_copies: false,
            keeps_drawings: false,
            folder: Some(PathBuf::from("C:\\Capturas")),
            file_name: "tela {time}".into(),
            format: ImageFormat::Jpeg,
            jpeg_quality: 75,
            shrinks_zoomed: true,
            color_format: ColorFormat::Hsl,
            hotkeys: [
                DEFAULT_HOTKEYS[1],
                Hotkey { key: 0x53, is_control: true, is_alt: true, is_shift: false },
                DEFAULT_HOTKEYS[0],
                Hotkey { key: 0x47, is_control: true, is_alt: true, is_shift: false },
                Hotkey { key: 0x50, is_control: true, is_alt: true, is_shift: false },
            ],
            video_quality: VideoQuality::Sharp,
            video_rate: FrameRate::Sixty,
            video_format: VideoFormat::H265,
            video_encoder: VideoEncoder::Processor,
            video_folder: Some(PathBuf::from("D:\\Videos")),
            smaller_share: 35,
            hears_computer: false,
            hears_microphone: true,
            marks_clicks: true,
        };

        store.save(&changed).unwrap();
        let loaded = store.load();
        store.save(&Settings { folder: None, ..changed.clone() }).unwrap();
        let without_folder = store.load().folder;
        clean_up(key);

        assert_eq!(first, Settings::default());
        assert_eq!(loaded, changed);
        assert_eq!(without_folder, None);
    }

    #[test]
    fn a_copy_that_had_automatic_updates_off_by_default_starts_with_them_on_and_can_turn_them_off() {
        let key = w!("Software\\capta-tests\\automatic-updates");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        registry::write_number(key, INSTALLS_UPDATES_WHEN_OFF_BY_DEFAULT, 0).unwrap();
        let updated = store.load();
        store.save(&Settings { installs_updates: false, ..updated.clone() }).unwrap();
        let turned_off = store.load();
        let old_value = registry::read_number(key, INSTALLS_UPDATES_WHEN_OFF_BY_DEFAULT);
        clean_up(key);

        assert!(updated.installs_updates);
        assert!(!turned_off.installs_updates);
        assert_eq!(old_value, None);
    }

    #[test]
    fn a_copy_that_recorded_in_light_before_the_frame_rate_could_be_chosen_keeps_its_15_a_second() {
        let key = w!("Software\\capta-tests\\light-before-the-rate");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        registry::write_number(key, VIDEO_QUALITY, VideoQuality::Light as u32).unwrap();
        let kept = store.load();
        store.save(&Settings { video_rate: FrameRate::Thirty, ..kept.clone() }).unwrap();
        let chosen = store.load();
        clean_up(key);

        assert_eq!((kept.video_quality, kept.video_rate), (VideoQuality::Light, FrameRate::Fifteen));
        assert_eq!((chosen.video_quality, chosen.video_rate), (VideoQuality::Light, FrameRate::Thirty));
    }

    #[test]
    fn a_copy_that_captured_before_saving_hotkeys_keeps_print_screen_and_a_new_one_keeps_the_letters() {
        let used = w!("Software\\capta-tests\\used-hotkeys");
        let fresh = w!("Software\\capta-tests\\fresh-hotkeys");
        let used_store = RegistrySettings { key: used, windows_language: Language::Portuguese };
        let fresh_store = RegistrySettings { key: fresh, windows_language: Language::Portuguese };
        used_store.remember_choices(LastChoices::default());
        let kept = used_store.load().hotkeys;
        let first = fresh_store.load().hotkeys;
        fresh_store.remember_choices(LastChoices::default());
        let after_a_capture = fresh_store.load().hotkeys;
        clean_up(used);
        clean_up(fresh);

        assert_eq!(kept, PRINT_SCREEN_HOTKEYS);
        assert_eq!(first, DEFAULT_HOTKEYS);
        assert_eq!(after_a_capture, DEFAULT_HOTKEYS);
    }

    #[test]
    fn a_copy_from_before_the_recording_hotkeys_keeps_its_three_and_gains_the_others() {
        let key = w!("Software\\capta-tests\\three-hotkeys");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let chosen = Hotkey { key: 0x4B, is_control: true, is_alt: false, is_shift: false };
        store.remember_choices(LastChoices::default());

        for name in &HOTKEYS[..3] {
            registry::write_number(key, *name, packed(chosen)).unwrap();
        }

        let loaded = store.load().hotkeys;
        clean_up(key);

        assert_eq!(loaded, [chosen, chosen, chosen, DEFAULT_HOTKEYS[3], DEFAULT_HOTKEYS[4]]);
    }

    #[test]
    fn only_the_first_start_of_a_copy_that_never_captured_is_the_first_run() {
        let fresh = w!("Software\\capta-tests\\first-run");
        let used = w!("Software\\capta-tests\\not-first-run");
        let fresh_store = RegistrySettings { key: fresh, windows_language: Language::Portuguese };
        let used_store = RegistrySettings { key: used, windows_language: Language::Portuguese };
        used_store.remember_choices(LastChoices::default());
        let first = fresh_store.is_first_run();
        fresh_store.load();
        let second = fresh_store.is_first_run();
        let after_capturing = used_store.is_first_run();
        clean_up(fresh);
        clean_up(used);

        assert!(first);
        assert!(!second && !after_capturing);
    }

    #[test]
    fn element_detection_turned_off_before_blueprint_comes_back_on_and_the_old_value_goes() {
        let key = w!("Software\\capta-tests\\element-detection");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        registry::write_number(key, ACCESSIBLE_DETECTS_ELEMENTS, 0).unwrap();
        let loaded = store.load();
        store.save(&loaded).unwrap();
        let old_value = registry::read_number(key, ACCESSIBLE_DETECTS_ELEMENTS);
        clean_up(key);

        assert!(loaded.detects_elements);
        assert_eq!(old_value, None);
    }

    #[test]
    fn with_no_language_saved_the_one_of_windows_is_used_until_one_is_chosen() {
        let key = w!("Software\\capta-tests\\language");
        let store = RegistrySettings { key, windows_language: Language::English };
        let first = store.load().language;
        store.save(&Settings { language: Language::Portuguese, ..Settings::default() }).unwrap();
        let chosen = store.load().language;
        clean_up(key);

        assert_eq!(first, Language::English);
        assert_eq!(chosen, Language::Portuguese);
    }

    #[test]
    fn portuguese_of_any_country_opens_in_portuguese_and_any_other_language_in_english() {
        let brazil = 0x0416;
        let portugal = 0x0816;
        let united_states = 0x0409;
        let spain = 0x0C0A;

        assert_eq!(language_of(brazil), Language::Portuguese);
        assert_eq!(language_of(portugal), Language::Portuguese);
        assert_eq!(language_of(united_states), Language::English);
        assert_eq!(language_of(spain), Language::English);
    }

    #[test]
    fn the_faces_of_the_split_buttons_and_the_styles_of_the_tools_come_back() {
        let key = w!("Software\\capta-tests\\last-choices");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let nothing = store.recall_choices();
        let thick_blue = StyleChange {
            color: Some(PALETTE[3]),
            thickness: Some(8),
            backing: Some(Backing::Plate),
            extras: Some(Extras::NONE.toggled(Extra::TwoHeads)),
        };
        let of_a_brand = Color::from_bgra(0x1A_73E8);
        let chosen = LastChoices::from_positions([1, 0, 1])
            .with_tool_at(8)
            .styling(Tool::Text, thick_blue)
            .styling(Tool::Badge, StyleChange { color: Some(of_a_brand), ..StyleChange::default() })
            .with_own_color(Color::from_bgra(0x12_3456))
            .with_backdrop(Backdrop::default().with_swatch(4).turned());
        store.remember_choices(chosen);
        let recalled = store.recall_choices();
        clean_up(key);

        assert_eq!(nothing, LastChoices::default());
        assert_eq!(recalled, chosen);
    }

    #[test]
    fn recent_areas_come_back_newest_first_also_on_a_monitor_left_of_the_main_one() {
        let key = w!("Software\\capta-tests\\recent-areas");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let left_monitor = Rect { left: -1920, top: -200, right: -100, bottom: 900 };
        let main_monitor = Rect { left: 100, top: 100, right: 600, bottom: 400 };
        let nothing = store.recall();
        store.remember(left_monitor);
        store.remember(main_monitor);
        store.remember(left_monitor);
        let recalled = store.recall();
        clean_up(key);

        assert_eq!(nothing, []);
        assert_eq!(recalled, [left_monitor, main_monitor]);
    }

    #[test]
    fn recent_captures_come_back_newest_first_without_repeating() {
        let key = w!("Software\\capta-tests\\recent-captures");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let [first, second] = [Path::new("C:\\Capturas\\a b.png"), Path::new("D:\\Outra\\c (2).png")];
        let nothing = store.recall_captures();
        store.remember_capture(first);
        store.remember_capture(second);
        store.remember_capture(first);
        let recalled = store.recall_captures();
        clean_up(key);

        assert_eq!(nothing, Vec::<PathBuf>::new());
        assert_eq!(recalled, [first, second]);
    }

    #[test]
    fn the_last_recordings_are_kept_apart_from_the_captures() {
        let key = w!("Software\\capta-tests\\recent-recordings");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let videos: Vec<PathBuf> =
            (0..=KEPT_RECORDINGS).map(|number| format!("C:\\Vídeos\\{number}.mp4").into()).collect();
        videos.iter().for_each(|video| store.remember_recording(video));
        let (recordings, captures) = (store.recall_recordings(), store.recall_captures());
        clean_up(key);

        assert!(recordings.iter().eq(videos[1..].iter().rev()));
        assert!(captures.is_empty());
    }

    #[test]
    fn the_area_kept_before_the_history_comes_back_as_the_newest() {
        let key = w!("Software\\capta-tests\\single-area");
        let store = RegistrySettings { key, windows_language: Language::Portuguese };
        let single = Rect { left: -50, top: 20, right: 300, bottom: 200 };

        for (name, side) in LAST_AREA.into_iter().zip([single.left, single.top, single.right, single.bottom]) {
            registry::write_number(key, name, side as u32).unwrap();
        }

        let recalled = store.recall();
        clean_up(key);

        assert_eq!(recalled, [single]);
    }
}
