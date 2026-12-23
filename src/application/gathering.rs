use std::rc::Rc;

use crate::domain::{
    geometry::{Point, Rect},
    layers::Layer,
};

#[derive(Default)]
pub struct Gathering {
    group: Vec<Layer>,
    marquee: Option<Marquee>,
    moving: Option<Moving>,
}

#[derive(Clone, Copy)]
struct Marquee {
    from: Point,
    to: Point,
}

struct Moving {
    grab: Point,
    previews: Vec<Layer>,
}

impl Marquee {
    fn area(self) -> Rect {
        Rect::spanning(self.from, self.to)
    }
}

impl Gathering {
    pub fn group(&self) -> &[Layer] {
        &self.group
    }

    pub fn is_empty(&self) -> bool {
        self.group.is_empty()
    }

    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    pub fn gather(&mut self, group: Vec<Layer>) -> Vec<Rect> {
        let before = self.clear();
        self.group = group;

        before.into_iter().chain(self.outlines()).collect()
    }

    pub fn clear(&mut self) -> Vec<Rect> {
        let shown: Vec<Rect> = self.outlines().into_iter().chain(self.marquee()).collect();
        *self = Gathering::default();

        shown
    }

    pub fn start_marquee(&mut self, at: Point) {
        self.marquee = Some(Marquee { from: at, to: at });
    }

    pub fn stretch_to(&mut self, at: Point) -> Vec<Rect> {
        let Some(marquee) = self.marquee.as_mut() else {
            return Vec::new();
        };

        let before = marquee.area();
        marquee.to = at;

        vec![before, marquee.area()]
    }

    pub fn marquee(&self) -> Option<Rect> {
        self.marquee.map(Marquee::area)
    }

    pub fn close_marquee(&mut self) -> Option<Rect> {
        self.marquee.take().map(Marquee::area)
    }

    pub fn grab(&mut self, at: Point) {
        self.moving = Some(Moving { grab: at, previews: self.group.clone() });
    }

    pub fn grabbed_at(&self) -> Option<Point> {
        self.moving.as_ref().map(|moving| moving.grab)
    }

    pub fn show_moved(&mut self, previews: Vec<Layer>) -> Vec<Rect> {
        let before = self.outlines();
        let Some(moving) = self.moving.as_mut() else {
            return Vec::new();
        };

        moving.previews = previews;

        before.into_iter().chain(self.outlines()).collect()
    }

    pub fn drop(&mut self) -> Option<Vec<(Layer, Layer)>> {
        let moved = self.moving.take()?.previews;
        let pairs = self.group.iter().cloned().zip(moved.iter().cloned());
        let changed: Vec<(Layer, Layer)> = pairs.filter(|(before, after)| !Rc::ptr_eq(before, after)).collect();
        self.group = moved;

        (!changed.is_empty()).then_some(changed)
    }

    pub fn shown<'a>(&'a self, layer: &'a Layer) -> &'a Layer {
        let index = self.group.iter().position(|kept| Rc::ptr_eq(kept, layer));
        let preview = self.moving.as_ref().zip(index).map(|(moving, index)| &moving.previews[index]);

        preview.unwrap_or(layer)
    }

    pub fn bounds(&self) -> Option<Rect> {
        self.current().iter().map(|layer| layer.outlined()).reduce(Rect::union)
    }

    pub fn each(&self) -> Vec<Rect> {
        self.current().iter().map(|layer| layer.outlined()).collect()
    }

    pub fn each_at_rest(&self) -> Vec<Rect> {
        if self.has_moved() {
            return Vec::new();
        }

        self.each()
    }

    pub fn start(&self) -> Option<Rect> {
        self.group.iter().map(|layer| layer.outlined()).reduce(Rect::union)
    }

    fn outlines(&self) -> Vec<Rect> {
        self.current().iter().map(|layer| layer.bounds()).chain(self.bounds()).collect()
    }

    fn has_moved(&self) -> bool {
        let Some(moving) = &self.moving else {
            return false;
        };

        moving.previews.iter().zip(&self.group).any(|(preview, kept)| !Rc::ptr_eq(preview, kept))
    }

    fn current(&self) -> &[Layer] {
        self.moving.as_ref().map_or(&self.group, |moving| &moving.previews)
    }
}

pub fn toggled(chosen: &[Layer], layer: Layer) -> Vec<Layer> {
    if holds(chosen, &layer) {
        return chosen.iter().filter(|kept| !Rc::ptr_eq(kept, &layer)).cloned().collect();
    }

    [chosen, &[layer]].concat()
}

pub fn touched_by(area: Rect, layers: &[Layer]) -> Vec<Layer> {
    let is_touched = |layer: &&Layer| area.intersection(layer.outlined()).is_some();

    layers.iter().filter(is_touched).cloned().collect()
}

fn holds(layers: &[Layer], wanted: &Layer) -> bool {
    layers.iter().any(|layer| Rc::ptr_eq(layer, wanted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{
        Stroke,
        tests::{ink, point},
    };

    fn line(from: Point, to: Point) -> Layer {
        let mut shape = Stroke::Line.start(from, ink(2));
        shape.extend(to);

        Rc::from(shape)
    }

    #[test]
    fn a_marquee_takes_the_shapes_it_touches_even_in_part() {
        let inside = line(point(10, 10), point(40, 40));
        let across = line(point(50, 50), point(150, 50));
        let away = line(point(300, 300), point(400, 300));
        let area = Rect { left: 0, top: 0, right: 100, bottom: 100 };

        let taken = touched_by(area, &[Rc::clone(&inside), Rc::clone(&across), away]);

        assert_eq!(taken.len(), 2);
        assert!(Rc::ptr_eq(&taken[0], &inside) && Rc::ptr_eq(&taken[1], &across));
    }

    #[test]
    fn toggling_adds_a_shape_once_and_takes_it_out_the_second_time() {
        let (first, second) = (line(point(0, 0), point(10, 0)), line(point(0, 20), point(10, 20)));
        let both = toggled(&[Rc::clone(&first)], Rc::clone(&second));

        assert_eq!(both.len(), 2);
        assert!(Rc::ptr_eq(&toggled(&both, second)[0], &first));
    }

    #[test]
    fn a_moved_group_hands_over_each_shape_with_its_new_version() {
        let mut gathering = Gathering::default();
        let shapes = vec![line(point(0, 0), point(10, 0)), line(point(0, 20), point(10, 20))];
        gathering.gather(shapes.clone());
        gathering.grab(point(5, 5));
        let moved = vec![line(point(0, 30), point(10, 30)), Rc::clone(&shapes[1])];
        gathering.show_moved(moved.clone());

        assert!(Rc::ptr_eq(gathering.shown(&shapes[0]), &moved[0]));

        let pairs = gathering.drop().unwrap();

        assert_eq!(pairs.len(), 1);
        assert!(Rc::ptr_eq(&pairs[0].0, &shapes[0]));
        assert!(Rc::ptr_eq(&gathering.group()[0], &moved[0]));
    }
}
