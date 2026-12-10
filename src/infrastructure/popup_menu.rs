use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_STRING, PostMessageW,
            SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
        },
    },
    core::{HSTRING, Result},
};

const FIRST_COMMAND: usize = 1;

pub fn pick(window: HWND, labels: &[&str]) -> Result<Option<usize>> {
    let menu = unsafe { CreatePopupMenu()? };
    let filled = (FIRST_COMMAND..).zip(labels).try_for_each(|(command, label)| append(menu, command, label));
    let picked = filled.map(|_| track(window, menu));
    let _ = unsafe { DestroyMenu(menu) };

    Ok(usize::try_from(picked?).ok().and_then(|command| command.checked_sub(FIRST_COMMAND)))
}

fn append(menu: HMENU, command: usize, label: &str) -> Result<()> {
    unsafe { AppendMenuW(menu, MF_STRING, command, &HSTRING::from(label)) }
}

pub fn track(window: HWND, menu: HMENU) -> i32 {
    let mut cursor = POINT::default();

    unsafe {
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(window);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));

        picked.0
    }
}
