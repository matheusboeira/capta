use std::path::PathBuf;

use windows::core::{PCWSTR, w};

use super::registry;
use crate::{
    application::ports::{SettingsNotSaved, SettingsStore},
    domain::settings::{DEFAULT_HOTKEYS, Hotkey, Language, Settings, with_english_tokens},
};

const SETTINGS_KEY: PCWSTR = w!("Software\\capta");
const LANGUAGE: PCWSTR = w!("Language");
const NOTIFIES: PCWSTR = w!("Notifies");
const FOLDER: PCWSTR = w!("Folder");
const FILE_NAME: PCWSTR = w!("FileName");
const HOTKEYS: [PCWSTR; 3] = [w!("AreaHotkey"), w!("ScreenHotkey"), w!("WindowHotkey")];
const LANGUAGES: [Language; 2] = [Language::Portuguese, Language::English];
const KEY_BITS: u32 = 0xFFFF;
const CONTROL_BIT: u32 = 1 << 16;
const ALT_BIT: u32 = 1 << 17;
const SHIFT_BIT: u32 = 1 << 18;

pub struct RegistrySettings {
    key: PCWSTR,
}

impl RegistrySettings {
    pub fn new() -> RegistrySettings {
        RegistrySettings { key: SETTINGS_KEY }
    }

    fn write(&self, settings: &Settings) -> windows::core::Result<()> {
        registry::write_number(self.key, LANGUAGE, settings.language as u32)?;
        registry::write_number(self.key, NOTIFIES, u32::from(settings.notifies))?;
        registry::write_text(self.key, FILE_NAME, &settings.file_name)?;

        for (name, hotkey) in HOTKEYS.into_iter().zip(settings.hotkeys) {
            registry::write_number(self.key, name, packed(hotkey))?;
        }

        match &settings.folder {
            Some(folder) => registry::write_text(self.key, FOLDER, &folder.to_string_lossy()),
            None => registry::delete(self.key, FOLDER),
        }
    }
}

impl RegistrySettings {
    fn hotkeys(&self) -> [Hotkey; 3] {
        let stored = HOTKEYS.map(|name| registry::read_number(self.key, name).map(unpacked));

        [0, 1, 2].map(|index| stored[index].unwrap_or(DEFAULT_HOTKEYS[index]))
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

        Settings {
            language: language.copied().unwrap_or(defaults.language),
            notifies: registry::read_number(self.key, NOTIFIES).map_or(defaults.notifies, |number| number != 0),
            folder: registry::read_text(self.key, FOLDER).map(PathBuf::from),
            file_name: registry::read_text(self.key, FILE_NAME)
                .map_or(defaults.file_name, |name| with_english_tokens(&name)),
            hotkeys: self.hotkeys(),
        }
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsNotSaved> {
        self.write(settings).map_err(|_| SettingsNotSaved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::registry::tests::clean_up;

    #[test]
    fn nothing_saved_loads_the_defaults_and_saved_settings_come_back() {
        let key = w!("Software\\capta-tests\\settings");
        let store = RegistrySettings { key };
        let first = store.load();

        let changed = Settings {
            language: Language::English,
            notifies: false,
            folder: Some(PathBuf::from("C:\\Capturas")),
            file_name: "tela {time}".into(),
            hotkeys: [
                DEFAULT_HOTKEYS[1],
                Hotkey { key: 0x53, is_control: true, is_alt: true, is_shift: false },
                DEFAULT_HOTKEYS[0],
            ],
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
}
