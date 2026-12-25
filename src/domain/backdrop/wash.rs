use super::{Paint, oklab::Oklab};
use crate::domain::geometry::{Point, Rect, Size};

const OPAQUE: u32 = 0xFF00_0000;
const MOST_STEPS: usize = 1024;
const STEPS_IN_A_PIXEL: f32 = 4.0;
const EIGHTH_OF_A_TURN: f32 = 45.0;
const HALF_A_PIXEL: f32 = 0.5;
const HALF_A_STEP: f32 = 0.5;

pub struct Wash {
    pixels: Vec<u32>,
    start: f32,
    across: f32,
    down: f32,
}

impl Wash {
    pub fn new(paint: Paint, canvas: Rect) -> Wash {
        let Paint::Gradient { ends, turn } = paint else {
            return Wash::still(paint);
        };

        let (from, to) = (Oklab::of(ends[0]), Oklab::of(ends[1]));
        let Size { width, height } = canvas.size();
        let (sine, cosine) = (turn as f32 * EIGHTH_OF_A_TURN).to_radians().sin_cos();
        let length = (width as f32 * sine).abs() + (height as f32 * cosine).abs();
        let steps = ((length * STEPS_IN_A_PIXEL) as usize).clamp(2, MOST_STEPS);
        let share = |step: usize| step as f32 / (steps - 1) as f32;
        let (across, down) = (sine / length, -cosine / length);
        let middle_x = canvas.left as f32 + width as f32 / 2.0 - HALF_A_PIXEL;
        let middle_y = canvas.top as f32 + height as f32 / 2.0 - HALF_A_PIXEL;

        Wash {
            pixels: (0..steps).map(|step| OPAQUE | from.mixed(to, share(step)).color().number()).collect(),
            start: 0.5 - middle_x * across - middle_y * down,
            across,
            down,
        }
    }

    pub fn pixel(&self, at: Point) -> u32 {
        let share = self.start + at.x as f32 * self.across + at.y as f32 * self.down;
        let last = self.pixels.len() - 1;

        self.pixels[((share * last as f32 + HALF_A_STEP) as usize).min(last)]
    }

    fn still(paint: Paint) -> Wash {
        Wash {
            pixels: vec![OPAQUE | paint.first().number()],
            start: 0.0,
            across: 0.0,
            down: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{Color, PALETTE};

    const CANVAS: Rect = Rect { left: -50, top: 20, right: 150, bottom: 120 };

    fn color_at(turn: i32, x: i32, y: i32) -> Color {
        let ends = [PALETTE[0], PALETTE[3]];

        Color::from_bgra(Wash::new(Paint::Gradient { ends, turn }, CANVAS).pixel(Point { x, y }))
    }

    fn is_near(one: Color, other: Color) -> bool {
        let channels = [(one.red, other.red), (one.green, other.green), (one.blue, other.blue)];

        channels.into_iter().all(|(one, other)| one.abs_diff(other) <= 3)
    }

    #[test]
    fn a_gradient_runs_from_corner_to_corner_and_each_eighth_of_a_turn_moves_its_start() {
        assert!(is_near(color_at(3, -50, 20), PALETTE[0]));
        assert!(is_near(color_at(3, 149, 119), PALETTE[3]));
        assert!(is_near(color_at(2, -50, 119), PALETTE[0]));
        assert!(is_near(color_at(4, 149, 20), PALETTE[0]));
        assert!(is_near(color_at(7, 149, 119), PALETTE[0]));
    }

    #[test]
    fn a_plain_paint_is_the_same_everywhere() {
        let wash = Wash::new(Paint::Plain(PALETTE[2]), CANVAS);

        assert_eq!(wash.pixel(CANVAS.origin()), wash.pixel(Point { x: 900, y: -900 }));
        assert_eq!(Color::from_bgra(wash.pixel(Point::default())), PALETTE[2]);
    }
}
