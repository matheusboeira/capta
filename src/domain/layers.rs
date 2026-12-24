use std::rc::Rc;

use super::{
    assembly::{Assembly, Reassembled},
    backdrop::Backdrop,
    geometry::{Point, Rect},
    history::History,
    shapes::Shape,
};

pub type Layer = Rc<dyn Shape>;

#[derive(Default)]
pub struct Layers {
    history: History<Sketch>,
    nudged: Option<Nudged>,
    saved: Option<Sketch>,
}

#[derive(Clone, Default)]
struct Sketch {
    shapes: Vec<Layer>,
    area: Option<Rect>,
    backdrop: Option<Backdrop>,
    assembly: Assembly,
}

impl Sketch {
    fn is_same_as(&self, other: &Sketch) -> bool {
        let shapes = self.shapes.iter().zip(&other.shapes);

        self.area == other.area
            && self.backdrop == other.backdrop
            && self.assembly == other.assembly
            && self.shapes.len() == other.shapes.len()
            && shapes.into_iter().all(|(first, second)| Rc::ptr_eq(first, second))
    }
}

enum Nudged {
    Area,
    Backdrop,
    Spacing,
    Moved(Layer),
    Thickened(Layer),
    Recolored(Layer),
}

impl Nudged {
    fn is_continued_by(&self, next: &Nudged) -> bool {
        match (self, next) {
            (Nudged::Area, Nudged::Area)
            | (Nudged::Backdrop, Nudged::Backdrop)
            | (Nudged::Spacing, Nudged::Spacing) => true,
            (Nudged::Moved(last), Nudged::Moved(next))
            | (Nudged::Thickened(last), Nudged::Thickened(next))
            | (Nudged::Recolored(last), Nudged::Recolored(next)) => Rc::ptr_eq(last, next),
            _ => false,
        }
    }
}

impl Layers {
    pub fn starting_with(shapes: Vec<Layer>, area: Option<Rect>, backdrop: Option<Backdrop>) -> Layers {
        Layers {
            history: History::starting_at(Sketch { shapes, area, backdrop, ..Sketch::default() }),
            nudged: None,
            saved: None,
        }
    }

    pub fn starting_as(self, assembly: Assembly) -> Layers {
        Layers {
            history: History::starting_at(Sketch { assembly, ..self.history.current().clone() }),
            ..self
        }
    }

    pub fn keep_as_saved(&mut self) {
        self.saved = Some(self.history.current().clone());
    }

    pub fn is_saved(&self) -> bool {
        self.saved.as_ref().is_some_and(|saved| saved.is_same_as(self.history.current()))
    }

    pub fn shapes(&self) -> &[Layer] {
        &self.history.current().shapes
    }

    pub fn area(&self) -> Option<Rect> {
        self.history.current().area
    }

    pub fn backdrop(&self) -> Option<Backdrop> {
        self.history.current().backdrop
    }

    pub fn assembly(&self) -> &Assembly {
        &self.history.current().assembly
    }

    pub fn is_empty(&self) -> bool {
        self.shapes().is_empty() && self.backdrop().is_none() && self.assembly().is_as_it_came()
    }

    pub fn rearrange(&mut self, next: Reassembled, area: Option<Rect>) {
        let next = self.rearranged(next, area);
        self.record(next);
    }

    pub fn space(&mut self, next: Reassembled, area: Option<Rect>) {
        let next = self.rearranged(next, area);
        self.keep_nudge(next, Nudged::Spacing, Nudged::Spacing);
    }

    pub fn put_on(&mut self, backdrop: Option<Backdrop>) {
        if backdrop == self.backdrop() {
            return;
        }

        let next = Sketch { backdrop, ..self.history.current().clone() };
        self.keep_nudge(next, Nudged::Backdrop, Nudged::Backdrop);
    }

    pub fn choose(&mut self, area: Option<Rect>) {
        if area == self.area() {
            return;
        }

        let next = Sketch { area, ..self.history.current().clone() };

        if self.is_first_area() {
            *self = Layers::starting_with(next.shapes, area, next.backdrop).starting_as(next.assembly);
            return;
        }

        self.record(next);
    }

    pub fn nudge_area(&mut self, area: Option<Rect>) {
        if area == self.area() {
            return;
        }

        let next = Sketch { area, ..self.history.current().clone() };
        self.keep_nudge(next, Nudged::Area, Nudged::Area);
    }

    pub fn add(&mut self, shape: Layer) {
        self.edit(|layers| layers.push(shape));
    }

    pub fn remove(&mut self, layer: &Layer) -> Vec<Rect> {
        self.edit(|layers| layers.retain(|kept| !Rc::ptr_eq(kept, layer)))
    }

    pub fn replace(&mut self, layer: &Layer, by: Layer) {
        self.edit(replacing(layer, by));
    }

    pub fn replace_all(&mut self, pairs: Vec<(Layer, Layer)>) {
        self.edit(|layers| pairs.into_iter().for_each(|(layer, by)| replacing(&layer, by)(layers)));
    }

    pub fn add_all(&mut self, shapes: Vec<Layer>) -> Vec<Rect> {
        self.edit(|layers| layers.extend(shapes))
    }

    pub fn bring_to_front(&mut self, chosen: &[Layer]) -> Vec<Rect> {
        self.reorder(chosen, |staying, moving| [staying, moving].concat())
    }

    pub fn send_to_back(&mut self, chosen: &[Layer]) -> Vec<Rect> {
        self.reorder(chosen, |staying, moving| [moving, staying].concat())
    }

    pub fn in_order(&self, chosen: &[Layer]) -> Vec<Layer> {
        self.shapes().iter().filter(|layer| holds(chosen, layer)).cloned().collect()
    }

    pub fn remove_all(&mut self, doomed: &[Layer]) -> Vec<Rect> {
        self.edit(|layers| layers.retain(|kept| !holds(doomed, kept)))
    }

    pub fn nudge(&mut self, layer: &Layer, by: Layer) {
        self.adjust(layer, by, Nudged::Moved);
    }

    pub fn thicken(&mut self, layer: &Layer, by: Layer) {
        self.adjust(layer, by, Nudged::Thickened);
    }

    pub fn recolor(&mut self, layer: &Layer, by: Layer) {
        self.recolor_all(vec![(Rc::clone(layer), by)]);
    }

    pub fn recolor_all(&mut self, pairs: Vec<(Layer, Layer)>) {
        let Some((from, to)) = pairs.first().cloned() else {
            return;
        };

        let (next, _) = self.edited(|layers| pairs.into_iter().for_each(|(layer, by)| replacing(&layer, by)(layers)));
        self.keep_nudge(next, Nudged::Recolored(from), Nudged::Recolored(to));
    }

    pub fn end_step(&mut self) {
        self.nudged = None;
    }

    pub fn next_number(&self) -> usize {
        self.shapes().iter().filter(|layer| layer.number().is_some()).count() + 1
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

    fn reorder(&mut self, chosen: &[Layer], arrange: fn(Vec<Layer>, Vec<Layer>) -> Vec<Layer>) -> Vec<Rect> {
        let (moving, staying): (Vec<Layer>, Vec<Layer>) =
            self.shapes().iter().cloned().partition(|layer| holds(chosen, layer));
        let arranged = arrange(staying, moving);

        if arranged.iter().zip(self.shapes()).all(|(first, second)| Rc::ptr_eq(first, second)) {
            return Vec::new();
        }

        self.edit(|layers| *layers = arranged)
    }

    fn edit(&mut self, change: impl FnOnce(&mut Vec<Layer>)) -> Vec<Rect> {
        let (next, changed) = self.edited(change);
        self.record(next);

        changed
    }

    fn edited(&self, change: impl FnOnce(&mut Vec<Layer>)) -> (Sketch, Vec<Rect>) {
        let mut shapes = self.shapes().to_vec();
        change(&mut shapes);
        renumber(&mut shapes);
        let changed = changed_bounds(self.shapes(), &shapes);

        (Sketch { shapes, ..self.history.current().clone() }, changed)
    }

    fn rearranged(&self, next: Reassembled, area: Option<Rect>) -> Sketch {
        let Reassembled { assembly, mut shapes } = next;
        renumber(&mut shapes);

        Sketch { shapes, area, assembly, ..self.history.current().clone() }
    }

    fn record(&mut self, next: Sketch) {
        self.history.record(next);
        self.nudged = None;
    }

    fn adjust(&mut self, layer: &Layer, by: Layer, kind: fn(Layer) -> Nudged) {
        if Rc::ptr_eq(layer, &by) {
            return;
        }

        let (next, _) = self.edited(replacing(layer, Rc::clone(&by)));
        self.keep_nudge(next, kind(Rc::clone(layer)), kind(by));
    }

    fn keep_nudge(&mut self, next: Sketch, from: Nudged, to: Nudged) {
        let is_going_on = self.nudged.as_ref().is_some_and(|last| last.is_continued_by(&from));
        let keep: [fn(&mut History<Sketch>, Sketch); 2] = [History::record, History::amend];
        keep[usize::from(is_going_on)](&mut self.history, next);
        self.nudged = Some(to);
    }

    fn walking(&mut self, step: impl FnOnce(&mut History<Sketch>)) -> Vec<Rect> {
        let before = self.shapes().to_vec();
        step(&mut self.history);
        self.nudged = None;

        changed_bounds(&before, self.shapes())
    }

    fn is_first_area(&self) -> bool {
        self.area().is_none() && !self.can_undo() && !self.can_redo()
    }
}

pub fn is_same(first: Option<&Layer>, second: Option<&Layer>) -> bool {
    match (first, second) {
        (Some(first), Some(second)) => Rc::ptr_eq(first, second),
        (None, None) => true,
        _ => false,
    }
}

fn replacing(layer: &Layer, by: Layer) -> impl FnOnce(&mut Vec<Layer>) {
    move |layers| {
        let found = layers.iter_mut().find(|kept| Rc::ptr_eq(kept, layer));
        found.into_iter().for_each(|kept| *kept = Rc::clone(&by));
    }
}

fn renumber(layers: &mut [Layer]) {
    let numbered = layers.iter_mut().filter(|layer| layer.number().is_some());
    let misnumbered = numbered.zip(1..).filter(|(layer, number)| layer.number() != Some(*number));

    for (layer, number) in misnumbered {
        let renumbered = layer.with_number(number).map_or_else(|| Rc::clone(layer), Rc::from);
        *layer = renumbered;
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
        Badge, PALETTE, Stroke,
        tests::{ink, no_measure, point},
    };

    fn line(from: Point, to: Point) -> Layer {
        let mut shape = Stroke::Line.start(from, ink(2));
        shape.extend(to);

        Rc::from(shape)
    }

    #[test]
    fn what_was_saved_stays_saved_until_it_changes_and_again_when_undone_back_to_it() {
        let mut layers = Layers::default();
        layers.add(line(point(0, 0), point(100, 0)));

        assert!(!layers.is_saved());

        layers.keep_as_saved();
        let saved = layers.is_saved();
        layers.add(line(point(0, 50), point(100, 50)));
        let after_a_change = layers.is_saved();
        layers.undo();

        assert_eq!([saved, after_a_change, layers.is_saved()], [true, false, true]);
    }

    #[test]
    fn drawings_go_to_the_front_or_the_back_keeping_their_order_and_a_move_that_changes_nothing_is_no_step() {
        let mut layers = Layers::default();
        let [first, second, third] = [0, 50, 100].map(|y| line(point(0, y), point(100, y)));
        [&first, &second, &third].into_iter().for_each(|layer| layers.add(Rc::clone(layer)));
        let is_order = |layers: &Layers, wanted: [&Layer; 3]| {
            layers.shapes().iter().zip(wanted).all(|(kept, wanted)| Rc::ptr_eq(kept, wanted))
        };

        layers.bring_to_front(&[Rc::clone(&first), Rc::clone(&second)]);
        let in_front = is_order(&layers, [&third, &first, &second]);
        let unchanged = layers.send_to_back(&[Rc::clone(&third)]);
        layers.send_to_back(&[Rc::clone(&second)]);
        let behind = is_order(&layers, [&second, &third, &first]);
        layers.undo();
        layers.undo();

        assert!(in_front && behind && unchanged.is_empty());
        assert!(is_order(&layers, [&first, &second, &third]));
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
    fn the_first_area_starts_the_history_and_the_next_ones_are_steps() {
        let first = Rect { left: 0, top: 0, right: 10, bottom: 10 };
        let second = Rect { left: 20, top: 0, right: 30, bottom: 10 };
        let mut layers = Layers::default();
        layers.choose(Some(first));

        assert!(!layers.can_undo());

        layers.choose(Some(second));
        layers.undo();

        assert_eq!(layers.area(), Some(first));
        assert!(!layers.can_undo());
    }

    #[test]
    fn shapes_kept_from_before_stay_when_everything_since_is_undone() {
        let kept = line(point(0, 0), point(100, 0));
        let mut layers = Layers::starting_with(vec![Rc::clone(&kept)], None, None);
        layers.add(line(point(50, -50), point(50, 50)));
        layers.undo();
        layers.undo();

        assert_eq!(layers.shapes().len(), 1);
        assert!(is_same(layers.shapes().first(), Some(&kept)));
        assert!(!layers.can_undo());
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

    fn badge(at: Point, layers: &Layers) -> Layer {
        Rc::new(Badge::new(at, layers.next_number(), PALETTE[0], 20))
    }

    fn numbers(layers: &Layers) -> Vec<Option<usize>> {
        layers.shapes().iter().map(|layer| layer.number()).collect()
    }

    #[test]
    fn badges_count_up_past_other_shapes_and_close_the_gap_when_one_is_removed() {
        let mut layers = Layers::default();
        let first = badge(point(10, 10), &layers);
        layers.add(Rc::clone(&first));
        layers.add(line(point(0, 0), point(100, 0)));
        let second = badge(point(50, 10), &layers);
        layers.add(Rc::clone(&second));
        let third = badge(point(90, 10), &layers);
        layers.add(Rc::clone(&third));

        assert_eq!(numbers(&layers), vec![Some(1), None, Some(2), Some(3)]);
        assert_eq!(layers.remove(&second), vec![second.bounds(), third.bounds(), third.bounds()]);
        assert_eq!(numbers(&layers), vec![Some(1), None, Some(2)]);
        assert_eq!(layers.next_number(), 3);

        layers.undo();

        assert_eq!(numbers(&layers), vec![Some(1), None, Some(2), Some(3)]);
        assert!(is_same(layers.shapes().get(3), Some(&third)));
    }

    #[test]
    fn a_backdrop_is_one_step_while_it_is_pulled_and_undo_takes_it_off() {
        let mut layers = Layers::default();
        let pulled = |margin: i32| Some(Backdrop { margin, ..Backdrop::default() });
        layers.put_on(pulled(16));
        layers.end_step();
        [17, 18, 19].into_iter().for_each(|margin| layers.put_on(pulled(margin)));

        assert!(layers.backdrop() == pulled(19) && !layers.is_empty());

        layers.undo();

        assert_eq!(layers.backdrop(), pulled(16));

        layers.undo();

        assert!(layers.is_empty() && !layers.can_undo());

        layers.redo();

        assert_eq!(layers.backdrop(), pulled(16));
    }

    #[test]
    fn a_backdrop_changed_after_saving_is_not_saved() {
        let mut layers = Layers::default();
        layers.put_on(Some(Backdrop::default()));
        layers.keep_as_saved();

        assert!(layers.is_saved());

        layers.put_on(None);

        assert!(!layers.is_saved());
    }
}
