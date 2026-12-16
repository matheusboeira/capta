use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{InvalidateRect, UpdateWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CS_DBLCLKS, CreateWindowExW, GetClientRect, GetWindowPlacement, GetWindowRect, HWND_NOTOPMOST,
                HWND_TOPMOST, IDC_CROSS, IsIconic, IsZoomed, LoadCursorW, RegisterClassExW, SET_WINDOW_POS_FLAGS,
                SHOW_WINDOW_CMD, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowPlacement, SetWindowPos, ShowWindow,
                WINDOW_STYLE, WINDOWPLACEMENT, WM_NCCALCSIZE, WNDCLASSEXW, WS_CAPTION, WS_EX_TOPMOST, WS_MAXIMIZEBOX,
                WS_MINIMIZEBOX, WS_SYSMENU,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use super::{
    chrome_painter::window_edge,
    window_state::{self, Message},
};
use crate::{
    application::{caption::WindowState, pin::Standing},
    domain::geometry::{Rect, Scale, Size},
    infrastructure::{
        app_icon::executable_icon,
        gdi::{from_win_rect, win_rect},
        screen_areas::{work_area_around, work_area_of, work_area_shift},
        window_frame::{color_border, round_corners, wait_for_the_next_frame},
    },
};

const CLASS_NAME: PCWSTR = w!("capta.editor");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
const ORDER_ONLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);
const MOVE_AND_RESIZE: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOACTIVATE.0);

pub fn register_class() -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(empty_proc),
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
    let window = unsafe {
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
    }?;

    round_corners(window);
    color_border(window, window_edge());

    Ok(window)
}

pub fn show_at(window: HWND, area: Rect) {
    wait_for_the_next_frame();
    place(window, area);
    show(window);
}

pub fn show(window: HWND) {
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = InvalidateRect(Some(window), None, false);
        let _ = UpdateWindow(window);
        let _ = SetForegroundWindow(window);
    }
}

pub fn lead_the_other_windows(window: HWND) {
    let _ = unsafe { SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, ORDER_ONLY) };
}

pub fn stay_on_top(window: HWND) {
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, ORDER_ONLY) };
}

pub fn bring_forward(window: HWND) {
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }

        let _ = SetForegroundWindow(window);
    }
}

pub fn scale_of(window: HWND) -> Scale {
    Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32)
}

pub fn size_when_placed(window: HWND, area: Rect) -> Size {
    match state_of(window) {
        WindowState::Maximized => size_of_client(window),
        WindowState::Restored => area.size(),
    }
}

pub fn size_of_client(window: HWND) -> Size {
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };

    from_win_rect(client).size()
}

pub fn state_of(window: HWND) -> WindowState {
    match is_maximized(window) {
        true => WindowState::Maximized,
        false => WindowState::Restored,
    }
}

pub fn area_of(window: HWND) -> Rect {
    let mut area = RECT::default();
    let _ = unsafe { GetWindowRect(window, &mut area) };

    from_win_rect(area)
}

pub fn standing_of(window: HWND) -> Standing {
    let area = restored_area(window);

    Standing { window: area, work: work_area_of(window).unwrap_or(area) }
}

pub fn place(window: HWND, area: Rect) {
    if is_maximized(window) {
        place_as(window, area, SW_SHOWMAXIMIZED);
        return;
    }

    let _ = unsafe { SetWindowPos(window, None, area.left, area.top, area.width(), area.height(), MOVE_AND_RESIZE) };
}

pub fn restore_to(window: HWND, area: Rect) {
    if is_maximized(window) {
        place_as(window, area, SW_SHOWNORMAL);
    }

    place(window, area);
}

pub fn handle_frame(message: Message) -> Option<LRESULT> {
    (message.id == WM_NCCALCSIZE).then(|| paint_over_the_whole_frame(message.window, message.lparam))
}

unsafe extern "system" fn empty_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    handle_frame(message).unwrap_or_else(|| window_state::default_handling(message))
}

fn paint_over_the_whole_frame(window: HWND, lparam: LPARAM) -> LRESULT {
    if let Some(area) = unsafe { (lparam.0 as *mut RECT).as_mut() }.filter(|_| is_maximized(window)) {
        *area = work_area_around(from_win_rect(*area)).map_or(*area, win_rect);
    }

    LRESULT(0)
}

fn is_maximized(window: HWND) -> bool {
    unsafe { IsZoomed(window) }.as_bool()
}

fn restored_area(window: HWND) -> Rect {
    let placement = placement_of(window).filter(|_| is_maximized(window));

    placement.map_or_else(
        || area_of(window),
        |placement| from_win_rect(placement.rcNormalPosition).translated(work_area_shift(window)),
    )
}

fn place_as(window: HWND, area: Rect, state: SHOW_WINDOW_CMD) {
    let Some(placement) = placement_of(window) else {
        return;
    };

    let placed = WINDOWPLACEMENT {
        showCmd: state.0 as u32,
        rcNormalPosition: win_rect(area.translated(work_area_shift(window).opposite())),
        ..placement
    };

    let _ = unsafe { SetWindowPlacement(window, &placed) };
}

fn placement_of(window: HWND) -> Option<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };

    unsafe { GetWindowPlacement(window, &mut placement) }.ok()?;

    Some(placement)
}
