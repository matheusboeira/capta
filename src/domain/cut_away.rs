use super::{
    assembly::{Assembly, translated},
    geometry::Point,
    layers::Layer,
    shapes::Measure,
};

#[derive(Clone, Default)]
pub struct CutAway {
    pub corner: Point,
    pub left_out: Vec<Layer>,
    pub assembly: Assembly,
}

impl CutAway {
    pub fn undone(&self, shapes: &[Layer], measure: Measure<'_>) -> Vec<Layer> {
        let back_in_place = shapes.iter().map(|shape| translated(shape, self.corner, measure));
        let all: Vec<Layer> = self.left_out.iter().cloned().chain(back_in_place).collect();

        self.assembly.with_every_strip_back(&all, measure)
    }

    pub fn joins_others(&self) -> bool {
        self.assembly.joint().pieces().iter().any(|piece| piece.source > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        assembly::Strip,
        geometry::{Rect, Size},
        joint::{Joint, Piece},
        shapes::{Ink, PALETTE, Stroke},
    };

    const NO_TEXT: Measure<'static> = &|_, _| Size { width: 0, height: 0 };

    fn line_at(top: i32) -> Layer {
        let mut line = Stroke::Line.start(Point { x: 10, y: top }, Ink { color: PALETTE[0], width: 2, opacity: 255 });
        line.extend(Point { x: 60, y: top });

        line.into()
    }

    fn middles(shapes: &[Layer]) -> Vec<Point> {
        shapes.iter().map(|shape| shape.bounds().center()).collect()
    }

    fn page() -> Assembly {
        let from = Rect { left: 0, top: 0, right: 200, bottom: 300 };

        Assembly::of(Joint::of(Piece { from, ..Piece::default() }))
    }

    #[test]
    fn undoing_a_crop_puts_its_drawings_back_in_place_with_the_ones_left_out() {
        let crop = CutAway {
            corner: Point { x: 30, y: 40 },
            left_out: vec![line_at(10)],
            assembly: page(),
        };

        assert_eq!(middles(&crop.undone(&[line_at(60)], NO_TEXT)), [Point { x: 35, y: 10 }, Point { x: 65, y: 100 }]);
        assert!(!crop.joins_others());
    }

    #[test]
    fn undoing_a_strip_moves_the_drawings_under_it_down_again() {
        let below = [line_at(200)];
        let taken = page().without(Strip { top: 100, bottom: 150 }, &below, NO_TEXT).unwrap();
        let cut = CutAway { assembly: taken.assembly, ..CutAway::default() };

        assert_eq!(middles(&taken.shapes), [Point { x: 35, y: 150 }]);
        assert_eq!(middles(&cut.undone(&taken.shapes, NO_TEXT)), middles(&below));
    }
}
