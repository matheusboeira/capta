use std::path::PathBuf;

pub const DEFAULT_FILE_NAME: &str = "Captura {data} {hora}";
const FALLBACK_FILE_NAME: &str = "capta";
const FORBIDDEN_IN_FILE_NAMES: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const REPLACEMENT: char = '-';
const DATE_TOKENS: [&str; 2] = ["{data}", "{date}"];
const TIME_TOKENS: [&str; 2] = ["{hora}", "{time}"];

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
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: Language::default(),
            notifies: true,
            folder: None,
            file_name: DEFAULT_FILE_NAME.into(),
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
    fn a_name_left_empty_falls_back_to_the_app_name() {
        assert_eq!(file_name("  . ", MOMENT), FALLBACK_FILE_NAME);
    }
}
