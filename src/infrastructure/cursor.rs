use windows::Win32::{
    Foundation::{HANDLE, POINT},
    Graphics::Gdi::{DeleteObject, MONITOR_DEFAULTTONEAREST, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            CURSOR_SHOWING, CURSORINFO, CopyImage, DI_NORMAL, DestroyCursor, DrawIconEx, GetCursorInfo, GetIconInfo,
            HCURSOR, HICON, ICONINFO, IMAGE_CURSOR, IMAGE_FLAGS, LR_COPYFROMRESOURCE, LR_DEFAULTCOLOR, SM_CXCURSOR,
        },
    },
};

use super::frame::Frame;
use crate::domain::geometry::Point;

const STILL_FRAME: u32 = 0;
const RELOADED_THEN_STRETCHED: [IMAGE_FLAGS; 2] = [LR_COPYFROMRESOURCE, LR_DEFAULTCOLOR];

struct Pointer {
    icon: HICON,
    at: Point,
}

struct SizedPointer {
    icon: HICON,
    side: i32,
}

impl Drop for SizedPointer {
    fn drop(&mut self) {
        let _ = unsafe { DestroyCursor(HCURSOR(self.icon.0)) };
    }
}

pub fn draw_pointer(frame: &mut Frame, origin: Point) {
    let Some(pointer) = shown_pointer() else {
        return;
    };

    let Some(sized) = sized_for_its_monitor(&pointer) else {
        return;
    };

    let Some(hotspot) = hotspot(sized.icon) else {
        return;
    };

    let left = pointer.at.x - hotspot.x - origin.x;
    let top = pointer.at.y - hotspot.y - origin.y;

    let _ =
        unsafe { DrawIconEx(frame.dc(), left, top, sized.icon, sized.side, sized.side, STILL_FRAME, None, DI_NORMAL) };
}

fn shown_pointer() -> Option<Pointer> {
    let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe { GetCursorInfo(&mut info) }.ok()?;
    let is_shown = info.flags.0 & CURSOR_SHOWING.0 != 0 && !info.hCursor.is_invalid();

    is_shown.then_some(Pointer {
        icon: HICON(info.hCursor.0),
        at: Point { x: info.ptScreenPos.x, y: info.ptScreenPos.y },
    })
}

fn sized_for_its_monitor(pointer: &Pointer) -> Option<SizedPointer> {
    let side = unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, monitor_dpi(pointer.at)) };
    let source = HANDLE(pointer.icon.0);

    RELOADED_THEN_STRETCHED.into_iter().find_map(|flags| {
        let copy = unsafe { CopyImage(source, IMAGE_CURSOR, side, side, flags) }.ok()?;

        Some(SizedPointer { icon: HICON(copy.0), side })
    })
}

fn monitor_dpi(at: Point) -> u32 {
    let monitor = unsafe { MonitorFromPoint(POINT { x: at.x, y: at.y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0, 0);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };

    dpi_x
}

fn hotspot(icon: HICON) -> Option<Point> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;

    unsafe {
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DeleteObject(info.hbmColor.into());
    }

    Some(Point { x: info.xHotspot as i32, y: info.yHotspot as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Size;

    const WHITE: u32 = 0xFFFF_FFFF;
    const AROUND_THE_POINTER: i32 = 128;

    #[test]
    #[ignore]
    fn the_pointer_is_drawn_where_it_stands_at_the_size_of_its_monitor() {
        let pointer = shown_pointer().expect("the mouse pointer is shown");
        let side = unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, monitor_dpi(pointer.at)) };

        let origin = Point {
            x: pointer.at.x - AROUND_THE_POINTER / 2,
            y: pointer.at.y - AROUND_THE_POINTER / 2,
        };

        let mut frame = Frame::blank(Size { width: AROUND_THE_POINTER, height: AROUND_THE_POINTER }).unwrap();
        frame.fill(frame.bounds(), Point::default(), WHITE);
        draw_pointer(&mut frame, origin);

        let inked: Vec<i32> = frame
            .pixels()
            .iter()
            .enumerate()
            .filter(|(_, pixel)| **pixel | 0xFF00_0000 != WHITE)
            .map(|(index, _)| index as i32 / AROUND_THE_POINTER)
            .collect();

        let rows = inked.iter().max().zip(inked.iter().min()).map_or(0, |(last, first)| last - first + 1);

        assert!(rows > side / 2 && rows <= side, "{rows} rows inked for a {side} px pointer");
    }
}
