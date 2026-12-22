use std::cmp::Reverse;

use super::shades::Shades;
use crate::domain::geometry::Vector;

const RINGS: [f32; 5] = [1.0, 1.0, 3.0, 1.0, 1.0];
const MODULES_ACROSS: f32 = 7.0;
const LOOSENESS: f32 = 0.5;
const PIXEL_SLACK: f32 = 1.0;
const ROW_SLACK: f32 = 0.9;
const SMALLEST_MODULE: f32 = 0.8;
const LONGEST_RING: f32 = 6.0;
const MOST_STRETCHED: f32 = 1.6;
const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
const DIAGONAL_GROWTH: f32 = 1.5;
const SAME_EYE_MODULES: f32 = 2.0;
const ROWS_PER_MODULE: f32 = 1.2;
const FEWEST_ROWS: f32 = 2.0;
const MOST_EYES: usize = 24;
const MIDDLE_OF_A_PIXEL: f32 = 0.5;
const ACROSS: Vector = Vector { x: 1.0, y: 0.0 };
const DOWN: Vector = Vector { x: 0.0, y: 1.0 };
const SLANTED: Vector = Vector { x: DIAGONAL, y: DIAGONAL };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: Vector,
    pub module: f32,
    rows: u32,
}

impl Eye {
    fn is_the_same_as(&self, other: &Eye) -> bool {
        let reach = SAME_EYE_MODULES * other.module;

        (self.at.x - other.at.x).abs() < reach && (self.at.y - other.at.y).abs() < reach
    }

    fn averaged_with(self, other: Eye) -> Eye {
        let rows = self.rows as f32;
        let average = |one: f32, other: f32| (one * rows + other) / (rows + 1.0);

        Eye {
            at: Vector {
                x: average(self.at.x, other.at.x),
                y: average(self.at.y, other.at.y),
            },
            module: average(self.module, other.module),
            rows: self.rows + 1,
        }
    }

    fn is_seen_on_enough_rows(&self) -> bool {
        self.rows as f32 >= (self.module * ROWS_PER_MODULE).max(FEWEST_ROWS)
    }
}

struct Crossing {
    offset: f32,
    module: f32,
}

pub fn eyes_in(shades: &Shades) -> Vec<Eye> {
    let mut eyes: Vec<Eye> = Vec::new();

    for y in 0..shades.height {
        for found in eyes_on_row(shades, y) {
            match eyes.iter_mut().find(|eye| eye.is_the_same_as(&found)) {
                Some(eye) => *eye = eye.averaged_with(found),
                None => eyes.push(found),
            }
        }
    }

    eyes.retain(Eye::is_seen_on_enough_rows);
    eyes.sort_by_key(|eye| Reverse(eye.rows));
    eyes.truncate(MOST_EYES);

    eyes
}

fn eyes_on_row(shades: &Shades, y: usize) -> Vec<Eye> {
    let mut end = 0;
    let runs = shades.row(y).chunk_by(|one, other| one == other).map(|run| {
        end += run.len();

        (end - run.len(), run.len(), run[0])
    });
    let runs: Vec<(usize, usize, bool)> = runs.collect();
    let row = y as f32 + MIDDLE_OF_A_PIXEL;

    let candidates = runs.windows(RINGS.len()).filter(|window| window[0].2).filter_map(|window| {
        let lengths = std::array::from_fn(|ring| window[ring].1 as f32);
        let (start, length, _) = window[2];
        let module = module_of(lengths, ROW_SLACK).filter(|module| *module >= PIXEL_SLACK)?;

        Some((Vector { x: start as f32 + length as f32 / 2.0, y: row }, module))
    });

    candidates.filter_map(|(at, module)| eye_around(shades, at, module)).collect()
}

fn module_of(rings: [f32; 5], slack: f32) -> Option<f32> {
    let module = rings.iter().sum::<f32>() / MODULES_ACROSS;
    let fits = |(modules, ring): (&f32, f32)| {
        let wanted = modules * module;

        (ring - wanted).abs() <= (LOOSENESS * wanted).max(slack)
    };

    RINGS.iter().zip(rings).all(fits).then_some(module)
}

fn eye_around(shades: &Shades, at: Vector, module: f32) -> Option<Eye> {
    let down = crossing(shades, at, DOWN, module)?;
    let at = Vector { y: at.y + down.offset, ..at };
    let across = crossing(shades, at, ACROSS, module)?;
    let at = Vector { x: at.x + across.offset, ..at };
    crossing(shades, at, SLANTED, module * DIAGONAL_GROWTH)?;
    let stretched = (down.module / across.module).max(across.module / down.module);

    (stretched <= MOST_STRETCHED).then_some(Eye { at, module: (down.module + across.module) / 2.0, rows: 1 })
}

fn crossing(shades: &Shades, at: Vector, step: Vector, module: f32) -> Option<Crossing> {
    let is_dark = |distance: f32| shades.is_dark(Vector { x: at.x + step.x * distance, y: at.y + step.y * distance });

    if !is_dark(0.0) {
        return None;
    }

    let longest = module * LONGEST_RING;
    let before = rings_beside(|distance| is_dark(-distance), longest)?;
    let after = rings_beside(is_dark, longest)?;
    let rings = [before[2], before[1], before[0] + after[0] + 1.0, after[1], after[2]];
    let module = module_of(rings, PIXEL_SLACK).filter(|module| *module > SMALLEST_MODULE)?;

    Some(Crossing { offset: (after[0] - before[0]) / 2.0, module })
}

fn rings_beside(is_dark: impl Fn(f32) -> bool, longest: f32) -> Option<[f32; 3]> {
    let mut rings = [0.0; 3];
    let mut distance = 1.0;

    for (ring, is_ring_dark) in rings.iter_mut().zip([true, false, true]) {
        while is_dark(distance) == is_ring_dark && *ring < longest {
            *ring += 1.0;
            distance += 1.0;
        }

        if *ring >= longest {
            return None;
        }
    }

    Some(rings)
}
