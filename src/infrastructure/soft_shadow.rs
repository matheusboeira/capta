use super::frame::Frame;
use crate::domain::geometry::{Point, Rect, Scale};

const BLUR_TO_SPREAD: f32 = 0.5;
const STEEPNESS: f32 = 1.702;
const PIXEL_MIDDLE: f32 = 0.5;
const ALPHA_SHIFT: u32 = 24;

#[derive(Clone, Copy)]
pub struct SoftShadow {
    pub drop: i32,
    pub blur: i32,
    pub opacity: f32,
}

impl SoftShadow {
    pub fn scaled(self, scale: Scale) -> SoftShadow {
        SoftShadow { drop: scale.px(self.drop), blur: scale.px(self.blur), ..self }
    }

    pub fn room(self) -> i32 {
        self.drop + self.blur
    }

    pub fn lay_on_blank(self, frame: &mut Frame, shape: Rect, radius: f32) {
        let below = shape.translated(Point { x: 0, y: self.drop });
        let spread = self.blur as f32 * BLUR_TO_SPREAD;
        let hidden = shape.deflated(radius.ceil() as i32);

        frame.repaint(frame.bounds(), Point::default(), |at, _| {
            if hidden.contains(at) {
                return 0;
            }

            let covered = 1.0 / (1.0 + (STEEPNESS * distance_to(below, radius, at) / spread).exp());

            ((self.opacity * covered * f32::from(u8::MAX)).round() as u32) << ALPHA_SHIFT
        });
    }
}

fn distance_to(shape: Rect, radius: f32, at: Point) -> f32 {
    let past = |at: i32, start: i32, end: i32| {
        let middle = (start + end) as f32 / 2.0;

        (at as f32 + PIXEL_MIDDLE - middle).abs() - (end - start) as f32 / 2.0 + radius
    };

    let (x, y) = (past(at.x, shape.left, shape.right), past(at.y, shape.top, shape.bottom));

    (x.max(0.0).powi(2) + y.max(0.0).powi(2)).sqrt() + x.max(y).min(0.0) - radius
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHADOW: SoftShadow = SoftShadow { drop: 6, blur: 18, opacity: 0.4 };
    const SHAPE: Rect = Rect { left: 40, top: 40, right: 200, bottom: 100 };

    fn darkness(x: i32, y: i32) -> u32 {
        let mut frame = Frame::blank(SHAPE.inflated(40).size()).unwrap();
        SHADOW.lay_on_blank(&mut frame, SHAPE, 14.0);

        frame.pixel(Point { x, y }).unwrap() >> ALPHA_SHIFT
    }

    #[test]
    fn a_soft_shadow_is_half_as_dark_on_its_edge_and_fades_away_from_it() {
        let below = [100, 106, 112, 118, 124, 130].map(|y| darkness(120, y));

        assert!(below.is_sorted_by(|one, next| one > next), "{below:?}");
        assert!((45..=56).contains(&below[1]), "{below:?}");
        assert!(below[5] <= 2, "{below:?}");
    }

    #[test]
    fn a_soft_shadow_falls_below_its_shape() {
        assert!(darkness(120, 39) < darkness(120, 100));
        assert_eq!(darkness(30, 76), darkness(209, 76));
    }
}
