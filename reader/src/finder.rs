use rten::Model;
use rten_tensor::{NdTensor, prelude::*};

use crate::{
    Failure,
    area::Area,
    operations::known_operations,
    picture::{CHANNELS, Picture},
};

const MODEL: &[u8] = include_bytes!("../models/find.onnx");
const SIDE_STEP: usize = 32;
const MEANS: [f32; CHANNELS] = [0.485, 0.456, 0.406];
const SPREADS: [f32; CHANNELS] = [0.229, 0.224, 0.225];
const BRIGHTEST: f32 = 255.0;
const LEAST_CERTAINTY: f32 = 0.3;
const LEAST_MEAN_CERTAINTY: f32 = 0.5;
const SHORTEST_SIDE: usize = 3;
const GROWTH: f32 = 1.5;

pub struct Finder {
    model: Model,
}

struct Certainty {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Spot {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    total: f32,
    points: usize,
}

impl Finder {
    pub fn new() -> Result<Finder, Failure> {
        Ok(Finder { model: known_operations().load_static_slice(MODEL)? })
    }

    pub fn lines_in(&self, picture: &Picture) -> Result<Vec<Area>, Failure> {
        let spots = self.certainty_of(picture)?.spots();
        let are_text = spots.into_iter().filter(Spot::is_text);

        Ok(are_text.map(|spot| spot.grown_inside(picture)).collect())
    }

    fn certainty_of(&self, picture: &Picture) -> Result<Certainty, Failure> {
        let width = picture.width.next_multiple_of(SIDE_STEP);
        let height = picture.height.next_multiple_of(SIDE_STEP);
        let shades = NdTensor::from_fn([1, CHANNELS, height, width], |[_, channel, y, x]| {
            (f32::from(picture.color(x, y)[channel]) / BRIGHTEST - MEANS[channel]) / SPREADS[channel]
        });
        let found: NdTensor<f32, 4> = self.model.run_one(shades.into(), None)?.try_into()?;

        Ok(Certainty { width, height, values: found.to_vec() })
    }
}

impl Certainty {
    fn spots(&self) -> Vec<Spot> {
        let mut is_seen = vec![false; self.values.len()];

        (0..self.values.len()).filter_map(|start| self.spot_from(start, &mut is_seen)).collect()
    }

    fn spot_from(&self, start: usize, is_seen: &mut [bool]) -> Option<Spot> {
        let mut waiting = Vec::new();
        self.visit(start, is_seen, &mut waiting);
        let mut spot = Spot::at(*waiting.first()?, self.width);

        while let Some(place) = waiting.pop() {
            spot.take_in(place, self.width, self.values[place]);
            self.neighbors_of(place).for_each(|neighbor| self.visit(neighbor, is_seen, &mut waiting));
        }

        Some(spot)
    }

    fn visit(&self, place: usize, is_seen: &mut [bool], waiting: &mut Vec<usize>) {
        if self.values[place] > LEAST_CERTAINTY && !is_seen[place] {
            is_seen[place] = true;
            waiting.push(place);
        }
    }

    fn neighbors_of(&self, place: usize) -> impl Iterator<Item = usize> {
        let (x, y) = (place % self.width, place / self.width);
        let beside = [(x > 0).then(|| place - 1), (x + 1 < self.width).then(|| place + 1)];
        let around = [(y > 0).then(|| place - self.width), (y + 1 < self.height).then(|| place + self.width)];

        beside.into_iter().chain(around).flatten()
    }
}

impl Spot {
    fn at(place: usize, width: usize) -> Spot {
        let (x, y) = (place % width, place / width);

        Spot {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
            total: 0.0,
            points: 0,
        }
    }

    fn take_in(&mut self, place: usize, width: usize, certainty: f32) {
        let (x, y) = (place % width, place / width);

        *self = Spot {
            left: self.left.min(x),
            top: self.top.min(y),
            right: self.right.max(x + 1),
            bottom: self.bottom.max(y + 1),
            total: self.total + certainty,
            points: self.points + 1,
        };
    }

    fn is_text(&self) -> bool {
        let shortest = (self.right - self.left).min(self.bottom - self.top);

        shortest >= SHORTEST_SIDE && self.total / self.points as f32 >= LEAST_MEAN_CERTAINTY
    }

    fn grown_inside(self, picture: &Picture) -> Area {
        let (width, height) = ((self.right - self.left) as f32, (self.bottom - self.top) as f32);
        let by = GROWTH * width * height / (2.0 * (width + height));

        Area {
            left: (self.left as f32 - by).max(0.0),
            top: (self.top as f32 - by).max(0.0),
            right: (self.right as f32 + by).min(picture.width as f32),
            bottom: (self.bottom as f32 + by).min(picture.height as f32),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::tests::painted;

    fn certainty(rows: [&str; 5]) -> Certainty {
        let values = rows.iter().flat_map(|row| row.bytes()).map(|mark| f32::from(mark - b'0') / 10.0).collect();

        Certainty { width: rows[0].len(), height: rows.len(), values }
    }

    #[test]
    fn points_that_touch_make_one_line_and_faint_or_thin_ones_none() {
        let spots = certainty(["9990004440", "9990004440", "9990004440", "0000000000", "0099900000"]).spots();
        let places: Vec<_> = spots.iter().map(|spot| (spot.left, spot.top, spot.right, spot.bottom)).collect();
        let are_text: Vec<_> = spots.iter().map(Spot::is_text).collect();

        assert_eq!(places, [(0, 0, 3, 3), (6, 0, 9, 3), (2, 4, 5, 5)]);
        assert_eq!(are_text, [true, false, false]);
    }

    #[test]
    fn a_line_grows_around_what_was_found_and_stays_inside_the_picture() {
        let picture = painted(100, 40, |_, _| 0);
        let spot = Spot {
            left: 10,
            top: 2,
            right: 90,
            bottom: 10,
            total: 1.0,
            points: 1,
        };
        let area = spot.grown_inside(&picture);

        assert_eq!((area.top, area.left < 10.0, area.right > 90.0), (0.0, true, true));
        assert!(area.bottom > 14.0 && area.bottom < 17.0);
    }
}
