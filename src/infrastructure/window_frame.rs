use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, POINT, SIZE},
        Graphics::{
            Dwm::{
                DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
                DWMWCP_ROUND, DWMWINDOWATTRIBUTE, DwmFlush, DwmSetWindowAttribute,
            },
            Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION},
        },
        UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
    },
    core::Result,
};

use super::frame::Frame;
use crate::domain::geometry::Point;

const OPAQUE: u8 = 0xFF;

pub fn round_corners(window: HWND) -> bool {
    let corners = DWMWCP_ROUND;
    let size = size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32;
    let rounded =
        unsafe { DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast(), size) };

    rounded.is_ok()
}

pub fn wait_for_the_next_frame() {
    let _ = unsafe { DwmFlush() };
}

pub fn show_layered(window: HWND, scene: &Frame, corner: Point) -> Result<()> {
    show_layered_at(window, scene, corner, OPAQUE)
}

pub fn show_layered_at(window: HWND, scene: &Frame, corner: Point, opacity: u8) -> Result<()> {
    let size = SIZE { cx: scene.size().width, cy: scene.size().height };
    let (place, from) = (POINT { x: corner.x, y: corner.y }, POINT::default());

    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: opacity,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };

    unsafe {
        UpdateLayeredWindow(
            window,
            None,
            Some(&place),
            Some(&size),
            Some(scene.dc()),
            Some(&from),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
    }
}

pub fn color_border(window: HWND, color: COLORREF) {
    paint_part(window, DWMWA_BORDER_COLOR, color);
}

pub fn color_title_bar(window: HWND, color: COLORREF) {
    paint_part(window, DWMWA_CAPTION_COLOR, color);
}

fn paint_part(window: HWND, part: DWMWINDOWATTRIBUTE, color: COLORREF) {
    let size = size_of_val(&color) as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, part, (&raw const color).cast(), size) };
}
