use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP},
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO, SM_CXSMICON},
        },
    },
    core::Result,
};

use super::{
    chrome_canvas::{ChromeCanvas, Tint},
    frame::Frame,
    icons,
};
use crate::domain::{
    geometry::{Point, Size},
    shapes::Color,
};

const BACKGROUND: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };
const MARK: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const CORNER_RADIUS_PER_SIDE: f32 = 7.0 / 30.0;
const COLOR_BITS: u32 = 32;
const MASK_BITS: u32 = 1;
const PLANES: u32 = 1;
const ALPHA_SHIFT: u32 = 24;
const CHANNEL_MAX: u32 = 0xFF;
const COLOR_SHIFTS: [u32; 3] = [0, 8, 16];

pub struct AppIcon {
    handle: HICON,
}

impl AppIcon {
    pub fn for_window(window: HWND) -> Result<AppIcon> {
        let dpi = unsafe { GetDpiForWindow(window) };

        AppIcon::sized(unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) })
    }

    fn sized(side: i32) -> Result<AppIcon> {
        let pixels = drawn(side)?;
        let color = unsafe { CreateBitmap(side, side, PLANES, COLOR_BITS, Some(pixels.as_ptr().cast())) };
        let transparent_mask = vec![0_u8; pixels.len()];
        let mask = unsafe { CreateBitmap(side, side, PLANES, MASK_BITS, Some(transparent_mask.as_ptr().cast())) };
        let handle = icon_from(color, mask);

        unsafe {
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
        }

        Ok(AppIcon { handle: handle? })
    }

    pub fn handle(&self) -> HICON {
        self.handle
    }
}

impl Drop for AppIcon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.handle) };
    }
}

fn drawn(side: i32) -> Result<Vec<u32>> {
    let mut frame = Frame::blank(Size { width: side, height: side })?;
    let area = frame.bounds();
    let mut canvas = ChromeCanvas::new(&mut frame, Point::default());
    canvas.fill_rounded(area, side as f32 * CORNER_RADIUS_PER_SIDE, Tint::opaque(BACKGROUND));
    canvas.icon(icons::VIEWFINDER, area, Tint::opaque(MARK));

    Ok(frame.pixels().iter().map(|pixel| straight_alpha(*pixel)).collect())
}

fn icon_from(color: HBITMAP, mask: HBITMAP) -> Result<HICON> {
    let info = ICONINFO {
        fIcon: true.into(),
        hbmMask: mask,
        hbmColor: color,
        ..Default::default()
    };

    unsafe { CreateIconIndirect(&info) }
}

fn straight_alpha(pixel: u32) -> u32 {
    let alpha = pixel >> ALPHA_SHIFT;

    if alpha == 0 {
        return 0;
    }

    let channels = COLOR_SHIFTS.iter().map(|shift| ((pixel >> shift & CHANNEL_MAX) * CHANNEL_MAX / alpha) << shift);

    channels.fold(alpha << ALPHA_SHIFT, |straight, channel| straight | channel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_covered_pixels_get_their_full_color_back() {
        assert_eq!(straight_alpha(0x8040_2010), 0x807F_3F1F);
        assert_eq!(straight_alpha(0xFF3B_82F6), 0xFF3B_82F6);
        assert_eq!(straight_alpha(0x0000_0000), 0);
    }

    #[test]
    fn the_icon_is_opaque_in_the_middle_and_clear_in_the_corners() {
        let side = 16;
        let pixels = drawn(side).unwrap();
        let background = 0xFF3B_82F6;
        let dot = pixels[(side * side / 2 + side / 2) as usize];

        assert_eq!(pixels[0] >> ALPHA_SHIFT, 0);
        assert_eq!(pixels[(side + side / 2) as usize], background);
        assert_eq!(dot >> ALPHA_SHIFT, CHANNEL_MAX);
        assert_ne!(dot, background);
    }
}
