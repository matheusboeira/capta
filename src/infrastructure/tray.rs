use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HICON, HMENU, IDI_APPLICATION, LoadIconW,
                MENU_ITEM_FLAGS, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW, SetForegroundWindow,
                TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_NULL,
            },
        },
    },
    core::{Result, w},
};

use crate::application::ports::{DeliveryFailure, Receipt};

pub const TRAY_MESSAGE: u32 = WM_APP + 1;
pub const EXIT_COMMAND: i32 = 1;
pub const STARTUP_COMMAND: i32 = 2;
const CHECK_MARK: [MENU_ITEM_FLAGS; 2] = [MF_UNCHECKED, MF_CHECKED];
const ICON_ID: u32 = 1;
const TOOLTIP: &str = "capta: PrtSc ou clique para capturar";

struct Balloon {
    title: &'static str,
    text: String,
    flags: NOTIFY_ICON_INFOTIP_FLAGS,
}

pub fn add(window: HWND, icon: Option<HICON>) -> Result<()> {
    let data = NOTIFYICONDATAW {
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY_MESSAGE,
        hIcon: icon.map_or_else(stock_icon, Ok)?,
        szTip: filled(TOOLTIP),
        ..icon_data(window)
    };

    unsafe { Shell_NotifyIconW(NIM_ADD, &data).ok() }
}

fn stock_icon() -> Result<HICON> {
    unsafe { LoadIconW(None, IDI_APPLICATION) }
}

pub fn remove(window: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) };
}

pub fn announce(window: HWND, delivery: &std::result::Result<Receipt, DeliveryFailure>) {
    let balloon = match delivery {
        Ok(Receipt::Copied) => return,
        Ok(Receipt::Saved(path)) => Balloon {
            title: "Captura salva",
            text: path.display().to_string(),
            flags: NIIF_INFO,
        },
        Err(DeliveryFailure::ClipboardBusy) => Balloon {
            title: "Não foi possível copiar",
            text: "Outro programa está usando a área de transferência.".into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotSaved) => Balloon {
            title: "Não foi possível salvar",
            text: "Verifique a pasta Capturas de Tela.".into(),
            flags: NIIF_ERROR,
        },
    };

    show(window, balloon);
}

pub fn announce_capture_failure(window: HWND) {
    let balloon = Balloon {
        title: "Não foi possível capturar a tela",
        text: "Tente de novo.".into(),
        flags: NIIF_ERROR,
    };

    show(window, balloon);
}

pub fn announce_startup_failure(window: HWND) {
    let balloon = Balloon {
        title: "Não foi possível mudar o início com o Windows",
        text: "Tente de novo.".into(),
        flags: NIIF_ERROR,
    };

    show(window, balloon);
}

pub fn show_menu(window: HWND, is_starting_with_windows: bool) -> Result<i32> {
    let menu = unsafe { CreatePopupMenu()? };
    let picked = fill_menu(menu, is_starting_with_windows).map(|_| track(window, menu));
    let _ = unsafe { DestroyMenu(menu) };

    picked
}

fn fill_menu(menu: HMENU, is_starting_with_windows: bool) -> Result<()> {
    let startup_flags = MF_STRING | CHECK_MARK[usize::from(is_starting_with_windows)];

    unsafe {
        AppendMenuW(menu, startup_flags, STARTUP_COMMAND as usize, w!("Iniciar com o Windows"))?;
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        AppendMenuW(menu, MF_STRING, EXIT_COMMAND as usize, w!("Sair"))
    }
}

fn track(window: HWND, menu: HMENU) -> i32 {
    let mut cursor = POINT::default();

    unsafe {
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(window);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));

        picked.0
    }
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
    use super::*;

    #[test]
    fn long_text_is_cut_and_stays_null_terminated() {
        let buffer: [u16; 4] = filled("abcdef");

        assert_eq!(buffer, [97, 98, 99, 0]);
    }
}
