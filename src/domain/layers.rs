use std::rc::Rc;

use super::{
    geometry::{Point, Rect},
    history::History,
    shapes::Shape,
};

pub type Layer = Rc<dyn Shape>;

#[derive(Default)]
pub struct Layers {
    history: History<Vec<Layer>>,
}

impl Layers {
    pub fn shapes(&self) -> &[Layer] {
        self.history.current()
    }

    pub fn add(&mut self, shape: Layer) {
        self.edit(|layers| layers.push(shape));
    }

    pub fn remove(&mut self, layer: &Layer) {
        self.edit(|layers| layers.retain(|kept| !Rc::ptr_eq(kept, layer)));
    }

    pub fn replace(&mut self, layer: &Layer, by: Layer) {
        self.edit(|layers| {
            let found = layers.iter_mut().find(|kept| Rc::ptr_eq(kept, layer));
            found.into_iter().for_each(|kept| *kept = Rc::clone(&by));
        });
    }

    pub fn at(&self, point: Point, slop: i32) -> Option<Layer> {
        self.shapes().iter().rev().find(|layer| layer.is_hit(point, slop)).cloned()
    }

    pub fn undo(&mut self) -> Vec<Rect> {
        self.walking(History::undo)
    }

    pub fn redo(&mut self) -> Vec<Rect> {
        self.walking(History::redo)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    fn edit(&mut self, change: impl FnOnce(&mut Vec<Layer>)) {
        let mut next = self.shapes().to_vec();
        change(&mut next);
        self.history.record(next);
    }

    fn walking(&mut self, step: impl FnOnce(&mut History<Vec<Layer>>)) -> Vec<Rect> {
        let before = self.shapes().to_vec();
        step(&mut self.history);

        changed_bounds(&before, self.shapes())
    }
}

pub fn is_same(first: Option<&Layer>, second: Option<&Layer>) -> bool {
    match (first, second) {
        (Some(first), Some(second)) => Rc::ptr_eq(first, second),
        (None, None) => true,
        _ => false,
    }
}

fn changed_bounds(before: &[Layer], after: &[Layer]) -> Vec<Rect> {
    let gone = before.iter().filter(|layer| !holds(after, layer));
    let arrived = after.iter().filter(|layer| !holds(before, layer));

    gone.chain(arrived).map(|layer| layer.bounds()).collect()
}

fn holds(layers: &[Layer], wanted: &Layer) -> bool {
    layers.iter().any(|layer| Rc::ptr_eq(layer, wanted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{
        Stroke,
        tests::{ink, no_measure, point},
    };

    fn line(from: Point, to: Point) -> Layer {
        let mut shape = Stroke::Line.start(from, ink(2));
        shape.extend(to);

        Rc::from(shape)
    }

    #[test]
    fn the_topmost_shape_under_the_point_is_found() {
        let mut layers = Layers::default();
        let below = line(point(0, 0), point(100, 0));
        let above = line(point(50, -50), point(50, 50));
        layers.add(Rc::clone(&below));
        layers.add(Rc::clone(&above));

        assert!(is_same(layers.at(point(50, 0), 2).as_ref(), Some(&above)));
        assert!(is_same(layers.at(point(10, 0), 2).as_ref(), Some(&below)));
        assert!(layers.at(point(10, 30), 2).is_none());
    }

    #[test]
    fn replacing_and_removing_are_undone_one_step_at_a_time() {
        let mut layers = Layers::default();
        let original = line(point(0, 0), point(100, 0));
        let moved: Layer = Rc::from(original.reshaped(original.bounds().translated(point(0, 50)), &no_measure));
        layers.add(Rc::clone(&original));
        layers.replace(&original, Rc::clone(&moved));
        layers.remove(&moved);

        assert!(layers.shapes().is_empty());
        assert_eq!(layers.undo(), vec![moved.bounds()]);
        assert_eq!(layers.undo(), vec![moved.bounds(), original.bounds()]);
        assert!(is_same(layers.shapes().first(), Some(&original)));
        assert_eq!(layers.redo(), vec![original.bounds(), moved.bounds()]);
    }
}
