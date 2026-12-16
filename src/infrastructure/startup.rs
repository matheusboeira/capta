use std::path::PathBuf;

use windows::core::{PCWSTR, Result, w};

use super::registry;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("capta");

pub fn is_on() -> bool {
    is_on_at(RUN_KEY)
}

pub fn toggle() -> Result<()> {
    match is_on() {
        true => registry::delete(RUN_KEY, VALUE_NAME),
        false => turn_on_at(RUN_KEY),
    }
}

pub fn started_copy() -> Option<PathBuf> {
    let command = registry::read_text(RUN_KEY, VALUE_NAME)?;

    Some(PathBuf::from(command.trim_matches('"')))
}

fn is_on_at(key: PCWSTR) -> bool {
    let Some(expected) = command() else {
        return false;
    };

    registry::read_text(key, VALUE_NAME) == Some(expected)
}

fn turn_on_at(key: PCWSTR) -> Result<()> {
    let command = command().ok_or_else(windows::core::Error::empty)?;

    registry::write_text(key, VALUE_NAME, &command)
}

fn command() -> Option<String> {
    let executable = std::env::current_exe().ok()?;

    Some(format!("\"{}\"", executable.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::registry::tests::clean_up;

    const TEST_KEY: PCWSTR = w!("Software\\capta-tests\\startup");

    #[test]
    fn turning_on_registers_this_executable_and_turning_off_removes_it() {
        let was_off = !is_on_at(TEST_KEY);
        turn_on_at(TEST_KEY).unwrap();
        let is_registered = is_on_at(TEST_KEY);
        registry::delete(TEST_KEY, VALUE_NAME).unwrap();
        let is_still_on = is_on_at(TEST_KEY);
        clean_up(TEST_KEY);

        assert!(was_off);
        assert!(is_registered);
        assert!(!is_still_on);
    }

    #[test]
    fn the_command_quotes_the_executable_path() {
        let command = command().unwrap();

        assert!(command.starts_with('"') && command.ends_with(".exe\""));
    }
}
