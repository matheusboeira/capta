use windows::Win32::{
    Graphics::Gdi::DeleteObject,
    UI::WindowsAndMessaging::{
        CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, HICON, ICONINFO,
    },
};

use super::frame::Frame;
use crate::domain::geometry::Point;

const NATURAL_SIZE: i32 = 0;
const STILL_FRAME: u32 = 0;

struct Pointer {
    icon: HICON,
    at: Point,
}

pub fn draw_pointer(frame: &mut Frame, origin: Point) {
    let Some(pointer) = shown_pointer() else {
        return;
    };

    let Some(hotspot) = hotspot(pointer.icon) else {
        return;
    };

    let left = pointer.at.x - hotspot.x - origin.x;
    let top = pointer.at.y - hotspot.y - origin.y;

    let _ = unsafe {
        DrawIconEx(frame.dc(), left, top, pointer.icon, NATURAL_SIZE, NATURAL_SIZE, STILL_FRAME, None, DI_NORMAL)
    };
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
    const AROUND_THE_POINTER: i32 = 64;

    #[test]
    #[ignore]
    fn the_pointer_is_drawn_where_it_stands() {
        let pointer = shown_pointer().expect("the mouse pointer is shown");
        let origin = Point {
            x: pointer.at.x - AROUND_THE_POINTER / 2,
            y: pointer.at.y - AROUND_THE_POINTER / 2,
        };
        let mut frame = Frame::blank(Size { width: AROUND_THE_POINTER, height: AROUND_THE_POINTER }).unwrap();
        frame.fill(frame.bounds(), Point::default(), WHITE);
        draw_pointer(&mut frame, origin);

        assert!(frame.pixels().iter().any(|pixel| pixel | 0xFF00_0000 != WHITE));
    }
}
