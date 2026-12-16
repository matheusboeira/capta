use windows::Win32::{
    Foundation::{COLORREF, HWND},
    Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmFlush,
        DwmSetWindowAttribute,
    },
};

pub fn round_corners(window: HWND) {
    let corners = DWMWCP_ROUND;
    let size = size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast(), size) };
}

pub fn wait_for_the_next_frame() {
    let _ = unsafe { DwmFlush() };
}

pub fn color_border(window: HWND, color: COLORREF) {
    let size = size_of_val(&color) as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR, (&raw const color).cast(), size) };
}
