use std::cell::Cell;

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, GWL_EXSTYLE, GetWindowLongPtrW, IDC_ARROW, LoadCursorW, SetWindowDisplayAffinity,
            SetWindowLongPtrW, WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE, WNDCLASS_STYLES, WNDCLASSEXW, WNDPROC,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{PCWSTR, Result, w},
};

use super::window_state;
use crate::{
    domain::{
        geometry::{Point, Rect, Scale},
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{ChromeCanvas, Tint},
        frame::Frame,
        window_frame::{show_layered, show_layered_at},
    },
};

const FLOATING: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0);
const LAYERED: WINDOW_EX_STYLE = WINDOW_EX_STYLE(FLOATING.0 | WS_EX_LAYERED.0);
const UNREACHABLE: WINDOW_EX_STYLE = WINDOW_EX_STYLE(LAYERED.0 | WS_EX_TRANSPARENT.0);
const SHADOW_ROOM: i32 = 12;
const SHADOW_DROP: i32 = 3;
const SHAPE: Tint = Tint::opaque(Color { red: 0xFF, green: 0xFF, blue: 0xFF });

pub struct Surface {
    pub area: Rect,
    pub radius: f32,
    pub shadow: Tint,
    pub scale: Scale,
}

#[derive(Default)]
pub struct KeptShadow(Cell<Option<Frame>>);

impl KeptShadow {
    pub fn present_faded(
        &self,
        window: HWND,
        surface: Surface,
        opacity: u8,
        paint: impl FnOnce(&mut Frame),
    ) -> Result<()> {
        let shaded = surface.area.inflated(shadow_room(surface.scale).x);
        let kept = self.0.take().filter(|shadow| shadow.size() == shaded.size());
        let shadow = kept.map_or_else(|| shadow_of(&surface), Ok)?;
        let scene = laid_over(shadow.region(shadow.bounds())?, &surface, paint)?;
        self.0.set(Some(shadow));

        show_layered_at(window, &scene, shaded.origin(), opacity)
    }
}

pub fn register(name: PCWSTR, procedure: WNDPROC, style: WNDCLASS_STYLES) -> Result<()> {
    window_state::register_class(WNDCLASSEXW {
        style,
        lpfnWndProc: procedure,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: name,
        ..Default::default()
    })
}

pub fn create_window(class: PCWSTR, area: Rect, owner: Option<HWND>) -> Result<HWND> {
    create_styled(FLOATING, class, area, owner)
}

pub fn create_layered_window(class: PCWSTR, area: Rect) -> Result<HWND> {
    create_styled(LAYERED, class, area, None)
}

pub fn create_layered_window_of(owner: HWND, class: PCWSTR) -> Result<HWND> {
    create_styled(LAYERED, class, Rect::default(), Some(owner))
}

pub fn create_unreachable_window_of(owner: HWND, class: PCWSTR) -> Result<HWND> {
    create_styled(UNREACHABLE, class, Rect::default(), Some(owner))
}

pub fn shadow_room(scale: Scale) -> Point {
    let room = scale.px(SHADOW_ROOM);

    Point { x: room, y: room }
}

pub fn present(window: HWND, surface: Surface, paint: impl FnOnce(&mut Frame)) -> Result<()> {
    let scene = floating_scene(&surface, paint)?;

    show_layered(window, &scene, surface.area.inflated(shadow_room(surface.scale).x).origin())
}

pub fn present_faded(window: HWND, surface: Surface, opacity: u8, paint: impl FnOnce(&mut Frame)) -> Result<()> {
    let scene = floating_scene(&surface, paint)?;

    show_layered_at(window, &scene, surface.area.inflated(shadow_room(surface.scale).x).origin(), opacity)
}

pub fn floating_scene(surface: &Surface, paint: impl FnOnce(&mut Frame)) -> Result<Frame> {
    laid_over(shadow_of(surface)?, surface, paint)
}

fn laid_over(mut scene: Frame, surface: &Surface, paint: impl FnOnce(&mut Frame)) -> Result<Frame> {
    let mut look = Frame::blank(surface.area.size())?;
    paint(&mut look);
    let mut shape = Frame::blank(surface.area.size())?;
    let whole = shape.bounds();
    ChromeCanvas::new(&mut shape, Point::default()).fill_rounded(whole, surface.radius, SHAPE);
    look.cut_to(&shape);
    scene.blend(&look, shadow_room(surface.scale), Point::default());

    Ok(scene)
}

fn shadow_of(surface: &Surface) -> Result<Frame> {
    let room = shadow_room(surface.scale);
    let drop = surface.scale.px(SHADOW_DROP);
    let mut scene = Frame::blank(surface.area.inflated(room.x).size())?;
    let below = Rect::sized(Point { x: room.x, y: room.y + drop }, surface.area.size());
    let mut canvas = ChromeCanvas::new(&mut scene, Point::default());
    let steps = room.x - drop;
    let tint = surface.shadow.split_over(steps);

    for step in 1..=steps {
        canvas.fill_rounded(below.inflated(step), surface.radius + step as f32, tint);
    }

    Ok(scene)
}

fn create_styled(style: WINDOW_EX_STYLE, class: PCWSTR, area: Rect, owner: Option<HWND>) -> Result<HWND> {
    let window = unsafe {
        let instance = GetModuleHandleW(None)?;

        CreateWindowExW(
            style,
            class,
            w!(""),
            WS_POPUP,
            area.left,
            area.top,
            area.width(),
            area.height(),
            owner,
            None,
            Some(instance.into()),
            None,
        )?
    };

    let _ = unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) };

    Ok(window)
}

pub fn let_the_mouse_through(window: HWND) {
    restyle(window, |style| style | WS_EX_TRANSPARENT.0 as isize);
}

pub fn take_the_mouse(window: HWND) {
    restyle(window, |style| style & !(WS_EX_TRANSPARENT.0 as isize));
}

fn restyle(window: HWND, changed: impl FnOnce(isize) -> isize) {
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    unsafe { SetWindowLongPtrW(window, GWL_EXSTYLE, changed(style)) };
}
