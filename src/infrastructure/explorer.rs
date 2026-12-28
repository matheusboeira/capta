use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    thread,
};

use windows::{
    Win32::{
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::{
            Shell::{
                FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
                ILCreateFromPathW, ILFree, SHFILEOPSTRUCTW, SHFileOperationW, SHOpenFolderAndSelectItems,
                ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR, w},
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
    fn take(&self, link: &str) -> Result<Receipt, DeliveryFailure> {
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

pub fn select_in_folder(file: &Path) {
    let file = HSTRING::from(file.as_os_str());
    thread::spawn(move || select_while_dispatching_messages(&file));
}

fn select_while_dispatching_messages(file: &HSTRING) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let item = unsafe { ILCreateFromPathW(file) };

    if !item.is_null() {
        let _ = unsafe { SHOpenFolderAndSelectItems(item, None, 0) };
        unsafe { ILFree(Some(item)) };
    }

    unsafe { CoUninitialize() };
}

#[cfg(test)]
mod tests {
    use windows::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_APP},
    };

    use super::*;

    #[test]
    #[ignore]
    fn no_message_is_dispatched_while_the_folder_opens() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let folder = std::env::temp_dir().join(format!("capta-test-folder-{}", std::process::id()));
        let file = folder.join("video.mp4");
        fs::create_dir_all(&folder).unwrap();
        fs::write(&file, []).unwrap();
        let mut message = MSG::default();
        let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, Default::default(), Default::default()) }.unwrap();

        select_in_folder(&file);

        assert!(unsafe { PeekMessageW(&mut message, None, WM_APP, WM_APP, PM_REMOVE) }.as_bool());
    }
}
