use std::iter;

use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIN_BALLOONUSERCLICK, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{HICON, IDI_APPLICATION, LoadIconW, WM_APP},
        },
    },
    core::Result,
};

use super::{
    icons,
    popup_menu::{self, Entry},
};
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
const VERSION: &str = env!("CARGO_PKG_VERSION");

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
        Ok(Receipt::Copied | Receipt::Pinned | Receipt::Scrolling) | Err(DeliveryFailure::Cancelled) => return false,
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
        Err(DeliveryFailure::NotStarted) => Balloon {
            title: texts.scroll_failed,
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
    let groups = menu(texts, shortcut, recent);

    popup_menu::show(window, &groups.each_ref().map(Vec::as_slice))
}

fn menu(texts: &Texts, shortcut: &str, recent: &[String]) -> [Vec<Entry>; 4] {
    [
        captures(texts, shortcut),
        recent_captures(texts, recent),
        vec![
            Entry::Note(texts.version_menu.replace(PLACEHOLDER, VERSION)),
            Entry::command(SETTINGS_COMMAND, texts.settings_menu, icons::GEAR),
        ],
        vec![Entry::command(EXIT_COMMAND, texts.exit_menu, icons::POWER)],
    ]
}

fn captures(texts: &Texts, shortcut: &str) -> Vec<Entry> {
    let now = Entry::command(CAPTURE_COMMAND, &format!("{}\t{shortcut}", texts.capture_menu), icons::VIEWFINDER);

    let delayed = (FIRST_DELAYED_COMMAND..).zip(DELAYS).map(|(id, seconds)| {
        Entry::command(id, &texts.capture_in_menu.replace(PLACEHOLDER, &seconds.to_string()), icons::TIMER)
    });

    iter::once(now).chain(delayed).collect()
}

fn recent_captures(texts: &Texts, recent: &[String]) -> Vec<Entry> {
    if recent.is_empty() {
        return Vec::new();
    }

    let entries = (FIRST_RECENT_COMMAND..).zip(recent);
    let entries = entries.map(|(id, label)| Entry::Command { id, label: label.clone(), icon: None }).collect();

    vec![Entry::Submenu {
        label: texts.recent_menu.into(),
        icon: icons::RECENT,
        entries,
    }]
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
    use crate::domain::texts::PORTUGUESE;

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

    fn labels(group: &[Entry]) -> Vec<String> {
        group.iter().map(label).collect()
    }

    fn label(entry: &Entry) -> String {
        match entry {
            Entry::Command { label, .. } | Entry::Note(label) | Entry::Submenu { label, .. } => label.clone(),
        }
    }

    #[test]
    fn the_menu_keeps_captures_recent_ones_the_app_and_exit_apart() {
        let recent = ["1920 × 1080\t14:32".to_string()];
        let [captures, recent, app, leaving] = menu(&PORTUGUESE, "PrtSc", &recent);

        assert_eq!(labels(&captures), ["Capturar tela\tPrtSc", "Capturar em 3 s", "Capturar em 5 s"]);
        assert_eq!(labels(&recent), ["Capturas recentes"]);
        assert_eq!(labels(&app), [format!("Versão {}", env!("CARGO_PKG_VERSION")), "Configurações".to_string()]);
        assert_eq!(labels(&leaving), ["Sair"]);
        assert!(matches!(app[0], Entry::Note(_)));
    }

    #[test]
    fn the_recent_captures_open_in_their_own_menu_with_their_commands() {
        let recent = ["1920 × 1080\t14:32".to_string(), "640 × 480\t09/12".to_string()];
        let [_, recent, _, _] = menu(&PORTUGUESE, "PrtSc", &recent);

        let Entry::Submenu { entries, .. } = &recent[0] else {
            panic!("the recent captures are not a submenu");
        };

        let commands: Vec<Option<usize>> = entries
            .iter()
            .map(|entry| match entry {
                Entry::Command { id, .. } => recent_of(*id),
                _ => None,
            })
            .collect();

        assert_eq!(labels(entries), ["1920 × 1080\t14:32", "640 × 480\t09/12"]);
        assert_eq!(commands, [Some(0), Some(1)]);
    }

    #[test]
    fn without_recent_captures_their_group_stays_empty() {
        let [_, recent, _, _] = menu(&PORTUGUESE, "PrtSc", &[]);

        assert!(recent.is_empty());
    }

    #[test]
    fn long_text_is_cut_and_stays_null_terminated() {
        let buffer: [u16; 4] = filled("abcdef");

        assert_eq!(buffer, [97, 98, 99, 0]);
    }
}
