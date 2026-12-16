use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, IDC_ARROW, LoadCursorW, RegisterClassExW, SetWindowDisplayAffinity,
            WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE, WNDCLASS_STYLES, WNDCLASSEXW, WNDPROC, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use crate::domain::geometry::Rect;

const FLOATING: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0);

pub fn register(name: PCWSTR, procedure: WNDPROC, style: WNDCLASS_STYLES) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style,
        lpfnWndProc: procedure,
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: name,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn create_window(class: PCWSTR, area: Rect, owner: Option<HWND>) -> Result<HWND> {
    let window = unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            FLOATING,
            class,
            w!(""),
            WS_POPUP,
            area.left,
            area.top,
            area.width(),
            area.height(),
            owner,
            None,
            Some(instance.into()),
            None,
        )?
    };

    let _ = unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) };

    Ok(window)
}
