use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
                MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromRect, MonitorFromWindow,
            },
        },
        System::Threading::GetCurrentThreadId,
        UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        UI::WindowsAndMessaging::{
            EnumThreadWindows, EnumWindows, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetForegroundWindow,
            GetWindowDisplayAffinity, GetWindowLongPtrW, IsIconic, IsWindowVisible, WDA_EXCLUDEFROMCAPTURE,
            WINDOW_EX_STYLE, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        },
    },
    core::BOOL,
};

use super::gdi::{from_win_rect, win_rect};
use crate::domain::geometry::{Monitor, Point, Rect, Scale};

const DESKTOP_CLASSES: [&str; 2] = ["Progman", "WorkerW"];
const CLASS_NAME_LENGTH: usize = 64;
const UNZOOMED_DPI: i32 = 96;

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

pub fn work_area_of(window: HWND) -> Option<Rect> {
    monitor_info(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) }).map(|info| from_win_rect(info.rcWork))
}

pub fn work_area_shift(window: HWND) -> Point {
    let info = monitor_info(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) });
    let [work, whole] = info.map_or([Rect::default(); 2], |info| [info.rcWork, info.rcMonitor].map(from_win_rect));

    work.origin().translated(whole.origin().opposite())
}

pub fn area_of(monitor: HMONITOR) -> Option<Rect> {
    monitor_info(monitor).map(|info| from_win_rect(info.rcMonitor))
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

pub fn last_active_window() -> Option<Rect> {
    top_level_windows().into_iter().filter(|window| !stays_on_top(*window)).find_map(pickable_area)
}

pub fn visible_windows() -> Vec<Rect> {
    top_level_windows().into_iter().filter_map(pickable_area).collect()
}

fn top_level_windows() -> Vec<HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM((&raw mut windows) as isize)) };

    windows
}

pub fn thread_windows() -> Vec<HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    let list = LPARAM((&raw mut windows) as isize);
    let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(collect_window), list) };

    windows
}

pub fn class_of(window: HWND) -> String {
    let mut name = [0u16; CLASS_NAME_LENGTH];
    let length = unsafe { GetClassNameW(window, &mut name) } as usize;

    String::from_utf16_lossy(&name[..length])
}

pub fn scale_around(area: Rect) -> Scale {
    scale_of(unsafe { MonitorFromRect(&win_rect(area), MONITOR_DEFAULTTONEAREST) })
}

pub fn scale_under_cursor() -> Scale {
    let mut cursor = POINT::default();
    let _ = unsafe { GetCursorPos(&mut cursor) };

    scale_of(unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) })
}

pub fn scale_of_the_tray() -> Scale {
    scale_of(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) })
}

pub fn monitors() -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = Vec::new();
    let list = LPARAM((&raw mut monitors) as isize);
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect_monitor), list) };

    monitors
}

unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };

    BOOL::from(true)
}

unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _dc: HDC, area: *mut RECT, list: LPARAM) -> BOOL {
    let found = Monitor {
        area: from_win_rect(unsafe { *area }),
        scale: scale_of(monitor),
    };
    unsafe { (*(list.0 as *mut Vec<Monitor>)).push(found) };

    BOOL::from(true)
}

fn scale_of(monitor: HMONITOR) -> Scale {
    let (mut dpi_x, mut dpi_y) = (0, 0);
    let found = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };

    Scale::from_dpi(found.map_or(UNZOOMED_DPI, |_| dpi_x as i32))
}

fn pickable_area(window: HWND) -> Option<Rect> {
    let is_in_the_picture = is_shown(window) && !is_cloaked(window) && !is_left_out_of_captures(window);
    let is_pickable = is_in_the_picture && !ignores_pointer(window) && !is_desktop(window);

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

fn is_left_out_of_captures(window: HWND) -> bool {
    let mut affinity = 0u32;
    let read = unsafe { GetWindowDisplayAffinity(window, &mut affinity) };

    read.is_ok() && affinity == WDA_EXCLUDEFROMCAPTURE.0
}

fn ignores_pointer(window: HWND) -> bool {
    has_style(window, WS_EX_TRANSPARENT)
}

fn stays_on_top(window: HWND) -> bool {
    has_style(window, WS_EX_TOPMOST)
}

fn has_style(window: HWND, wanted: WINDOW_EX_STYLE) -> bool {
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;

    style & wanted.0 != 0
}

fn is_desktop(window: HWND) -> bool {
    DESKTOP_CLASSES.contains(&class_of(window).as_str())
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
