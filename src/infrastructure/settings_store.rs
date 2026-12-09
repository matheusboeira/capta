use std::path::PathBuf;

use windows::core::{PCWSTR, w};

use super::registry;
use crate::{
    application::ports::{SettingsNotSaved, SettingsStore},
    domain::settings::{Language, Settings},
};

const SETTINGS_KEY: PCWSTR = w!("Software\\capta");
const LANGUAGE: PCWSTR = w!("Language");
const NOTIFIES: PCWSTR = w!("Notifies");
const FOLDER: PCWSTR = w!("Folder");
const FILE_NAME: PCWSTR = w!("FileName");
const LANGUAGES: [Language; 2] = [Language::Portuguese, Language::English];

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

        match &settings.folder {
            Some(folder) => registry::write_text(self.key, FOLDER, &folder.to_string_lossy()),
            None => registry::delete(self.key, FOLDER),
        }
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
            file_name: registry::read_text(self.key, FILE_NAME).unwrap_or(defaults.file_name),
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
            file_name: "tela {hora}".into(),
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
