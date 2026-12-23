use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, POINT},
        Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP, MONITOR_DEFAULTTONEAREST, MonitorFromPoint},
        UI::{
            HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
            WindowsAndMessaging::{
                CURSOR_SHOWING, CURSORINFO, CopyImage, DI_NORMAL, DestroyCursor, DrawIconEx, GetCursorInfo,
                GetCursorPos, GetIconInfo, GetWindowDisplayAffinity, HCURSOR, HICON, ICONINFO, IMAGE_CURSOR,
                IMAGE_FLAGS, LR_COPYFROMRESOURCE, LR_DEFAULTCOLOR, SM_CXCURSOR, WDA_EXCLUDEFROMCAPTURE,
                WindowFromPoint,
            },
        },
    },
    core::{PCWSTR, w},
};

use super::{
    chrome_canvas::{ChromeCanvas, Tint},
    frame::Frame,
    registry,
};
use crate::domain::{
    click_mark::MouseButtons,
    geometry::{Point, Rect, Scale},
    shapes::Color,
};

const POINTERS: PCWSTR = w!("Control Panel\\Cursors");
const CHOSEN_SIDE: PCWSTR = w!("CursorBaseSize");
const ORDINARY_SIDE: i32 = 32;
const STILL_FRAME: u32 = 0;
const RELOADED_THEN_STRETCHED: [IMAGE_FLAGS; 2] = [LR_COPYFROMRESOURCE, LR_DEFAULTCOLOR];
const MOUSE_BUTTONS: [VIRTUAL_KEY; 3] = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON];
const PRESSED_SINCE_ASKED: i16 = 1;
const CLICK_RADIUS: i32 = 22;
const CLICK_EDGE: f32 = 2.0;
const CLICK_COLOR: Color = Color { red: 0xFF, green: 0xC4, blue: 0x00 };
const CLICK_EDGE_COLOR: Color = Color { red: 0xE0, green: 0x87, blue: 0x00 };
const CLICK_OPACITY: f32 = 150.0;
const CLICK_EDGE_OPACITY: f32 = 230.0;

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

    let Some(hotspot) = hotspot(&sized) else {
        return;
    };

    let left = pointer.at.x - hotspot.x - origin.x;
    let top = pointer.at.y - hotspot.y - origin.y;

    let _ =
        unsafe { DrawIconEx(frame.dc(), left, top, sized.icon, sized.side, sized.side, STILL_FRAME, None, DI_NORMAL) };
}

pub fn pointer_and_buttons() -> (Point, MouseButtons) {
    let states = MOUSE_BUTTONS.map(|button| unsafe { GetAsyncKeyState(button.0.into()) });
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    let pointer = Point { x: at.x, y: at.y };

    if is_left_out_of_captures(unsafe { WindowFromPoint(at) }) {
        return (pointer, MouseButtons::default());
    }

    let buttons = MouseButtons {
        are_down: states.iter().any(|state| *state < 0),
        were_pressed: states.iter().any(|state| state & PRESSED_SINCE_ASKED != 0),
    };

    (pointer, buttons)
}

fn is_left_out_of_captures(window: HWND) -> bool {
    let mut affinity = 0;
    let _ = unsafe { GetWindowDisplayAffinity(window, &mut affinity) };

    affinity == WDA_EXCLUDEFROMCAPTURE.0
}

pub fn draw_click(frame: &mut Frame, origin: Point, at: Point, strength: f32) {
    let scale = Scale::from_dpi(monitor_dpi(at) as i32);
    let radius = scale.px(CLICK_RADIUS);
    let (area, diameter) = (Rect::spanning(at, at).inflated(radius), (2 * radius) as f32);
    let faded = |color: Color, opacity: f32| Tint { color, opacity: (opacity * strength) as u8 };
    let mut canvas = ChromeCanvas::new(frame, origin);

    canvas.fill_circle(area, diameter, faded(CLICK_COLOR, CLICK_OPACITY));
    canvas.outline_circle(area, diameter, faded(CLICK_EDGE_COLOR, CLICK_EDGE_OPACITY), scale.exact_px(CLICK_EDGE));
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
    sized(pointer.icon, pointer_side(monitor_dpi(pointer.at)))
}

fn sized(icon: HICON, side: i32) -> Option<SizedPointer> {
    let source = HANDLE(icon.0);

    RELOADED_THEN_STRETCHED.into_iter().find_map(|flags| {
        let copy = unsafe { CopyImage(source, IMAGE_CURSOR, side, side, flags) }.ok()?;

        Some(SizedPointer { icon: HICON(copy.0), side })
    })
}

fn pointer_side(dpi: u32) -> i32 {
    let ordinary = unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, dpi) };
    let chosen = registry::read_number(POINTERS, CHOSEN_SIDE).map(|side| side as i32);

    enlarged(ordinary, chosen)
}

fn enlarged(ordinary: i32, chosen: Option<i32>) -> i32 {
    chosen.map_or(ordinary, |chosen| ordinary * chosen.max(ORDINARY_SIDE) / ORDINARY_SIDE)
}

fn monitor_dpi(at: Point) -> u32 {
    let monitor = unsafe { MonitorFromPoint(POINT { x: at.x, y: at.y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0, 0);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };

    dpi_x
}

fn hotspot(pointer: &SizedPointer) -> Option<Point> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(pointer.icon, &mut info) }.ok()?;
    let own_side = width_of(info.hbmMask).max(1);

    unsafe {
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DeleteObject(info.hbmColor.into());
    }

    let stretched = |place: u32| place as i32 * pointer.side / own_side;

    Some(Point { x: stretched(info.xHotspot), y: stretched(info.yHotspot) })
}

fn width_of(bitmap: HBITMAP) -> i32 {
    let mut facts = BITMAP::default();
    unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut facts).cast())) };

    facts.bmWidth
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{IDC_CROSS, IDC_IBEAM, LoadCursorW};

    use super::*;
    use crate::domain::geometry::Size;

    const WHITE: u32 = 0xFFFF_FFFF;
    const AROUND_THE_POINTER: i32 = 128;

    #[test]
    fn a_click_is_a_round_mark_around_the_point_that_gets_weaker_as_it_fades() {
        let center = Point { x: AROUND_THE_POINTER / 2, y: AROUND_THE_POINTER / 2 };

        let drawn = |strength: f32| {
            let mut frame = Frame::blank(Size { width: AROUND_THE_POINTER, height: AROUND_THE_POINTER }).unwrap();
            frame.fill(frame.bounds(), Point::default(), WHITE);
            draw_click(&mut frame, Point::default(), center, strength);

            [center, Point::default()].map(|at| Color::from_bgra(frame.pixel(at).unwrap()).blue)
        };

        let ([strong, corner], [weak, _]) = (drawn(1.0), drawn(0.5));

        assert_eq!(corner, 0xFF);
        assert!(strong < weak && weak < 0xFF, "{strong} {weak}");
    }

    #[test]
    fn the_pointer_has_the_size_chosen_in_windows_times_the_scale_of_its_monitor() {
        let drawn = |chosen| [32, 48].map(|ordinary| enlarged(ordinary, chosen));

        assert_eq!([drawn(None), drawn(Some(32)), drawn(Some(64))], [[32, 48], [32, 48], [64, 96]]);
    }

    #[test]
    fn the_point_a_pointer_marks_grows_with_it_also_when_windows_has_no_larger_one() {
        let marked = |name, side| {
            let icon = HICON(unsafe { LoadCursorW(None, name) }.unwrap().0);

            hotspot(&sized(icon, side).unwrap()).unwrap()
        };

        for name in [IDC_IBEAM, IDC_CROSS] {
            let (ordinary, larger) = (marked(name, 32), marked(name, 96));

            assert!(ordinary.x > 0);
            assert_eq!(larger, Point { x: 3 * ordinary.x, y: 3 * ordinary.y });
        }
    }

    #[test]
    #[ignore]
    fn the_pointer_is_drawn_where_it_stands_at_the_size_of_its_monitor() {
        let pointer = shown_pointer().expect("the mouse pointer is shown");
        let side = pointer_side(monitor_dpi(pointer.at));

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
