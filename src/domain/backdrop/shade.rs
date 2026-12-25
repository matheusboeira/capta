use std::f32::consts::SQRT_2;

use crate::domain::geometry::{Point, Rect};

pub const FARTHEST_SPREADS: f32 = 3.5;

const HALF_A_PIXEL: f32 = 0.5;
const TIGHT: Cast = Cast { fall: 3.0, spread: 4.0, strength: 0.22 };
const SOFT: Cast = Cast { fall: 24.0, spread: 30.0, strength: 0.5 };
const TAIL_SLOPE: f32 = 0.470_47;
const TAIL: [f32; 3] = [0.348_024_2, -0.095_879_8, 0.747_855_6];

struct Cast {
    fall: f32,
    spread: f32,
    strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    area: Rect,
    radius: f32,
}

pub struct Shade {
    card: Card,
    force: f32,
    origin: Point,
    columns: Vec<f32>,
    rows: Vec<f32>,
    near: Rect,
}

impl Card {
    pub fn new(area: Rect, radius: i32) -> Card {
        let most = area.width().min(area.height()) / 2;

        Card { area, radius: radius.min(most) as f32 }
    }

    pub fn radius(self) -> i32 {
        self.radius as i32
    }

    pub fn coverage(self, at: Point) -> f32 {
        (HALF_A_PIXEL - self.distance(at, 0.0)).clamp(0.0, 1.0)
    }

    pub fn area(self) -> Rect {
        self.area
    }

    pub fn gap(self, at: Point) -> f32 {
        self.distance(at, 0.0).max(0.0)
    }

    pub fn shadow(self, at: Point, fall: f32, spread: f32) -> f32 {
        softened(self.distance(at, fall), spread)
    }

    pub fn distance(self, at: Point, fall: f32) -> f32 {
        let past = |place: i32, start: i32, length: i32, moved: f32| {
            let half = length as f32 / 2.0;

            (place as f32 + HALF_A_PIXEL - moved - start as f32 - half).abs() - half + self.radius
        };

        let across = past(at.x, self.area.left, self.area.width(), 0.0);
        let down = past(at.y, self.area.top, self.area.height(), fall);

        let (beside, below) = (across.max(0.0), down.max(0.0));

        (beside * beside + below * below).sqrt() + across.max(down).min(0.0) - self.radius
    }
}

impl Shade {
    pub fn new(card: Card, force: f32, canvas: Rect) -> Shade {
        let Rect { left, top, right, bottom } = card.area;
        let lit = |place: i32, start: i32, end: i32, fall: f32| {
            let place = place as f32 + HALF_A_PIXEL - fall;

            share_below((place - start as f32) / SOFT.spread) - share_below((place - end as f32) / SOFT.spread)
        };

        Shade {
            card,
            force,
            origin: canvas.origin(),
            near: card.area.inflated((TIGHT.fall + FARTHEST_SPREADS * TIGHT.spread) as i32 + 1),
            columns: (canvas.left..canvas.right).map(|x| lit(x, left, right, 0.0)).collect(),
            rows: (canvas.top..canvas.bottom).map(|y| lit(y, top, bottom, SOFT.fall)).collect(),
        }
    }

    pub fn light_left(&self, at: Point) -> f32 {
        let soft = self.columns[(at.x - self.origin.x) as usize] * self.rows[(at.y - self.origin.y) as usize];
        let kept = |cast: Cast, share: f32| 1.0 - cast.strength * self.force * share;

        if !self.near.contains(at) {
            return kept(SOFT, soft);
        }

        kept(SOFT, soft) * kept(TIGHT, self.card.shadow(at, TIGHT.fall, TIGHT.spread))
    }
}

pub fn softened(distance: f32, spread: f32) -> f32 {
    let spreads = distance / spread;

    if spreads > FARTHEST_SPREADS {
        return 0.0;
    }

    share_below(-spreads)
}

fn share_below(spreads: f32) -> f32 {
    let far = spreads.abs() / SQRT_2;
    let near = 1.0 / (1.0 + TAIL_SLOPE * far);
    let [first, second, third] = TAIL;
    let tail = near * (first + near * (second + near * third)) * (-far * far).exp() / 2.0;

    if spreads < 0.0 { tail } else { 1.0 - tail }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { left: 100, top: 100, right: 500, bottom: 300 };
    const CANVAS: Rect = Rect { left: 0, top: 0, right: 600, bottom: 420 };

    fn at(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn the_card_covers_its_middle_and_not_the_tip_of_a_round_corner() {
        let (round, square) = (Card::new(AREA, 12), Card::new(AREA, 0));

        assert_eq!([round, square].map(|card| card.coverage(at(300, 200))), [1.0, 1.0]);
        assert_eq!([round, square].map(|card| card.coverage(at(100, 100))), [0.0, 1.0]);
        assert_eq!([round, square].map(|card| card.coverage(at(99, 200))), [0.0, 0.0]);
        assert_eq!(round.coverage(at(112, 100)), 1.0);
    }

    #[test]
    fn a_corner_larger_than_the_picture_stops_at_half_of_its_smaller_side() {
        let small = Rect { right: 120, bottom: 110, ..AREA };

        assert_eq!(Card::new(small, 40).radius(), 5);
    }

    #[test]
    fn the_shadow_falls_below_and_fades_away_from_the_card() {
        let shade = Shade::new(Card::new(AREA, 12), 0.6, CANVAS);
        let (below, above, far) = (at(300, 304), at(300, 95), at(300, 419));

        assert!(shade.light_left(below) < shade.light_left(above));
        assert!(shade.light_left(above) < 1.0);
        assert!(shade.light_left(far) > 0.99);
        assert!(shade.light_left(at(0, 0)) > 0.999);
    }

    #[test]
    fn no_force_leaves_no_shadow() {
        let shade = Shade::new(Card::new(AREA, 12), 0.0, CANVAS);

        assert_eq!(shade.light_left(at(300, 304)), 1.0);
    }

    #[test]
    fn the_share_below_follows_the_bell_curve() {
        for (spreads, share) in [(0.0, 0.5), (1.0, 0.841_3), (-1.0, 0.158_7), (3.0, 0.998_7)] {
            assert!((share_below(spreads) - share).abs() < 0.001, "{spreads}");
        }
    }
}
