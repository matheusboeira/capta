use std::path::Path;

use windows::{
    Win32::UI::{
        Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

const PRINT_SCREEN_SETTING: PCWSTR = w!("ms-settings:easeofaccess-keyboard");

pub fn open_print_screen_setting() {
    unsafe { ShellExecuteW(None, w!("open"), PRINT_SCREEN_SETTING, None, None, SW_SHOWNORMAL) };
}

pub fn select_in_folder(file: &Path) -> Result<()> {
    let item = unsafe { ILCreateFromPathW(&HSTRING::from(file.as_os_str())) };

    if item.is_null() {
        return Err(Error::empty());
    }

    let opened = unsafe { SHOpenFolderAndSelectItems(item, None, 0) };
    unsafe { ILFree(Some(item)) };

    opened
}
