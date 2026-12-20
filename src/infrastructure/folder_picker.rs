use std::path::{Path, PathBuf};

use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
            FileSaveDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName,
            SIGDN_FILESYSPATH,
        },
    },
    core::{HSTRING, w},
};

use crate::domain::settings::ImageFormat;

const FILE_TYPES: [[COMDLG_FILTERSPEC; 1]; 2] = [
    [COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") }],
    [COMDLG_FILTERSPEC { pszName: w!("JPEG"), pszSpec: w!("*.jpg;*.jpeg") }],
];

const OPENED_TYPES: [COMDLG_FILTERSPEC; 1] = [COMDLG_FILTERSPEC {
    pszName: w!("PNG, JPEG, BMP, GIF"),
    pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.gif"),
}];

pub fn pick_image_to_open(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST).ok()?;
        dialog.SetFileTypes(&OPENED_TYPES).ok()?;
        dialog.Show(Some(owner)).ok()?;

        file_system_path(&dialog.GetResult().ok()?)
    }
}

pub fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        dialog.Show(Some(owner)).ok()?;

        file_system_path(&dialog.GetResult().ok()?)
    }
}

pub fn pick_image_file(owner: HWND, start: Option<&Path>, name: &str, format: ImageFormat) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetFileTypes(&FILE_TYPES[format as usize]).ok()?;
        dialog.SetDefaultExtension(&HSTRING::from(format.extension())).ok()?;
        dialog.SetFileName(&HSTRING::from(name)).ok()?;

        if let Some(folder) = start.and_then(shell_item) {
            dialog.SetDefaultFolder(&folder).ok()?;
        }

        dialog.Show(Some(owner)).ok()?;

        file_system_path(&dialog.GetResult().ok()?)
    }
}

fn shell_item(folder: &Path) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(folder), None).ok() }
}

fn file_system_path(item: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let chosen = PathBuf::from(String::from_utf16_lossy(path.as_wide()));
        CoTaskMemFree(Some(path.0 as _));

        Some(chosen)
    }
}
