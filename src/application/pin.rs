use std::rc::Rc;

use super::{chrome::Label, ports::TextMeasure};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    input::Cursor,
    selection::{Handle, Side, handle_at},
};

const ZOOMS: [i32; 13] = [25, 33, 50, 67, 75, 90, 100, 110, 125, 150, 200, 300, 400];
const ACTUAL_SIZE: f32 = 1.0;
const PERCENT: i32 = 100;
const SMALLEST_ZOOM: f32 = ZOOMS[0] as f32 / PERCENT as f32;
const LARGEST_ZOOM: f32 = ZOOMS[ZOOMS.len() - 1] as f32 / PERCENT as f32;
const GRIP_REACH: i32 = 8;
const BORDER: i32 = 1;
const CLOSE_BUTTON: i32 = 24;
const CONTROL_INSET: i32 = 6;
const ZOOM_TEXT_HEIGHT: i32 = 11;
const ZOOM_PADDING_X: i32 = 6;
const ZOOM_PADDING_Y: i32 = 2;
const SMALLEST_SIDE: i32 = 1;
const CURSORS: [Cursor; 2] = [Cursor::Move, Cursor::Arrow];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinAction {
    Copy,
    CopyText,
    Save,
    Close,
}

pub const PIN_MENU: [PinAction; 4] = [PinAction::Copy, PinAction::CopyText, PinAction::Save, PinAction::Close];

pub fn window_around(place: Rect) -> Rect {
    place.inflated(BORDER)
}

pub struct PinChrome {
    pub border: Rect,
    pub is_hovered: bool,
    pub close_button: Option<Rect>,
    pub zoom: Option<Label>,
}

pub struct Pin {
    picture: Size,
    zoom: f32,
    is_hovered: bool,
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
}

impl Pin {
    pub fn new(picture: Size, scale: Scale, measure: Rc<dyn TextMeasure>) -> Pin {
        Pin {
            picture,
            zoom: ACTUAL_SIZE,
            is_hovered: false,
            scale,
            measure,
        }
    }

    pub fn fitted(self, view: Size) -> Pin {
        let across = view.width as f32 / self.picture.width.max(SMALLEST_SIDE) as f32;
        let down = view.height as f32 / self.picture.height.max(SMALLEST_SIDE) as f32;

        Pin { zoom: across.min(down).min(ACTUAL_SIZE), ..self }
    }

    pub fn window_size(&self) -> Size {
        let view = self.view().size();

        Size {
            width: view.width + 2 * BORDER,
            height: view.height + 2 * BORDER,
        }
    }

    pub fn view(&self) -> Rect {
        let zoomed = |side: i32| ((side as f32 * self.zoom).round() as i32).max(SMALLEST_SIDE);
        let size = Size {
            width: zoomed(self.picture.width),
            height: zoomed(self.picture.height),
        };

        Rect::sized(Point { x: BORDER, y: BORDER }, size)
    }

    pub fn zoom_by(&mut self, steps: i32) -> bool {
        let current = self.percent();
        let count = steps.unsigned_abs() as usize;

        let next = match steps.signum() {
            1 => ZOOMS.iter().filter(|level| **level > current).take(count).last(),
            -1 => ZOOMS.iter().rev().filter(|level| **level < current).take(count).last(),
            _ => None,
        };

        let Some(level) = next else {
            return false;
        };

        self.zoom = *level as f32 / PERCENT as f32;

        true
    }

    pub fn corner_at(&self, at: Point) -> Option<Handle> {
        let window = Rect::sized(Point::default(), self.window_size());
        let handle = handle_at(window, at, self.scale.px(GRIP_REACH))?;
        let is_corner = handle.horizontal.is_some() && handle.vertical.is_some();

        (is_corner && !self.is_on_close_button(at)).then_some(handle)
    }

    pub fn resize(&mut self, corner: Handle, start: Rect, pull: Point) -> Rect {
        let (Some(horizontal), Some(vertical)) = (corner.horizontal, corner.vertical) else {
            return start;
        };

        let across = Axis::of(start.left, start.right, horizontal);
        let down = Axis::of(start.top, start.bottom, vertical);
        let ratio = |reach: i32, original: i32| (reach - 2 * BORDER) as f32 / original as f32;
        let wide = ratio(across.reach(pull.x), self.picture.width);
        let tall = ratio(down.reach(pull.y), self.picture.height);
        self.zoom = wide.max(tall).clamp(SMALLEST_ZOOM, LARGEST_ZOOM);
        let size = self.window_size();
        let origin = Point { x: across.origin(size.width), y: down.origin(size.height) };

        Rect::sized(origin, size)
    }

    pub fn hover(&mut self, is_hovered: bool) -> bool {
        let has_changed = is_hovered != self.is_hovered;
        self.is_hovered = is_hovered;

        has_changed
    }

    pub fn is_on_close_button(&self, at: Point) -> bool {
        self.close_button().contains(at)
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        let body = CURSORS[usize::from(self.is_on_close_button(at))];

        self.corner_at(at).map_or(body, Handle::cursor)
    }

    pub fn chrome(&self) -> PinChrome {
        let border = Rect::sized(Point::default(), self.window_size());
        let is_hovered = self.is_hovered;

        PinChrome {
            border,
            is_hovered,
            close_button: is_hovered.then(|| self.close_button()),
            zoom: is_hovered.then(|| self.zoom_label()),
        }
    }

    fn percent(&self) -> i32 {
        (self.zoom * PERCENT as f32).round() as i32
    }

    fn close_button(&self) -> Rect {
        let side = self.scale.px(CLOSE_BUTTON);
        let inset = self.scale.px(CONTROL_INSET);
        let origin = Point { x: self.window_size().width - inset - side, y: inset };

        Rect::sized(origin, Size { width: side, height: side })
    }

    fn zoom_label(&self) -> Label {
        let text = format!("{}%", self.percent());
        let text_height = self.scale.px(ZOOM_TEXT_HEIGHT);
        let measured = self.measure.measure(&text, text_height);
        let width = measured.width + 2 * self.scale.px(ZOOM_PADDING_X);
        let height = measured.height + 2 * self.scale.px(ZOOM_PADDING_Y);
        let inset = self.scale.px(CONTROL_INSET);
        let window = self.window_size();
        let origin = Point {
            x: window.width - inset - width,
            y: window.height - inset - height,
        };

        Label {
            text,
            area: Rect::sized(origin, Size { width, height }),
            text_height,
        }
    }
}

struct Axis {
    anchor: i32,
    dragged: i32,
    direction: i32,
}

impl Axis {
    fn of(start: i32, end: i32, side: Side) -> Axis {
        match side {
            Side::Start => Axis { anchor: end, dragged: start, direction: -1 },
            Side::End => Axis { anchor: start, dragged: end, direction: 1 },
        }
    }

    fn reach(&self, pull: i32) -> i32 {
        (self.dragged + pull - self.anchor) * self.direction
    }

    fn origin(&self, length: i32) -> i32 {
        self.anchor + self.direction.min(0) * length
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::{ENGLISH, PORTUGUESE};

    #[test]
    fn every_pin_menu_action_has_a_label_in_each_language() {
        assert_eq!(PORTUGUESE.pin_menu.len(), PIN_MENU.len());
        assert_eq!(ENGLISH.pin_menu.len(), PIN_MENU.len());
    }

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 7 * text.len() as i32, height }
        }
    }

    const PICTURE: Size = Size { width: 400, height: 200 };

    fn pin() -> Pin {
        Pin::new(PICTURE, Scale::from_dpi(96), Rc::new(FixedMeasure))
    }

    #[test]
    fn the_window_wraps_the_place_the_picture_came_from() {
        let place = Rect { left: 100, top: 50, right: 500, bottom: 250 };

        assert_eq!(window_around(place), Rect { left: 99, top: 49, right: 501, bottom: 251 });
    }

    #[test]
    fn it_opens_at_actual_size_inside_a_one_pixel_border() {
        let pin = pin();

        assert_eq!(pin.window_size(), Size { width: 402, height: 202 });
        assert_eq!(pin.view(), Rect { left: 1, top: 1, right: 401, bottom: 201 });
    }

    #[test]
    fn a_smaller_place_shrinks_the_pin_to_fit_and_a_larger_one_keeps_actual_size() {
        let shrunk = pin().fitted(Size { width: 100, height: 100 });
        let kept = pin().fitted(Size { width: 800, height: 800 });

        assert_eq!(shrunk.window_size(), Size { width: 102, height: 52 });
        assert_eq!(kept.window_size(), Size { width: 402, height: 202 });
    }

    #[test]
    fn the_wheel_steps_through_zoom_levels_and_stops_at_both_ends() {
        let mut pin = pin();

        assert!(pin.zoom_by(-2));
        assert_eq!(pin.view().size(), Size { width: 300, height: 150 });
        assert!(pin.zoom_by(-20));
        assert_eq!(pin.view().size(), Size { width: 100, height: 50 });
        assert!(!pin.zoom_by(-1));
        assert!(pin.zoom_by(40));
        assert_eq!(pin.view().size(), Size { width: 1600, height: 800 });
    }

    #[test]
    fn a_tiny_picture_never_shrinks_to_nothing() {
        let mut pin = Pin::new(Size { width: 2, height: 1 }, Scale::from_dpi(96), Rc::new(FixedMeasure));
        pin.zoom_by(-10);

        assert_eq!(pin.view().size(), Size { width: 1, height: 1 });
    }

    #[test]
    fn controls_show_only_while_the_pointer_is_over_it() {
        let mut pin = pin();

        assert!(pin.chrome().close_button.is_none());
        assert!(pin.hover(true));
        assert!(!pin.hover(true));

        let chrome = pin.chrome();
        assert_eq!(chrome.close_button, Some(Rect { left: 372, top: 6, right: 396, bottom: 30 }));
        assert_eq!(
            chrome.zoom.map(|label| (label.text, label.area.right, label.area.bottom)),
            Some(("100%".into(), 396, 196))
        );
    }

    #[test]
    fn the_pointer_is_an_arrow_over_the_close_button_and_a_move_cross_elsewhere() {
        let pin = pin();

        assert_eq!(pin.cursor_at(Point { x: 384, y: 18 }), Cursor::Arrow);
        assert_eq!(pin.cursor_at(Point { x: 200, y: 100 }), Cursor::Move);
    }

    const WINDOW: Rect = Rect { left: 99, top: 49, right: 501, bottom: 251 };
    const TOP_LEFT: Handle = Handle { horizontal: Some(Side::Start), vertical: Some(Side::Start) };
    const BOTTOM_RIGHT: Handle = Handle { horizontal: Some(Side::End), vertical: Some(Side::End) };

    #[test]
    fn corners_show_a_diagonal_pointer_and_the_close_button_keeps_its_arrow() {
        let pin = pin();

        assert_eq!(pin.cursor_at(Point { x: 1, y: 1 }), Cursor::ResizeDiagonal);
        assert_eq!(pin.cursor_at(Point { x: 400, y: 200 }), Cursor::ResizeDiagonal);
        assert_eq!(pin.cursor_at(Point { x: 401, y: 1 }), Cursor::ResizeAntiDiagonal);
        assert_eq!(pin.cursor_at(Point { x: 1, y: 200 }), Cursor::ResizeAntiDiagonal);
        assert_eq!(pin.corner_at(Point { x: 200, y: 1 }), None);
    }

    #[test]
    fn pulling_a_corner_keeps_the_proportions_and_the_opposite_corner_in_place() {
        let mut pin = pin();

        assert_eq!(
            pin.resize(BOTTOM_RIGHT, WINDOW, Point { x: 200, y: 0 }),
            Rect { left: 99, top: 49, right: 701, bottom: 351 }
        );
        assert_eq!(pin.view().size(), Size { width: 600, height: 300 });
        assert_eq!(
            pin.resize(TOP_LEFT, WINDOW, Point { x: 100, y: 100 }),
            Rect { left: 199, top: 99, right: 501, bottom: 251 }
        );
    }

    #[test]
    fn a_corner_pulled_past_its_opposite_stops_at_the_smallest_zoom_without_flipping() {
        let mut pin = pin();

        assert_eq!(
            pin.resize(BOTTOM_RIGHT, WINDOW, Point { x: -1000, y: -1000 }),
            Rect { left: 99, top: 49, right: 201, bottom: 101 }
        );
        assert_eq!(pin.resize(BOTTOM_RIGHT, WINDOW, Point { x: 5000, y: 0 }).width(), 1602);
    }

    #[test]
    fn after_a_resize_the_wheel_goes_on_from_the_size_it_has() {
        let mut pin = pin();
        pin.resize(BOTTOM_RIGHT, WINDOW, Point { x: 30, y: 0 });
        pin.hover(true);

        assert_eq!(pin.chrome().zoom.map(|label| label.text), Some("108%".into()));
        assert!(pin.zoom_by(1));
        assert_eq!(pin.view().size(), Size { width: 440, height: 220 });
        assert!(pin.zoom_by(-1));
        assert_eq!(pin.view().size(), Size { width: 400, height: 200 });
    }

    #[test]
    fn the_close_button_follows_the_right_edge_as_it_zooms() {
        let mut pin = pin();
        pin.zoom_by(-6);

        assert!(pin.is_on_close_button(Point { x: 90, y: 10 }));
        assert!(!pin.is_on_close_button(Point { x: 10, y: 10 }));
    }
}
