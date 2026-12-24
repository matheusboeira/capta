use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW},
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Downloads, FOLDERID_UserProgramFiles, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath},
    },
    core::{GUID, HSTRING, PCWSTR, w},
};

use super::{executable_swap, last_update::LastUpdate, registry, startup};
use crate::{
    application::ports::ReleaseFeed,
    domain::{
        recent::with_newest,
        release::{OlderCopy, Release, Version},
    },
};

const KEY: PCWSTR = w!("Software\\capta");
const COPIES: PCWSTR = w!("Copies");
const SEPARATOR: &str = "|";
const REMEMBERED: usize = 8;
const EXECUTABLE: &str = "capta.exe";
const INSTALLED: &str = "capta\\capta.exe";
const HALF: u32 = 16;
const LOW_HALF: u32 = 0xFFFF;

pub fn remember_this_copy() {
    if let Ok(here) = env::current_exe() {
        remember_at(KEY, here);
    }
}

pub fn older_copy() -> Option<OlderCopy> {
    let here = env::current_exe().ok()?;
    let this_version = Version::of_this_build();

    let others = remembered_at(KEY)
        .into_iter()
        .chain(usual_places())
        .filter(|file| file.is_file() && !is_same_file(file, &here))
        .map(described);

    others.into_iter().find(|copy| copy.version.is_none_or(|version| version < this_version))
}

pub fn update(copy: &Path) -> io::Result<()> {
    executable_swap::replace(copy, &fs::read(env::current_exe()?)?)
}

fn remembered_at(key: PCWSTR) -> Vec<PathBuf> {
    let text = registry::read_text(key, COPIES).unwrap_or_default();

    text.split(SEPARATOR).filter(|path| !path.is_empty()).map(PathBuf::from).collect()
}

fn remember_at(key: PCWSTR, copy: PathBuf) {
    let copies = with_newest(&remembered_at(key), copy, REMEMBERED);
    let text: Vec<String> = copies.iter().map(|copy| copy.display().to_string()).collect();
    let _ = registry::write_text(key, COPIES, &text.join(SEPARATOR));
}

fn usual_places() -> Vec<PathBuf> {
    let installed = known_folder(&FOLDERID_UserProgramFiles).map(|folder| folder.join(INSTALLED));
    let downloaded = known_folder(&FOLDERID_Downloads).map(|folder| folder.join(EXECUTABLE));

    [startup::started_copy(), installed, downloaded].into_iter().flatten().collect()
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    let path = unsafe { SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None) }.ok()?;
    let folder = unsafe { path.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(path.0.cast())) };

    folder.map(PathBuf::from)
}

pub fn is_same_file(one: &Path, other: &Path) -> bool {
    matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

fn described(file: PathBuf) -> OlderCopy {
    let version = version_of(&file);
    let latest = LastUpdate.manifest().and_then(|manifest| Release::parse(&manifest)).map(|release| release.version);

    OlderCopy {
        path: file.display().to_string(),
        version,
        updates_itself: version.is_some() && latest > version,
    }
}

fn version_of(file: &Path) -> Option<Version> {
    let name = HSTRING::from(file);
    let size = unsafe { GetFileVersionInfoSizeW(&name, None) };
    let mut block = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(&name, None, size, block.as_mut_ptr().cast()) }.ok()?;
    let (mut found, mut length) = (std::ptr::null_mut(), 0);
    unsafe { VerQueryValueW(block.as_ptr().cast(), w!("\\"), &mut found, &mut length) }.ok().ok()?;
    let info = unsafe { found.cast::<VS_FIXEDFILEINFO>().as_ref() }?;
    let (first, last) = (info.dwFileVersionMS, info.dwFileVersionLS);

    Version::parse(&format!("{}.{}.{}", first >> HALF, first & LOW_HALF, last >> HALF))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::registry::tests::clean_up;

    #[test]
    fn the_version_is_read_from_the_file_and_one_without_it_has_none() {
        let windows = PathBuf::from(env::var("SystemRoot").unwrap());
        let plain = env::temp_dir().join(format!("capta-test-no-version-{}.exe", std::process::id()));
        fs::write(&plain, b"capta").unwrap();
        let unversioned = version_of(&plain);
        fs::remove_file(&plain).unwrap();

        assert!(version_of(&windows.join("explorer.exe")).is_some());
        assert_eq!(unversioned, None);
    }

    #[test]
    fn a_copy_is_remembered_once_and_the_latest_one_run_comes_first() {
        let key = w!("Software\\capta-tests\\copies");

        for copy in ["C:\\a\\capta.exe", "C:\\b\\capta.exe", "C:\\a\\capta.exe"] {
            remember_at(key, PathBuf::from(copy));
        }

        let remembered = remembered_at(key);
        clean_up(key);

        assert_eq!(remembered, ["C:\\a\\capta.exe", "C:\\b\\capta.exe"].map(PathBuf::from));
    }

    #[test]
    fn the_same_file_is_recognized_however_its_path_is_written() {
        let windows = PathBuf::from(env::var("SystemRoot").unwrap());
        let shouted = PathBuf::from(windows.display().to_string().to_uppercase());

        assert!(is_same_file(&windows, &shouted));
        assert!(!is_same_file(&windows, &windows.join("System32")));
        assert!(!is_same_file(Path::new("C:\\capta-no-such-file"), Path::new("C:\\capta-no-such-file")));
    }
}
