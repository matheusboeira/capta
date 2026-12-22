use crate::domain::geometry::Vector;

const UNKNOWNS: usize = 8;
const FLAT: f64 = 1e-9;

pub struct Warp([f32; UNKNOWNS]);

impl Warp {
    pub fn new(from: [Vector; 4], onto: [Vector; 4]) -> Option<Warp> {
        let mut equations: Vec<[f64; UNKNOWNS + 1]> = from.into_iter().zip(onto).flat_map(equations_for).collect();

        for column in 0..UNKNOWNS {
            let size = |row: &usize| equations[*row][column].abs();
            let pivot = (column..UNKNOWNS).max_by(|one, other| size(one).total_cmp(&size(other)))?;
            equations.swap(column, pivot);

            if equations[column][column].abs() < FLAT {
                return None;
            }

            clear_the_column(&mut equations, column);
        }

        Some(Warp(std::array::from_fn(|row| (equations[row][UNKNOWNS] / equations[row][row]) as f32)))
    }

    pub fn at(&self, x: f32, y: f32) -> Vector {
        let [a, b, c, d, e, f, g, h] = self.0;
        let depth = g * x + h * y + 1.0;

        Vector {
            x: (a * x + b * y + c) / depth,
            y: (d * x + e * y + f) / depth,
        }
    }
}

fn equations_for((from, onto): (Vector, Vector)) -> [[f64; UNKNOWNS + 1]; 2] {
    let [x, y, u, v] = [from.x, from.y, onto.x, onto.y].map(f64::from);

    [[x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u], [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v]]
}

fn clear_the_column(equations: &mut [[f64; UNKNOWNS + 1]], column: usize) {
    let pivot = equations[column];

    for equation in equations.iter_mut().enumerate().filter(|(row, _)| *row != column).map(|(_, equation)| equation) {
        let share = equation[column] / pivot[column];
        equation.iter_mut().zip(pivot).skip(column).for_each(|(term, pivot)| *term -= share * pivot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [Vector; 4] = [
        Vector { x: 0.0, y: 0.0 },
        Vector { x: 10.0, y: 0.0 },
        Vector { x: 0.0, y: 10.0 },
        Vector { x: 10.0, y: 10.0 },
    ];

    #[test]
    fn a_square_seen_from_the_side_keeps_its_corners_and_the_crossing_of_its_diagonals() {
        let seen = [(20.0, 20.0), (100.0, 40.0), (20.0, 120.0), (100.0, 100.0)].map(|(x, y)| Vector { x, y });
        let warp = Warp::new(SQUARE, seen).unwrap();
        let is_near = |one: Vector, other: Vector| (one.x - other.x).hypot(one.y - other.y) < 0.01;

        assert!(SQUARE.iter().zip(seen).all(|(from, onto)| is_near(warp.at(from.x, from.y), onto)));
        assert!(is_near(warp.at(5.0, 5.0), Vector { x: 70.0, y: 70.0 }));
        assert!(Warp::new([SQUARE[0]; 4], seen).is_none());
    }
}
