use super::notation::{Notation, Words, noted};
use super::{
    Canvas, Color, Extra, Extras, FILL_OPACITY, Ink, Measure, Shape, Stroke, Thickening, Tool, is_near_path, reach,
    span::Span, thicker,
};
use crate::domain::geometry::{Point, Rect};

const CORNER_PER_WIDTH: i32 = 2;
const SMALLEST_CORNER: i32 = 6;

const OUTLINES: [Outline; 2] = [
    |canvas, area, _, ink| canvas.stroke_rectangle(area, ink),
    |canvas, area, radius, ink| canvas.stroke_rounded(area, radius, ink),
];

type Outline = fn(&mut dyn Canvas, Rect, i32, Ink);

#[derive(Clone)]
pub struct Rectangle {
    span: Span,
    ink: Ink,
    extras: Extras,
}

impl Rectangle {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Rectangle {
            span: Span::read(words)?,
            ink: Ink::read(words)?,
            extras: Extras::read(words)?,
        }))
    }

    pub fn new(at: Point, ink: Ink) -> Rectangle {
        Rectangle { span: Span::starting_at(at), ink, extras: Extras::NONE }
    }

    fn radius(&self) -> i32 {
        let is_rounded = self.extras.has(Extra::Rounded);

        [0, self.ink.width * CORNER_PER_WIDTH + SMALLEST_CORNER][usize::from(is_rounded)]
    }
}

impl Shape for Rectangle {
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
        let (area, radius) = (self.span.area(), self.radius());

        if self.extras.has(Extra::Filled) {
            canvas.tint_box(area, radius, self.ink.color, FILL_OPACITY);
        }

        OUTLINES[usize::from(self.extras.has(Extra::Rounded))](canvas, area, radius, self.ink);
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        let [top_left, top_right, bottom_right, bottom_left] = self.span.area().corners();
        let outline = [top_left, top_right, bottom_right, bottom_left, top_left];

        is_near_path(&outline, at, reach(self.ink) + slop)
    }

    fn recolored(&self, color: Color) -> Box<dyn Shape> {
        Box::new(Rectangle { ink: Ink { color, ..self.ink }, ..self.clone() })
    }

    fn color(&self) -> Option<Color> {
        Some(self.ink.color)
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Rectangle)
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.ink.width)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Rectangle { ink: thicker(self.ink, by), ..self.clone() })
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Rectangle {
            span: self.span.carried(to.deflated(reach(self.ink))),
            ..self.clone()
        })
    }

    fn extras(&self) -> Option<Extras> {
        Some(self.extras)
    }

    fn with_extras(&self, extras: Extras) -> Option<Box<dyn Shape>> {
        Some(Box::new(Rectangle { extras, ..self.clone() }))
    }

    fn noted(&self) -> Option<String> {
        noted("rectangle", &[&self.span, &self.ink, &self.extras])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::tests::{Drawn, drawing_of, ink, point};

    #[test]
    fn a_rectangle_dragged_backwards_draws_the_same_area() {
        let mut rectangle = Rectangle::new(point(50, 40), ink(2));
        rectangle.extend(point(10, 20));

        assert_eq!(
            drawing_of(&rectangle),
            vec![Drawn::Rectangle(Rect { left: 10, top: 20, right: 50, bottom: 40 }, ink(2))]
        );
    }

    #[test]
    fn a_filled_rectangle_is_tinted_with_its_own_color_under_its_outline() {
        let mut rectangle = Rectangle::new(point(10, 20), ink(2));
        rectangle.extend(point(50, 40));
        let filled = rectangle.with_extras(Extras::NONE.toggled(Extra::Filled)).unwrap();
        let area = Rect { left: 10, top: 20, right: 50, bottom: 40 };

        assert_eq!(
            drawing_of(filled.as_ref()),
            vec![Drawn::TintedBox(area, 0, ink(2).color, FILL_OPACITY), Drawn::Rectangle(area, ink(2))]
        );
    }

    #[test]
    fn rounded_corners_grow_with_the_line() {
        let mut rectangle = Rectangle::new(point(10, 20), ink(4));
        rectangle.extend(point(90, 80));
        let rounded = rectangle.with_extras(Extras::NONE.toggled(Extra::Rounded)).unwrap();
        let both = rectangle.with_extras(Extras::NONE.toggled(Extra::Rounded).toggled(Extra::Filled)).unwrap();
        let area = Rect { left: 10, top: 20, right: 90, bottom: 80 };

        assert_eq!(drawing_of(rounded.as_ref()), vec![Drawn::RoundedRectangle(area, 14, ink(4))]);
        assert_eq!(drawing_of(both.as_ref())[0], Drawn::TintedBox(area, 14, ink(4).color, FILL_OPACITY));
    }

    #[test]
    fn a_flat_rectangle_is_not_kept() {
        let mut rectangle = Rectangle::new(point(10, 10), ink(2));
        rectangle.extend(point(90, 10));

        assert!(!rectangle.is_visible());
    }
}
