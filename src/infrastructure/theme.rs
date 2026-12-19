use windows::{
    Win32::{
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
        UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        },
    },
    core::{BOOL, PCSTR, PCWSTR, w},
};

use super::registry;

const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
const APPS_USE_LIGHT_THEME: PCWSTR = w!("AppsUseLightTheme");
const APPS_USE_DARK_THEME: u32 = 0;
const SET_PREFERRED_APP_MODE: PCSTR = PCSTR(135 as *const u8);
const FLUSH_MENU_THEMES: PCSTR = PCSTR(136 as *const u8);
const FORCE_DARK: i32 = 2;
const FORCE_LIGHT: i32 = 3;
const MENU_MODES: [i32; 2] = [FORCE_DARK, FORCE_LIGHT];

type Exported = unsafe extern "system" fn() -> isize;
type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
type FlushMenuThemes = unsafe extern "system" fn();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

pub fn animations_are_on() -> bool {
    let mut is_on = BOOL::from(true);
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut is_on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };

    asked.is_err() || is_on.as_bool()
}

pub fn system_theme() -> Theme {
    theme_from(registry::read_number(PERSONALIZE, APPS_USE_LIGHT_THEME))
}

fn theme_from(apps_use_light_theme: Option<u32>) -> Theme {
    match apps_use_light_theme {
        Some(APPS_USE_DARK_THEME) => Theme::Dark,
        _ => Theme::Light,
    }
}

pub fn use_for_menus(theme: Theme) {
    let Ok(uxtheme) = (unsafe { LoadLibraryW(w!("uxtheme.dll")) }) else {
        return;
    };

    let exports =
        unsafe { (GetProcAddress(uxtheme, SET_PREFERRED_APP_MODE), GetProcAddress(uxtheme, FLUSH_MENU_THEMES)) };

    let (Some(set_mode), Some(flush)) = exports else {
        return;
    };

    unsafe {
        let set_mode = std::mem::transmute::<Exported, SetPreferredAppMode>(set_mode);
        let flush = std::mem::transmute::<Exported, FlushMenuThemes>(flush);
        set_mode(MENU_MODES[theme as usize]);
        flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_follows_the_light_theme_unless_it_says_dark() {
        assert_eq!(theme_from(Some(APPS_USE_DARK_THEME)), Theme::Dark);
        assert_eq!(theme_from(Some(1)), Theme::Light);
        assert_eq!(theme_from(None), Theme::Light);
    }
}
