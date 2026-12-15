use std::rc::Rc;

use super::{chrome::Label, ports::TextMeasure, session::Ending};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    image::Image,
    input::{Cursor, Modifiers},
    layers::Layer,
    selection::{Handle, Side, handle_at},
};

const ZOOMS: [i32; 13] = [25, 33, 50, 67, 75, 90, 100, 110, 125, 150, 200, 300, 400];
const ACTUAL_SIZE: f32 = 1.0;
const PERCENT: i32 = 100;
const SMALLEST_ZOOM: f32 = ZOOMS[0] as f32 / PERCENT as f32;
const LARGEST_ZOOM: f32 = ZOOMS[ZOOMS.len() - 1] as f32 / PERCENT as f32;
const GRIP_REACH: i32 = 8;
const BORDER: i32 = 1;
const FRAME: i32 = 12;
const TITLE_BAR: i32 = 32;
const CAPTION_BUTTON: i32 = 46;
const TITLE_ICON: i32 = 16;
const TITLE_ICON_LEFT: i32 = 12;
const TITLE_GAP: i32 = 10;
const TITLE_TEXT_HEIGHT: i32 = 12;
const TITLE_TEXT_DROP: i32 = 1;
const NARROWEST_WINDOW: i32 = 246;
const DIGIT_GROUP: usize = 3;
const SMALLEST_SIDE: i32 = 1;
const UNLIMITED: i32 = i32::MAX;
const SCROLL_STEP: i32 = 120;
const BAR_WIDTHS: [i32; 2] = [5, 9];
const BAR_REACH: i32 = 14;
const BAR_INSET: i32 = 3;
const SMALLEST_BAR: i32 = 24;
const SMALLEST_WHOLE_PREVIEW: i32 = 50;
const CURSORS: [Cursor; 2] = [Cursor::Move, Cursor::Arrow];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinAction {
    Copy,
    CopyText,
    Save,
    Close,
}

pub const PIN_MENU: [PinAction; 4] = [PinAction::Copy, PinAction::CopyText, PinAction::Save, PinAction::Close];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPress {
    Thumb { grab: i32 },
    Paged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinKind {
    Capture,
    Scrolling,
}

impl PinKind {
    pub fn index(self) -> usize {
        self as usize
    }
}

pub struct TitleBar {
    pub area: Rect,
    pub kind: PinKind,
    pub icon: Rect,
    pub title: Option<Label>,
    pub info: Option<Label>,
    pub edit_button: Option<Rect>,
    pub close_button: Rect,
    pub is_edit_hovered: bool,
    pub is_close_hovered: bool,
    pub is_editing: bool,
}

pub struct PinChrome {
    pub border: Rect,
    pub picture: Rect,
    pub is_hovered: bool,
    pub title_bar: TitleBar,
    pub scroll_bar: Option<Rect>,
}

pub struct Drawings {
    pub original: Image,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinLook {
    pub kind: PinKind,
    pub title: &'static str,
    pub digit_group: char,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    BackToThePin,
    Away,
}

impl Closing {
    pub fn settled(self, ending: Ending) -> Option<Ending> {
        match (ending, self) {
            (Ending::Cancel, Closing::Away) => None,
            (Ending::Pin, _) => Some(Ending::Cancel),
            (other, _) => Some(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldCorner {
    corner: Handle,
    start: Rect,
    view: Size,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinView {
    zoom: f32,
    tallest: i32,
    top: i32,
}

pub const FRESH_VIEW: PinView = PinView { zoom: ACTUAL_SIZE, tallest: UNLIMITED, top: 0 };

pub struct Pin {
    picture: Size,
    look: PinLook,
    zoom: f32,
    tallest: i32,
    top: i32,
    is_hovered: bool,
    is_edit_hovered: bool,
    is_close_hovered: bool,
    is_bar_hovered: bool,
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
}

impl Pin {
    pub fn new(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> Pin {
        Pin {
            picture,
            look,
            zoom: ACTUAL_SIZE,
            tallest: UNLIMITED,
            top: 0,
            is_hovered: false,
            is_edit_hovered: false,
            is_close_hovered: false,
            is_bar_hovered: false,
            scale,
            measure,
        }
    }

    pub fn within(mut self, room: Size) -> Pin {
        let current = self.percent();
        let smaller = ZOOMS.iter().rev().filter(|level| **level < current);

        for level in smaller {
            if self.fits(room) {
                break;
            }

            self.zoom = *level as f32 / PERCENT as f32;
        }

        self
    }

    pub fn previewed(self, room: Size) -> Pin {
        let whole = self.within(room);

        if whole.percent() >= SMALLEST_WHOLE_PREVIEW {
            return whole;
        }

        let view = Size {
            width: room.width - 2 * whole.edge(),
            height: room.height - 2 * whole.edge() - whole.title_height(),
        };

        Pin { zoom: ACTUAL_SIZE, ..whole }.fitted(view)
    }

    pub fn window_centered_in(&self, area: Rect) -> Rect {
        let size = self.window_size();

        let origin = Point {
            x: area.left + (area.width() - size.width) / 2,
            y: area.top + (area.height() - size.height) / 2,
        };

        Rect::sized(origin, size)
    }

    pub fn window_around(&self, place: Rect) -> Rect {
        let origin = Point {
            x: place.left - self.edge(),
            y: place.top - self.edge() - self.title_height(),
        };

        Rect::sized(origin, self.window_size())
    }

    pub fn fitted(self, view: Size) -> Pin {
        let across = view.width as f32 / self.picture.width.max(SMALLEST_SIDE) as f32;
        let fitted = Pin { zoom: across.min(ACTUAL_SIZE), ..self };
        let is_taller = fitted.zoomed(fitted.picture.height) > view.height;
        let tallest = [UNLIMITED, view.height.max(SMALLEST_SIDE)][usize::from(is_taller)];

        Pin { tallest, ..fitted }
    }

    pub fn window_size(&self) -> Size {
        let view = self.view().size();

        Size {
            width: (view.width + 2 * self.edge()).max(self.scale.px(NARROWEST_WINDOW)),
            height: view.height + 2 * self.edge() + self.title_height(),
        }
    }

    pub fn view(&self) -> Rect {
        let size = Size {
            width: self.zoomed(self.picture.width),
            height: self.zoomed(self.picture.height).min(self.tallest),
        };

        Rect::sized(Point { x: self.edge(), y: self.edge() + self.title_height() }, size)
    }

    pub fn kept_view(&self) -> PinView {
        PinView { zoom: self.zoom, tallest: self.tallest, top: self.top() }
    }

    pub fn showing(self, view: PinView) -> Pin {
        Pin {
            zoom: view.zoom,
            tallest: view.tallest,
            top: view.top,
            ..self
        }
    }

    pub fn whole_zoom(&self) -> i32 {
        (self.percent() / PERCENT).max(1)
    }

    pub fn top_row(&self) -> i32 {
        self.top()
    }

    pub fn shown_part(&self) -> Rect {
        let origin = Point { x: 0, y: self.top() };

        Rect::sized(origin, Size { width: self.picture.width, height: self.shown_rows() })
    }

    pub fn turn_wheel(&mut self, steps: i32, modifiers: Modifiers) -> bool {
        if modifiers.is_control || !self.is_scrollable() {
            return self.zoom_by(steps);
        }

        self.scroll_by(steps)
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

    pub fn hold_corner(&self, corner: Handle, start: Rect) -> HeldCorner {
        HeldCorner { corner, start, view: self.view().size() }
    }

    pub fn resize(&mut self, held: HeldCorner, pull: Point) -> Rect {
        let HeldCorner { corner, start, view } = held;

        let (Some(horizontal), Some(vertical)) = (corner.horizontal, corner.vertical) else {
            return start;
        };

        let across = Axis::of(start.left, start.right, horizontal);
        let down = Axis::of(start.top, start.bottom, vertical);
        let ratio = |grown: i32, original: i32| grown as f32 / original.max(SMALLEST_SIDE) as f32;
        let wide = ratio(view.width + across.reach(pull.x) - start.width(), self.picture.width);
        let tall = ratio(view.height + down.reach(pull.y) - start.height(), self.picture.height);
        self.zoom = wide.max(tall).clamp(SMALLEST_ZOOM, LARGEST_ZOOM);
        let size = self.window_size();
        let origin = Point { x: across.origin(size.width), y: down.origin(size.height) };

        Rect::sized(origin, size)
    }

    pub fn hover(&mut self, pointer: Option<Point>) -> bool {
        let is_hovered = pointer.is_some();
        let is_edit_hovered = pointer.is_some_and(|at| self.is_on_edit_button(at));
        let is_close_hovered = pointer.is_some_and(|at| self.is_on_close_button(at));
        let is_bar_hovered = pointer.is_some_and(|at| self.is_on_bar(at));
        let now = (is_hovered, is_edit_hovered, is_close_hovered, is_bar_hovered);
        let has_changed = now != (self.is_hovered, self.is_edit_hovered, self.is_close_hovered, self.is_bar_hovered);
        (self.is_hovered, self.is_edit_hovered, self.is_close_hovered, self.is_bar_hovered) = now;

        has_changed
    }

    pub fn is_on_edit_button(&self, at: Point) -> bool {
        self.edit_button().contains(at)
    }

    pub fn is_on_close_button(&self, at: Point) -> bool {
        self.close_button().contains(at)
    }

    pub fn closes_on_double_click(&self, at: Point) -> bool {
        !self.is_on_bar(at)
    }

    pub fn press_bar(&mut self, at: Point) -> Option<BarPress> {
        if !self.is_on_bar(at) {
            return None;
        }

        let thumb = self.scroll_bar();

        if (thumb.top..thumb.bottom).contains(&at.y) {
            return Some(BarPress::Thumb { grab: at.y - thumb.top });
        }

        let direction = [1, -1][usize::from(at.y < thumb.top)];
        self.scroll_rows(direction * self.shown_rows());

        Some(BarPress::Paged)
    }

    pub fn drag_bar(&mut self, pointer_y: i32, grab: i32) -> bool {
        let room = self.thumb_room();
        let offset = (pointer_y - grab - self.track().top).clamp(0, room);
        let top = (offset as f32 * self.lowest_top() as f32 / room.max(1) as f32).round() as i32;

        self.scroll_rows(top - self.top())
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        let is_on_button = self.is_on_edit_button(at) || self.is_on_close_button(at);
        let body = CURSORS[usize::from(is_on_button || self.is_on_bar(at))];

        self.corner_at(at).map_or(body, Handle::cursor)
    }

    pub fn look(&self) -> PinLook {
        self.look
    }

    pub fn chrome(&self) -> PinChrome {
        PinChrome {
            border: Rect::sized(Point::default(), self.window_size()),
            picture: self.view(),
            is_hovered: self.is_hovered,
            title_bar: self.title_bar(),
            scroll_bar: self.is_scrollable().then(|| self.scroll_bar()),
        }
    }

    fn fits(&self, room: Size) -> bool {
        let size = self.window_size();

        size.width <= room.width && size.height <= room.height
    }

    fn title_height(&self) -> i32 {
        self.scale.px(TITLE_BAR)
    }

    fn edge(&self) -> i32 {
        BORDER + self.scale.px(FRAME)
    }

    fn zoomed(&self, side: i32) -> i32 {
        ((side as f32 * self.zoom).round() as i32).max(SMALLEST_SIDE)
    }

    fn shown_rows(&self) -> i32 {
        if self.zoomed(self.picture.height) <= self.tallest {
            return self.picture.height.max(SMALLEST_SIDE);
        }

        let rows = (self.view().height() as f32 / self.zoom).round() as i32;

        rows.clamp(SMALLEST_SIDE, self.picture.height.max(SMALLEST_SIDE))
    }

    fn lowest_top(&self) -> i32 {
        (self.picture.height - self.shown_rows()).max(0)
    }

    fn top(&self) -> i32 {
        self.top.clamp(0, self.lowest_top())
    }

    fn is_scrollable(&self) -> bool {
        self.lowest_top() > 0
    }

    fn scroll_by(&mut self, steps: i32) -> bool {
        let step = (self.scale.px(SCROLL_STEP) as f32 / self.zoom).round() as i32;

        self.scroll_rows(-steps * step)
    }

    fn scroll_rows(&mut self, rows: i32) -> bool {
        let top = (self.top() + rows).clamp(0, self.lowest_top());
        let has_moved = top != self.top();
        self.top = top;

        has_moved
    }

    fn track(&self) -> Rect {
        let view = self.view();
        let inset = self.scale.px(BAR_INSET);

        Rect {
            left: view.right - self.scale.px(BAR_REACH),
            top: view.top + inset,
            right: view.right,
            bottom: view.bottom - inset,
        }
    }

    fn is_on_bar(&self, at: Point) -> bool {
        self.is_scrollable() && self.track().contains(at)
    }

    fn thumb_length(&self) -> i32 {
        let track = self.track().height();
        let share = (i64::from(track) * i64::from(self.shown_rows()) / i64::from(self.picture.height.max(1))) as i32;

        share.max(self.scale.px(SMALLEST_BAR)).min(track)
    }

    fn thumb_room(&self) -> i32 {
        self.track().height() - self.thumb_length()
    }

    fn scroll_bar(&self) -> Rect {
        let track = self.track();
        let offset = (self.thumb_room() as f32 * self.top() as f32 / self.lowest_top().max(1) as f32).round() as i32;
        let width = self.scale.px(BAR_WIDTHS[usize::from(self.is_bar_hovered)]);
        let origin = Point {
            x: track.right - self.scale.px(BAR_INSET) - width,
            y: track.top + offset,
        };

        Rect::sized(origin, Size { width, height: self.thumb_length() })
    }

    fn percent(&self) -> i32 {
        (self.zoom * PERCENT as f32).round() as i32
    }

    fn title_area(&self) -> Rect {
        let width = self.window_size().width - 2 * BORDER;

        Rect::sized(Point { x: BORDER, y: BORDER }, Size { width, height: self.title_height() })
    }

    fn title_row(&self) -> TitleRow<'_> {
        TitleRow {
            area: self.title_area(),
            scale: self.scale,
            measure: &*self.measure,
        }
    }

    fn close_button(&self) -> Rect {
        self.title_row().close_button()
    }

    fn edit_button(&self) -> Rect {
        self.title_row().edit_button()
    }

    fn title_bar(&self) -> TitleBar {
        let row = self.title_row();
        let edit_button = self.edit_button();
        let (title, info) = row.labels(self.look.title, self.info_text(), edit_button.left);

        TitleBar {
            area: row.area,
            kind: self.look.kind,
            icon: row.icon(),
            title,
            info,
            edit_button: Some(edit_button),
            close_button: row.close_button(),
            is_edit_hovered: self.is_edit_hovered,
            is_close_hovered: self.is_close_hovered,
            is_editing: false,
        }
    }

    fn info_text(&self) -> String {
        format!("{} · {}%", size_text(self.picture, self.look.digit_group), self.percent())
    }
}

pub struct EditingBar {
    width: i32,
    picture: Size,
    look: PinLook,
    percent: i32,
    has_pencil: bool,
    is_edit_hovered: bool,
    is_close_hovered: bool,
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
}

impl EditingBar {
    pub fn new(picture: Size, look: PinLook, scale: Scale, measure: Rc<dyn TextMeasure>) -> EditingBar {
        EditingBar {
            width: 0,
            picture,
            look,
            percent: PERCENT,
            has_pencil: false,
            is_edit_hovered: false,
            is_close_hovered: false,
            scale,
            measure,
        }
    }

    pub fn across(self, width: i32) -> EditingBar {
        EditingBar { width, ..self }
    }

    pub fn with_pencil(self) -> EditingBar {
        EditingBar { has_pencil: true, ..self }
    }

    pub fn zoom_to(&mut self, percent: i32) {
        self.percent = percent;
    }

    pub fn area(&self) -> Rect {
        Rect::sized(Point::default(), Size { width: self.width, height: self.scale.px(TITLE_BAR) })
    }

    pub fn hover(&mut self, at: Point) -> bool {
        let now = (self.is_on_edit_button(at), self.is_on_close_button(at));
        let before = (self.is_edit_hovered, self.is_close_hovered);
        (self.is_edit_hovered, self.is_close_hovered) = now;

        now != before
    }

    pub fn is_on_close_button(&self, at: Point) -> bool {
        self.row().close_button().contains(at)
    }

    pub fn is_on_edit_button(&self, at: Point) -> bool {
        self.edit_button().is_some_and(|button| button.contains(at))
    }

    pub fn title_bar(&self) -> TitleBar {
        let row = self.row();
        let close_button = row.close_button();
        let edit_button = self.edit_button();
        let labels_end = edit_button.map_or(close_button.left, |button| button.left);
        let info = format!("{} · {}%", size_text(self.picture, self.look.digit_group), self.percent);
        let (title, info) = row.labels(self.look.title, info, labels_end);

        TitleBar {
            area: row.area,
            kind: self.look.kind,
            icon: row.icon(),
            title,
            info,
            edit_button,
            close_button,
            is_edit_hovered: self.is_edit_hovered,
            is_close_hovered: self.is_close_hovered,
            is_editing: true,
        }
    }

    fn edit_button(&self) -> Option<Rect> {
        self.has_pencil.then(|| self.row().edit_button())
    }

    fn row(&self) -> TitleRow<'_> {
        TitleRow {
            area: self.area(),
            scale: self.scale,
            measure: &*self.measure,
        }
    }
}

struct TitleRow<'a> {
    area: Rect,
    scale: Scale,
    measure: &'a dyn TextMeasure,
}

impl TitleRow<'_> {
    fn icon(&self) -> Rect {
        let side = self.scale.px(TITLE_ICON);

        let origin = Point {
            x: self.area.left + self.scale.px(TITLE_ICON_LEFT),
            y: self.area.top + (self.area.height() - side) / 2,
        };

        Rect::sized(origin, Size { width: side, height: side })
    }

    fn close_button(&self) -> Rect {
        let width = self.scale.px(CAPTION_BUTTON);

        Rect { left: self.area.right - width, ..self.area }
    }

    fn edit_button(&self) -> Rect {
        let close = self.close_button();

        Rect { left: close.left - close.width(), right: close.left, ..close }
    }

    fn labels(&self, title: &str, info: String, before: i32) -> (Option<Label>, Option<Label>) {
        let title = self.label(title.to_string(), self.icon().right, before);
        let after_title = title.as_ref().map_or(before, |label| label.area.right);
        let info = title.as_ref().and_then(|_| self.label(info, after_title, before));

        (title, info)
    }

    fn label(&self, text: String, after: i32, before: i32) -> Option<Label> {
        let text_height = self.scale.px(TITLE_TEXT_HEIGHT);
        let gap = self.scale.px(TITLE_GAP);
        let width = self.measure.measure(&text, text_height).width;
        let left = after + gap;
        let drop = self.scale.px(TITLE_TEXT_DROP);
        let fits = left + width + gap <= before;

        fits.then(|| Label {
            text,
            area: Rect {
                left,
                top: self.area.top + drop,
                right: left + width,
                bottom: self.area.bottom + drop,
            },
            text_height,
        })
    }
}

fn size_text(picture: Size, digit_group: char) -> String {
    format!("{} × {} px", grouped(picture.width, digit_group), grouped(picture.height, digit_group))
}

fn grouped(number: i32, separator: char) -> String {
    let digits = number.to_string();
    let first = digits.len() % DIGIT_GROUP;
    let first = [first, DIGIT_GROUP][usize::from(first == 0)];
    let (head, tail) = digits.split_at(first.min(digits.len()));
    let groups = tail.as_bytes().chunks(DIGIT_GROUP).map(|chunk| String::from_utf8_lossy(chunk).into_owned());

    std::iter::once(head.to_string()).chain(groups).collect::<Vec<_>>().join(&separator.to_string())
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
    fn closing_the_editor_of_a_pin_goes_back_to_the_pin_and_so_does_pinning() {
        assert_eq!(Closing::BackToThePin.settled(Ending::Cancel), Some(Ending::Cancel));
        assert_eq!(Closing::BackToThePin.settled(Ending::Pin), Some(Ending::Cancel));
        assert_eq!(Closing::BackToThePin.settled(Ending::Save), Some(Ending::Save));
    }

    #[test]
    fn closing_an_editor_opened_straight_from_a_capture_delivers_nothing_but_pinning_still_pins() {
        assert_eq!(Closing::Away.settled(Ending::Cancel), None);
        assert_eq!(Closing::Away.settled(Ending::Pin), Some(Ending::Cancel));
        assert_eq!(Closing::Away.settled(Ending::Copy), Some(Ending::Copy));
    }

    #[test]
    fn every_pin_menu_action_has_a_label_in_each_language() {
        assert_eq!(PORTUGUESE.pin_menu.len(), PIN_MENU.len());
        assert_eq!(ENGLISH.pin_menu.len(), PIN_MENU.len());
    }

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 7 * text.chars().count() as i32, height }
        }
    }

    const PICTURE: Size = Size { width: 400, height: 200 };

    fn look() -> PinLook {
        PinLook {
            kind: PinKind::Capture,
            title: "Captura fixada",
            digit_group: '.',
        }
    }

    fn pin() -> Pin {
        Pin::new(PICTURE, look(), Scale::from_dpi(96), Rc::new(FixedMeasure))
    }

    #[test]
    fn the_title_bar_sits_above_the_place_the_picture_came_from() {
        let place = Rect { left: 100, top: 50, right: 500, bottom: 250 };

        assert_eq!(pin().window_around(place), Rect { left: 87, top: 5, right: 513, bottom: 263 });
    }

    #[test]
    fn it_opens_at_actual_size_under_a_title_bar_inside_a_frame_and_a_one_pixel_border() {
        let pin = pin();

        assert_eq!(pin.window_size(), Size { width: 426, height: 258 });
        assert_eq!(pin.view(), Rect { left: 13, top: 45, right: 413, bottom: 245 });
        assert_eq!(pin.chrome().picture, pin.view());
    }

    #[test]
    fn a_narrower_place_shrinks_the_pin_to_fit_and_a_larger_one_keeps_actual_size() {
        let shrunk = pin().fitted(Size { width: 100, height: 100 });
        let kept = pin().fitted(Size { width: 800, height: 800 });

        assert_eq!(shrunk.view().size(), Size { width: 100, height: 50 });
        assert_eq!(kept.window_size(), Size { width: 426, height: 258 });
        assert!(kept.chrome().scroll_bar.is_none());
    }

    fn preview_of(picture: Size) -> Pin {
        Pin::new(picture, look(), Scale::from_dpi(96), Rc::new(FixedMeasure)).previewed(WORK_AREA)
    }

    #[test]
    fn a_preview_shows_the_whole_capture_at_the_largest_zoom_that_fits() {
        let pin = preview_of(Size { width: 1920, height: 1080 });

        assert_eq!(pin.window_size(), Size { width: 1754, height: 1030 });
        assert!(pin.chrome().scroll_bar.is_none());
    }

    #[test]
    fn a_preview_of_a_tall_capture_keeps_actual_size_and_scrolls_in_the_whole_height() {
        let pin = preview_of(Size { width: 960, height: 2600 });

        assert_eq!(pin.window_size(), Size { width: 986, height: 1032 });
        assert_eq!(pin.shown_part(), Rect { left: 0, top: 0, right: 960, bottom: 974 });
        assert!(pin.chrome().scroll_bar.is_some());
    }

    #[test]
    fn a_small_preview_opens_at_actual_size_in_the_middle_of_its_area() {
        let pin = preview_of(PICTURE);
        let area = Rect { left: 1920, top: 0, right: 3840, bottom: 1032 };

        assert_eq!(pin.window_centered_in(area), Rect { left: 2667, top: 387, right: 3093, bottom: 645 });
    }

    const TALL: Size = Size { width: 400, height: 2000 };
    const NO_KEYS: Modifiers = Modifiers { is_control: false, is_shift: false };
    const CONTROL: Modifiers = Modifiers { is_control: true, is_shift: false };

    #[test]
    fn a_pin_reopened_with_its_kept_view_shows_the_same_part_at_the_same_size() {
        let mut moved = tall_pin();
        moved.zoom_by(1);
        moved.turn_wheel(-3, Modifiers::default());
        let reopened = Pin::new(TALL, look(), Scale::from_dpi(96), Rc::new(FixedMeasure)).showing(moved.kept_view());

        assert_eq!((reopened.view(), reopened.shown_part()), (moved.view(), moved.shown_part()));
        assert_eq!(Pin::new(TALL, look(), Scale::from_dpi(96), Rc::new(FixedMeasure)).kept_view(), FRESH_VIEW);
    }

    #[test]
    fn a_pin_is_drawn_on_at_its_zoom_rounded_down_to_a_whole_one_and_never_below_actual_size() {
        let mut pin = pin();
        let whole = |pin: &Pin| pin.whole_zoom();

        assert_eq!(whole(&pin), 1);
        pin.zoom_by(4);
        assert_eq!((pin.percent(), whole(&pin)), (200, 2));
        pin.zoom_by(-1);
        assert_eq!((pin.percent(), whole(&pin)), (150, 1));
        pin.zoom_by(-7);
        assert_eq!((pin.percent(), whole(&pin)), (50, 1));
    }

    fn tall_pin() -> Pin {
        Pin::new(TALL, look(), Scale::from_dpi(96), Rc::new(FixedMeasure)).fitted(Size { width: 400, height: 500 })
    }

    #[test]
    fn a_picture_taller_than_its_place_opens_at_actual_size_cut_to_the_place_height() {
        let pin = tall_pin();

        assert_eq!(pin.window_size(), Size { width: 426, height: 558 });
        assert_eq!(pin.shown_part(), Rect { left: 0, top: 0, right: 400, bottom: 500 });
        assert_eq!(pin.chrome().scroll_bar, Some(Rect { left: 405, top: 48, right: 410, bottom: 171 }));
    }

    #[test]
    fn the_wheel_scrolls_a_tall_pin_inside_and_stops_at_both_ends() {
        let mut pin = tall_pin();

        assert!(!pin.turn_wheel(1, NO_KEYS));
        assert!(pin.turn_wheel(-2, NO_KEYS));
        assert_eq!(pin.shown_part().top, 240);
        assert!(pin.turn_wheel(-100, NO_KEYS));
        assert_eq!(pin.shown_part(), Rect { left: 0, top: 1500, right: 400, bottom: 2000 });
        assert_eq!(pin.chrome().scroll_bar.map(|bar| bar.bottom), Some(542));
        assert!(!pin.turn_wheel(-1, NO_KEYS));
        assert_eq!(pin.window_size(), Size { width: 426, height: 558 });
    }

    #[test]
    fn the_scroll_bar_widens_under_the_pointer_and_shows_an_arrow_there() {
        let mut tall = tall_pin();

        assert!(tall.hover(Some(Point { x: 402, y: 300 })));
        assert_eq!(tall.chrome().scroll_bar, Some(Rect { left: 401, top: 48, right: 410, bottom: 171 }));
        assert_eq!(tall.cursor_at(Point { x: 402, y: 300 }), Cursor::Arrow);
        assert_eq!(tall.cursor_at(Point { x: 380, y: 300 }), Cursor::Move);
        assert!(tall.hover(Some(Point { x: 200, y: 300 })));
        assert_eq!(tall.chrome().scroll_bar.map(|bar| bar.width()), Some(5));
        assert_eq!(pin().cursor_at(Point { x: 407, y: 112 }), Cursor::Move);
    }

    #[test]
    fn dragging_the_scroll_bar_scrolls_the_picture_and_stops_at_both_ends() {
        let mut pin = tall_pin();

        assert_eq!(pin.press_bar(Point { x: 406, y: 62 }), Some(BarPress::Thumb { grab: 14 }));
        assert!(pin.drag_bar(162, 14));
        assert_eq!(pin.shown_part().top, 404);
        assert_eq!(pin.chrome().scroll_bar.map(|bar| bar.top), Some(148));
        assert!(pin.drag_bar(10_000, 14));
        assert_eq!(pin.shown_part().top, 1500);
        assert!(pin.drag_bar(-100, 14));
        assert_eq!(pin.shown_part().top, 0);
        assert!(!pin.drag_bar(-200, 14));
    }

    #[test]
    fn a_click_on_the_track_turns_one_page_toward_it_and_elsewhere_is_not_the_bar() {
        let mut tall = tall_pin();

        assert_eq!(tall.press_bar(Point { x: 406, y: 412 }), Some(BarPress::Paged));
        assert_eq!(tall.shown_part().top, 500);
        assert_eq!(tall.press_bar(Point { x: 406, y: 52 }), Some(BarPress::Paged));
        assert_eq!(tall.shown_part().top, 0);
        assert_eq!(tall.press_bar(Point { x: 200, y: 100 }), None);
        assert_eq!(pin().press_bar(Point { x: 406, y: 112 }), None);
    }

    #[test]
    fn a_double_click_on_the_scroll_bar_pages_instead_of_closing_the_pin() {
        let tall = tall_pin();

        assert!(!tall.closes_on_double_click(Point { x: 406, y: 412 }));
        assert!(tall.closes_on_double_click(Point { x: 200, y: 300 }));
        assert!(pin().closes_on_double_click(Point { x: 406, y: 112 }));
    }

    #[test]
    fn a_whole_picture_shown_at_a_rounded_zoom_has_no_scroll_bar_and_the_wheel_zooms_it() {
        let mut pin = Pin::new(Size { width: 400, height: 201 }, look(), Scale::from_dpi(96), Rc::new(FixedMeasure));
        pin.zoom_by(-5);

        assert_eq!(pin.view().size(), Size { width: 132, height: 66 });
        assert_eq!(pin.shown_part(), Rect { left: 0, top: 0, right: 400, bottom: 201 });
        assert!(pin.chrome().scroll_bar.is_none());
        assert!(pin.turn_wheel(1, NO_KEYS));
        assert_eq!(pin.view().size(), Size { width: 200, height: 101 });
    }

    #[test]
    fn control_and_the_wheel_zoom_a_tall_pin_until_it_fits_and_then_the_wheel_zooms() {
        let mut pin = tall_pin();
        pin.turn_wheel(-100, NO_KEYS);

        assert!(pin.turn_wheel(-1, CONTROL));
        assert_eq!(pin.window_size(), Size { width: 386, height: 558 });
        assert!(pin.turn_wheel(-5, CONTROL));
        assert_eq!(pin.view().size(), Size { width: 100, height: 500 });
        assert_eq!(pin.shown_part(), Rect { left: 0, top: 0, right: 400, bottom: 2000 });
        assert!(pin.chrome().scroll_bar.is_none());
        assert!(pin.turn_wheel(1, NO_KEYS));
        assert_eq!(pin.view().size().width, 132);
        assert_eq!(pin.window_size().height, 558);
    }

    #[test]
    fn a_pin_that_fits_zooms_with_the_wheel_and_grows_past_its_place_as_before() {
        let mut pin = pin().fitted(PICTURE);

        assert!(pin.turn_wheel(2, NO_KEYS));
        assert_eq!(pin.window_size(), Size { width: 526, height: 308 });
        assert!(pin.chrome().scroll_bar.is_none());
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
        let mut pin = Pin::new(Size { width: 2, height: 1 }, look(), Scale::from_dpi(96), Rc::new(FixedMeasure));
        pin.zoom_by(-10);

        assert_eq!(pin.view().size(), Size { width: 1, height: 1 });
    }

    #[test]
    fn the_title_bar_shows_the_title_the_size_and_the_zoom_with_the_close_button_at_its_right() {
        let bar = pin().chrome().title_bar;
        let text_of = |label: Option<Label>| label.map(|label| (label.text, label.area.left, label.area.right));

        assert_eq!(bar.area, Rect { left: 1, top: 1, right: 425, bottom: 33 });
        assert_eq!(bar.icon, Rect { left: 13, top: 9, right: 29, bottom: 25 });
        assert_eq!(text_of(bar.title), Some(("Captura fixada".into(), 39, 137)));
        assert_eq!(text_of(bar.info), Some(("400 × 200 px · 100%".into(), 147, 280)));
        assert_eq!(bar.close_button, Rect { left: 379, top: 1, right: 425, bottom: 33 });
    }

    #[test]
    fn the_edit_button_sits_left_of_the_close_button_with_an_arrow_and_lights_up_under_the_pointer() {
        let mut pin = pin();

        assert_eq!(pin.chrome().title_bar.edit_button, Some(Rect { left: 333, top: 1, right: 379, bottom: 33 }));
        assert_eq!(pin.cursor_at(Point { x: 354, y: 18 }), Cursor::Arrow);
        assert!(pin.hover(Some(Point { x: 354, y: 15 })));
        assert!(pin.chrome().title_bar.is_edit_hovered);
        assert!(!pin.chrome().title_bar.is_close_hovered);
        assert!(pin.hover(Some(Point { x: 404, y: 15 })));
        assert!(!pin.chrome().title_bar.is_edit_hovered);
    }

    #[test]
    fn the_editing_bar_spans_the_screen_with_its_title_the_size_and_only_a_close_button() {
        let editing = PinLook {
            kind: PinKind::Scrolling,
            title: "Editando a captura com rolagem",
            ..look()
        };
        let page = Size { width: 700, height: 6403 };
        let mut bar = EditingBar::new(page, editing, Scale::from_dpi(96), Rc::new(FixedMeasure)).across(1920);
        let title_bar = bar.title_bar();
        let text_of = |label: Option<Label>| label.map(|label| label.text);

        assert_eq!(bar.area(), Rect { left: 0, top: 0, right: 1920, bottom: 32 });
        assert_eq!(title_bar.close_button, Rect { left: 1874, top: 0, right: 1920, bottom: 32 });
        assert_eq!(title_bar.edit_button, None);
        assert_eq!(title_bar.kind, PinKind::Scrolling);
        assert_eq!(text_of(title_bar.title).as_deref(), Some("Editando a captura com rolagem"));
        assert_eq!(text_of(title_bar.info).as_deref(), Some("700 × 6.403 px · 100%"));

        bar.zoom_to(300);

        assert_eq!(text_of(bar.title_bar().info).as_deref(), Some("700 × 6.403 px · 300%"));
    }

    #[test]
    fn the_editing_bar_lights_its_close_button_only_while_the_pointer_is_on_it() {
        let mut bar = EditingBar::new(PICTURE, look(), Scale::from_dpi(96), Rc::new(FixedMeasure)).across(1920);

        assert!(!bar.hover(Point { x: 900, y: 10 }));
        assert!(bar.hover(Point { x: 1900, y: 10 }));
        assert!(bar.title_bar().is_close_hovered);
        assert!(bar.is_on_close_button(Point { x: 1900, y: 10 }));
        assert!(!bar.hover(Point { x: 1890, y: 20 }));
        assert!(bar.hover(Point { x: 1900, y: 40 }));
        assert!(!bar.title_bar().is_close_hovered);
    }

    #[test]
    fn the_editing_bar_of_a_pin_shows_its_pencil_lit_left_of_the_close_button_and_lights_it_on_hover() {
        let mut bar =
            EditingBar::new(PICTURE, look(), Scale::from_dpi(96), Rc::new(FixedMeasure)).across(400).with_pencil();
        let title_bar = bar.title_bar();
        let pencil = Rect { left: 308, top: 0, right: 354, bottom: 32 };

        assert_eq!((title_bar.edit_button, title_bar.is_editing), (Some(pencil), true));
        assert!(title_bar.info.is_some_and(|info| info.area.right <= pencil.left));
        assert!(bar.is_on_edit_button(Point { x: 330, y: 10 }) && !bar.is_on_close_button(Point { x: 330, y: 10 }));
        assert!(bar.hover(Point { x: 330, y: 10 }));
        assert!(bar.title_bar().is_edit_hovered && !bar.title_bar().is_close_hovered);
        assert!(bar.hover(Point { x: 380, y: 10 }));
        assert!(!bar.title_bar().is_edit_hovered && bar.title_bar().is_close_hovered);
    }

    #[test]
    fn the_title_texts_sit_one_pixel_below_the_middle_of_the_bar() {
        let bar = pin().chrome().title_bar;
        let rows_of = |label: Option<Label>| label.map(|label| (label.area.top, label.area.bottom));

        assert_eq!(rows_of(bar.title), Some((2, 34)));
        assert_eq!(rows_of(bar.info), Some((2, 34)));
    }

    #[test]
    fn a_narrow_pin_keeps_a_title_bar_wide_enough_for_its_title_and_drops_the_size() {
        let mut pin = pin();
        pin.zoom_by(-6);
        let bar = pin.chrome().title_bar;

        assert_eq!(pin.view().size(), Size { width: 100, height: 50 });
        assert_eq!(pin.window_size().width, 246);
        assert!(bar.title.is_some());
        assert!(bar.info.is_none());
        assert!(pin.is_on_edit_button(Point { x: 160, y: 10 }));
        assert!(pin.is_on_close_button(Point { x: 206, y: 10 }));
        assert!(!pin.is_on_close_button(Point { x: 10, y: 10 }));
    }

    #[test]
    fn the_close_button_lights_up_only_under_the_pointer() {
        let mut pin = pin();

        assert!(pin.hover(Some(Point { x: 200, y: 100 })));
        assert!(!pin.chrome().title_bar.is_close_hovered);
        assert!(pin.hover(Some(Point { x: 380, y: 15 })));
        assert!(pin.chrome().title_bar.is_close_hovered);
        assert!(!pin.hover(Some(Point { x: 381, y: 16 })));
        assert!(pin.hover(None));
        assert!(!pin.chrome().title_bar.is_close_hovered);
    }

    #[test]
    fn the_pointer_is_an_arrow_over_the_close_button_and_a_move_cross_elsewhere() {
        let pin = pin();

        assert_eq!(pin.cursor_at(Point { x: 384, y: 18 }), Cursor::Arrow);
        assert_eq!(pin.cursor_at(Point { x: 200, y: 18 }), Cursor::Move);
        assert_eq!(pin.cursor_at(Point { x: 200, y: 100 }), Cursor::Move);
    }

    const WINDOW: Rect = Rect { left: 99, top: 49, right: 525, bottom: 307 };
    const TOP_LEFT: Handle = Handle { horizontal: Some(Side::Start), vertical: Some(Side::Start) };
    const BOTTOM_RIGHT: Handle = Handle { horizontal: Some(Side::End), vertical: Some(Side::End) };

    #[test]
    fn corners_show_a_diagonal_pointer_and_the_close_button_keeps_its_arrow() {
        let pin = pin();

        assert_eq!(pin.cursor_at(Point { x: 1, y: 1 }), Cursor::ResizeDiagonal);
        assert_eq!(pin.cursor_at(Point { x: 424, y: 256 }), Cursor::ResizeDiagonal);
        assert_eq!(pin.cursor_at(Point { x: 1, y: 256 }), Cursor::ResizeAntiDiagonal);
        assert_eq!(pin.cursor_at(Point { x: 424, y: 2 }), Cursor::Arrow);
        assert_eq!(pin.corner_at(Point { x: 200, y: 1 }), None);
    }

    #[test]
    fn pulling_a_corner_keeps_the_proportions_and_the_opposite_corner_in_place() {
        let mut pin = pin();
        let (growing, shrinking) = (pin.hold_corner(BOTTOM_RIGHT, WINDOW), pin.hold_corner(TOP_LEFT, WINDOW));

        assert_eq!(pin.resize(growing, Point { x: 200, y: 0 }), Rect { left: 99, top: 49, right: 725, bottom: 407 });
        assert_eq!(pin.view().size(), Size { width: 600, height: 300 });
        assert_eq!(
            pin.resize(shrinking, Point { x: 100, y: 100 }),
            Rect { left: 199, top: 99, right: 525, bottom: 307 }
        );
    }

    #[test]
    fn a_corner_pulled_past_its_opposite_stops_at_the_smallest_zoom_without_flipping() {
        let mut pin = pin();
        let held = pin.hold_corner(BOTTOM_RIGHT, WINDOW);

        assert_eq!(pin.resize(held, Point { x: -1000, y: -1000 }), Rect { left: 99, top: 49, right: 345, bottom: 157 });
        assert_eq!(pin.resize(held, Point { x: 5000, y: 0 }).width(), 1626);
    }

    #[test]
    fn a_pin_narrower_than_its_window_grows_by_the_pull_without_a_jump() {
        let mut pin = Pin::new(Size { width: 150, height: 100 }, look(), Scale::from_dpi(96), Rc::new(FixedMeasure));
        let window = Rect::sized(Point { x: 99, y: 49 }, pin.window_size());
        let held = pin.hold_corner(BOTTOM_RIGHT, window);

        assert_eq!(window.width(), 246);
        pin.resize(held, Point { x: 1, y: 0 });
        assert_eq!(pin.view().size(), Size { width: 151, height: 101 });
        pin.resize(held, Point { x: 0, y: 50 });
        assert_eq!(pin.view().size(), Size { width: 225, height: 150 });
    }

    #[test]
    fn after_a_resize_the_wheel_goes_on_from_the_size_it_has() {
        let mut pin = pin();
        let held = pin.hold_corner(BOTTOM_RIGHT, WINDOW);
        pin.resize(held, Point { x: 30, y: 0 });

        assert!(pin.chrome().title_bar.info.is_some_and(|label| label.text.ends_with("· 108%")));
        assert!(pin.zoom_by(1));
        assert_eq!(pin.view().size(), Size { width: 440, height: 220 });
        assert!(pin.zoom_by(-1));
        assert_eq!(pin.view().size(), Size { width: 400, height: 200 });
    }

    const WORK_AREA: Size = Size { width: 1920, height: 1032 };

    #[test]
    fn a_pin_that_fits_its_monitor_keeps_actual_size() {
        let pin = pin().within(WORK_AREA);

        assert_eq!(pin.window_size(), Size { width: 426, height: 258 });
    }

    #[test]
    fn a_pin_larger_than_its_monitor_opens_at_the_largest_zoom_that_fits() {
        let screen = Pin::new(Size { width: 1920, height: 1080 }, look(), Scale::from_dpi(96), Rc::new(FixedMeasure));
        let pin = screen.within(WORK_AREA);

        assert_eq!(pin.view().size(), Size { width: 1728, height: 972 });
        assert_eq!(pin.window_size(), Size { width: 1754, height: 1030 });
        assert!(pin.chrome().title_bar.info.is_some_and(|label| label.text.ends_with("· 90%")));
    }

    #[test]
    fn a_pin_that_fits_nowhere_stops_at_the_smallest_zoom() {
        let pin = pin().within(Size { width: 10, height: 10 });

        assert_eq!(pin.view().size(), Size { width: 100, height: 50 });
    }

    #[test]
    fn long_sizes_group_their_digits_by_thousands() {
        let tall = Pin::new(Size { width: 760, height: 17680 }, look(), Scale::from_dpi(96), Rc::new(FixedMeasure));

        assert!(tall.chrome().title_bar.info.is_some_and(|label| label.text == "760 × 17.680 px · 100%"));
        assert_eq!(grouped(1000, ','), "1,000");
        assert_eq!(grouped(999, ','), "999");
        assert_eq!(grouped(0, '.'), "0");
    }

    #[test]
    fn every_pin_kind_has_a_title_in_each_language() {
        assert_eq!(PORTUGUESE.pin_titles[PinKind::Scrolling.index()], "Captura com rolagem");
        assert_eq!(ENGLISH.pin_titles[PinKind::Capture.index()], "Pinned capture");
    }
}
