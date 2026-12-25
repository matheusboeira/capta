use std::rc::Rc;

use super::{
    geometry::{Point, Rect, Size},
    joint::{Joint, Laid, Piece},
    layers::Layer,
    shapes::{Measure, Stroke, Tool},
};

const STRETCHED_BY_A_CUT: [Tool; 7] = [
    Tool::Stroke(Stroke::Line),
    Tool::Stroke(Stroke::Arrow),
    Tool::Stroke(Stroke::Rectangle),
    Tool::Stroke(Stroke::Ellipse),
    Tool::Stroke(Stroke::Pixelate),
    Tool::Stroke(Stroke::Blur),
    Tool::Stroke(Stroke::Spotlight),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Strip {
    pub top: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seam {
    #[default]
    Bare,
    Torn,
    Dashed,
}

#[derive(Clone)]
struct Cut {
    strip: Strip,
    hidden: Vec<(usize, Layer)>,
}

#[derive(Clone, Default)]
pub struct Assembly {
    joint: Joint,
    cuts: Vec<Cut>,
    seam: Seam,
}

pub struct Reassembled {
    pub assembly: Assembly,
    pub shapes: Vec<Layer>,
}

impl Strip {
    pub fn spanning(first: i32, second: i32) -> Strip {
        Strip { top: first.min(second), bottom: first.max(second) }
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn moved_inside(self, by: i32, page: i32) -> Strip {
        let top = (self.top + by).min(page - self.height()).max(0);

        Strip { top, bottom: top + self.height() }
    }

    pub fn contains(self, row: i32) -> bool {
        (self.top..self.bottom).contains(&row)
    }

    pub fn across(self, area: Rect) -> Rect {
        Rect { top: self.top, bottom: self.bottom, ..area }
    }

    fn meets(self, other: Strip) -> bool {
        self.top <= other.bottom && other.top <= self.bottom
    }

    fn holds(self, frame: Rect) -> bool {
        self.top <= frame.top && frame.bottom <= self.bottom
    }

    fn gone_before(self, row: i32) -> i32 {
        (row - self.top).clamp(0, self.height())
    }
}

impl PartialEq for Assembly {
    fn eq(&self, other: &Assembly) -> bool {
        let is_marked_alike = self.seam == other.seam || !self.has_cuts();

        self.joint == other.joint && is_marked_alike && self.strips().eq(other.strips())
    }
}

impl Assembly {
    pub fn of(joint: Joint) -> Assembly {
        Assembly { joint, ..Assembly::default() }
    }

    pub fn joint(&self) -> &Joint {
        &self.joint
    }

    pub fn seam(&self) -> Seam {
        self.seam
    }

    pub fn marked_with(&self, seam: Seam) -> Assembly {
        Assembly { seam, ..self.clone() }
    }

    pub fn has_cuts(&self) -> bool {
        !self.cuts.is_empty()
    }

    pub fn is_as_it_came(&self) -> bool {
        self.joint.is_alone() && !self.has_cuts()
    }

    pub fn settled(&self) -> Option<Joint> {
        self.with_cuts_taken_in().map(|joint| joint.with_each(|piece| Piece { from: piece.from, ..Piece::default() }))
    }

    pub fn taken_from(&self, source: usize) -> Assembly {
        let alone = self.joint.pieces().first().map(|piece| Piece { from: self.whole(), ..*piece }).unwrap_or_default();
        let joint = self.with_cuts_taken_in().unwrap_or_else(|| self.joint.holding(alone));

        Assembly {
            joint: joint.with_each(|piece| Piece { source, ..piece }),
            cuts: Vec::new(),
            seam: self.seam,
        }
    }

    pub fn shows_the_same_as(&self, other: &Assembly) -> bool {
        self.joint.laid() == other.joint.laid() && Assembly { joint: other.joint.clone(), ..self.clone() } == *other
    }

    fn with_cuts_taken_in(&self) -> Option<Joint> {
        let joint = self.joint.cut_into(&self.shown_spots());
        let laid = joint.laid();
        let is_alike = laid.size == self.size() && laid.spots.iter().all(|(piece, spot)| piece.from == *spot);

        (is_alike && !joint.is_alone()).then_some(joint)
    }

    pub fn strips(&self) -> impl Iterator<Item = Strip> {
        self.cuts.iter().map(|cut| cut.strip)
    }

    pub fn seams(&self) -> Vec<(i32, i32)> {
        self.strips().map(|strip| (self.shown(strip.top), strip.height())).collect()
    }

    pub fn size(&self) -> Size {
        let whole = self.joint.laid().size;

        Size { height: self.shown(whole.height), ..whole }
    }

    pub fn cards(&self) -> Vec<Rect> {
        self.shown_spots().into_iter().filter(|card| !card.is_empty()).collect()
    }

    pub fn kept_strips(&self) -> Vec<(Strip, i32)> {
        let height = self.joint.laid().size.height;
        let starts = [0].into_iter().chain(self.strips().map(|strip| strip.bottom));
        let ends = self.strips().map(|strip| strip.top).chain([height]);
        let kept = starts.zip(ends).map(|(top, bottom)| Strip { top, bottom });

        kept.filter(|strip| strip.height() > 0).map(|strip| (strip, self.shown(strip.top))).collect()
    }

    pub fn without(&self, strip: Strip, shapes: &[Layer], measure: Measure<'_>) -> Option<Reassembled> {
        if strip.height() <= 0 || strip.height() >= self.size().height {
            return None;
        }

        let wanted = Strip { top: self.below(strip.top), bottom: self.above(strip.bottom) };
        let (met, apart): (Vec<Cut>, Vec<Cut>) = self.cuts.iter().cloned().partition(|cut| cut.strip.meets(wanted));
        let (gone, staying): (Vec<_>, Vec<_>) =
            shapes.iter().enumerate().partition(|(_, shape)| strip.holds(shape.frame()));

        let to_the_whole = |(place, shape): (usize, &Layer)| {
            let row = shape.frame().top;

            (place, lowered(shape, self.below(row) - row, measure))
        };

        let grown = met.iter().map(|cut| cut.strip).fold(wanted, |whole, strip| Strip {
            top: whole.top.min(strip.top),
            bottom: whole.bottom.max(strip.bottom),
        });
        let hidden = met.into_iter().flat_map(|cut| cut.hidden).chain(gone.into_iter().map(to_the_whole)).collect();

        let mut cuts = [apart, vec![Cut { strip: grown, hidden }]].concat();
        cuts.sort_by_key(|cut| cut.strip.top);
        let assembly = Assembly { cuts, ..self.clone() };
        let shapes = staying.into_iter().map(|(_, shape)| self.carried_to(&assembly, shape, measure)).collect();

        Some(Reassembled { assembly, shapes })
    }

    pub fn restoring(&self, index: usize, shapes: &[Layer], measure: Measure<'_>) -> Option<Reassembled> {
        let mut cuts = self.cuts.clone();
        let restored = (index < cuts.len()).then(|| cuts.remove(index))?;
        let assembly = Assembly { cuts, ..self.clone() };
        let mut shapes: Vec<Layer> = shapes.iter().map(|shape| self.carried_to(&assembly, shape, measure)).collect();

        for (place, shape) in restored.hidden {
            let row = shape.frame().top;
            shapes.insert(place.min(shapes.len()), lowered(&shape, assembly.shown(row) - row, measure));
        }

        Some(Reassembled { assembly, shapes })
    }

    pub fn uncut(&self) -> Assembly {
        Assembly { cuts: Vec::new(), ..self.clone() }
    }

    pub fn with_every_strip_back(&self, shapes: &[Layer], measure: Measure<'_>) -> Vec<Layer> {
        let whole = Reassembled { assembly: self.clone(), shapes: shapes.to_vec() };
        let restored = std::iter::successors(Some(whole), |last| last.assembly.restoring(0, &last.shapes, measure));

        restored.last().map(|last| last.shapes).unwrap_or_default()
    }

    pub fn area_in(&self, next: &Assembly, area: Rect) -> Rect {
        let (before, after) = (self.whole(), next.whole());
        let carried = self.rows_in(next, area);

        let is_the_whole = area == before || carried.is_empty() || self.joint != next.joint;

        [carried, after][usize::from(is_the_whole)]
    }

    pub fn joined_as(&self, joint: Joint, shapes: &[Layer], measure: Measure<'_>) -> Reassembled {
        let (before, after) = (self.joint.laid(), joint.laid());
        let carried = |shape: &Layer| carried_between((&before, &after), shape, measure);
        let shapes = shapes.iter().filter_map(carried).collect();

        Reassembled { assembly: Assembly { joint, ..self.clone() }, shapes }
    }

    fn whole(&self) -> Rect {
        Rect::sized(Point::default(), self.size())
    }

    fn shown_spots(&self) -> Vec<Rect> {
        let shown = |(_, spot): (Piece, Rect)| Rect {
            top: self.shown(spot.top),
            bottom: self.shown(spot.bottom),
            ..spot
        };

        self.joint.laid().spots.into_iter().map(shown).collect()
    }

    fn shown(&self, row: i32) -> i32 {
        row - self.strips().map(|strip| strip.gone_before(row)).sum::<i32>()
    }

    fn below(&self, shown: i32) -> i32 {
        self.strips().fold(shown, |row, strip| row + strip.height() * i32::from(row >= strip.top))
    }

    fn above(&self, shown: i32) -> i32 {
        self.strips().fold(shown, |row, strip| row + strip.height() * i32::from(row > strip.top))
    }

    fn rows_in(&self, next: &Assembly, area: Rect) -> Rect {
        Rect {
            top: next.shown(self.below(area.top)),
            bottom: next.shown(self.above(area.bottom)),
            ..area
        }
    }

    fn carried_to(&self, next: &Assembly, shape: &Layer, measure: Measure<'_>) -> Layer {
        let frame = shape.frame();
        let carried = self.rows_in(next, frame);

        if carried.height() == frame.height() {
            return lowered(shape, carried.top - frame.top, measure);
        }

        if STRETCHED_BY_A_CUT.contains(&shape.tool()) && carried.height() > 0 {
            return Rc::from(shape.framed(carried, measure));
        }

        let middle = frame.center().y;

        lowered(shape, next.shown(self.below(middle)) - middle, measure)
    }
}

fn lowered(shape: &Layer, by: i32, measure: Measure<'_>) -> Layer {
    translated(shape, Point { x: 0, y: by }, measure)
}

pub(super) fn translated(shape: &Layer, by: Point, measure: Measure<'_>) -> Layer {
    if by == Point::default() {
        return Rc::clone(shape);
    }

    Rc::from(shape.reshaped(shape.bounds().translated(by), measure))
}

fn carried_between((before, after): (&Laid, &Laid), shape: &Layer, measure: Measure<'_>) -> Option<Layer> {
    let (piece, from) = before.nearest(shape.frame().center())?;
    let to = after.spot_of(piece)?;

    if from.size() == to.size() {
        return Some(translated(shape, to.origin().translated(from.origin().opposite()), measure));
    }

    let along = |place: i32, (start, length): (i32, i32), (next, room): (i32, i32)| {
        next + ((place - start) as f32 * room as f32 / length.max(1) as f32).round() as i32
    };
    let across = |x: i32| along(x, (from.left, from.width()), (to.left, to.width()));
    let down = |y: i32| along(y, (from.top, from.height()), (to.top, to.height()));
    let Rect { left, top, right, bottom } = shape.frame();
    let carried = Rect {
        left: across(left),
        top: down(top),
        right: across(right),
        bottom: down(bottom),
    };

    Some(Rc::from(shape.framed(carried, measure)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        joint::Arrangement,
        shapes::{
            Badge, PALETTE,
            tests::{ink, no_measure, point},
        },
    };

    const INK: i32 = 3;

    fn piece(source: usize, width: i32, height: i32) -> Piece {
        Piece {
            source,
            tile: source,
            from: Rect::sized(Point::default(), Size { width, height }),
        }
    }

    fn page() -> Assembly {
        Assembly::of(Joint::of(piece(0, 400, 1000)))
    }

    fn strip(top: i32, bottom: i32) -> Strip {
        Strip { top, bottom }
    }

    fn boxed(from: Point, to: Point) -> Layer {
        let mut shape = Stroke::Rectangle.start(from, ink(2));
        shape.extend(to);

        Rc::from(shape)
    }

    fn badge(at: Point) -> Layer {
        Rc::new(Badge::new(at, 20, PALETTE[0], 1))
    }

    fn rows(shapes: &[Layer]) -> Vec<(i32, i32)> {
        let without_ink = shapes.iter().map(|shape| shape.frame().deflated(INK));

        without_ink.map(|frame| (frame.top, frame.bottom)).collect()
    }

    fn cut(assembly: &Assembly, strip: Strip, shapes: &[Layer]) -> Reassembled {
        assembly.without(strip, shapes, &no_measure).unwrap()
    }

    #[test]
    fn a_strip_taken_out_closes_the_page_and_moves_what_is_below_it() {
        let above = boxed(point(10, 50), point(60, 90));
        let below = boxed(point(10, 500), point(60, 560));
        let Reassembled { assembly, shapes } = cut(&page(), strip(200, 300), &[above, below]);

        assert_eq!(assembly.size(), Size { width: 400, height: 900 });
        assert_eq!(assembly.kept_strips(), [(strip(0, 200), 0), (strip(300, 1000), 200)]);
        assert_eq!(rows(&shapes), [(50, 90), (400, 460)]);
        assert_eq!(assembly.seams(), [(200, 100)]);
    }

    #[test]
    fn a_drawing_inside_the_strip_leaves_with_it_and_comes_back_in_its_place() {
        let layers = [
            boxed(point(10, 50), point(60, 90)),
            boxed(point(10, 220), point(60, 280)),
            boxed(point(10, 500), point(60, 560)),
        ];
        let without = cut(&page(), strip(200, 300), &layers);
        let back = without.assembly.restoring(0, &without.shapes, &no_measure).unwrap();

        assert_eq!(rows(&without.shapes), [(50, 90), (400, 460)]);
        assert_eq!(rows(&back.shapes), [(50, 90), (220, 280), (500, 560)]);
        assert!(!back.assembly.has_cuts() && back.assembly == page());
        assert!(back.assembly.restoring(0, &back.shapes, &no_measure).is_none());
    }

    #[test]
    fn a_box_across_the_strip_gets_shorter_and_a_badge_keeps_its_size() {
        let layers = [boxed(point(10, 150), point(60, 400)), badge(point(100, 195))];
        let without = cut(&page(), strip(200, 300), &layers);
        let back = without.assembly.restoring(0, &without.shapes, &no_measure).unwrap();

        assert_eq!(rows(&without.shapes)[0], (150, 300));
        assert_eq!(without.shapes[1].bounds(), layers[1].bounds());
        assert_eq!(rows(&back.shapes)[0], (150, 400));
    }

    #[test]
    fn a_settled_picture_keeps_its_captures_apart_only_when_they_would_be_laid_in_the_same_places() {
        let joined = Assembly::of(Joint::of(piece(0, 400, 300)).with(piece(1, 200, 300)));
        let uneven = Assembly::of(Joint::of(piece(0, 400, 300)).with(piece(1, 200, 100)));
        let shorter = cut(&joined, strip(100, 200), &[]).assembly;
        let settled = shorter.settled().unwrap().laid();

        assert_eq!((settled.size, settled.spots.len()), (shorter.size(), 2));
        assert_eq!(settled.spots.iter().map(|(_, spot)| *spot).collect::<Vec<_>>(), shorter.cards());
        assert!(settled.spots.iter().all(|(piece, spot)| piece.source == 0 && piece.from == *spot));
        assert!(cut(&uneven, strip(0, 50), &[]).assembly.settled().is_none());
        assert!(page().settled().is_none());
    }

    #[test]
    fn strips_that_touch_become_one_and_come_back_together() {
        let hidden = boxed(point(10, 220), point(60, 280));
        let first = cut(&page(), strip(200, 300), &[hidden]);
        let around = cut(&first.assembly, strip(150, 250), &first.shapes);
        let beside = cut(&first.assembly, strip(200, 260), &first.shapes);
        let apart = cut(&first.assembly, strip(500, 600), &first.shapes);
        let back = around.assembly.restoring(0, &around.shapes, &no_measure).unwrap();

        assert_eq!(around.assembly.strips().collect::<Vec<_>>(), [strip(150, 350)]);
        assert_eq!(beside.assembly.strips().collect::<Vec<_>>(), [strip(200, 360)]);
        assert_eq!(apart.assembly.strips().collect::<Vec<_>>(), [strip(200, 300), strip(600, 700)]);
        assert_eq!(apart.assembly.seams(), [(200, 100), (500, 100)]);
        assert_eq!(rows(&back.shapes), [(220, 280)]);
    }

    #[test]
    fn the_whole_page_never_goes_away() {
        assert!(page().without(strip(0, 1000), &[], &no_measure).is_none());
        assert!(page().without(strip(10, 10), &[], &no_measure).is_none());
        assert_eq!(cut(&page(), strip(0, 999), &[]).assembly.size().height, 1);
    }

    #[test]
    fn the_chosen_area_follows_the_page_and_the_whole_page_stays_whole() {
        let next = cut(&page(), strip(0, 100), &[]).assembly;
        let whole = Rect::sized(Point::default(), page().size());
        let area = Rect { left: 10, top: 50, right: 300, bottom: 400 };

        assert_eq!(page().area_in(&next, whole).size(), next.size());
        assert_eq!(page().area_in(&next, area), Rect { top: 0, bottom: 300, ..area });
        assert_eq!(page().area_in(&next, Rect { bottom: 90, ..area }).size(), next.size());
        assert_eq!(next.area_in(&page(), page().area_in(&next, whole)), whole);
    }

    #[test]
    fn a_drawing_follows_the_capture_it_was_made_on() {
        let alone = Assembly::of(Joint::of(piece(0, 200, 100)));
        let drawing = boxed(point(20, 20), point(60, 40));
        let with_a_second = alone.joint().arranged(Arrangement::Row).with(piece(1, 100, 50));
        let joined = alone.joined_as(with_a_second.clone(), &[drawing], &no_measure);
        let turned = with_a_second.landing_at(piece(0, 200, 100), point(310, 50)).unwrap();
        let moved = with_a_second.moved(piece(0, 200, 100), turned);
        let after = joined.assembly.joined_as(moved, &joined.shapes, &no_measure);
        let even = joined.assembly.joined_as(with_a_second.evened(true), &joined.shapes, &no_measure);
        let gone = joined.assembly.joined_as(with_a_second.without(piece(0, 200, 100)), &joined.shapes, &no_measure);

        let sides = |all: &Reassembled| (all.shapes[0].frame().left, all.shapes[0].frame().right);

        assert_eq!(sides(&joined), (20 - INK, 60 + INK));
        assert_eq!(sides(&after), (136 - INK, 176 + INK));
        assert_eq!(sides(&even), (9, 32));
        assert!(gone.shapes.is_empty());
    }

    #[test]
    fn a_page_with_strips_out_becomes_one_capture_to_be_joined() {
        let without = cut(&page(), strip(200, 300), &[]).assembly;
        let flat = without.taken_from(7);

        assert_eq!(flat.size(), without.size());
        assert_eq!(flat.joint().pieces(), [Piece { source: 7, ..piece(0, 400, 900) }]);
        assert!(!flat.has_cuts());
    }

    #[test]
    fn each_joined_capture_is_a_card_and_a_strip_shortens_them() {
        let joint = Joint::of(piece(0, 200, 300)).with(piece(1, 100, 100));
        let joined = Assembly::of(joint);
        let without = cut(&joined, strip(50, 220), &[]).assembly;
        let sizes = |cards: Vec<Rect>| cards.iter().map(|card| card.size().height).collect::<Vec<_>>();

        assert_eq!(sizes(joined.cards()), [300, 100]);
        assert_eq!(sizes(without.cards()), [130]);
    }
}
