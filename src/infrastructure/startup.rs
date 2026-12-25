use std::path::PathBuf;

use windows::core::{PCWSTR, Result, w};

use super::registry;
use crate::domain::settings::Startup;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const WINDOWS_CHOICES_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const VALUE_NAME: PCWSTR = w!("capta");
const TURNED_OFF_BIT: u8 = 1;

pub fn state() -> Startup {
    state_at(RUN_KEY, WINDOWS_CHOICES_KEY)
}

pub fn toggle() -> Result<()> {
    match is_on_at(RUN_KEY) {
        true => registry::delete(RUN_KEY, VALUE_NAME),
        false => turn_on_at(RUN_KEY),
    }
}

pub fn started_copy() -> Option<PathBuf> {
    let command = registry::read_text(RUN_KEY, VALUE_NAME)?;

    Some(PathBuf::from(command.trim_matches('"')))
}

fn state_at(run: PCWSTR, windows_choices: PCWSTR) -> Startup {
    match (is_on_at(run), is_turned_off_by_windows(windows_choices)) {
        (false, _) => Startup::Off,
        (true, false) => Startup::On,
        (true, true) => Startup::TurnedOffByWindows,
    }
}

fn is_turned_off_by_windows(key: PCWSTR) -> bool {
    let choice = registry::read_bytes(key, VALUE_NAME).unwrap_or_default();

    choice.first().is_some_and(|flags| flags & TURNED_OFF_BIT != 0)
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
    use crate::infrastructure::registry::tests::{clean_up, write_bytes};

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
    fn windows_can_turn_off_a_startup_that_capta_registered() {
        let (run, choices) = (w!("Software\\capta-tests\\run"), w!("Software\\capta-tests\\startup-choices"));
        let state = || state_at(run, choices);
        write_bytes(choices, VALUE_NAME, &[3, 0, 0, 0]);
        let not_registered = state();
        turn_on_at(run).unwrap();
        let turned_off = state();
        write_bytes(choices, VALUE_NAME, &[2, 0, 0, 0]);
        let allowed = state();
        registry::delete(choices, VALUE_NAME).unwrap();
        let never_touched = state();
        clean_up(run);
        clean_up(choices);

        assert_eq!([not_registered, turned_off], [Startup::Off, Startup::TurnedOffByWindows]);
        assert_eq!([allowed, never_touched], [Startup::On, Startup::On]);
    }

    #[test]
    fn the_command_quotes_the_executable_path() {
        let command = command().unwrap();

        assert!(command.starts_with('"') && command.ends_with(".exe\""));
    }
}
