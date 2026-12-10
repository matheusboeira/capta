use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIN_BALLOONUSERCLICK, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, HICON, HMENU, IDI_APPLICATION, LoadIconW, MF_POPUP,
                MF_SEPARATOR, MF_STRING, WM_APP,
            },
        },
    },
    core::{HSTRING, Result},
};

use super::popup_menu::track;
use crate::{
    application::ports::{DeliveryFailure, Receipt},
    domain::texts::{PLACEHOLDER, Texts},
};

pub const TRAY_MESSAGE: u32 = WM_APP + 1;
pub const BALLOON_CLICK: u32 = NIN_BALLOONUSERCLICK;
pub const CAPTURE_COMMAND: i32 = 1;
pub const SETTINGS_COMMAND: i32 = 2;
pub const EXIT_COMMAND: i32 = 3;
const FIRST_DELAYED_COMMAND: i32 = 4;
const DELAYS: [usize; 2] = [3, 5];
const FIRST_RECENT_COMMAND: i32 = FIRST_DELAYED_COMMAND + DELAYS.len() as i32;
const ICON_ID: u32 = 1;

struct Balloon {
    title: &'static str,
    text: String,
    flags: NOTIFY_ICON_INFOTIP_FLAGS,
}

pub fn add(window: HWND, icon: Option<HICON>, tooltip: &str) -> Result<()> {
    let data = NOTIFYICONDATAW {
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY_MESSAGE,
        hIcon: icon.map_or_else(stock_icon, Ok)?,
        szTip: filled(tooltip),
        ..icon_data(window)
    };

    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.ok();

    added.or_else(|_| unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.ok())
}

pub fn retitle(window: HWND, tooltip: &str) {
    let data = NOTIFYICONDATAW { uFlags: NIF_TIP, szTip: filled(tooltip), ..icon_data(window) };
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

pub fn change_icon(window: HWND, icon: HICON) {
    let data = NOTIFYICONDATAW { uFlags: NIF_ICON, hIcon: icon, ..icon_data(window) };
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

fn stock_icon() -> Result<HICON> {
    unsafe { LoadIconW(None, IDI_APPLICATION) }
}

pub fn remove(window: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) };
}

pub fn announce(window: HWND, delivery: &std::result::Result<Receipt, DeliveryFailure>, texts: &'static Texts) -> bool {
    let balloon = match delivery {
        Ok(Receipt::Copied | Receipt::Pinned) => return false,
        Ok(Receipt::Saved(path)) => Balloon {
            title: texts.saved,
            text: path.display().to_string(),
            flags: NIIF_INFO,
        },
        Err(DeliveryFailure::ClipboardBusy) => Balloon {
            title: texts.copy_failed,
            text: texts.clipboard_busy.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotSaved) => Balloon {
            title: texts.save_failed,
            text: texts.check_folder.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotPinned) => Balloon {
            title: texts.pin_failed,
            text: texts.try_again.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotRead) => Balloon {
            title: texts.read_failed,
            text: texts.needs_text_language.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NoText) => Balloon {
            title: texts.no_text,
            text: texts.select_text.into(),
            flags: NIIF_INFO,
        },
    };

    show(window, balloon);

    true
}

pub fn announce_failure(window: HWND, title: &'static str, texts: &'static Texts) {
    show(window, Balloon { title, text: texts.try_again.into(), flags: NIIF_ERROR });
}

pub fn show_menu(window: HWND, texts: &Texts, shortcut: &str, recent: &[String]) -> Result<i32> {
    let menu = unsafe { CreatePopupMenu()? };
    let picked = fill_menu(menu, texts, shortcut, recent).map(|_| track(window, menu));
    let _ = unsafe { DestroyMenu(menu) };

    picked
}

fn fill_menu(menu: HMENU, texts: &Texts, shortcut: &str, recent: &[String]) -> Result<()> {
    let capture = HSTRING::from(format!("{}	{shortcut}", texts.capture_menu));

    unsafe {
        AppendMenuW(menu, MF_STRING, CAPTURE_COMMAND as usize, &capture)?;

        for (command, seconds) in (FIRST_DELAYED_COMMAND..).zip(DELAYS) {
            let label = texts.capture_in_menu.replace(PLACEHOLDER, &seconds.to_string());
            AppendMenuW(menu, MF_STRING, command as usize, &HSTRING::from(label))?;
        }

        append_recent(menu, texts, recent)?;
        AppendMenuW(menu, MF_STRING, SETTINGS_COMMAND as usize, &HSTRING::from(texts.settings_menu))?;
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        AppendMenuW(menu, MF_STRING, EXIT_COMMAND as usize, &HSTRING::from(texts.exit_menu))
    }
}

fn append_recent(menu: HMENU, texts: &Texts, recent: &[String]) -> Result<()> {
    if recent.is_empty() {
        return Ok(());
    }

    let submenu = unsafe { CreatePopupMenu()? };
    let (item, title) = (submenu.0 as usize, HSTRING::from(texts.recent_menu));
    let appended = fill_recent(submenu, recent).and_then(|_| unsafe { AppendMenuW(menu, MF_POPUP, item, &title) });

    appended.inspect_err(|_| {
        let _ = unsafe { DestroyMenu(submenu) };
    })
}

fn fill_recent(submenu: HMENU, recent: &[String]) -> Result<()> {
    (FIRST_RECENT_COMMAND..).zip(recent).try_for_each(|(command, label)| unsafe {
        AppendMenuW(submenu, MF_STRING, command as usize, &HSTRING::from(label.as_str()))
    })
}

pub fn delay_of(command: i32) -> Option<usize> {
    let index = usize::try_from(command - FIRST_DELAYED_COMMAND).ok()?;

    DELAYS.get(index).copied()
}

pub fn recent_of(command: i32) -> Option<usize> {
    usize::try_from(command - FIRST_RECENT_COMMAND).ok()
}

fn show(window: HWND, balloon: Balloon) {
    let data = NOTIFYICONDATAW {
        uFlags: NIF_INFO,
        dwInfoFlags: balloon.flags,
        szInfoTitle: filled(balloon.title),
        szInfo: filled(&balloon.text),
        ..icon_data(window)
    };

    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: ICON_ID,
        ..Default::default()
    }
}

fn filled<const LENGTH: usize>(text: &str) -> [u16; LENGTH] {
    let mut buffer = [0; LENGTH];
    let room = LENGTH - 1;

    for (slot, unit) in buffer.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
    }

    buffer
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE},
        core::{PCWSTR, w},
    };

    use super::*;

    #[test]
    #[ignore]
    fn adding_the_icon_again_keeps_it_instead_of_failing() {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();

        let first = add(window, None, "capta test");
        let second = add(window, None, "capta test");
        remove(window);
        unsafe { DestroyWindow(window).unwrap() };

        assert!(first.is_ok());
        assert!(second.is_ok());
    }

    #[test]
    fn each_delayed_command_maps_to_its_seconds_and_others_to_none() {
        assert_eq!(delay_of(FIRST_DELAYED_COMMAND), Some(3));
        assert_eq!(delay_of(FIRST_DELAYED_COMMAND + 1), Some(5));
        assert_eq!(delay_of(CAPTURE_COMMAND), None);
        assert_eq!(delay_of(FIRST_DELAYED_COMMAND + 2), None);
    }

    #[test]
    fn long_text_is_cut_and_stays_null_terminated() {
        let buffer: [u16; 4] = filled("abcdef");

        assert_eq!(buffer, [97, 98, 99, 0]);
    }
}
