use std::{ops::RangeInclusive, path::PathBuf};

pub const DEFAULT_FILE_NAME: &str = "Captura {data} {hora}";
const FALLBACK_FILE_NAME: &str = "capta";
const FORBIDDEN_IN_FILE_NAMES: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const REPLACEMENT: char = '-';
const DATE_TOKENS: [&str; 2] = ["{data}", "{date}"];
const TIME_TOKENS: [&str; 2] = ["{hora}", "{time}"];
const FUNCTION_KEYS: RangeInclusive<u16> = 0x70..=0x87;
const KEY_SEPARATOR: &str = " + ";
pub const PRINT_SCREEN: u16 = 0x2C;

pub const DEFAULT_HOTKEYS: [Hotkey; 3] = [
    Hotkey {
        key: PRINT_SCREEN,
        is_control: false,
        is_alt: false,
        is_shift: false,
    },
    Hotkey {
        key: PRINT_SCREEN,
        is_control: false,
        is_alt: false,
        is_shift: true,
    },
    Hotkey {
        key: PRINT_SCREEN,
        is_control: false,
        is_alt: true,
        is_shift: false,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub key: u16,
    pub is_control: bool,
    pub is_alt: bool,
    pub is_shift: bool,
}

impl Hotkey {
    pub fn is_usable(self) -> bool {
        self.is_control || self.is_alt || self.key == PRINT_SCREEN || FUNCTION_KEYS.contains(&self.key)
    }

    pub fn label(self, key_name: &str) -> String {
        let held = [(self.is_control, "Ctrl"), (self.is_alt, "Alt"), (self.is_shift, "Shift")];
        let modifiers = held.into_iter().filter(|(is_held, _)| *is_held).map(|(_, name)| name);

        modifiers.chain([key_name]).collect::<Vec<_>>().join(KEY_SEPARATOR)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Portuguese,
    English,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub language: Language,
    pub notifies: bool,
    pub folder: Option<PathBuf>,
    pub file_name: String,
    pub hotkeys: [Hotkey; 3],
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: Language::default(),
            notifies: true,
            folder: None,
            file_name: DEFAULT_FILE_NAME.into(),
            hotkeys: DEFAULT_HOTKEYS,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

pub fn file_name(pattern: &str, at: Moment) -> String {
    let date = format!("{:04}-{:02}-{:02}", at.year, at.month, at.day);
    let time = format!("{:02}-{:02}-{:02}", at.hour, at.minute, at.second);
    let dated = DATE_TOKENS.iter().fold(pattern.to_owned(), |name, token| name.replace(token, &date));
    let timed = TIME_TOKENS.iter().fold(dated, |name, token| name.replace(token, &time));
    let safe: String = timed.chars().map(|unit| if is_forbidden(unit) { REPLACEMENT } else { unit }).collect();
    let trimmed = safe.trim().trim_end_matches('.');

    match trimmed.is_empty() {
        true => FALLBACK_FILE_NAME.into(),
        false => trimmed.into(),
    }
}

fn is_forbidden(unit: char) -> bool {
    unit.is_control() || FORBIDDEN_IN_FILE_NAMES.contains(&unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOMENT: Moment = Moment {
        year: 2026,
        month: 12,
        day: 9,
        hour: 14,
        minute: 32,
        second: 5,
    };

    #[test]
    fn the_default_name_spells_out_the_date_and_time() {
        assert_eq!(file_name(DEFAULT_FILE_NAME, MOMENT), "Captura 2026-12-09 14-32-05");
    }

    #[test]
    fn english_tokens_work_too() {
        assert_eq!(file_name("shot {date} at {time}", MOMENT), "shot 2026-12-09 at 14-32-05");
    }

    #[test]
    fn characters_windows_refuses_in_names_are_replaced() {
        assert_eq!(file_name("a/b:c?{hora}", MOMENT), "a-b-c-14-32-05");
    }

    #[test]
    fn a_hotkey_reads_with_its_modifiers_first() {
        let hotkey = Hotkey { key: 0x41, is_control: true, is_alt: false, is_shift: true };

        assert_eq!(hotkey.label("A"), "Ctrl + Shift + A");
        assert_eq!(DEFAULT_HOTKEYS[0].label("PrtSc"), "PrtSc");
    }

    #[test]
    fn a_hotkey_that_would_eat_typing_is_not_usable() {
        let plain = |key| Hotkey { key, is_control: false, is_alt: false, is_shift: false };

        assert!(!plain(0x41).is_usable());
        assert!(!Hotkey { is_shift: true, ..plain(0x41) }.is_usable());
        assert!(Hotkey { is_control: true, ..plain(0x41) }.is_usable());
        assert!(plain(0x74).is_usable());
        assert!(DEFAULT_HOTKEYS.iter().all(|hotkey| hotkey.is_usable()));
    }

    #[test]
    fn a_name_left_empty_falls_back_to_the_app_name() {
        assert_eq!(file_name("  . ", MOMENT), FALLBACK_FILE_NAME);
    }
}
