use windows::Win32::{
    Foundation::{POINT, RECT},
    Graphics::{
        Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    },
    UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow},
};

use super::gdi::from_win_rect;
use crate::domain::geometry::Rect;

pub fn monitor_under_cursor() -> Option<Rect> {
    monitor_info_under_cursor().map(|info| from_win_rect(info.rcMonitor))
}

pub fn work_area_under_cursor() -> Option<Rect> {
    monitor_info_under_cursor().map(|info| from_win_rect(info.rcWork))
}

fn monitor_info_under_cursor() -> Option<MONITORINFO> {
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.ok()?;
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;

    Some(info)
}

pub fn active_window() -> Option<Rect> {
    let window = unsafe { GetForegroundWindow() };
    let mut area = RECT::default();
    let target = (&raw mut area).cast();
    unsafe { DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, target, size_of::<RECT>() as u32) }.ok()?;

    Some(from_win_rect(area))
}
