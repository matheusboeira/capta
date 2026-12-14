use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                MonitorFromPoint, MonitorFromRect,
            },
        },
        System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW,
            GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_EX_TRANSPARENT,
        },
    },
    core::BOOL,
};

use super::gdi::{from_win_rect, win_rect};
use crate::domain::geometry::Rect;

const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];
const CLASS_NAME_LENGTH: usize = 64;

pub fn monitor_under_cursor() -> Option<Rect> {
    monitor_info_under_cursor().map(|info| from_win_rect(info.rcMonitor))
}

pub fn work_area_under_cursor() -> Option<Rect> {
    monitor_info_under_cursor().map(|info| from_win_rect(info.rcWork))
}

pub fn work_area_around(area: Rect) -> Option<Rect> {
    let monitor = unsafe { MonitorFromRect(&win_rect(area), MONITOR_DEFAULTTONEAREST) };

    monitor_info(monitor).map(|info| from_win_rect(info.rcWork))
}

fn monitor_info_under_cursor() -> Option<MONITORINFO> {
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.ok()?;

    monitor_info(unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) })
}

fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;

    Some(info)
}

pub fn active_window() -> Option<Rect> {
    frame_of(unsafe { GetForegroundWindow() })
}

pub fn visible_windows() -> Vec<Rect> {
    top_level_windows().into_iter().filter_map(pickable_area).collect()
}

pub fn other_app_window_framed_by(frame: Rect) -> Option<HWND> {
    let own_process = unsafe { GetCurrentProcessId() };
    let is_other_app = |window: &HWND| process_of(*window) != own_process;

    top_level_windows().into_iter().filter(is_other_app).find(|window| pickable_area(*window) == Some(frame))
}

fn top_level_windows() -> Vec<HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM((&raw mut windows) as isize)) };

    windows
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };

    process
}

pub fn monitors() -> Vec<Rect> {
    let mut monitors: Vec<Rect> = Vec::new();
    let list = LPARAM((&raw mut monitors) as isize);
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect_monitor), list) };

    monitors
}

pub(super) unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };

    BOOL::from(true)
}

unsafe extern "system" fn collect_monitor(_monitor: HMONITOR, _dc: HDC, area: *mut RECT, list: LPARAM) -> BOOL {
    unsafe { (*(list.0 as *mut Vec<Rect>)).push(from_win_rect(*area)) };

    BOOL::from(true)
}

fn pickable_area(window: HWND) -> Option<Rect> {
    let is_pickable = is_shown(window) && !is_cloaked(window) && !ignores_pointer(window) && !is_desktop(window);

    is_pickable.then(|| frame_of(window)).flatten().filter(|area| !area.is_empty())
}

fn is_shown(window: HWND) -> bool {
    unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() }
}

fn is_cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    let target = (&raw mut cloaked).cast();
    let read = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, target, size_of::<u32>() as u32) };

    read.is_ok() && cloaked != 0
}

fn ignores_pointer(window: HWND) -> bool {
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;

    style & WS_EX_TRANSPARENT.0 != 0
}

fn is_desktop(window: HWND) -> bool {
    let mut name = [0u16; CLASS_NAME_LENGTH];
    let length = unsafe { GetClassNameW(window, &mut name) } as usize;
    let class = String::from_utf16_lossy(&name[..length]);

    DESKTOP_CLASSES.contains(&class.as_str())
}

fn frame_of(window: HWND) -> Option<Rect> {
    let mut area = RECT::default();
    let target = (&raw mut area).cast();
    unsafe { DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, target, size_of::<RECT>() as u32) }.ok()?;

    Some(from_win_rect(area))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn every_monitor_is_listed_and_windows_have_an_area() {
        assert!(!monitors().is_empty());
        assert!(visible_windows().iter().all(|window| !window.is_empty()));
    }
}
