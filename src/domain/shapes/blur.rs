use super::notation::{Notation, Words, noted};
use super::{Canvas, Color, Ink, Measure, Shape, Stroke, Thickening, Tool, span::Span};
use crate::domain::geometry::{Point, Rect};

const RADIUS_PER_WIDTH: i32 = 2;
const MINIMUM_RADIUS: i32 = 2;

#[derive(Clone)]
pub struct Blur {
    span: Span,
    radius: i32,
}

impl Blur {
    pub fn read(words: &mut Words<'_>) -> Option<Box<dyn Shape>> {
        Some(Box::new(Blur { span: Span::read(words)?, radius: i32::read(words)? }))
    }

    pub fn new(at: Point, ink: Ink) -> Blur {
        Blur {
            span: Span::starting_at(at),
            radius: (ink.width * RADIUS_PER_WIDTH).max(MINIMUM_RADIUS),
        }
    }
}

impl Shape for Blur {
    fn extend(&mut self, to: Point) -> Rect {
        let before = self.bounds();
        self.span.to = to;

        before.union(self.bounds())
    }

    fn constrained(&self, to: Point) -> Point {
        self.span.squared(to)
    }

    fn bounds(&self) -> Rect {
        self.span.area()
    }

    fn is_visible(&self) -> bool {
        !self.span.area().is_empty()
    }

    fn draw(&self, canvas: &mut dyn Canvas) {
        canvas.blur(self.span.area(), self.radius);
    }

    fn is_hit(&self, at: Point, slop: i32) -> bool {
        self.bounds().inflated(slop).contains(at)
    }

    fn recolored(&self, _color: Color) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn color(&self) -> Option<Color> {
        None
    }

    fn hides(&self) -> bool {
        true
    }

    fn tool(&self) -> Tool {
        Tool::Stroke(Stroke::Blur)
    }

    fn thickness(&self) -> Option<i32> {
        Some(self.radius / RADIUS_PER_WIDTH)
    }

    fn thickened(&self, by: Thickening, _measure: Measure<'_>) -> Box<dyn Shape> {
        let radius = by.stroke.times(RADIUS_PER_WIDTH).stepped(self.radius, by.steps);

        Box::new(Blur { radius, ..self.clone() })
    }

    fn reshaped(&self, to: Rect, _measure: Measure<'_>) -> Box<dyn Shape> {
        Box::new(Blur { span: self.span.carried(to), ..self.clone() })
    }

    fn noted(&self) -> Option<String> {
        noted("blur", &[&self.span, &self.radius])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{
        Sizes,
        tests::{Drawn, drawing_of, ink, no_measure, point},
    };

    const STROKE_SIZES: Sizes = Sizes { step: 2, least: 1, most: 20 };

    fn blur_from(from: Point, to: Point, width: i32) -> Blur {
        let mut blur = Blur::new(from, ink(width));
        blur.extend(to);

        blur
    }

    #[test]
    fn the_radius_grows_with_the_thickness_and_never_vanishes() {
        let thick = blur_from(point(30, 10), point(10, 40), 5);

        assert_eq!(drawing_of(&thick), vec![Drawn::Blurred(Rect { left: 10, top: 10, right: 30, bottom: 40 }, 10)]);
        assert_eq!(Blur::new(point(0, 0), ink(0)).radius, MINIMUM_RADIUS);
    }

    #[test]
    fn an_area_without_height_is_not_kept() {
        assert!(!blur_from(point(10, 10), point(90, 10), 3).is_visible());
    }

    #[test]
    fn a_thicker_blur_spreads_further_over_the_same_area() {
        let blur = blur_from(point(10, 10), point(60, 40), 4);
        let thickening = Thickening {
            steps: 1,
            stroke: STROKE_SIZES,
            text: STROKE_SIZES,
            badge: STROKE_SIZES,
            zoom: STROKE_SIZES,
        };
        let thicker = blur.thickened(thickening, &no_measure);

        assert_eq!(drawing_of(thicker.as_ref()), vec![Drawn::Blurred(blur.bounds(), 12)]);
    }
}
