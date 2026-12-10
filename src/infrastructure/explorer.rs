use std::path::Path;

use windows::{
    Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems},
    core::{Error, HSTRING, Result},
};

pub fn select_in_folder(file: &Path) -> Result<()> {
    let item = unsafe { ILCreateFromPathW(&HSTRING::from(file.as_os_str())) };

    if item.is_null() {
        return Err(Error::empty());
    }

    let opened = unsafe { SHOpenFolderAndSelectItems(item, None, 0) };
    unsafe { ILFree(Some(item)) };

    opened
}
