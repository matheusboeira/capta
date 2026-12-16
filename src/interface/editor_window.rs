use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CS_DBLCLKS, CreateWindowExW, HWND_NOTOPMOST, IDC_CROSS, IsIconic, IsZoomed, LoadCursorW, RegisterClassExW,
            SET_WINDOW_POS_FLAGS, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
            SetWindowPos, ShowWindow, WINDOW_STYLE, WM_NCCALCSIZE, WNDCLASSEXW, WS_CAPTION, WS_EX_TOPMOST,
            WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use super::overlay::overlay_proc;
use crate::{
    domain::geometry::Rect,
    infrastructure::{
        app_icon::executable_icon,
        gdi::{from_win_rect, win_rect},
        screen_areas::work_area_around,
    },
};

const CLASS_NAME: PCWSTR = w!("capta.editor");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
const ORDER_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);

pub fn register_class() -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(editor_proc),
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_CROSS)? },
        hIcon: executable_icon().unwrap_or_default(),
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn create(area: Rect, title: &str) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            WS_EX_TOPMOST,
            CLASS_NAME,
            &HSTRING::from(title),
            STYLE,
            area.left,
            area.top,
            area.width(),
            area.height(),
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

pub fn lead_the_other_windows(window: HWND) {
    let _ = unsafe { SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, ORDER_ONLY) };
}

pub fn bring_forward(window: HWND) {
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }

        let _ = SetForegroundWindow(window);
    }
}

pub fn is_maximized(window: HWND) -> bool {
    unsafe { IsZoomed(window) }.as_bool()
}

unsafe extern "system" fn editor_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if id == WM_NCCALCSIZE {
        return paint_over_the_whole_frame(window, lparam);
    }

    unsafe { overlay_proc(window, id, wparam, lparam) }
}

fn paint_over_the_whole_frame(window: HWND, lparam: LPARAM) -> LRESULT {
    if let Some(area) = unsafe { (lparam.0 as *mut RECT).as_mut() }.filter(|_| is_maximized(window)) {
        *area = work_area_around(from_win_rect(*area)).map_or(*area, win_rect);
    }

    LRESULT(0)
}
