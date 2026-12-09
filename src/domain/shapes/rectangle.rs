use super::{Canvas, Ink, Shape, reach, span::Span};
use crate::domain::geometry::{Point, Rect};

pub struct Rectangle {
    span: Span,
    ink: Ink,
}

impl Rectangle {
    pub fn new(at: Point, ink: Ink) -> Rectangle {
        Rectangle { span: Span::starting_at(at), ink }
    }
}

impl Shape for Rectangle {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to;

        before.union(self.bounds())
    }

    fn bounds(&self) -> Rect {
        self.span.area().inflated(reach(self.ink))
    }

    fn is_visible(&self) -> bool {
        !self.span.area().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        canvas.stroke_rectangle(self.span.area(), self.ink);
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
    fn a_flat_rectangle_is_not_kept() {
        let mut rectangle = Rectangle::new(point(10, 10), ink(2));
        rectangle.extend(point(90, 10));

        assert!(!rectangle.is_visible());
    }
}
