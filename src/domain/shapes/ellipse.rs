use std::f32::consts::TAU;

use super::notation::{Notation, Words, noted};
use super::{
    Canvas, Color, Extra, Extras, FILL_OPACITY, Ink, Measure, Shape, Stroke, Thickening, Tool, is_near_path, reach,
    span::Span, thicker,
};
use crate::domain::geometry::{Point, Rect, Vector};

const OUTLINE_SEGMENTS: u16 = 64;
const HALF: f32 = 2.0;

#[derive(Clone)]
pub struct Ellipse {
    span: Span,
    ink: Ink,
    extras: Extras,
}

impl Ellipse {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Ellipse {
            span: Span::read(words)?,
            ink: Ink::read(words)?,
            extras: Extras::read(words)?,
        }))
    }

    pub fn new(at: Point, ink: Ink) -> Ellipse {
        Ellipse { span: Span::starting_at(at), ink, extras: Extras::NONE }
    }
}

impl Shape for Ellipse {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to;

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        self.span.squared(to)
    }

    fn bounds(&self) -> Rect {
        self.span.area().inflated(reach(self.ink))
    }

    fn is_visible(&self) -> bool {
        !self.span.area().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        if self.extras.has(Extra::Filled) {
            canvas.tint_oval(self.span.area(), self.ink.color, FILL_OPACITY);
        }

        canvas.stroke_ellipse(self.span.area(), self.ink);
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        is_near_path(&outline(self.span.area()), at, reach(self.ink) + slop)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Ellipse { ink: Ink { color, ..self.ink }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.ink.color)
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Ellipse)
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.ink.width)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Ellipse { ink: thicker(self.ink, by), ..self.clone() })
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Ellipse {
            span: self.span.carried(to.deflated(reach(self.ink))),
            ..self.clone()
        })
    }

    fn extras(&self) -> Option<Extras> {
        Some(self.extras)
    }

    fn with_extras(&self, extras: Extras) -> Option<Box<dyn Shape>> {
        Some(Box::new(Ellipse { extras, ..self.clone() }))
    }

    fn noted(&self) -> Option<String> {
        noted("ellipse", &[&self.span, &self.ink, &self.extras])
    }
}

fn outline(area: Rect) -> Vec<Point> {
    let center = Vector {
        x: (area.left + area.right) as f32 / HALF,
        y: (area.top + area.bottom) as f32 / HALF,
    };

    let radii = Vector {
        x: area.width() as f32 / HALF,
        y: area.height() as f32 / HALF,
    };

    let around = (0..=OUTLINE_SEGMENTS).map(|step| {
        let angle = TAU * f32::from(step) / f32::from(OUTLINE_SEGMENTS);

        Vector {
            x: center.x + radii.x * angle.cos(),
            y: center.y + radii.y * angle.sin(),
        }
        .rounded()
    });

    around.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, drawing_of, ink, point};

    fn dragged(from: Point, to: Point) -> Ellipse {
        let mut ellipse = Ellipse::new(from, ink(2));
        ellipse.extend(to);

        ellipse
    }

    #[test]
    fn an_ellipse_dragged_backwards_draws_in_the_same_box() {
        let area = Rect { left: 10, top: 20, right: 50, bottom: 40 };

        assert_eq!(drawing_of(&dragged(point(50, 40), point(10, 20))), vec![Drawn::Ellipse(area, ink(2))]);
    }

    #[test]
    fn a_filled_ellipse_is_tinted_with_its_own_color_under_its_outline() {
        let area = Rect { left: 10, top: 20, right: 50, bottom: 40 };
        let filled = dragged(point(10, 20), point(50, 40)).with_extras(Extras::NONE.toggled(Extra::Filled)).unwrap();

        assert_eq!(
            drawing_of(filled.as_ref()),
            vec![Drawn::TintedOval(area, ink(2).color, FILL_OPACITY), Drawn::Ellipse(area, ink(2))]
        );
    }

    #[test]
    fn only_the_outline_is_hit_so_shapes_can_be_drawn_inside() {
        let ellipse = dragged(point(0, 0), point(100, 60));

        assert!(ellipse.is_hit(point(100, 30), 0));
        assert!(ellipse.is_hit(point(50, 1), 0));
        assert!(ellipse.is_hit(point(15, 54), 2));
        assert!(!ellipse.is_hit(point(50, 30), 2));
        assert!(!ellipse.is_hit(point(98, 58), 2));
    }

    #[test]
    fn shift_turns_it_into_a_circle_and_a_click_leaves_nothing() {
        let ellipse = Ellipse::new(point(10, 10), ink(2));

        assert_eq!(ellipse.constrained(point(70, 30)), point(70, 70));
        assert!(!ellipse.is_visible());
        assert!(!dragged(point(10, 10), point(90, 10)).is_visible());
    }
}
