use std::rc::Rc;

use super::{
    chrome::{Chrome, ChromeText, Label, Loupe, MenuChrome, SizePreview, StylePreview, ToolbarItem},
    element_search::ElementSearch,
    loupe::loupe_at,
    picking::{Grab, Picking},
    ports::{ElementFinder, TextMeasure},
    tips::tip_text,
    viewport::Viewport,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    input::{Cursor, Key, Modifiers},
    layers::{Layer, Layers, is_same},
    selection::{Adjustable, Drag, Fixed, Handle, Selecting, handle_at, handle_squares, label_origin, square_around},
    shapes::{Badge, Color, FULL_OPACITY, Font, Ink, PALETTE, Shape, Sizes, Stroke, Text, Thickening, Tool},
    texts::Texts,
    toolbar::{self, Bar, Button, Docked, Floating, LastChoices, Menu, MenuSpot, Metrics, Placement},
};

type DraggedArea = fn(Drag, Point, Rect) -> Rect;
type PickedEnd = fn(&dyn Shape, usize, Point) -> Point;

const GRIP_REACH: i32 = 6;
const HANDLE_SIZE: i32 = 8;
const CLICK_SLOP: i32 = 4;
const WINDOW_OUTLINE_REACH: i32 = 2;
const LABEL_GAP: i32 = 10;
const LABEL_PADDING_X: i32 = 6;
const LABEL_PADDING_Y: i32 = 3;
const LABEL_TEXT_HEIGHT: i32 = 12;
const TIP_GAP: i32 = 6;
const HIT_SLOP: i32 = 4;
const OUTLINE_GAP: i32 = 4;
const TOOLBAR_BUTTON: i32 = 30;
const TOOLBAR_SWATCH: i32 = 20;
const TOOLBAR_OPENER: i32 = 13;
const MENU_TEXT_PADDING: i32 = 10;
const TOOLBAR_GROUP_GAP: i32 = 8;
const TOOLBAR_DISTANCE: i32 = 10;
const TOOLBAR_PADDING: i32 = 3;
const TOOLBAR_DOCK_INSET: i32 = 8;
const DEFAULT_THICKNESS: i32 = 4;
const SIZE_PRESETS: [i32; 3] = [2, 4, 8];
const MINIMUM_THICKNESS: i32 = 1;
const THICKNESS_STEP: i32 = 1;
const MAXIMUM_THICKNESS: i32 = 20;
const STROKE_GROWTH: Growth = Growth { base: 0, per_thickness: 1 };
const TEXT_GROWTH: Growth = Growth { base: 10, per_thickness: 3 };
const BADGE_GROWTH: Growth = Growth { base: 14, per_thickness: 3 };
const DRAGGED_AREAS: [DraggedArea; 2] = [Drag::selection, Drag::proportional];
const STROKE_ENDS: [fn(&dyn Shape, Point) -> Point; 2] = [|_, at| at, |stroke, at| stroke.constrained(at)];
const PICKED_ENDS: [PickedEnd; 2] = [|_, _, at| at, |shape, end, at| shape.constrained_end(end, at)];
const PICKED_NUDGES: [i32; 2] = [1, 10];
const ONE_PIXEL: Size = Size { width: 1, height: 1 };

const TOOL_KEYS: [(Key, Tool); 10] = [
    (Key::P, Tool::Stroke(Stroke::Pen)),
    (Key::L, Tool::Stroke(Stroke::Line)),
    (Key::A, Tool::Stroke(Stroke::Arrow)),
    (Key::R, Tool::Stroke(Stroke::Rectangle)),
    (Key::E, Tool::Stroke(Stroke::Ellipse)),
    (Key::M, Tool::Stroke(Stroke::Marker)),
    (Key::X, Tool::Stroke(Stroke::Pixelate)),
    (Key::S, Tool::Stroke(Stroke::Spotlight)),
    (Key::T, Tool::Text),
    (Key::N, Tool::Badge),
];

#[derive(Clone, Copy)]
struct Growth {
    base: i32,
    per_thickness: i32,
}

impl Growth {
    fn size(self, thickness: i32) -> i32 {
        self.base + thickness * self.per_thickness
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Cancel,
    Copy,
    CopyText,
    Save,
    Pin,
    Scroll,
    CopyColor,
}

impl Ending {
    pub fn shows_drawings(self) -> bool {
        !matches!(self, Ending::CopyColor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Continue,
    Finish(Ending),
}

pub struct CaptureSession {
    bounds: Rect,
    viewport: Viewport,
    scale: Scale,
    text_measure: Rc<dyn TextMeasure>,
    chrome_measure: Rc<dyn TextMeasure>,
    texts: &'static Texts,
    selection: Option<Rect>,
    selecting: Box<dyn Selecting>,
    recent_areas: Vec<Rect>,
    recalled: Option<(usize, Rect)>,
    windows: Vec<Rect>,
    elements: Option<ElementSearch>,
    element_level: usize,
    innermost: Option<Rect>,
    pointer_window: Option<Rect>,
    hovered_window: Option<Rect>,
    pointer: Option<Point>,
    shows_loupe: bool,
    shown_loupe: Option<Loupe>,
    is_veiled: bool,
    drag: Option<Drag>,
    tool: Option<Tool>,
    color: Color,
    thickness: i32,
    layers: Layers,
    picking: Picking,
    stroke: Option<Box<dyn Shape>>,
    editing: Option<Text>,
    reopened: Option<Layer>,
    hovered: Option<(Button, Rect)>,
    open_menu: Option<Menu>,
    choices: LastChoices,
    is_tip_shown: bool,
    offers_scrolling: bool,
    placement: Box<dyn Placement>,
    dirty: Vec<Rect>,
    dirty_on_window: Vec<Rect>,
}

impl CaptureSession {
    pub fn new(bounds: Rect, scale: Scale, text_measure: Rc<dyn TextMeasure>, chrome: ChromeText) -> CaptureSession {
        CaptureSession {
            bounds,
            viewport: Viewport::new(bounds.size(), bounds, scale),
            scale,
            text_measure,
            chrome_measure: chrome.measure,
            texts: chrome.texts,
            selection: None,
            selecting: Box::new(Adjustable),
            recent_areas: Vec::new(),
            recalled: None,
            windows: Vec::new(),
            elements: None,
            element_level: 0,
            innermost: None,
            pointer_window: None,
            hovered_window: None,
            pointer: None,
            shows_loupe: true,
            shown_loupe: None,
            is_veiled: false,
            drag: None,
            tool: None,
            color: PALETTE[0],
            thickness: DEFAULT_THICKNESS,
            layers: Layers::default(),
            picking: Picking::default(),
            stroke: None,
            editing: None,
            reopened: None,
            hovered: None,
            open_menu: None,
            choices: LastChoices::default(),
            is_tip_shown: false,
            offers_scrolling: true,
            placement: Box::new(Floating),
            dirty: Vec::new(),
            dirty_on_window: Vec::new(),
        }
    }

    pub fn preselect(&mut self, area: Rect) {
        self.select(self.on_screen(area));
    }

    pub fn fix_area(&mut self) {
        self.selecting = Box::new(Fixed);
        self.choose_tool(self.choices.tool());
    }

    pub fn keep_windows(&mut self, windows: impl IntoIterator<Item = Rect>) {
        let on_screen = windows.into_iter().filter_map(|window| self.on_screen(window)).collect();
        self.windows = on_screen;
    }

    pub fn find_elements_with(&mut self, finder: Rc<dyn ElementFinder>, to_screen: Point) {
        self.elements = Some(ElementSearch::new(finder, to_screen));
    }

    pub fn receive_element(&mut self) {
        let Some(search) = self.elements.as_mut() else {
            return;
        };

        search.receive();
        self.light_under_pointer();
    }

    pub fn is_looking_for_element(&self) -> bool {
        self.elements.as_ref().is_some_and(ElementSearch::is_waiting)
    }

    pub fn lit_area(&self) -> Option<Rect> {
        self.lit_window().or(self.chosen_area())
    }

    pub fn turn_off_loupe(&mut self) {
        self.shows_loupe = false;
    }

    pub fn turn_off_scrolling(&mut self) {
        self.offers_scrolling = false;
    }

    pub fn dock_toolbar(&mut self, docked: Docked) {
        self.placement = Box::new(docked);
    }

    pub fn keep_drawings(&mut self, drawings: Vec<Layer>) {
        self.layers = Layers::starting_with(drawings);
    }

    pub fn finished_drawings(&mut self) -> Vec<Layer> {
        self.finish_editing();

        self.layers.shapes().to_vec()
    }

    pub fn look_through(&mut self, viewport: Viewport) {
        self.viewport = viewport;
    }

    pub fn takes_the_wheel(&self) -> bool {
        self.picking.picked().is_some() || self.editing.is_some()
    }

    pub fn keep_recent_areas(&mut self, areas: Vec<Rect>) {
        self.recent_areas = areas;
    }

    pub fn keep_choices(&mut self, choices: LastChoices) {
        self.choices = choices;
    }

    pub fn choices(&self) -> LastChoices {
        self.choices
    }

    pub fn select_newest_area(&mut self) {
        let found = self.first_recalled(0..self.recent_areas.len());
        self.show_recalled(found);
    }

    pub fn press(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        self.pointer = Some(at);
        self.hide_tip();
        self.finish_editing();

        if let Some(button) = self.button_at(at) {
            return self.push(button);
        }

        if self.is_on_open_menu(at) {
            return Reaction::Continue;
        }

        if self.open_menu.is_some() {
            self.set_menu(None);
            return Reaction::Continue;
        }

        if self.is_on_toolbar(at) {
            return Reaction::Continue;
        }

        let pixel = self.on_picture(at);

        match (self.tool, self.chosen_area()) {
            (Some(tool), Some(area)) => self.press_with_tool(tool, area, pixel, modifiers),
            (None, Some(_)) => self.press_without_tool(pixel, modifiers),
            _ => self.begin_drag(pixel),
        }

        Reaction::Continue
    }

    pub fn double_press(&mut self, at: Point, modifiers: Modifiers) -> Reaction {
        let reaction = self.press(at, modifiers);
        let layer = self.shape_at(self.on_picture(at), modifiers).filter(|_| self.button_at(at).is_none());

        if let Some((layer, text)) = layer.and_then(|layer| layer.editable_text().map(|text| (layer, text))) {
            self.reopen(layer, text);
        }

        reaction
    }

    pub fn move_to(&mut self, at: Point, modifiers: Modifiers) {
        self.pointer = Some(at);
        self.hover(at, modifiers);
        let pixel = self.on_picture(at);
        let dragged_area = DRAGGED_AREAS[usize::from(modifiers.is_shift)];

        if let Some(drag) = self.drag {
            self.select(Some(dragged_area(drag, pixel, self.bounds)));
            return;
        }

        self.drag_picked(pixel, dragged_area, PICKED_ENDS[usize::from(modifiers.is_shift)]);
        let stroke_end = STROKE_ENDS[usize::from(modifiers.is_shift)];

        let changed = self.stroke.as_mut().map(|stroke| {
            let end = stroke_end(stroke.as_ref(), pixel);
            stroke.extend(end)
        });

        self.dirty.extend(changed);
    }

    pub fn release(&mut self) {
        if let Some(drag) = self.drag.take() {
            self.settle_selection(drag);
            return;
        }

        if let Some((original, moved)) = self.picking.drop() {
            self.layers.replace(&original, moved);
            self.refresh_toolbar();
            return;
        }

        let Some(stroke) = self.stroke.take() else {
            return;
        };

        self.keep(stroke);
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) -> Reaction {
        if self.editing.is_some() && !modifiers.is_control {
            return self.key_while_editing(key);
        }

        if let Some(step) = key.arrow_step() {
            self.step(step, modifiers);
            return Reaction::Continue;
        }

        match (key, modifiers.is_control, modifiers.is_shift) {
            (Key::Escape, _, _) if self.open_menu.is_some() => self.set_menu(None),
            (Key::Escape, _, _) if self.picking.picked().is_some() => self.clear_picking(),
            (Key::Escape, _, _) if self.tool.is_some() => self.put_tool_down(),
            (Key::Escape, _, _) => Reaction::Finish(Ending::Cancel),
            (Key::Delete, _, _) => self.delete_picked(),
            (Key::Enter, _, _) => self.push(self.ending_face()),
            (Key::C, true, false) => self.push(Button::Copy),
            (Key::C, true, true) => self.push(Button::CopyText),
            (Key::S, true, _) => self.push(Button::Save),
            (Key::Z, true, false) => self.walk_history(Layers::undo),
            (Key::Z, true, true) | (Key::Y, true, _) => self.walk_history(Layers::redo),
            (Key::U, false, false) => self.recall_older_area(),
            (Key::U, false, true) => self.recall_newer_area(),
            (Key::C, false, false) if self.loupe().is_some() => Reaction::Finish(Ending::CopyColor),
            (Key::F, false, false) => self.push(Button::Pin),
            (_, false, false) => self.choose_tool_by_key(key),
            _ => Reaction::Continue,
        }
    }

    pub fn step_back(&mut self) -> Reaction {
        if self.drag.is_some() || self.stroke.is_some() {
            return Reaction::Continue;
        }

        if self.chosen_area().is_none() {
            return Reaction::Finish(Ending::Cancel);
        }

        self.finish_editing();
        self.clear_picking();
        self.put_tool_down();
        self.select(None);

        Reaction::Continue
    }

    pub fn type_unit(&mut self, unit: u16) {
        self.edit_text(|text| text.type_unit(unit));
    }

    pub fn wheel(&mut self, steps: i32) {
        if self.picking.picked().is_some() {
            self.thicken_picked(steps);
            return;
        }

        if self.editing.is_none() {
            self.climb(steps);
            return;
        }

        self.thickness = (self.thickness + steps * THICKNESS_STEP).clamp(MINIMUM_THICKNESS, MAXIMUM_THICKNESS);
        self.refresh_toolbar();

        let sizes = self.thickening(steps).text;
        self.edit_text(|text| {
            text.set_font(Font {
                height: sizes.stepped(text.font().height, steps),
                ..text.font()
            })
        });
    }

    pub fn show_tip(&mut self) {
        self.is_tip_shown = self.hovered.is_some();
        self.refresh_tip();
    }

    pub fn take_dirty(&mut self) -> Vec<Rect> {
        self.refresh_loupe();
        self.refresh_veil();
        let on_window = std::mem::take(&mut self.dirty_on_window);
        let on_picture = std::mem::take(&mut self.dirty);

        on_picture.into_iter().map(|area| self.shown(area)).chain(on_window).collect()
    }

    pub fn loupe(&self) -> Option<Loupe> {
        let is_sizing = self.drag.map_or(self.chosen_area().is_none(), Drag::is_sizing);
        let at = self.pointer.filter(|_| self.shows_loupe && is_sizing)?;

        Some(loupe_at(at, self.scale, self.stage(), self.chrome_measure.as_ref()).showing(self.on_picture(at)))
    }

    pub fn exported_area(&self, ending: Ending) -> Option<Rect> {
        match ending {
            Ending::CopyColor => self.loupe().map(|loupe| Rect::sized(loupe.pixel, ONE_PIXEL)),
            Ending::Cancel => Some(self.bounds),
            Ending::Copy | Ending::CopyText | Ending::Save | Ending::Pin | Ending::Scroll => self.selection,
        }
    }

    pub fn cursor_at(&self, at: Point, modifiers: Modifiers) -> Cursor {
        if let Some(drag) = self.drag {
            return drag.cursor();
        }

        if let Some(cursor) = self.picking.cursor() {
            return cursor;
        }

        if self.stroke.is_some() {
            return Cursor::Crosshair;
        }

        if self.button_at(at).is_some() {
            return Cursor::Arrow;
        }

        let pixel = self.on_picture(at);

        if let Some(grab) = self.grab_at(pixel, modifiers) {
            return grab.cursor();
        }

        if self.shape_at(pixel, modifiers).is_some() {
            return Cursor::Move;
        }

        let handle = self.chosen_area().and_then(|area| self.handle_under(area, pixel));

        match (self.tool, handle) {
            (None, None) => Cursor::Crosshair,
            (None, Some(handle)) => handle.cursor(),
            (Some(_), None) => Cursor::Arrow,
            (Some(Tool::Text), Some(Handle::BODY)) => Cursor::TextBeam,
            (Some(_), Some(Handle::BODY)) => Cursor::Crosshair,
            (Some(_), Some(handle)) => handle.cursor(),
        }
    }

    pub fn selection(&self) -> Option<Rect> {
        self.chosen_area()
    }

    pub fn veiled(&self, area: Rect) -> Vec<Rect> {
        let lit: Vec<Rect> = self.shapes().filter_map(|shape| shape.spotlit()).collect();

        if lit.is_empty() {
            return Vec::new();
        }

        area.without(&lit)
    }

    pub fn shapes(&self) -> impl Iterator<Item = &(dyn Shape + 'static)> {
        let shown = self.layers.shapes().iter().filter(|layer| !is_same(Some(layer), self.reopened.as_ref()));
        let kept = shown.map(|layer| self.picking.shown(layer));
        let editing = self.editing.iter().map(|text| text as &(dyn Shape + 'static));

        kept.chain(self.stroke.as_deref()).chain(editing)
    }

    pub fn chrome(&self) -> Option<Chrome> {
        if let Some(window) = self.lit_window() {
            return Some(self.window_chrome(window));
        }

        let area = self.chosen_area()?;

        Some(Chrome {
            outlined: Some(self.shown(area)),
            grips: self.selecting.handles(area).map(|area| self.shown(area)),
            label: self.selecting.handles(area).map(|area| self.label(area)),
            toolbar_panel: self.toolbar_panel(area),
            toolbar: self.toolbar_items(area),
            size_preview: self.size_preview(),
            style: self.style_preview(),
            menu: self.menu_chrome(area),
            tip: self.tip(area),
            picked_outline: self.picked_frame().map(|frame| self.shown(frame)),
            picked_handles: self.picked_handles(),
            hovered_outline: self.picking.hovered_bounds().map(|bounds| self.shown(self.outline(bounds))),
            editing_box: self.editing.as_ref().map(|text| self.shown(text.editing_box())),
            window_outline: self.hovered_window.map(|window| self.shown(window)),
        })
    }

    fn window_chrome(&self, window: Rect) -> Chrome {
        Chrome {
            outlined: None,
            grips: None,
            label: Some(self.label(window)),
            toolbar_panel: None,
            toolbar: Vec::new(),
            size_preview: self.size_preview(),
            style: self.style_preview(),
            menu: None,
            tip: None,
            picked_outline: None,
            picked_handles: Vec::new(),
            hovered_outline: None,
            editing_box: None,
            window_outline: Some(self.shown(window)),
        }
    }

    fn press_with_tool(&mut self, tool: Tool, area: Rect, at: Point, modifiers: Modifiers) {
        if self.grabs_shape(at, modifiers) {
            return;
        }

        let Some(handle) = self.handle_under(area, at) else {
            return;
        };

        if handle != Handle::BODY {
            self.begin_drag(at);
            return;
        }

        self.clear_picking();

        match tool {
            Tool::Text => self.start_text(at),
            Tool::Stroke(stroke) => self.start_stroke(stroke, at),
            Tool::Badge => self.start_badge(at),
        }
    }

    fn press_without_tool(&mut self, at: Point, modifiers: Modifiers) {
        if self.grabs_shape(at, modifiers) {
            return;
        }

        self.clear_picking();
        self.begin_drag(at);
    }

    fn grabs_shape(&mut self, at: Point, modifiers: Modifiers) -> bool {
        if let Some(grab) = self.grab_at(at, modifiers) {
            self.picking.grab(grab);
            return true;
        }

        let Some(layer) = self.shape_at(at, modifiers) else {
            return false;
        };

        let start = self.outline(layer.bounds());
        let changed = self.picking.pick(layer);
        self.extend_outlines(changed);
        self.refresh_toolbar();
        self.picking.grab(Grab::Frame(Drag::Move { grab: at, start }));

        true
    }

    fn drag_picked(&mut self, at: Point, dragged_area: DraggedArea, picked_end: PickedEnd) {
        let (bounds, gap, text_measure) = (self.bounds, self.picture_px(OUTLINE_GAP), Rc::clone(&self.text_measure));

        let fit = |layer: &Layer, grab: Grab| match grab {
            Grab::Frame(drag) => refit(layer, dragged_area(drag, at, bounds).deflated(gap), text_measure.as_ref()),
            Grab::End(end) => {
                let to = picked_end(layer.as_ref(), end, at).clamped(bounds);

                layer.with_end(end, to).map_or_else(|| Rc::clone(layer), Rc::from)
            }
        };

        let dragged = self.picking.drag_to(fit);
        self.extend_outlines(dragged);
    }

    fn picked_frame(&self) -> Option<Rect> {
        let layer = self.picking.current().filter(|layer| layer.ends().is_none())?;

        Some(self.outline(layer.bounds()))
    }

    fn picked_ends(&self) -> Option<[Point; 2]> {
        self.picking.current()?.ends()
    }

    fn picked_handles(&self) -> Vec<Rect> {
        let size = self.scale.px(HANDLE_SIZE);
        let shown_end = |end| square_around(self.viewport.point_on_window(end), size);
        let ends = self.picked_ends().map(|ends| ends.map(shown_end).to_vec());

        ends.or_else(|| self.picked_frame().map(|frame| handle_squares(self.shown(frame), size))).unwrap_or_default()
    }

    fn picked_grab(&self, at: Point) -> Option<Grab> {
        let reach = self.picture_px(GRIP_REACH);

        if let Some(ends) = self.picked_ends() {
            return ends.iter().position(|end| at.is_near_segment(*end, *end, reach)).map(Grab::End);
        }

        let frame = self.picked_frame()?;
        let handle = handle_at(frame, at, reach).filter(|handle| *handle != Handle::BODY)?;

        Some(Grab::Frame(Drag::Resize { handle, start: frame }))
    }

    fn clear_picking(&mut self) -> Reaction {
        let changed = self.picking.clear();
        self.extend_outlines(changed);
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn delete_picked(&mut self) -> Reaction {
        let Some(layer) = self.picking.picked().cloned() else {
            return Reaction::Continue;
        };

        self.clear_picking();
        let renumbered = self.layers.remove(&layer);
        self.dirty.extend(renumbered);
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn shape_at(&self, at: Point, modifiers: Modifiers) -> Option<Layer> {
        self.layer_at(at).filter(|_| modifiers.reaches_shapes())
    }

    fn grab_at(&self, at: Point, modifiers: Modifiers) -> Option<Grab> {
        self.picked_grab(at).filter(|_| modifiers.reaches_shapes())
    }

    fn layer_at(&self, at: Point) -> Option<Layer> {
        let area = self.chosen_area()?;
        let is_inside = self.handle_under(area, at) == Some(Handle::BODY);

        is_inside.then(|| self.layers.at(at, self.picture_px(HIT_SLOP))).flatten()
    }

    fn extend_outlines(&mut self, bounds: Vec<Rect>) {
        let handle_reach = self.picture_px(HANDLE_SIZE);
        let outlines: Vec<Rect> =
            bounds.into_iter().map(|bounds| self.outline(bounds).inflated(handle_reach)).collect();
        self.dirty.extend(outlines);
    }

    fn outline(&self, bounds: Rect) -> Rect {
        bounds.inflated(self.picture_px(OUTLINE_GAP))
    }

    fn handle_under(&self, area: Rect, at: Point) -> Option<Handle> {
        self.selecting.handle_at(area, at, self.picture_px(GRIP_REACH))
    }

    fn begin_drag(&mut self, at: Point) {
        let drag = self.selecting.drag_from(self.chosen_area(), at, self.picture_px(GRIP_REACH));
        self.drag = drag;

        if matches!(drag, Some(Drag::Draw { .. })) {
            self.select(Some(Rect::spanning(at, at)));
        }
    }

    fn start_stroke(&mut self, stroke: Stroke, at: Point) {
        self.begin_shape(stroke.start(at, self.ink()));
    }

    fn start_badge(&mut self, at: Point) {
        let diameter = self.scale.px(BADGE_GROWTH.size(self.thickness));
        self.begin_shape(Box::new(Badge::new(at, self.layers.next_number(), self.color, diameter)));
    }

    fn begin_shape(&mut self, shape: Box<dyn Shape>) {
        self.dirty.push(shape.bounds());
        self.stroke = Some(shape);
    }

    fn start_text(&mut self, at: Point) {
        let mut text = Text::new(at, self.font());
        text.set_extent(measured(self.text_measure.as_ref(), &text));
        self.dirty.push(text.editing_box());
        self.editing = Some(text);
    }

    fn edit_text(&mut self, change: impl FnOnce(&mut Text)) {
        let Some(text) = self.editing.as_mut() else {
            return;
        };

        let before = text.editing_box();
        change(text);
        text.set_extent(measured(self.text_measure.as_ref(), text));
        self.dirty.push(before.union(text.editing_box()));
    }

    fn finish_editing(&mut self) {
        let Some(text) = self.editing.take() else {
            return;
        };

        self.dirty.push(text.editing_box());

        let Some(original) = self.reopened.take() else {
            self.keep(Box::new(text));
            return;
        };

        self.put_back(&original, text);
    }

    fn reopen(&mut self, layer: Layer, text: Text) {
        self.clear_picking();
        self.dirty.extend([layer.bounds(), text.editing_box()]);
        self.editing = Some(text);
        self.reopened = Some(layer);
    }

    fn put_back(&mut self, original: &Layer, text: Text) {
        self.dirty.push(original.bounds());
        self.refresh_toolbar();

        if !text.is_visible() {
            self.layers.remove(original);
            return;
        }

        let is_unchanged = original.editable_text().is_some_and(|before| is_same_text(&before, &text));

        if is_unchanged {
            return;
        }

        self.layers.replace(original, Rc::new(text));
    }

    fn key_while_editing(&mut self, key: Key) -> Reaction {
        if key == Key::Escape {
            self.finish_editing();
        }

        Reaction::Continue
    }

    fn keep(&mut self, shape: Box<dyn Shape>) {
        self.dirty.push(shape.bounds());

        if shape.is_visible() {
            self.layers.add(Rc::from(shape));
            self.refresh_toolbar();
        }
    }

    fn finish(&mut self, ending: Ending) -> Reaction {
        self.finish_editing();

        match self.chosen_area() {
            Some(_) => Reaction::Finish(ending),
            None => Reaction::Continue,
        }
    }

    fn push(&mut self, button: Button) -> Reaction {
        if !self.is_enabled(button) {
            return Reaction::Continue;
        }

        let was_open = self.open_menu;
        self.set_menu(was_open.filter(|menu| menu.stays_open_after(button)));

        match button {
            Button::Tool(tool) => self.choose_tool(tool),
            Button::Color(index) => self.choose_color(index),
            Button::Size(index) => self.choose_size(index),
            Button::Open(menu) => self.set_menu(Some(menu).filter(|menu| was_open != Some(*menu))),
            Button::Undo => self.walk_history(Layers::undo),
            Button::Redo => self.walk_history(Layers::redo),
            Button::Copy => self.end_with(button, Ending::Copy),
            Button::CopyText => self.end_with(button, Ending::CopyText),
            Button::Save => self.end_with(button, Ending::Save),
            Button::Pin => self.end_with(button, Ending::Pin),
            Button::Scroll => self.finish(Ending::Scroll),
            Button::Close => Reaction::Finish(Ending::Cancel),
        }
    }

    fn end_with(&mut self, button: Button, ending: Ending) -> Reaction {
        self.choices = self.choices.showing(button);

        self.finish(ending)
    }

    fn ending_face(&self) -> Button {
        self.choices.face(Menu::Endings).unwrap_or(Button::Copy)
    }

    fn set_menu(&mut self, menu: Option<Menu>) -> Reaction {
        if menu == self.open_menu {
            return Reaction::Continue;
        }

        self.set_hover(None);
        self.refresh_toolbar();
        self.open_menu = menu;
        self.refresh_toolbar();
        self.set_hover(self.pointer.and_then(|at| self.control_at(at)));

        Reaction::Continue
    }

    fn choose_tool(&mut self, tool: Tool) -> Reaction {
        self.clear_picking();
        self.tool = (self.tool != Some(tool)).then_some(tool);
        self.choices = self.choices.showing(Button::Tool(tool));
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn choose_tool_by_key(&mut self, key: Key) -> Reaction {
        let Some((_, tool)) = TOOL_KEYS.into_iter().find(|(letter, _)| *letter == key) else {
            return Reaction::Continue;
        };

        self.choose_tool(tool)
    }

    fn put_tool_down(&mut self) -> Reaction {
        self.tool = None;
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn choose_size(&mut self, index: usize) -> Reaction {
        self.thickness = SIZE_PRESETS.get(index).copied().unwrap_or(self.thickness);
        self.resize_picked();
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn resize_picked(&mut self) {
        let steps_past_any_size_on_screen = self.bounds.width().max(self.bounds.height());
        let thinnest = self.thickening(-steps_past_any_size_on_screen);
        let chosen = self.thickening(self.thickness - MINIMUM_THICKNESS);
        let text_measure = Rc::clone(&self.text_measure);
        let measure = |text: &str, height: i32| text_measure.measure(text, height);
        self.change_picked(|layer| Rc::from(layer.thickened(thinnest, &measure).thickened(chosen, &measure)));
    }

    fn choose_color(&mut self, index: usize) -> Reaction {
        self.color = PALETTE.get(index).copied().unwrap_or(self.color);
        self.recolor_picked();
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn recolor_picked(&mut self) {
        let color = self.color;
        self.change_picked(|layer| Rc::from(layer.recolored(color)));
    }

    fn thicken_picked(&mut self, steps: i32) {
        let (by, text_measure) = (self.thickening(steps), Rc::clone(&self.text_measure));
        let measure = |text: &str, height: i32| text_measure.measure(text, height);
        self.change_picked(|layer| Rc::from(layer.thickened(by, &measure)));
    }

    fn nudge_picked(&mut self, by: Point) {
        let (bounds, text_measure) = (self.bounds, Rc::clone(&self.text_measure));
        self.change_picked(|layer| refit(layer, layer.bounds().nudged(by, bounds), text_measure.as_ref()));
    }

    fn change_picked(&mut self, change: impl FnOnce(&Layer) -> Layer) {
        let Some(layer) = self.picking.picked().cloned().filter(|_| !self.picking.is_editing()) else {
            return;
        };

        let changed = change(&layer);
        self.layers.replace(&layer, Rc::clone(&changed));
        let bounds = self.picking.pick(changed);
        self.extend_outlines(bounds);
    }

    fn walk_history(&mut self, step: fn(&mut Layers) -> Vec<Rect>) -> Reaction {
        self.finish_editing();
        self.clear_picking();
        let changed = step(&mut self.layers);
        self.dirty.extend(changed);
        self.refresh_toolbar();

        Reaction::Continue
    }

    fn step(&mut self, by: Point, modifiers: Modifiers) {
        if self.picking.picked().is_some() {
            let distance = PICKED_NUDGES[usize::from(modifiers.is_shift)];
            self.nudge_picked(Point { x: by.x * distance, y: by.y * distance });
            return;
        }

        let Some(area) = self.chosen_area() else {
            return;
        };

        let stepped = if modifiers.is_shift { area.grown(by, self.bounds) } else { area.nudged(by, self.bounds) };
        self.select(Some(stepped));
    }

    fn recall_older_area(&mut self) -> Reaction {
        let start = self.recalled_position().map_or(0, |position| position + 1);
        let found = self.first_recalled(start..self.recent_areas.len());
        self.show_recalled(found);

        Reaction::Continue
    }

    fn recall_newer_area(&mut self) -> Reaction {
        let end = self.recalled_position().unwrap_or_default();
        let found = self.first_recalled((0..end).rev());
        self.show_recalled(found);

        Reaction::Continue
    }

    fn first_recalled(&self, mut positions: impl Iterator<Item = usize>) -> Option<(usize, Rect)> {
        positions.find_map(|position| {
            let area = self.recent_areas.get(position).and_then(|area| self.on_screen(*area));
            area.map(|area| (position, area))
        })
    }

    fn show_recalled(&mut self, found: Option<(usize, Rect)>) {
        let Some((_, area)) = found else {
            return;
        };

        self.select(Some(area));
        self.recalled = found;
        self.refresh_surroundings();
    }

    fn recalled_position(&self) -> Option<usize> {
        let (position, area) = self.recalled?;

        (self.selection == Some(area)).then_some(position)
    }

    fn recalled_mark(&self, area: Rect) -> String {
        let shown = self.recalled_position().filter(|_| self.selection == Some(area));

        shown.map(|position| format!(" · {}/{}", position + 1, self.recent_areas.len())).unwrap_or_default()
    }

    fn on_screen(&self, area: Rect) -> Option<Rect> {
        area.intersection(self.bounds).filter(|area| !area.is_empty())
    }

    fn select(&mut self, selection: Option<Rect>) {
        let (window, before) = (self.hovered_window, self.chosen_area());
        self.show_window(None);
        self.set_hover(None);
        self.refresh_surroundings();
        self.open_menu = None;
        self.selection = self.selecting.kept(self.selection, selection);
        self.refresh_surroundings();
        self.refresh_change(before, self.chosen_area());
        self.show_window(window.filter(|_| self.is_pending_click()));
    }

    fn hover(&mut self, at: Point, modifiers: Modifiers) {
        let is_pointer_free =
            self.drag.is_none() && self.stroke.is_none() && self.editing.is_none() && !self.picking.is_editing();
        let hovered = self.control_at(at).filter(|_| is_pointer_free);
        let layer = self.shape_at(self.on_picture(at), modifiers).filter(|_| is_pointer_free && hovered.is_none());
        let changed = self.picking.hover(layer);
        self.extend_outlines(changed);
        self.hover_window(at, modifiers);

        if hovered == self.hovered {
            return;
        }

        self.set_hover(hovered);
    }

    fn set_hover(&mut self, hovered: Option<(Button, Rect)>) {
        self.hide_tip();
        self.dirty_on_window.extend(self.hovered.map(|(_, area)| self.piece_around(area)));
        self.hovered = hovered;
        self.dirty_on_window.extend(self.hovered.map(|(_, area)| self.piece_around(area)));
    }

    fn piece_around(&self, area: Rect) -> Rect {
        let layout = self.chosen_area().map(|selection| self.toolbar_layout(selection)).unwrap_or_default();

        toolbar::piece_around(&layout, area)
    }

    fn hide_tip(&mut self) {
        self.refresh_tip();
        self.is_tip_shown = false;
    }

    fn refresh_tip(&mut self) {
        let tip = self.chosen_area().and_then(|area| self.tip(area));
        self.dirty_on_window.extend(tip.map(|tip| tip.area));
    }

    fn settle_selection(&mut self, drag: Drag) {
        let Some(window) = self.clicked_window(drag) else {
            self.forget_empty_selection();
            return;
        };

        self.select(Some(window));
    }

    fn clicked_window(&self, drag: Drag) -> Option<Rect> {
        let Drag::Draw { anchor } = drag else {
            return None;
        };

        self.window_at(anchor).filter(|_| self.is_a_click())
    }

    fn is_a_click(&self) -> bool {
        let slop = self.picture_px(CLICK_SLOP);

        self.selection.is_none_or(|area| area.width() <= slop && area.height() <= slop)
    }

    fn is_pending_click(&self) -> bool {
        matches!(self.drag, Some(Drag::Draw { .. })) && self.is_a_click()
    }

    fn lit_window(&self) -> Option<Rect> {
        self.hovered_window.filter(|_| self.is_a_click())
    }

    fn window_at(&self, at: Point) -> Option<Rect> {
        self.window_under(at).map(|window| self.element_or(window, at))
    }

    fn window_under(&self, at: Point) -> Option<Rect> {
        self.windows.iter().copied().find(|window| window.contains(at))
    }

    fn element_or(&self, window: Rect, at: Point) -> Rect {
        let levels = self.levels_at(window, at);

        levels[self.element_level.min(levels.len() - 1)]
    }

    fn levels_at(&self, window: Rect, at: Point) -> Vec<Rect> {
        let mut levels = self.elements.as_ref().map(|search| search.elements_at(at, window)).unwrap_or_default();
        levels.push(window);

        levels
    }

    fn climb(&mut self, steps: i32) {
        let Some((window, at)) = self.pointer_window.zip(self.pointer_on_picture()) else {
            return;
        };

        let outermost = self.levels_at(window, at).len() - 1;
        self.element_level = self.element_level.saturating_add_signed(steps as isize).min(outermost);
        self.show_window(Some(self.element_or(window, at)));
    }

    fn light_under_pointer(&mut self) {
        let under = self.pointer_window.zip(self.pointer_on_picture());
        let innermost = under.map(|(window, at)| self.levels_at(window, at)[0]);

        if innermost != self.innermost {
            self.innermost = innermost;
            self.element_level = 0;
        }

        self.show_window(under.map(|(window, at)| self.element_or(window, at)));
    }

    fn look_for_element(&mut self, at: Point, window: Option<Rect>) {
        let (Some(search), Some(window)) = (self.elements.as_mut(), window) else {
            return;
        };

        search.look_for(at, window);
    }

    fn hover_window(&mut self, at: Point, modifiers: Modifiers) {
        let is_free = self.drag.is_none() && self.stroke.is_none() && !self.picking.is_editing();
        let selects_window = self.is_pending_click() || (is_free && self.press_selects_window(at, modifiers));
        let pixel = self.on_picture(at);
        let window = selects_window.then(|| self.window_under(pixel)).flatten();
        self.pointer_window = window;
        self.look_for_element(pixel, window);
        self.light_under_pointer();
    }

    fn press_selects_window(&self, at: Point, modifiers: Modifiers) -> bool {
        let Some(area) = self.chosen_area().filter(|_| !self.is_a_click()) else {
            return true;
        };

        let pixel = self.on_picture(at);
        let is_outside = self.handle_under(area, pixel).is_none() && !self.is_on_toolbar(at);

        self.tool.is_none() && is_outside && self.shape_at(pixel, modifiers).is_none()
    }

    fn is_on_open_menu(&self, at: Point) -> bool {
        let panel = self.chosen_area().and_then(|area| self.menu_panel(area));

        panel.is_some_and(|panel| panel.contains(at))
    }

    fn is_on_toolbar(&self, at: Point) -> bool {
        let Some(area) = self.chosen_area() else {
            return false;
        };

        let panels = [self.toolbar_panel(area), self.menu_panel(area)];

        panels.into_iter().flatten().any(|panel| panel.contains(at))
    }

    fn show_window(&mut self, window: Option<Rect>) {
        if window == self.hovered_window {
            return;
        }

        let windows: Vec<Rect> = [self.hovered_window, window].into_iter().flatten().collect();
        let changed: Vec<Rect> = windows.iter().flat_map(|area| self.marked(*area)).collect();
        let labels: Vec<Rect> =
            windows.iter().filter(|_| self.is_a_click()).map(|area| self.label(*area).area).collect();
        self.dirty.extend(changed);
        self.dirty_on_window.extend(labels);
        self.hovered_window = window;
    }

    fn marked(&self, window: Rect) -> Vec<Rect> {
        if self.is_a_click() {
            return vec![window.inflated(self.picture_px(HANDLE_SIZE))];
        }

        let reach = self.picture_px(WINDOW_OUTLINE_REACH);

        window.inflated(reach).around_hole(window.inflated(-reach))
    }

    fn refresh_loupe(&mut self) {
        let loupe = self.loupe();

        if loupe == self.shown_loupe {
            return;
        }

        let panels = [&self.shown_loupe, &loupe].map(|shown| shown.as_ref().map(|loupe| loupe.panel));
        self.dirty_on_window.extend(panels.into_iter().flatten());
        self.shown_loupe = loupe;
    }

    fn refresh_veil(&mut self) {
        let is_veiled = self.shapes().any(|shape| shape.spotlit().is_some());

        if is_veiled == self.is_veiled {
            return;
        }

        self.is_veiled = is_veiled;
        let selection = self.chosen_area();
        self.dirty.extend(selection);
    }

    fn forget_empty_selection(&mut self) {
        if self.chosen_area().is_none() {
            self.select(None);
        }
    }

    fn refresh_surroundings(&mut self) {
        let Some(area) = self.chosen_area() else {
            return;
        };

        let around = [Some(self.label(area).area), self.toolbar_panel(area), self.menu_panel(area)];
        self.dirty_on_window.extend(around.into_iter().flatten());
    }

    fn refresh_change(&mut self, before: Option<Rect>, after: Option<Rect>) {
        let reach = self.picture_px(HANDLE_SIZE);

        let changed = match (before, after) {
            (Some(before), Some(after)) => changed_band(before, after, reach),
            (Some(area), None) | (None, Some(area)) => vec![area.inflated(reach)],
            (None, None) => Vec::new(),
        };

        self.dirty.extend(changed);
    }

    fn refresh_toolbar(&mut self) {
        let Some(area) = self.chosen_area() else {
            return;
        };

        let panels = [self.toolbar_panel(area), self.menu_panel(area)];
        self.dirty_on_window.extend(panels.into_iter().flatten());
    }

    fn chosen_area(&self) -> Option<Rect> {
        self.selection.filter(|area| !area.is_empty())
    }

    fn button_at(&self, at: Point) -> Option<Button> {
        self.control_at(at).map(|(button, _)| button)
    }

    fn control_at(&self, at: Point) -> Option<(Button, Rect)> {
        let area = self.chosen_area()?;

        toolbar::control_at(&self.menu_layout(area), at).or_else(|| toolbar::control_at(&self.toolbar_layout(area), at))
    }

    fn toolbar_layout(&self, area: Rect) -> Vec<(Button, Rect)> {
        self.placement.layout(self.in_view(area), self.stage(), &self.metrics(), self.choices)
    }

    fn menu_layout(&self, area: Rect) -> Vec<(Button, Rect)> {
        let Some(menu) = self.open_menu else {
            return Vec::new();
        };

        let Some(spot) = self.menu_spot(menu, area) else {
            return Vec::new();
        };

        toolbar::menu_layout(menu, &spot, &self.metrics(), self.menu_width(menu))
    }

    fn menu_spot(&self, menu: Menu, area: Rect) -> Option<MenuSpot> {
        let layout = self.toolbar_layout(area);
        let opener = toolbar::area_of(&layout, Button::Open(menu))?;
        let face = self.choices.face(menu).and_then(|face| toolbar::area_of(&layout, face));

        Some(MenuSpot {
            anchor: face.map_or(opener, |face| face.union(opener)),
            toolbar: toolbar::panel(&layout, self.metrics().padding)?,
            selection: self.in_view(area),
            bounds: self.stage(),
        })
    }

    fn menu_width(&self, menu: Menu) -> i32 {
        let text_height = self.scale.px(LABEL_TEXT_HEIGHT);
        let width_of = |option| self.chrome_measure.measure(tip_text(option, self.texts), text_height).width;
        let widest = menu.options().map(width_of).max().unwrap_or_default();

        widest + self.scale.px(TOOLBAR_BUTTON) + self.scale.px(MENU_TEXT_PADDING)
    }

    fn menu_panel(&self, area: Rect) -> Option<Rect> {
        toolbar::panel(&self.menu_layout(area), self.metrics().padding)
    }

    fn menu_chrome(&self, area: Rect) -> Option<MenuChrome> {
        let menu = self.open_menu?;
        let layout = self.menu_layout(area);
        let labels = menu.has_labels().then(|| layout.iter().map(|(button, _)| tip_text(*button, self.texts).into()));

        Some(MenuChrome {
            panel: toolbar::panel(&layout, self.metrics().padding)?,
            items: layout.iter().map(|(button, place)| self.menu_item(*button, *place)).collect(),
            labels: labels.into_iter().flatten().collect(),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        })
    }

    fn menu_item(&self, button: Button, area: Rect) -> ToolbarItem {
        ToolbarItem { is_primary: false, ..self.toolbar_item(button, area) }
    }

    fn tip(&self, area: Rect) -> Option<Label> {
        let (button, place) = self.hovered.filter(|_| self.is_tip_shown)?;
        let panel = self.panel_around(area, place)?;
        let text = tip_text(button, self.texts).to_string();
        let size = self.label_size(&text);
        let origin = toolbar::tip_origin(place, panel, size, self.scale.px(TIP_GAP), self.stage());

        Some(Label {
            text,
            area: Rect::sized(origin, size),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        })
    }

    fn panel_around(&self, area: Rect, place: Rect) -> Option<Rect> {
        let is_on_toolbar = |panel: &Rect| self.open_menu.is_none() && panel.contains(place.origin());
        let toolbar = self.toolbar_panel(area).filter(is_on_toolbar);
        let menu = self.open_menu.filter(|menu| !menu.has_labels()).and_then(|_| self.menu_panel(area));

        toolbar.or(menu)
    }

    fn toolbar_panel(&self, area: Rect) -> Option<Rect> {
        self.placement.panel(&self.toolbar_layout(area), &self.metrics())
    }

    fn toolbar_items(&self, area: Rect) -> Vec<ToolbarItem> {
        let layout = self.toolbar_layout(area);

        layout.into_iter().map(|(button, place)| self.toolbar_item(button, place)).collect()
    }

    fn toolbar_item(&self, button: Button, area: Rect) -> ToolbarItem {
        ToolbarItem {
            button,
            area,
            is_active: self.is_active(button),
            is_enabled: self.is_enabled(button),
            is_hovered: self.hovered == Some((button, area)),
            is_primary: self.is_primary(button),
        }
    }

    fn is_primary(&self, button: Button) -> bool {
        button == self.ending_face()
    }

    fn is_active(&self, button: Button) -> bool {
        match button {
            Button::Tool(tool) => self.tool == Some(tool),
            Button::Open(menu) => self.open_menu == Some(menu),
            Button::Color(index) => PALETTE.get(index) == Some(&self.shown_color()),
            Button::Size(index) => self.shown_size() == Some(index),
            _ => false,
        }
    }

    fn shown_size(&self) -> Option<usize> {
        let distances = SIZE_PRESETS.iter().map(|preset| (preset - self.thickness).abs());

        distances.enumerate().min_by_key(|(_, distance)| *distance).map(|(index, _)| index)
    }

    fn size_preview(&self) -> SizePreview {
        match self.tool {
            Some(Tool::Text) => SizePreview::Letters,
            _ => SizePreview::Dots(self.shown_color()),
        }
    }

    fn style_preview(&self) -> StylePreview {
        StylePreview {
            color: self.shown_color(),
            size: self.shown_size().unwrap_or_default(),
        }
    }

    fn shown_color(&self) -> Color {
        self.picking.picked().and_then(|layer| layer.color()).unwrap_or(self.color)
    }

    fn is_enabled(&self, button: Button) -> bool {
        match button {
            Button::Undo => self.layers.can_undo(),
            Button::Redo => self.layers.can_redo(),
            Button::Scroll => self.offers_scrolling,
            _ => true,
        }
    }

    fn label(&self, area: Rect) -> Label {
        let text = format!("{} × {}{}", area.width(), area.height(), self.recalled_mark(area));
        let size = self.label_size(&text);
        let origin = label_origin(self.in_view(area), size, self.scale.px(LABEL_GAP), self.stage());

        Label {
            text,
            area: Rect::sized(origin, size),
            text_height: self.scale.px(LABEL_TEXT_HEIGHT),
        }
    }

    fn in_view(&self, area: Rect) -> Rect {
        self.shown(area).intersection(self.stage()).unwrap_or(self.stage())
    }

    fn stage(&self) -> Rect {
        self.viewport.stage()
    }

    fn shown(&self, area: Rect) -> Rect {
        self.viewport.area_on_window(area)
    }

    fn on_picture(&self, at: Point) -> Point {
        self.viewport.on_picture(at)
    }

    fn pointer_on_picture(&self) -> Option<Point> {
        self.pointer.map(|at| self.on_picture(at))
    }

    fn picture_px(&self, logical: i32) -> i32 {
        self.viewport.length_on_picture(self.scale.px(logical))
    }

    fn label_size(&self, text: &str) -> Size {
        let measured = self.chrome_measure.measure(text, self.scale.px(LABEL_TEXT_HEIGHT));

        Size {
            width: measured.width + 2 * self.scale.px(LABEL_PADDING_X),
            height: measured.height + 2 * self.scale.px(LABEL_PADDING_Y),
        }
    }

    fn metrics(&self) -> Metrics {
        metrics_at(self.scale)
    }

    fn ink(&self) -> Ink {
        Ink {
            color: self.color,
            width: self.scale.px(self.thickness).max(MINIMUM_THICKNESS),
            opacity: FULL_OPACITY,
        }
    }

    fn thickening(&self, steps: i32) -> Thickening {
        Thickening {
            steps,
            stroke: self.sizes(STROKE_GROWTH),
            text: self.sizes(TEXT_GROWTH),
            badge: self.sizes(BADGE_GROWTH),
        }
    }

    fn sizes(&self, growth: Growth) -> Sizes {
        let size = |thickness| self.scale.px(growth.size(thickness));

        Sizes {
            step: self.scale.px(THICKNESS_STEP * growth.per_thickness),
            least: size(MINIMUM_THICKNESS),
            most: size(MAXIMUM_THICKNESS),
        }
    }

    fn font(&self) -> Font {
        Font {
            color: self.color,
            height: self.scale.px(TEXT_GROWTH.size(self.thickness)),
        }
    }
}

pub fn docked_toolbar(bar: Bar, below: Rect, scale: Scale) -> Rect {
    let height = toolbar::docked_height(bar, below.width(), &metrics_at(scale));

    Rect::sized(below.origin(), Size { width: below.width(), height })
}

pub fn narrowest_docked_toolbar(bar: Bar, scale: Scale) -> i32 {
    toolbar::narrowest_dock(bar, &metrics_at(scale))
}

pub fn room_for_menus(scale: Scale) -> i32 {
    toolbar::tallest_menu(&metrics_at(scale))
}

fn metrics_at(scale: Scale) -> Metrics {
    Metrics {
        button: scale.px(TOOLBAR_BUTTON),
        opener: scale.px(TOOLBAR_OPENER),
        swatch: scale.px(TOOLBAR_SWATCH),
        group_gap: scale.px(TOOLBAR_GROUP_GAP),
        distance: scale.px(TOOLBAR_DISTANCE),
        padding: scale.px(TOOLBAR_PADDING),
        dock_inset: scale.px(TOOLBAR_DOCK_INSET),
    }
}

fn changed_band(before: Rect, after: Rect, reach: i32) -> Vec<Rect> {
    let outer = before.union(after).inflated(reach);
    let kept = before.intersection(after).map(|kept| kept.inflated(-reach)).filter(|kept| !kept.is_empty());

    kept.map_or_else(|| vec![outer], |kept| outer.around_hole(kept))
}

fn refit(layer: &Layer, bounds: Rect, text_measure: &dyn TextMeasure) -> Layer {
    let measure = |text: &str, height: i32| text_measure.measure(text, height);

    Rc::from(layer.reshaped(bounds, &measure))
}

fn is_same_text(before: &Text, after: &Text) -> bool {
    before.content() == after.content() && before.font() == after.font()
}

fn measured(text_measure: &dyn TextMeasure, text: &Text) -> Size {
    text_measure.measure(text.content(), text.font().height)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::{
        application::{ports::FoundElement, viewport::Viewport},
        domain::{
            shapes::tests::colors_of,
            texts::PORTUGUESE,
            toolbar::{Edge, FLAT_BAR, GROUPED_BAR},
        },
    };

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const AREA: Rect = Rect { left: 400, top: 100, right: 1000, bottom: 500 };
    const PEN: Button = Button::Tool(Tool::Stroke(Stroke::Pen));
    const TEXT: Button = Button::Tool(Tool::Text);
    const LINE: Button = Button::Tool(Tool::Stroke(Stroke::Line));
    const MENUS: [Menu; 5] = [Menu::Style, Menu::Lines, Menu::Boxes, Menu::Effects, Menu::Endings];
    const NO_MODIFIERS: Modifiers = Modifiers { is_control: false, is_shift: false };
    const CONTROL: Modifiers = Modifiers { is_control: true, is_shift: false };
    const SHIFT: Modifiers = Modifiers { is_control: false, is_shift: true };
    const CONTROL_SHIFT: Modifiers = Modifiers { is_control: true, is_shift: true };

    struct HalfHeightPerCharacter;

    impl TextMeasure for HalfHeightPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn drag(session: &mut CaptureSession, from: Point, to: Point) {
        session.press(from, NO_MODIFIERS);
        session.move_to(to, NO_MODIFIERS);
        session.release();
    }

    fn fresh() -> CaptureSession {
        fresh_on(SCREEN)
    }

    fn fresh_on(bounds: Rect) -> CaptureSession {
        let measure = Rc::new(HalfHeightPerCharacter);

        CaptureSession::new(bounds, Scale::from_dpi(96), measure.clone(), ChromeText { measure, texts: &PORTUGUESE })
    }

    fn selected() -> CaptureSession {
        let mut session = fresh();
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));

        session
    }

    fn click(session: &mut CaptureSession, button: Button) -> Reaction {
        if area_of(session, button) == Rect::default() {
            open_menu_holding(session, button);
        }

        let reaction = session.press(center_of(session, button), NO_MODIFIERS);
        session.release();

        reaction
    }

    fn open_menu_holding(session: &mut CaptureSession, button: Button) {
        let Some(menu) = MENUS.into_iter().find(|menu| menu.options().any(|option| option == button)) else {
            return;
        };

        session.press(center_of(session, Button::Open(menu)), NO_MODIFIERS);
        session.release();
    }

    fn center_of(session: &CaptureSession, button: Button) -> Point {
        let area = area_of(session, button);

        point((area.left + area.right) / 2, (area.top + area.bottom) / 2)
    }

    fn area_of(session: &CaptureSession, button: Button) -> Rect {
        let Some(chrome) = session.chrome() else {
            return Rect::default();
        };

        let menu = chrome.menu.map(|menu| menu.items).unwrap_or_default();
        let controls = menu.into_iter().chain(chrome.toolbar);
        let found = controls.into_iter().find(|item| item.button == button);

        found.map(|item| item.area).unwrap_or_default()
    }

    fn toolbar_buttons(session: &CaptureSession) -> Vec<Button> {
        let toolbar = session.chrome().map(|chrome| chrome.toolbar).unwrap_or_default();

        toolbar.iter().map(|item| item.button).collect()
    }

    fn open_menu(session: &CaptureSession) -> Option<Rect> {
        session.chrome().and_then(|chrome| chrome.menu).map(|menu| menu.panel)
    }

    fn tip(session: &CaptureSession) -> Option<Label> {
        session.chrome().and_then(|chrome| chrome.tip)
    }

    fn label_text(session: &CaptureSession) -> String {
        session.chrome().and_then(|chrome| chrome.label).map(|label| label.text).unwrap_or_default()
    }

    #[test]
    fn a_preselected_area_is_kept_inside_the_screen_and_shows_the_toolbar() {
        let mut session = fresh();
        session.preselect(Rect { left: -50, top: 100, right: 300, bottom: 400 });

        assert_eq!(session.selection(), Some(Rect { left: 0, top: 100, right: 300, bottom: 400 }));
        assert!(session.chrome().is_some_and(|chrome| !chrome.toolbar.is_empty()));
    }

    #[test]
    fn a_preselected_area_off_the_screen_selects_nothing() {
        let mut session = fresh();
        session.preselect(Rect { left: -500, top: 0, right: -10, bottom: 100 });

        assert_eq!(session.selection(), None);
    }

    #[test]
    fn dragging_selects_an_area_and_reports_where_to_repaint() {
        let mut session = selected();

        assert_eq!(session.selection(), Some(AREA));
        assert!(!session.take_dirty().is_empty());
        assert!(session.take_dirty().is_empty());
    }

    #[test]
    fn a_click_without_dragging_selects_nothing() {
        let mut session = fresh();
        session.press(point(50, 50), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), None);
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn a_pen_stroke_is_kept_and_can_be_undone_and_redone() {
        let mut session = selected();
        click(&mut session, PEN);
        drag(&mut session, point(500, 200), point(600, 300));

        assert_eq!(session.shapes().count(), 1);
        assert_eq!(session.key(Key::Z, CONTROL), Reaction::Continue);
        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.key(Key::Y, CONTROL), Reaction::Continue);
        assert_eq!(session.shapes().count(), 1);
    }

    #[test]
    fn s_lights_an_area_and_darkens_the_rest_of_the_selection_until_it_is_undone() {
        let mut session = selected();
        session.take_dirty();
        session.key(Key::S, NO_MODIFIERS);
        drag(&mut session, point(500, 200), point(600, 300));
        let lit = Rect { left: 500, top: 200, right: 600, bottom: 300 };

        assert!(session.take_dirty().contains(&AREA));
        assert_eq!(session.veiled(AREA), AREA.around_hole(lit));

        session.key(Key::Z, CONTROL);

        assert!(session.take_dirty().contains(&AREA));
        assert!(session.veiled(AREA).is_empty());
    }

    #[test]
    fn a_spotlight_drawn_inside_another_leaves_both_lit() {
        let mut session = selected();
        session.key(Key::S, NO_MODIFIERS);
        drag(&mut session, point(500, 200), point(600, 300));
        drag(&mut session, point(550, 250), point(700, 400));
        let veiled = session.veiled(AREA);
        let is_dark = |at: Point| veiled.iter().any(|band| band.contains(at));

        assert_eq!(session.shapes().count(), 2);
        assert!(!is_dark(point(520, 220)));
        assert!(!is_dark(point(680, 380)));
        assert!(is_dark(point(450, 450)));
    }

    #[test]
    fn shift_keeps_the_proportions_while_resizing() {
        let mut session = selected();
        session.press(point(AREA.right, AREA.bottom), NO_MODIFIERS);
        session.move_to(point(1300, 520), SHIFT);
        session.release();

        assert_eq!(session.selection(), Some(Rect { right: 1300, bottom: 700, ..AREA }));
    }

    #[test]
    fn a_tool_ignores_presses_outside_the_selection_but_still_resizes_it() {
        let mut session = selected();
        click(&mut session, PEN);
        drag(&mut session, point(1500, 800), point(1600, 900));
        drag(&mut session, point(AREA.right, 300), point(1200, 300));

        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.selection(), Some(Rect { right: 1200, ..AREA }));
    }

    #[test]
    fn escape_ends_typing_then_puts_the_tool_down_then_cancels() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();

        assert!(session.chrome().is_some_and(|chrome| chrome.editing_box.is_some()));

        for unit in "hi".encode_utf16() {
            session.type_unit(unit);
        }

        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.chrome().and_then(|chrome| chrome.editing_box), None);
        assert_eq!(session.shapes().count(), 1);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(label_text(&session), "600 × 400");
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    fn type_text(session: &mut CaptureSession, text: &str) {
        for unit in text.encode_utf16() {
            session.type_unit(unit);
        }
    }

    #[test]
    fn a_double_click_edits_a_kept_text_again_and_one_undo_brings_the_old_text_back() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        let typed = shape_bounds(&session);
        session.press(point(505, 205), NO_MODIFIERS);
        session.release();
        session.double_press(point(505, 205), NO_MODIFIERS);
        session.release();

        assert!(session.chrome().is_some_and(|chrome| chrome.editing_box.is_some()));
        assert_eq!(session.shapes().count(), 1);

        type_text(&mut session, "!");
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(shape_bounds(&session), vec![Rect { right: typed[0].right + 11, ..typed[0] }]);

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), typed);
    }

    #[test]
    fn the_copied_color_is_the_screens_as_the_loupe_shows_it_without_drawings() {
        assert!(!Ending::CopyColor.shows_drawings());
        assert!(
            [Ending::Copy, Ending::Save, Ending::Pin, Ending::CopyText, Ending::Cancel]
                .iter()
                .all(|ending| ending.shows_drawings())
        );
    }

    #[test]
    fn reopening_a_text_and_leaving_it_unchanged_adds_no_undo_step() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        session.press(point(505, 205), NO_MODIFIERS);
        session.release();
        session.double_press(point(505, 205), NO_MODIFIERS);
        session.release();
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(session.shapes().count(), 1);

        session.key(Key::Z, CONTROL);

        assert!(session.layers.shapes().is_empty());
    }

    #[test]
    fn a_size_brings_a_text_stretched_by_its_corner_back_to_that_size() {
        let mut session = selected();
        click(&mut session, TEXT);
        click(&mut session, Button::Size(0));
        drag(&mut session, point(900, 450), point(900, 450));
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        let typed = shape_bounds(&session);
        drag(&mut session, point(505, 205), point(505, 205));
        let corner = outlines(&session).0.map(|frame| point(frame.right, frame.bottom)).unwrap_or_default();
        drag(&mut session, corner, point(corner.x + 300, corner.y + 300));

        assert!(shape_bounds(&session)[0].height() > 5 * typed[0].height());

        click(&mut session, Button::Size(0));

        assert_eq!(shape_bounds(&session), typed);
    }

    #[test]
    fn the_wheel_leaves_the_tools_thickness_alone_when_no_shape_is_picked() {
        let mut session = selected();
        click(&mut session, LINE);
        session.wheel(100);
        drag(&mut session, point(500, 200), point(700, 200));

        assert!(is_active(&session, Button::Size(1)));
        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(700, 200)).inflated(4)]);
    }

    #[test]
    fn a_size_sets_the_thickness_of_the_next_shapes_and_of_the_picked_one_in_one_undo_step() {
        let mut session = with_line();
        let drawn = shape_bounds(&session);
        drag(&mut session, point(600, 200), point(600, 200));
        click(&mut session, Button::Size(2));

        assert!(is_active(&session, Button::Size(2)));
        assert_eq!(shape_bounds(&session), vec![drawn[0].inflated(2)]);

        session.key(Key::Z, CONTROL);
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(500, 350), point(700, 350));

        assert_eq!(
            shape_bounds(&session),
            vec![drawn[0], Rect::spanning(point(500, 350), point(700, 350)).inflated(6)]
        );
    }

    const SMALL_WINDOW: Rect = Rect { left: 500, top: 300, right: 700, bottom: 400 };
    const BIG_WINDOW: Rect = Rect { left: 100, top: 100, right: 1500, bottom: 900 };

    fn with_windows() -> CaptureSession {
        let mut session = fresh();
        session.keep_windows([SMALL_WINDOW, BIG_WINDOW, Rect { left: -300, top: 0, right: 50, bottom: 80 }]);

        session
    }

    #[test]
    fn with_nothing_selected_the_topmost_window_under_the_pointer_lights_up() {
        let mut session = with_windows();
        session.move_to(point(600, 350), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));
        assert_eq!(session.chrome().and_then(|chrome| chrome.window_outline), Some(SMALL_WINDOW));

        session.move_to(point(200, 200), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BIG_WINDOW));

        session.move_to(point(10, 10), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(Rect { left: 0, top: 0, right: 50, bottom: 80 }));

        session.move_to(point(1800, 1000), NO_MODIFIERS);

        assert_eq!(session.lit_area(), None);
        assert!(session.chrome().is_none());
    }

    #[test]
    fn a_click_selects_the_window_under_it_and_a_drag_still_draws_an_area() {
        let mut session = with_windows();
        session.move_to(point(600, 350), NO_MODIFIERS);
        session.press(point(600, 350), NO_MODIFIERS);
        session.move_to(point(602, 351), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(SMALL_WINDOW));

        session.move_to(point(200, 200), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        let mut session = with_windows();
        drag(&mut session, point(200, 200), point(400, 450));

        assert_eq!(session.selection(), Some(Rect::spanning(point(200, 200), point(400, 450))));
        assert_eq!(session.lit_area(), session.selection());
    }

    const SCREEN_OFFSET: Point = Point { x: 100, y: 50 };
    const BUTTON_ON_SCREEN: Rect = Rect { left: 640, top: 370, right: 700, bottom: 400 };
    const BUTTON: Rect = Rect { left: 540, top: 320, right: 600, bottom: 350 };

    #[derive(Default)]
    struct OneButton {
        answer: Cell<Option<FoundElement>>,
        is_due: Cell<bool>,
        answers_at_once: bool,
    }

    impl ElementFinder for OneButton {
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, at: Point, window: Rect) {
            let is_on_button = window == SMALL_WINDOW.translated(SCREEN_OFFSET) && BUTTON_ON_SCREEN.contains(at);
            let elements = is_on_button.then_some(BUTTON_ON_SCREEN).into_iter().collect();
            self.answer.set(Some(FoundElement { at, window, elements }));
            self.is_due.set(self.answers_at_once);
        }

        fn found(&self) -> Option<FoundElement> {
            self.is_due.replace(true).then(|| self.answer.take()).flatten()
        }
    }

    fn with_one_button() -> CaptureSession {
        let mut session = with_windows();
        session.find_elements_with(Rc::new(OneButton::default()), SCREEN_OFFSET);

        session
    }

    const PANEL_ON_SCREEN: Rect = Rect { left: 610, top: 360, right: 720, bottom: 440 };
    const PANEL: Rect = Rect { left: 510, top: 310, right: 620, bottom: 390 };

    #[derive(Default)]
    struct NestedButton {
        answer: RefCell<Option<FoundElement>>,
    }

    impl ElementFinder for NestedButton {
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, at: Point, window: Rect) {
            let elements = [BUTTON_ON_SCREEN, PANEL_ON_SCREEN].into_iter().filter(|element| element.contains(at));
            *self.answer.borrow_mut() = Some(FoundElement { at, window, elements: elements.collect() });
        }

        fn found(&self) -> Option<FoundElement> {
            self.answer.borrow_mut().take()
        }
    }

    fn with_a_nested_button() -> CaptureSession {
        let mut session = with_windows();
        session.find_elements_with(Rc::new(NestedButton::default()), SCREEN_OFFSET);

        session
    }

    #[test]
    fn the_wheel_climbs_from_the_element_to_the_ones_around_it_and_back() {
        let mut session = with_a_nested_button();
        session.move_to(point(550, 330), NO_MODIFIERS);

        let mut lit_after = |steps: i32| {
            session.wheel(steps);
            session.lit_area()
        };

        assert_eq!(lit_after(1), Some(PANEL));
        assert_eq!(lit_after(1), Some(SMALL_WINDOW));
        assert_eq!(lit_after(5), Some(SMALL_WINDOW));
        assert_eq!(lit_after(-1), Some(PANEL));
        assert_eq!(lit_after(-9), Some(BUTTON));
    }

    #[test]
    fn the_level_holds_on_the_same_element_and_starts_again_on_another() {
        let mut session = with_a_nested_button();
        session.move_to(point(550, 330), NO_MODIFIERS);
        session.wheel(1);
        session.move_to(point(560, 335), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(PANEL));

        session.move_to(point(680, 380), NO_MODIFIERS);
        session.move_to(point(550, 330), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));
    }

    #[test]
    fn a_click_takes_the_level_the_wheel_lit() {
        let mut session = with_a_nested_button();
        session.move_to(point(550, 330), NO_MODIFIERS);
        session.wheel(1);
        session.press(point(550, 330), NO_MODIFIERS);
        session.release();

        assert_eq!(session.chosen_area(), Some(PANEL));
    }

    fn move_and_receive(session: &mut CaptureSession, at: Point) {
        session.move_to(at, NO_MODIFIERS);
        session.receive_element();
    }

    #[test]
    fn an_element_known_at_once_lights_up_with_the_move_itself() {
        let mut session = with_windows();
        let finder = OneButton { answers_at_once: true, ..OneButton::default() };
        session.find_elements_with(Rc::new(finder), SCREEN_OFFSET);
        session.move_to(point(550, 330), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));
        assert!(!session.is_looking_for_element());
    }

    #[test]
    fn the_element_under_the_pointer_lights_up_once_its_answer_arrives() {
        let mut session = with_one_button();
        session.move_to(point(550, 330), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));
        assert!(session.is_looking_for_element());

        session.receive_element();

        assert_eq!(session.lit_area(), Some(BUTTON));
        assert!(!session.is_looking_for_element());
    }

    #[test]
    fn the_element_stays_lit_while_the_pointer_is_on_it_and_its_window_lights_once_it_leaves() {
        let mut session = with_one_button();
        move_and_receive(&mut session, point(550, 330));
        session.move_to(point(560, 340), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));

        session.move_to(point(650, 380), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        session.receive_element();

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        session.move_to(point(200, 200), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BIG_WINDOW));
    }

    #[test]
    fn an_element_found_before_lights_at_once_when_the_pointer_comes_back() {
        let mut session = with_one_button();
        move_and_receive(&mut session, point(550, 330));
        session.move_to(point(650, 380), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(SMALL_WINDOW));

        session.move_to(point(545, 325), NO_MODIFIERS);

        assert_eq!(session.lit_area(), Some(BUTTON));
    }

    #[test]
    fn a_click_on_an_element_selects_just_that_element() {
        let mut session = with_one_button();
        move_and_receive(&mut session, point(550, 330));
        session.press(point(550, 330), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(BUTTON));
    }

    fn window_outline(session: &CaptureSession) -> Option<Rect> {
        session.chrome().and_then(|chrome| chrome.window_outline)
    }

    #[test]
    fn with_an_area_selected_a_dashed_outline_marks_the_window_a_click_outside_would_take() {
        let mut session = with_windows();
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));
        session.move_to(point(1200, 700), NO_MODIFIERS);

        assert_eq!(window_outline(&session), Some(BIG_WINDOW));
        assert_eq!(session.lit_area(), Some(AREA));

        session.move_to(point(600, 350), NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);

        session.move_to(point(1200, 700), NO_MODIFIERS);
        session.press(point(1200, 700), NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(BIG_WINDOW));
    }

    #[test]
    fn once_a_press_becomes_a_drag_the_lit_window_goes_dark_and_stays_unmarked() {
        let mut session = with_windows();
        session.press(point(600, 350), NO_MODIFIERS);
        session.move_to(point(606, 356), NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);
        assert!(session.take_dirty().iter().any(|area| area.intersection(SMALL_WINDOW) == Some(SMALL_WINDOW)));

        session.move_to(point(1200, 700), NO_MODIFIERS);
        session.release();

        assert_eq!(window_outline(&session), None);
        assert_eq!(session.lit_area(), Some(Rect { left: 600, top: 350, right: 1200, bottom: 700 }));
    }

    #[test]
    fn with_a_tool_on_or_over_the_toolbar_no_window_is_outlined() {
        let mut session = with_windows();
        drag(&mut session, AREA.origin(), point(AREA.right, AREA.bottom));
        let panel = session.chrome().and_then(|chrome| chrome.toolbar_panel).unwrap();
        let between_buttons = point(panel.left + 1, panel.top + panel.height() / 2);
        session.move_to(between_buttons, NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);

        session.press(between_buttons, NO_MODIFIERS);
        session.release();

        assert_eq!(session.selection(), Some(AREA));

        click(&mut session, LINE);
        session.move_to(point(1200, 700), NO_MODIFIERS);

        assert_eq!(window_outline(&session), None);
    }

    #[test]
    fn the_loupe_follows_the_pointer_while_an_area_is_picked_and_leaves_once_it_is_chosen() {
        let mut session = fresh();

        assert_eq!(session.loupe(), None);

        session.move_to(point(300, 200), NO_MODIFIERS);
        let first = session.loupe().map(|loupe| loupe.panel).unwrap();

        assert!(session.take_dirty().contains(&first));

        session.move_to(point(310, 200), NO_MODIFIERS);
        let second = session.loupe().map(|loupe| loupe.panel).unwrap();

        assert!(session.take_dirty().starts_with(&[first, second]));

        session.press(point(310, 200), NO_MODIFIERS);
        session.move_to(point(600, 500), NO_MODIFIERS);

        assert_eq!(session.loupe().map(|loupe| loupe.pixel), Some(point(600, 500)));

        session.release();

        assert_eq!(session.loupe(), None);
    }

    #[test]
    fn c_copies_the_color_under_the_loupe_and_is_ignored_once_an_area_is_chosen() {
        let mut session = fresh();
        session.move_to(point(300, 200), NO_MODIFIERS);

        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Finish(Ending::CopyColor));
        assert_eq!(
            session.exported_area(Ending::CopyColor),
            Some(Rect { left: 300, top: 200, right: 301, bottom: 201 })
        );

        let mut session = selected();

        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.exported_area(Ending::Copy), Some(AREA));
    }

    #[test]
    fn with_the_loupe_turned_off_nothing_follows_the_pointer_and_c_does_nothing() {
        let mut session = fresh();
        session.turn_off_loupe();
        session.move_to(point(300, 200), NO_MODIFIERS);

        assert_eq!(session.loupe(), None);
        assert_eq!(session.key(Key::C, NO_MODIFIERS), Reaction::Continue);
    }

    #[test]
    fn stepping_back_clears_the_area_keeps_the_drawings_and_closes_only_with_nothing_selected() {
        let mut session = selected();
        session.keep_recent_areas(vec![AREA]);
        click(&mut session, PEN);
        drag(&mut session, point(500, 200), point(600, 300));

        assert_eq!(session.step_back(), Reaction::Continue);
        assert_eq!(session.selection(), None);
        assert!(session.loupe().is_some());

        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(session.shapes().count(), 1);

        session.step_back();

        assert_eq!(session.step_back(), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn stepping_back_while_the_left_button_drags_does_nothing() {
        let mut session = fresh();
        session.press(point(300, 200), NO_MODIFIERS);
        session.move_to(point(600, 500), NO_MODIFIERS);

        assert_eq!(session.step_back(), Reaction::Continue);
        assert!(session.selection().is_some());
    }

    const OLDER: Rect = Rect { left: 100, top: 100, right: 300, bottom: 250 };
    const OLDEST: Rect = Rect { left: 1200, top: 600, right: 1500, bottom: 900 };
    const OFF_SCREEN: Rect = Rect { left: -500, top: 0, right: -10, bottom: 100 };

    fn with_recent_areas(areas: &[Rect]) -> CaptureSession {
        let mut session = fresh();
        session.keep_recent_areas(areas.to_vec());

        session
    }

    #[test]
    fn u_brings_back_the_last_area_and_does_nothing_without_one() {
        let mut session = fresh();
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), None);

        session.keep_recent_areas(vec![AREA]);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn u_goes_back_through_the_recent_areas_and_shift_u_comes_forward() {
        let mut session = with_recent_areas(&[AREA, OLDER, OLDEST]);
        let mut press = |modifiers| {
            session.key(Key::U, modifiers);
            session.selection()
        };

        let backwards = [press(NO_MODIFIERS), press(NO_MODIFIERS), press(NO_MODIFIERS), press(NO_MODIFIERS)];
        let forwards = [press(SHIFT), press(SHIFT), press(SHIFT)];

        assert_eq!(backwards, [Some(AREA), Some(OLDER), Some(OLDEST), Some(OLDEST)]);
        assert_eq!(forwards, [Some(OLDER), Some(AREA), Some(AREA)]);
    }

    #[test]
    fn an_area_off_the_screen_is_skipped_and_kept_out_of_the_selection() {
        let mut session = with_recent_areas(&[OFF_SCREEN, AREA, OFF_SCREEN, OLDER]);
        session.key(Key::U, NO_MODIFIERS);
        let first = session.selection();
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(first, Some(AREA));
        assert_eq!(session.selection(), Some(OLDER));

        let mut alone = with_recent_areas(&[OFF_SCREEN]);
        alone.key(Key::U, NO_MODIFIERS);

        assert_eq!(alone.selection(), None);
    }

    #[test]
    fn changing_the_area_by_hand_starts_again_from_the_newest() {
        let mut session = with_recent_areas(&[AREA, OLDER]);
        session.key(Key::U, NO_MODIFIERS);
        session.key(Key::U, NO_MODIFIERS);
        drag(&mut session, point(1300, 700), point(1600, 900));
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn the_size_label_shows_which_recent_area_is_on() {
        let mut session = with_recent_areas(&[AREA, OLDER, OLDEST]);
        session.key(Key::U, NO_MODIFIERS);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(label_text(&session), "200 × 150 · 2/3");

        session.press(point(OLDER.right, OLDER.bottom), NO_MODIFIERS);
        session.move_to(point(OLDER.right + 10, OLDER.bottom), NO_MODIFIERS);
        session.release();

        assert_eq!(label_text(&session), "210 × 150");
    }

    #[test]
    fn starting_on_the_newest_area_lets_u_go_on_to_the_one_before() {
        let mut session = with_recent_areas(&[OFF_SCREEN, AREA, OLDER]);
        session.select_newest_area();
        let started_on = session.selection();
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(started_on, Some(AREA));
        assert_eq!(session.selection(), Some(OLDER));
    }

    #[test]
    fn a_last_area_off_the_screen_keeps_the_current_selection() {
        let mut session = selected();
        session.keep_recent_areas(vec![OFF_SCREEN]);
        session.key(Key::U, NO_MODIFIERS);

        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn a_letter_picks_its_tool_but_not_while_typing() {
        let mut session = selected();
        session.key(Key::A, NO_MODIFIERS);

        assert!(is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));
        assert_eq!(label_text(&session), "600 × 400");

        session.key(Key::A, NO_MODIFIERS);

        assert!(!is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));

        session.key(Key::T, NO_MODIFIERS);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        session.key(Key::P, NO_MODIFIERS);

        assert!(is_active(&session, TEXT));
        assert_eq!(session.key(Key::P, CONTROL), Reaction::Continue);
        assert!(is_active(&session, TEXT));
    }

    #[test]
    fn the_sizes_show_letters_for_text_and_dots_in_the_current_color_otherwise() {
        let mut session = selected();
        click(&mut session, Button::Color(3));

        assert_eq!(session.chrome().map(|chrome| chrome.size_preview), Some(SizePreview::Dots(PALETTE[3])));

        click(&mut session, TEXT);

        assert_eq!(session.chrome().map(|chrome| chrome.size_preview), Some(SizePreview::Letters));
    }

    #[test]
    fn the_tool_stays_on_so_shapes_can_be_drawn_one_after_another() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Arrow)));
        drag(&mut session, point(500, 200), point(700, 300));
        drag(&mut session, point(500, 350), point(700, 450));

        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(session.shapes().count(), 2);
        assert!(is_active(&session, Button::Tool(Tool::Stroke(Stroke::Arrow))));
    }

    #[test]
    fn with_a_tool_on_the_pointer_over_a_shape_shows_it_can_be_moved() {
        let session = with_line();

        assert_eq!(session.cursor_at(point(600, 201), NO_MODIFIERS), Cursor::Move);
        assert_eq!(session.cursor_at(point(600, 300), NO_MODIFIERS), Cursor::Crosshair);
    }

    #[test]
    fn choosing_the_active_tool_again_turns_it_off() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, PEN);

        assert_eq!(label_text(&session), "600 × 400");
    }

    #[test]
    fn keys_and_buttons_finish_the_session() {
        let mut session = selected();

        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Copy));
        assert_eq!(session.key(Key::S, CONTROL), Reaction::Finish(Ending::Save));
        assert_eq!(click(&mut session, Button::Save), Reaction::Finish(Ending::Save));
        assert_eq!(click(&mut session, Button::Pin), Reaction::Finish(Ending::Pin));
        assert_eq!(session.key(Key::F, NO_MODIFIERS), Reaction::Finish(Ending::Pin));
        assert_eq!(click(&mut session, Button::Close), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn the_scroll_button_hands_over_the_selection_without_changing_the_endings_face() {
        let mut session = selected();
        let face = session.choices();

        assert_eq!(click(&mut session, Button::Scroll), Reaction::Finish(Ending::Scroll));
        assert_eq!(session.exported_area(Ending::Scroll), session.selection());
        assert_eq!(session.choices(), face);
    }

    #[test]
    fn the_scroll_button_does_nothing_once_scrolling_is_turned_off() {
        let mut session = selected();
        session.turn_off_scrolling();
        let toolbar = session.chrome().map(|chrome| chrome.toolbar).unwrap_or_default();
        let scroll = toolbar.iter().find(|item| item.button == Button::Scroll);

        assert_eq!(scroll.map(|item| item.is_enabled), Some(false));
        assert_eq!(click(&mut session, Button::Scroll), Reaction::Continue);
    }

    #[test]
    fn canceling_hands_over_the_whole_picture_with_its_drawings() {
        let session = selected();

        assert_eq!(session.exported_area(Ending::Cancel), Some(SCREEN));
        assert!(Ending::Cancel.shows_drawings());
    }

    #[test]
    fn drawings_kept_from_an_earlier_edit_come_back_and_undo_stops_at_them() {
        let mut first = selected();
        click(&mut first, LINE);
        drag(&mut first, point(450, 150), point(650, 150));
        let kept = first.finished_drawings();
        let mut again = selected();
        again.keep_drawings(kept.clone());

        assert_eq!(shape_bounds(&again), shape_bounds(&first));
        assert!(!again.is_enabled(Button::Undo));

        again.key(Key::Z, CONTROL);

        assert_eq!(again.finished_drawings().len(), 1);
    }

    #[test]
    fn the_finished_drawings_include_the_text_still_being_typed() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");

        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.finished_drawings().len(), 1);
    }

    #[test]
    fn the_toolbar_and_label_stay_in_the_part_of_a_tall_selection_in_view() {
        let page = Rect { left: 0, top: 0, right: 960, bottom: 2600 };
        let window = Rect { left: 0, top: 0, right: 1440, bottom: 900 };
        let mut session = fresh_on(page);
        session.look_through(Viewport::new(page.size(), window, Scale::from_dpi(96)).scrolled(-8));
        session.preselect(page);
        let chrome = session.chrome().unwrap();
        let is_in_view = |area: Rect| area.intersection(window) == Some(area);

        assert!(chrome.toolbar_panel.is_some_and(is_in_view));
        assert!(chrome.label.as_ref().is_some_and(|label| is_in_view(label.area)));
        assert_eq!(chrome.label.map(|label| label.text).as_deref(), Some("960 × 2600"));
    }

    const SHORT_PICTURE: Rect = Rect { left: 0, top: 0, right: 960, bottom: 600 };
    const EDITOR_WINDOW: Rect = Rect { left: 0, top: 0, right: 1440, bottom: 900 };

    fn editing(viewport: Viewport) -> CaptureSession {
        let mut session = fresh_on(SHORT_PICTURE);
        session.look_through(viewport);
        session.preselect(SHORT_PICTURE);

        session
    }

    fn actual_size() -> Viewport {
        Viewport::new(SHORT_PICTURE.size(), EDITOR_WINDOW, Scale::from_dpi(96)).zoomable()
    }

    #[test]
    fn a_docked_toolbar_sits_on_its_strip_above_the_picture_and_its_buttons_work() {
        let strip = docked_toolbar(FLAT_BAR, EDITOR_WINDOW, Scale::from_dpi(96));
        let below = Rect { top: strip.bottom, ..EDITOR_WINDOW };
        let mut session = editing(Viewport::new(SHORT_PICTURE.size(), below, Scale::from_dpi(96)).zoomable());
        session.dock_toolbar(Docked { strip, bar: FLAT_BAR, edge: Edge::Top });
        let buttons = toolbar_buttons(&session);

        assert!(session.chrome().unwrap().toolbar.iter().all(|item| strip.contains(item.area.origin())));
        assert!(buttons.contains(&Button::Color(3)) && !buttons.contains(&Button::Open(Menu::Style)));
        assert_eq!(click(&mut session, Button::Tool(Tool::Stroke(Stroke::Ellipse))), Reaction::Continue);
        assert_eq!(session.tool, Some(Tool::Stroke(Stroke::Ellipse)));
        assert_eq!(click(&mut session, Button::Save), Reaction::Finish(Ending::Save));
    }

    #[test]
    fn a_menu_of_the_bar_docked_under_a_pin_opens_above_the_bar_inside_the_picture() {
        let scale = Scale::from_dpi(96);
        let stage = Rect::sized(point(1, 33), Size { width: 511, height: room_for_menus(scale) });
        let strip = docked_toolbar(GROUPED_BAR, Rect { left: 0, top: stage.bottom, right: 513, bottom: 900 }, scale);
        let mut session = editing(Viewport::new(SHORT_PICTURE.size(), stage, scale).zoomable().in_place());
        session.dock_toolbar(Docked { strip, bar: GROUPED_BAR, edge: Edge::Bottom });
        click(&mut session, Button::Open(Menu::Endings));
        let menu = open_menu(&session).unwrap();

        assert!(menu.top >= stage.top && menu.bottom <= strip.top, "{menu:?} {stage:?} {strip:?}");
        assert_eq!(click(&mut session, Button::Save), Reaction::Finish(Ending::Save));
    }

    #[test]
    fn a_fixed_area_shows_only_its_outline_and_starts_with_the_last_tool() {
        let arrow = Tool::Stroke(Stroke::Arrow);
        let mut session = editing(actual_size());
        session.keep_choices(LastChoices::default().showing(Button::Tool(arrow)));
        session.fix_area();
        let chrome = session.chrome().unwrap();

        assert_eq!((chrome.outlined.is_some(), chrome.grips, chrome.label.is_some()), (true, None, false));
        assert_eq!(session.tool, Some(arrow));
    }

    #[test]
    fn a_fixed_area_stays_put_under_drags_arrows_and_right_clicks_while_tools_still_draw_from_its_edge() {
        let mut session = editing(actual_size());
        session.fix_area();
        let shown = session.chrome().and_then(|chrome| chrome.outlined).unwrap();
        drag(&mut session, shown.origin(), point(shown.left + 80, shown.top + 40));
        let drawn = session.shapes().count();
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(shown.left + 200, shown.top + 200), point(shown.left + 300, shown.top + 260));
        drag(&mut session, shown.origin(), point(shown.left - 100, shown.top - 100));
        session.key(Key::Right, NO_MODIFIERS);
        session.step_back();

        assert_eq!(drawn, 1);
        assert_eq!(session.selection(), Some(SHORT_PICTURE));
        assert!(session.drag.is_none());
    }

    #[test]
    fn a_zoomed_picture_keeps_its_toolbar_at_screen_size_and_draws_on_the_pixel_under_the_pointer() {
        let toolbar = editing(actual_size()).chrome().and_then(|chrome| chrome.toolbar_panel).unwrap();
        let twice = actual_size().zoomed(1, point(240, 150));
        let mut session = editing(twice);
        let chrome = session.chrome().unwrap();

        assert_eq!(chrome.toolbar_panel.map(Rect::size), Some(toolbar.size()));
        assert_eq!(chrome.outlined, Some(Rect { left: 40, top: 40, right: 1960, bottom: 1240 }));

        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Line)));
        session.take_dirty();
        drag(&mut session, point(241, 141), point(441, 341));
        let ends = session.shapes().find_map(|shape| shape.ends());
        let shown = twice.area_on_window(shape_bounds(&session)[0]);
        let painted = session.take_dirty().into_iter().reduce(Rect::union).unwrap();

        assert_eq!(ends, Some([point(100, 50), point(200, 150)]));
        assert_eq!(painted.intersection(shown), Some(shown));
    }

    #[test]
    fn a_corner_grip_reaches_about_as_far_on_the_screen_at_four_times_the_size() {
        let session = editing(actual_size().zoomed(3, point(240, 150)));

        assert_ne!(session.cursor_at(point(35, 35), NO_MODIFIERS), Cursor::Crosshair);
        assert_eq!(session.cursor_at(point(20, 20), NO_MODIFIERS), Cursor::Crosshair);
    }

    #[test]
    fn a_picture_taller_than_the_window_keeps_its_toolbar_inside_the_bottom_of_the_view() {
        for dpi in [96, 120, 144, 168] {
            toolbar_stays_inside_the_bottom_of_the_view(Scale::from_dpi(dpi));
        }
    }

    fn toolbar_stays_inside_the_bottom_of_the_view(scale: Scale) {
        let page = Rect { left: 0, top: 0, right: 960, bottom: 2600 };
        let under_a_title_bar = Rect { left: 0, top: scale.px(32), right: 1440, bottom: 900 };
        let top = Viewport::new(page.size(), under_a_title_bar, scale);
        let measure = Rc::new(HalfHeightPerCharacter);
        let mut session = CaptureSession::new(page, scale, measure.clone(), ChromeText { measure, texts: &PORTUGUESE });
        session.preselect(page);

        for viewport in [top, top.scrolled(-1), top.scrolled(-100)] {
            session.look_through(viewport);
            let panel = session.chrome().and_then(|chrome| chrome.toolbar_panel).unwrap();
            let shown = viewport.area_on_window(page);

            assert_eq!(panel.intersection(shown), Some(panel), "{scale:?}");
            assert_eq!(
                panel.bottom,
                under_a_title_bar.bottom.min(shown.bottom) - scale.px(TOOLBAR_DISTANCE),
                "{scale:?}"
            );
        }
    }

    #[test]
    fn the_wheel_belongs_to_the_session_only_on_a_picked_shape_or_the_text_being_typed() {
        let mut session = with_line();

        assert!(!session.takes_the_wheel());

        drag(&mut session, point(600, 200), point(600, 200));

        assert!(session.takes_the_wheel());

        session.key(Key::Escape, NO_MODIFIERS);
        session.key(Key::T, NO_MODIFIERS);
        session.press(point(500, 400), NO_MODIFIERS);
        session.release();

        assert!(session.takes_the_wheel());
    }

    #[test]
    fn ctrl_shift_c_copies_the_text_and_enter_repeats_it_next_time() {
        let mut session = selected();

        assert_eq!(session.key(Key::C, CONTROL_SHIFT), Reaction::Finish(Ending::CopyText));
        assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::CopyText));
        assert_eq!(session.key(Key::C, CONTROL), Reaction::Finish(Ending::Copy));
        assert_eq!(session.exported_area(Ending::CopyText), Some(AREA));
    }

    #[test]
    fn hovering_a_button_repaints_only_the_buttons_it_leaves_and_enters() {
        let mut session = selected();
        session.take_dirty();
        session.move_to(center_of(&session, PEN), NO_MODIFIERS);
        let entered = session.take_dirty();
        session.move_to(center_of(&session, TEXT), NO_MODIFIERS);

        assert_eq!(entered, vec![area_of(&session, PEN)]);
        assert_eq!(session.take_dirty(), vec![area_of(&session, PEN), area_of(&session, TEXT)]);
    }

    #[test]
    fn hovering_a_split_opener_repaints_the_face_beside_it_too() {
        let mut session = selected();
        let opener = Button::Open(Menu::Boxes);
        let face = Button::Tool(Tool::Stroke(Stroke::Rectangle));
        session.take_dirty();
        session.move_to(center_of(&session, opener), NO_MODIFIERS);

        assert_eq!(session.take_dirty(), vec![area_of(&session, face).union(area_of(&session, opener))]);
    }

    #[test]
    fn closing_a_menu_from_its_opener_keeps_the_opener_hovered() {
        let mut session = selected();
        let opener = Button::Open(Menu::Boxes);
        let at = center_of(&session, opener);
        session.move_to(at, NO_MODIFIERS);

        for _ in 0..2 {
            session.press(at, NO_MODIFIERS);
            session.release();
        }

        let toolbar = session.chrome().map(|chrome| chrome.toolbar).unwrap_or_default();
        let is_hovered = toolbar.iter().any(|item| item.button == opener && item.is_hovered);

        assert!(is_hovered);
    }

    #[test]
    fn the_tip_names_the_hovered_button_until_the_pointer_leaves_it() {
        let mut session = selected();
        session.move_to(center_of(&session, Button::Undo), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session).map(|tip| tip.text), Some("Desfazer (Ctrl+Z)".into()));

        let shown = tip(&session).map(|tip| tip.area);
        session.take_dirty();
        session.move_to(point(10, 10), NO_MODIFIERS);

        assert_eq!(tip(&session), None);
        assert!(session.take_dirty().contains(&shown.unwrap_or_default()));
    }

    #[test]
    fn no_tip_shows_away_from_the_toolbar_or_after_a_press() {
        let mut session = selected();
        session.move_to(point(10, 10), NO_MODIFIERS);
        session.show_tip();

        assert_eq!(tip(&session), None);

        session.move_to(center_of(&session, PEN), NO_MODIFIERS);
        session.show_tip();
        session.press(center_of(&session, PEN), NO_MODIFIERS);

        assert_eq!(tip(&session), None);
    }

    fn with_line() -> CaptureSession {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Line)));
        drag(&mut session, point(500, 200), point(700, 200));

        session
    }

    fn shape_bounds(session: &CaptureSession) -> Vec<Rect> {
        session.shapes().map(|shape| shape.bounds()).collect()
    }

    fn colors(session: &CaptureSession) -> Vec<Color> {
        session.shapes().flat_map(colors_of).collect()
    }

    fn with_rectangle() -> CaptureSession {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Rectangle)));
        drag(&mut session, point(500, 200), point(700, 300));

        session
    }

    fn picked_handles(session: &CaptureSession) -> Vec<Rect> {
        session.chrome().map(|chrome| chrome.picked_handles).unwrap_or_default()
    }

    fn outlines(session: &CaptureSession) -> (Option<Rect>, Option<Rect>) {
        let chrome = session.chrome();

        (chrome.as_ref().and_then(|chrome| chrome.picked_outline), chrome.and_then(|chrome| chrome.hovered_outline))
    }

    #[test]
    fn with_control_held_a_tool_draws_over_a_kept_shape_instead_of_grabbing_it() {
        let mut session = with_line();
        let drawn = shape_bounds(&session);
        session.move_to(point(600, 201), CONTROL);

        assert_eq!(outlines(&session), (None, None));
        assert_eq!(session.cursor_at(point(600, 201), CONTROL), Cursor::Crosshair);

        session.press(point(600, 201), CONTROL);
        session.move_to(point(650, 300), CONTROL);
        session.release();

        assert_eq!(session.shapes().count(), 2);
        assert_eq!(shape_bounds(&session)[0], drawn[0]);
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn a_control_double_click_on_a_kept_text_starts_a_new_one_over_it() {
        let mut session = selected();
        click(&mut session, TEXT);
        session.press(point(500, 200), NO_MODIFIERS);
        session.release();
        type_text(&mut session, "hi");
        session.key(Key::Escape, NO_MODIFIERS);
        session.press(point(505, 205), CONTROL);
        session.release();
        session.double_press(point(505, 205), CONTROL);
        session.release();
        type_text(&mut session, "!");
        session.key(Key::Escape, NO_MODIFIERS);

        assert_eq!(session.shapes().count(), 2);
    }

    #[test]
    fn a_press_on_a_drawn_shape_drags_it_even_with_its_tool_on() {
        let mut session = with_line();
        let drawn = shape_bounds(&session);
        drag(&mut session, point(600, 201), point(650, 301));

        assert_eq!(session.selection(), Some(AREA));
        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(50, 100))]);
        assert_eq!(session.key(Key::Z, CONTROL), Reaction::Continue);
        assert_eq!(shape_bounds(&session), drawn);
    }

    #[test]
    fn delete_removes_the_picked_shape_and_escape_lets_go_of_it_and_the_tool_before_closing() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));

        assert!(!picked_handles(&session).is_empty());
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert!(picked_handles(&session).is_empty());

        drag(&mut session, point(600, 200), point(600, 200));
        session.key(Key::Delete, NO_MODIFIERS);

        assert!(session.layers.shapes().is_empty());
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Finish(Ending::Cancel));
    }

    #[test]
    fn a_shape_is_outlined_while_the_pointer_is_over_it_even_with_a_tool_on() {
        let mut session = with_line();
        session.move_to(point(600, 202), NO_MODIFIERS);

        assert!(outlines(&session).1.is_some());

        session.move_to(point(600, 300), NO_MODIFIERS);

        assert_eq!(outlines(&session), (None, None));
    }

    #[test]
    fn dragging_a_corner_of_the_picked_shape_stretches_it_and_undo_restores_it() {
        let mut session = with_rectangle();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        let corner = outlines(&session).0.map(|frame| point(frame.right, frame.bottom)).unwrap_or_default();
        drag(&mut session, corner, point(corner.x + 100, corner.y + 100));

        assert_eq!(
            shape_bounds(&session),
            vec![Rect {
                right: drawn[0].right + 100,
                bottom: drawn[0].bottom + 100,
                ..drawn[0]
            }]
        );
        assert_eq!(session.selection(), Some(AREA));

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);
    }

    fn is_active(session: &CaptureSession, button: Button) -> bool {
        session.is_active(button)
    }

    #[test]
    fn resizing_a_large_selection_repaints_only_the_strips_along_its_edges() {
        let mut session = fresh();
        let large = Rect { left: 100, top: 100, right: 1800, bottom: 1000 };
        drag(&mut session, large.origin(), point(large.right, large.bottom));
        session.take_dirty();
        drag(&mut session, point(large.right, large.bottom), point(1790, 990));
        let painted: i32 = session.take_dirty().iter().map(|area| area.width() * area.height()).sum();
        let changed = Rect { left: 1790, top: 990, right: 1800, bottom: 1000 };

        assert!(painted < large.width() * large.height() / 4);
        assert!(session.take_dirty().is_empty());
        assert_eq!(changed_band(large, Rect { right: 1790, bottom: 990, ..large }, 8)[1].top, 982);
        assert!(changed_band(large, changed, 8).contains(&large.inflated(8)));
    }

    #[test]
    fn enter_does_what_the_blue_button_shows_and_the_shortcuts_keep_their_own() {
        let mut first = selected();

        assert_eq!(click(&mut first, Button::Save), Reaction::Finish(Ending::Save));

        let mut second = selected();
        second.keep_choices(first.choices());

        assert!(toolbar_buttons(&second).contains(&Button::Save));
        assert!(!toolbar_buttons(&second).contains(&Button::Copy));
        assert_eq!(second.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Save));
        assert_eq!(second.key(Key::C, CONTROL), Reaction::Finish(Ending::Copy));
        assert_eq!(second.key(Key::Enter, NO_MODIFIERS), Reaction::Finish(Ending::Copy));
    }

    #[test]
    fn the_blue_button_follows_the_last_ending() {
        let session = selected();
        let toolbar = session.chrome().unwrap().toolbar;
        let primary: Vec<Button> = toolbar.iter().filter(|item| item.is_primary).map(|item| item.button).collect();

        assert_eq!(primary, vec![Button::Copy]);
    }

    #[test]
    fn a_tool_key_puts_its_shape_on_the_face_of_its_group() {
        let mut session = selected();
        session.key(Key::E, NO_MODIFIERS);
        session.key(Key::L, NO_MODIFIERS);

        assert!(toolbar_buttons(&session).contains(&Button::Tool(Tool::Stroke(Stroke::Ellipse))));
        assert!(!toolbar_buttons(&session).contains(&Button::Tool(Tool::Stroke(Stroke::Rectangle))));
        assert!(toolbar_buttons(&session).contains(&LINE));
        assert!(is_active(&session, LINE));
    }

    #[test]
    fn choosing_from_a_menu_closes_it_and_a_second_click_on_its_opener_closes_it_too() {
        let mut session = selected();
        click(&mut session, Button::Open(Menu::Lines));

        assert!(open_menu(&session).is_some());

        click(&mut session, LINE);

        assert_eq!(open_menu(&session), None);
        assert!(is_active(&session, LINE));

        click(&mut session, Button::Open(Menu::Style));
        click(&mut session, Button::Open(Menu::Style));

        assert_eq!(open_menu(&session), None);
    }

    #[test]
    fn a_press_outside_an_open_menu_only_closes_it() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::Open(Menu::Style));
        drag(&mut session, point(600, 300), point(700, 300));

        assert_eq!(open_menu(&session), None);
        assert!(session.layers.shapes().is_empty());
        assert!(is_active(&session, PEN));
    }

    #[test]
    fn escape_closes_an_open_menu_before_dropping_the_tool() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::Open(Menu::Style));

        assert_eq!(session.key(Key::Escape, NO_MODIFIERS), Reaction::Continue);
        assert_eq!(open_menu(&session), None);
        assert!(is_active(&session, PEN));
    }

    #[test]
    fn opening_a_menu_repaints_only_the_toolbar_and_the_menu() {
        let mut session = selected();
        session.take_dirty();
        click(&mut session, Button::Open(Menu::Style));
        let toolbar = session.chrome().and_then(|chrome| chrome.toolbar_panel).unwrap();
        let painted = toolbar.union(open_menu(&session).unwrap());

        assert!(session.take_dirty().iter().all(|area| area.union(painted) == painted));
    }

    #[test]
    fn the_style_button_shows_the_color_and_the_nearest_size() {
        let mut session = selected();
        click(&mut session, Button::Color(3));
        click(&mut session, Button::Size(2));

        let style = session.chrome().map(|chrome| chrome.style);

        assert_eq!(style, Some(StylePreview { color: PALETTE[3], size: 2 }));
    }

    #[test]
    fn choosing_a_color_or_a_size_keeps_the_style_menu_open_until_a_press_outside() {
        let mut session = selected();
        click(&mut session, PEN);
        click(&mut session, Button::Color(3));
        click(&mut session, Button::Size(2));

        assert!(open_menu(&session).is_some());
        assert!(is_active(&session, Button::Color(3)));
        assert!(is_active(&session, Button::Size(2)));

        let gap = open_menu(&session).map(|panel| point(panel.left + 1, panel.top + 1)).unwrap();
        drag(&mut session, gap, gap);

        assert!(open_menu(&session).is_some());

        drag(&mut session, point(600, 300), point(700, 300));

        assert_eq!(open_menu(&session), None);
        assert!(session.layers.shapes().is_empty());
    }

    #[test]
    fn the_palette_shows_the_picked_shapes_color_until_it_is_let_go() {
        let mut session = with_line();
        click(&mut session, Button::Color(3));
        session.key(Key::Escape, NO_MODIFIERS);
        drag(&mut session, point(600, 200), point(600, 200));

        assert!(is_active(&session, Button::Color(0)));
        assert!(!is_active(&session, Button::Color(3)));

        session.key(Key::Escape, NO_MODIFIERS);

        assert!(is_active(&session, Button::Color(3)));
    }

    #[test]
    fn the_wheel_thickens_the_picked_shape_and_leaves_the_tools_thickness_alone() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.wheel(2);

        assert_eq!(shape_bounds(&session), vec![drawn[0].inflated(1)]);

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);

        drag(&mut session, point(500, 350), point(700, 350));

        assert_eq!(shape_bounds(&session)[1], Rect::spanning(point(500, 350), point(700, 350)).inflated(4));
    }

    fn drag_holding_shift(session: &mut CaptureSession, from: Point, to: Point) {
        session.press(from, SHIFT);
        session.move_to(to, SHIFT);
        session.release();
    }

    #[test]
    fn shift_lays_the_dragged_end_of_a_picked_line_on_the_nearest_eighth_of_a_turn() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        drag_holding_shift(&mut session, point(700, 200), point(700, 300));

        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(650, 350)).inflated(4)]);
    }

    #[test]
    fn shift_squares_a_rectangle_and_lays_a_line_on_the_nearest_eighth_of_a_turn() {
        let mut session = selected();
        click(&mut session, Button::Tool(Tool::Stroke(Stroke::Rectangle)));
        drag_holding_shift(&mut session, point(500, 200), point(600, 250));
        click(&mut session, LINE);
        drag_holding_shift(&mut session, point(500, 400), point(700, 420));
        let [square, line] = shape_bounds(&session)[..] else { panic!("two shapes") };

        assert_eq!(square, Rect::spanning(point(500, 200), point(600, 300)).inflated(4));
        assert_eq!(line, Rect::spanning(point(500, 400), point(700, 400)).inflated(4));
    }

    #[test]
    fn shift_with_an_arrow_key_nudges_the_picked_shape_ten_pixels() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.key(Key::Left, SHIFT);

        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(-10, 0))]);
    }

    #[test]
    fn arrow_keys_nudge_the_picked_shape_instead_of_the_selection() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);
        session.key(Key::Right, NO_MODIFIERS);
        session.key(Key::Down, NO_MODIFIERS);

        assert_eq!(shape_bounds(&session), vec![drawn[0].translated(point(1, 1))]);
        assert_eq!(session.selection(), Some(AREA));
    }

    #[test]
    fn a_picked_line_has_a_handle_on_each_end_and_dragging_one_moves_only_that_end() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        let drawn = shape_bounds(&session);

        assert_eq!(outlines(&session).0, None);
        assert_eq!(picked_handles(&session).len(), 2);

        drag(&mut session, point(701, 199), point(700, 300));

        assert_eq!(shape_bounds(&session), vec![Rect::spanning(point(500, 200), point(700, 300)).inflated(4)]);

        session.key(Key::Z, CONTROL);

        assert_eq!(shape_bounds(&session), drawn);
    }

    #[test]
    fn a_swatch_recolors_the_picked_shape_and_undo_brings_its_color_back() {
        let mut session = with_line();
        drag(&mut session, point(600, 200), point(600, 200));
        click(&mut session, Button::Color(3));

        assert_eq!(colors(&session), vec![PALETTE[3]]);

        session.key(Key::Z, CONTROL);

        assert_eq!(colors(&session), vec![PALETTE[0]]);
    }

    const BADGE: Button = Button::Tool(Tool::Badge);

    fn place(session: &mut CaptureSession, at: Point) {
        session.press(at, NO_MODIFIERS);
        session.release();
    }

    fn numbers(session: &CaptureSession) -> Vec<Option<usize>> {
        session.shapes().map(|shape| shape.number()).collect()
    }

    fn badges_at(xs: &[i32]) -> CaptureSession {
        let mut session = selected();
        session.key(Key::N, NO_MODIFIERS);
        xs.iter().for_each(|x| place(&mut session, point(*x, 200)));

        session
    }

    #[test]
    fn n_picks_the_badge_tool_and_each_click_places_the_next_number_where_it_is_let_go() {
        let mut session = badges_at(&[500]);
        drag(&mut session, point(600, 200), point(700, 300));

        assert!(is_active(&session, BADGE));
        assert_eq!(numbers(&session), vec![Some(1), Some(2)]);
        assert!(session.shapes().nth(1).is_some_and(|badge| badge.is_hit(point(700, 300), 0)));
        assert_eq!(session.shapes().next().map(|badge| badge.bounds().width()), Some(30));
    }

    #[test]
    fn deleting_a_badge_renumbers_and_repaints_the_ones_after_it() {
        let mut session = badges_at(&[500, 600, 700]);
        place(&mut session, point(600, 200));
        session.take_dirty();
        session.key(Key::Delete, NO_MODIFIERS);

        assert_eq!(numbers(&session), vec![Some(1), Some(2)]);
        assert!(session.take_dirty().iter().any(|area| area.contains(point(700, 200))));

        session.key(Key::Z, CONTROL);

        assert_eq!(numbers(&session), vec![Some(1), Some(2), Some(3)]);
    }

    #[test]
    fn undoing_a_badge_gives_its_number_to_the_next_click() {
        let mut session = badges_at(&[500, 600]);
        session.key(Key::Z, CONTROL);
        place(&mut session, point(800, 200));

        assert_eq!(numbers(&session), vec![Some(1), Some(2)]);
    }
}
