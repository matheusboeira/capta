use std::rc::Rc;

use crate::domain::{
    geometry::Rect,
    input::Cursor,
    layers::{Layer, is_same},
    selection::Drag,
    shapes::Shape,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    Frame(Drag),
    End(usize),
    Pointer,
}

impl Grab {
    pub fn cursor(self) -> Cursor {
        match self {
            Grab::Frame(drag) => drag.cursor(),
            Grab::End(_) | Grab::Pointer => Cursor::Crosshair,
        }
    }
}

#[derive(Default)]
pub struct Picking {
    picked: Option<Layer>,
    hovered: Option<Layer>,
    editing: Option<Editing>,
}

struct Editing {
    grab: Grab,
    preview: Layer,
}

impl Picking {
    pub fn picked(&self) -> Option<&Layer> {
        self.picked.as_ref()
    }

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    pub fn grabbed(&self) -> Option<Grab> {
        self.editing.as_ref().map(|editing| editing.grab)
    }

    pub fn cursor(&self) -> Option<Cursor> {
        self.editing.as_ref().map(|editing| editing.grab.cursor())
    }

    pub fn hover(&mut self, layer: Option<Layer>) -> Vec<Rect> {
        if is_same(self.hovered.as_ref(), layer.as_ref()) {
            return Vec::new();
        }

        let before = std::mem::replace(&mut self.hovered, layer);

        before.iter().chain(&self.hovered).map(|layer| layer.bounds()).collect()
    }

    pub fn pick(&mut self, layer: Layer) -> Vec<Rect> {
        let before = self.picked.replace(Rc::clone(&layer));
        self.forget_hover_of(before.as_ref());

        before.iter().chain([&layer]).map(|layer| layer.bounds()).collect()
    }

    fn forget_hover_of(&mut self, replaced: Option<&Layer>) {
        self.hovered.take_if(|hovered| is_same(replaced, Some(hovered)));
    }

    pub fn grab(&mut self, grab: Grab) {
        self.editing = self.picked.clone().map(|preview| Editing { grab, preview });
    }

    pub fn drag_to(&mut self, reshape: impl FnOnce(&Layer, Grab) -> Layer) -> Vec<Rect> {
        let (Some(editing), Some(picked)) = (self.editing.as_mut(), self.picked.as_ref()) else {
            return Vec::new();
        };

        let before = editing.preview.bounds();
        editing.preview = reshape(picked, editing.grab);

        vec![before, editing.preview.bounds()]
    }

    pub fn drop(&mut self) -> Option<(Layer, Layer)> {
        let moved = self.editing.take()?.preview;
        let original = self.picked.replace(Rc::clone(&moved))?;
        self.forget_hover_of(Some(&original));

        (!Rc::ptr_eq(&original, &moved)).then_some((original, moved))
    }

    pub fn clear(&mut self) -> Vec<Rect> {
        let shown = [self.picked_bounds(), self.hovered_bounds()];
        *self = Picking::default();

        shown.into_iter().flatten().collect()
    }

    pub fn shown<'a>(&'a self, layer: &'a Layer) -> &'a (dyn Shape + 'static) {
        let editing = self.editing.as_ref().filter(|_| is_same(self.picked.as_ref(), Some(layer)));

        editing.map_or(layer.as_ref(), |editing| editing.preview.as_ref())
    }

    pub fn current(&self) -> Option<&Layer> {
        let preview = self.editing.as_ref().map(|editing| &editing.preview);

        preview.or(self.picked.as_ref())
    }

    pub fn picked_bounds(&self) -> Option<Rect> {
        self.current().map(|layer| layer.bounds())
    }

    pub fn hovered_bounds(&self) -> Option<Rect> {
        let hovered = self.hovered.as_ref().filter(|layer| !is_same(self.picked.as_ref(), Some(layer)));

        hovered.map(|layer| layer.outlined())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Point,
        shapes::{
            Stroke,
            tests::{ink, no_measure, point},
        },
    };

    const GRAB: Grab = Grab::Frame(Drag::Move {
        grab: Point { x: 50, y: 0 },
        start: Rect { left: 0, top: 0, right: 0, bottom: 0 },
    });

    fn line() -> Layer {
        let mut shape = Stroke::Line.start(point(0, 0), ink(2));
        shape.extend(point(100, 0));

        Rc::from(shape)
    }

    #[test]
    fn dragging_a_picked_shape_previews_it_and_dropping_hands_both_versions_over() {
        let mut picking = Picking::default();
        let original = line();
        picking.pick(Rc::clone(&original));
        picking.grab(GRAB);
        let repainted =
            picking.drag_to(|layer, _| Rc::from(layer.reshaped(layer.bounds().translated(point(0, 30)), &no_measure)));

        assert_eq!(repainted, vec![original.bounds(), original.bounds().translated(point(0, 30))]);
        assert_eq!(picking.shown(&original).bounds(), original.bounds().translated(point(0, 30)));

        let (before, after) = picking.drop().unwrap();

        assert!(Rc::ptr_eq(&before, &original));
        assert!(is_same(picking.picked(), Some(&after)));
        assert!(!picking.is_editing());
    }

    #[test]
    fn a_click_on_a_picked_shape_without_moving_records_nothing() {
        let mut picking = Picking::default();
        picking.pick(line());
        picking.grab(GRAB);

        assert!(picking.drop().is_none());
        assert!(picking.picked().is_some());
    }

    #[test]
    fn changing_the_picked_shape_drops_the_hover_outline_of_its_old_version() {
        let mut picking = Picking::default();
        let shape = line();
        picking.hover(Some(Rc::clone(&shape)));
        picking.pick(Rc::clone(&shape));
        picking.pick(Rc::from(shape.reshaped(shape.bounds().translated(point(0, 30)), &no_measure)));

        assert_eq!(picking.hovered_bounds(), None);
    }

    #[test]
    fn the_picked_shape_shows_no_hover_outline_and_clearing_forgets_both() {
        let mut picking = Picking::default();
        let shape = line();
        picking.hover(Some(Rc::clone(&shape)));

        assert_eq!(picking.hovered_bounds(), Some(shape.bounds()));

        picking.pick(Rc::clone(&shape));

        assert_eq!(picking.hovered_bounds(), None);
        assert_eq!(picking.clear(), vec![shape.bounds()]);
        assert!(picking.picked().is_none());
    }
}
