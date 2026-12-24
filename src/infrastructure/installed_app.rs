use std::{
    env,
    path::{Path, PathBuf},
};

use windows::core::{PCWSTR, w};

use super::{other_copies::is_same_file, registry};
use crate::domain::release::Version;

const KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{27F1BC10-9E12-4E4A-AD6A-147D48B86149}_is1");
const PLACE: PCWSTR = w!("InstallLocation");
const NAME: PCWSTR = w!("DisplayName");
const VERSION: PCWSTR = w!("DisplayVersion");
const NAME_WITHOUT_VERSION: &str = "capta";

pub fn show_this_version() {
    show_at(KEY, Version::of_this_build());
}

fn show_at(key: PCWSTR, version: Version) {
    if !is_installed_here(key) {
        return;
    }

    let _ = registry::write_text(key, NAME, NAME_WITHOUT_VERSION);
    let _ = registry::write_text(key, VERSION, &version.to_string());
}

fn is_installed_here(key: PCWSTR) -> bool {
    let (Some(installed), Some(here)) = (registry::read_text(key, PLACE), folder_of_this_copy()) else {
        return false;
    };

    is_same_file(Path::new(&installed), &here)
}

fn folder_of_this_copy() -> Option<PathBuf> {
    Some(env::current_exe().ok()?.parent()?.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::registry::tests::clean_up;

    const INSTALLER: &str = include_str!("../../installer/capta.iss");

    fn shown_when_installed_in(key: PCWSTR, place: &Path) -> [Option<String>; 2] {
        registry::write_text(key, PLACE, &format!("{}\\", place.display())).unwrap();
        registry::write_text(key, NAME, "capta 0.14.0").unwrap();
        registry::write_text(key, VERSION, "0.14.0").unwrap();
        show_at(key, Version::parse("0.16.0").unwrap());
        let shown = [NAME, VERSION].map(|value| registry::read_text(key, value));
        clean_up(key);

        shown
    }

    #[test]
    fn the_installed_copy_tells_windows_the_version_it_has_now() {
        let shown = shown_when_installed_in(w!("Software\\capta-tests\\installed"), &folder_of_this_copy().unwrap());

        assert_eq!(shown, [Some("capta".into()), Some("0.16.0".into())]);
    }

    #[test]
    fn a_copy_outside_the_installed_folder_leaves_what_windows_shows_alone() {
        let shown = shown_when_installed_in(w!("Software\\capta-tests\\elsewhere"), &env::temp_dir());

        assert_eq!(shown, [Some("capta 0.14.0".into()), Some("0.14.0".into())]);
    }

    #[test]
    fn nothing_is_written_where_no_installer_ran() {
        let key = w!("Software\\capta-tests\\not-installed");
        show_at(key, Version::default());

        assert_eq!(registry::read_text(key, VERSION), None);
    }

    #[test]
    fn the_key_is_the_one_the_installer_writes() {
        let key = unsafe { KEY.to_string() }.unwrap();
        let id = key.rsplit('\\').next().unwrap().trim_end_matches("_is1");

        assert!(INSTALLER.contains(&format!("AppId={{{id}")));
    }
}
