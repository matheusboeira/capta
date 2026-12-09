use std::{ffi::c_void, iter};

use windows::{
    Win32::{
        Foundation::E_FAIL,
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
        },
    },
    core::{Error, PCWSTR, Result, w},
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("capta");
const BYTES_PER_UNIT: u32 = 2;

pub fn is_on() -> bool {
    is_on_at(RUN_KEY)
}

pub fn toggle() -> Result<()> {
    match is_on() {
        true => turn_off_at(RUN_KEY),
        false => turn_on_at(RUN_KEY),
    }
}

fn is_on_at(key: PCWSTR) -> bool {
    let Ok(expected) = command() else {
        return false;
    };

    registered_at(key) == Some(expected)
}

fn turn_on_at(key: PCWSTR) -> Result<()> {
    let command = command()?;
    let size = command.len() as u32 * BYTES_PER_UNIT;

    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, VALUE_NAME, REG_SZ.0, Some(command.as_ptr().cast()), size).ok() }
}

fn turn_off_at(key: PCWSTR) -> Result<()> {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, VALUE_NAME).ok() }
}

fn registered_at(key: PCWSTR) -> Option<Vec<u16>> {
    let mut size = 0;
    read_value(key, None, &mut size)?;
    let mut value = vec![0u16; (size / BYTES_PER_UNIT) as usize];
    read_value(key, Some(value.as_mut_ptr().cast()), &mut size)?;
    value.truncate((size / BYTES_PER_UNIT) as usize);

    Some(value)
}

fn read_value(key: PCWSTR, data: Option<*mut c_void>, size: &mut u32) -> Option<()> {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, VALUE_NAME, RRF_RT_REG_SZ, None, data, Some(size)) }.ok().ok()
}

fn command() -> Result<Vec<u16>> {
    let executable = std::env::current_exe().map_err(|_| Error::from(E_FAIL))?;
    let quoted = format!("\"{}\"", executable.display());

    Ok(quoted.encode_utf16().chain(iter::once(0)).collect())
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Registry::RegDeleteKeyW;

    use super::*;

    const TEST_KEY: PCWSTR = w!("Software\\capta-tests\\startup");
    const TEST_PARENT: PCWSTR = w!("Software\\capta-tests");

    #[test]
    fn turning_on_registers_this_executable_and_turning_off_removes_it() {
        let was_off = !is_on_at(TEST_KEY);
        turn_on_at(TEST_KEY).unwrap();
        let is_registered = is_on_at(TEST_KEY);
        turn_off_at(TEST_KEY).unwrap();

        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, TEST_KEY);
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, TEST_PARENT);
        }

        assert!(was_off);
        assert!(is_registered);
        assert!(!is_on_at(TEST_KEY));
    }

    #[test]
    fn the_command_quotes_the_executable_path_and_ends_in_a_null() {
        let command = String::from_utf16_lossy(&command().unwrap());

        assert!(command.starts_with('"'));
        assert!(command.ends_with("\"\0"));
    }
}
