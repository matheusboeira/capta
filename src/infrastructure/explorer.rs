use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use windows::{
    Win32::UI::{
        Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
            ILCreateFromPathW, ILFree, SHFILEOPSTRUCTW, SHFileOperationW, SHOpenFolderAndSelectItems, ShellExecuteW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use crate::application::ports::{CodeOutlet, DeliveryFailure, Receipt};

const LAST_ERROR_CODE: isize = 32;
const PRINT_SCREEN_SETTING: PCWSTR = w!("ms-settings:easeofaccess-keyboard");
const STARTUP_SETTING: PCWSTR = w!("ms-settings:startupapps");

pub fn open_print_screen_setting() {
    open_setting(PRINT_SCREEN_SETTING);
}

pub fn open_startup_setting() {
    open_setting(STARTUP_SETTING);
}

fn open_setting(setting: PCWSTR) {
    unsafe { ShellExecuteW(None, w!("open"), setting, None, None, SW_SHOWNORMAL) };
}

pub struct Browser;

impl CodeOutlet for Browser {
    fn take(&self, link: &str) -> std::result::Result<Receipt, DeliveryFailure> {
        let opened = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(link), None, None, SW_SHOWNORMAL) };

        if opened.0 as isize > LAST_ERROR_CODE { Ok(Receipt::Opened) } else { Err(DeliveryFailure::LinkNotOpened) }
    }
}

pub fn recycle(files: &[PathBuf]) -> bool {
    let separated = files.iter().flat_map(|file| file.as_os_str().encode_wide().chain([0]));
    let list: Vec<u16> = separated.chain([0]).collect();

    let mut request = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(list.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };

    unsafe { SHFileOperationW(&mut request) == 0 }
}

pub fn open_folder(folder: &Path) -> bool {
    let is_there = fs::create_dir_all(folder).is_ok();
    let folder = HSTRING::from(folder.as_os_str());

    is_there
        && unsafe { ShellExecuteW(None, w!("open"), &folder, None, None, SW_SHOWNORMAL) }.0 as isize > LAST_ERROR_CODE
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
