use std::{ffi::c_void, iter};

use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{
            HKEY_CURRENT_USER, REG_DWORD, REG_ROUTINE_FLAGS, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_BINARY,
            RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
        },
    },
    core::{PCWSTR, Result},
};

const BYTES_PER_UNIT: u32 = 2;

pub fn read_text(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut size = 0;
    read(key, name, RRF_RT_REG_SZ, None, &mut size)?;
    let mut text = vec![0u16; (size / BYTES_PER_UNIT) as usize];
    read(key, name, RRF_RT_REG_SZ, Some(text.as_mut_ptr().cast()), &mut size)?;
    let length = text.iter().position(|unit| *unit == 0).unwrap_or(text.len());

    Some(String::from_utf16_lossy(&text[..length]))
}

pub fn read_number(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut number = 0u32;
    let mut size = size_of::<u32>() as u32;
    read(key, name, RRF_RT_REG_DWORD, Some((&raw mut number).cast()), &mut size)?;

    Some(number)
}

pub fn read_bytes(key: PCWSTR, name: PCWSTR) -> Option<Vec<u8>> {
    let mut size = 0;
    read(key, name, RRF_RT_REG_BINARY, None, &mut size)?;
    let mut bytes = vec![0u8; size as usize];
    read(key, name, RRF_RT_REG_BINARY, Some(bytes.as_mut_ptr().cast()), &mut size)?;
    bytes.truncate(size as usize);

    Some(bytes)
}

pub fn write_text(key: PCWSTR, name: PCWSTR, text: &str) -> Result<()> {
    let wide: Vec<u16> = text.encode_utf16().chain(iter::once(0)).collect();

    write(key, name, REG_SZ, wide.as_ptr().cast(), wide.len() as u32 * BYTES_PER_UNIT)
}

pub fn write_number(key: PCWSTR, name: PCWSTR, number: u32) -> Result<()> {
    write(key, name, REG_DWORD, (&raw const number).cast(), size_of::<u32>() as u32)
}

pub fn delete(key: PCWSTR, name: PCWSTR) -> Result<()> {
    let deleted = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) };

    match deleted {
        ERROR_FILE_NOT_FOUND => Ok(()),
        _ => deleted.ok(),
    }
}

fn read(key: PCWSTR, name: PCWSTR, kind: REG_ROUTINE_FLAGS, data: Option<*mut c_void>, size: &mut u32) -> Option<()> {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, kind, None, data, Some(size)) }.ok().ok()
}

fn write(key: PCWSTR, name: PCWSTR, kind: REG_VALUE_TYPE, data: *const c_void, size: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, kind.0, Some(data), size).ok() }
}

#[cfg(test)]
pub mod tests {
    use windows::{
        Win32::System::Registry::{REG_BINARY, RegDeleteKeyW, RegDeleteTreeW},
        core::w,
    };

    use super::*;

    const TEST_ROOT: PCWSTR = w!("Software\\capta-tests");

    pub fn write_bytes(key: PCWSTR, name: PCWSTR, bytes: &[u8]) {
        write(key, name, REG_BINARY, bytes.as_ptr().cast(), bytes.len() as u32).unwrap();
    }

    pub fn clean_up(key: PCWSTR) {
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, key);
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, key);
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, TEST_ROOT);
        }
    }

    #[test]
    fn values_come_back_as_written_and_a_missing_one_reads_as_none() {
        let key = w!("Software\\capta-tests\\registry");
        write_text(key, w!("text"), "Captura {data}").unwrap();
        write_number(key, w!("number"), 7).unwrap();
        let text = read_text(key, w!("text"));
        let number = read_number(key, w!("number"));
        delete(key, w!("text")).unwrap();
        let deleted = read_text(key, w!("text"));
        let deleted_again = delete(key, w!("text"));
        clean_up(key);

        assert_eq!(text.as_deref(), Some("Captura {data}"));
        assert_eq!(number, Some(7));
        assert_eq!(deleted, None);
        assert!(deleted_again.is_ok());
    }
}
