use super::{
    QrCode,
    eyes::{Eye, eyes_in},
    field::Field,
    shades::Shades,
    symbol::{LARGEST_VERSION, Version},
    warp::Warp,
};
use crate::domain::geometry::{Rect, Vector};

const EYE_MIDDLE: f32 = 3.5;
const EYE_SIDE: f32 = 7.0;
const ALIGNMENT_MIDDLE: f32 = 6.5;
const TIMING_MIDDLE: f32 = 6.5;
const TIMING_START: f32 = 8.5;
const TIMING_MARGINS: usize = 16;
const FEWEST_RIGHT_TIMING: f32 = 0.7;
const MODULES_PER_VERSION: f32 = 4.0;
const MODULES_BEFORE_THE_FIRST: f32 = 17.0;
const GUESSES: [i32; 5] = [0, 1, -1, 2, -2];
const MOST_TRIOS: usize = 40;
const MOST_UNEVEN_MODULES: f32 = 1.5;
const SHORTEST_SIDE_MODULES: f32 = 12.0;
const MOST_UNEVEN_SIDES: f32 = 1.4;
const MOST_OFF_SQUARE: f32 = 0.2;
const LENGTH_DOUBT: f32 = 100_000.0;
const HALF: f32 = 0.5;
const ALIGNMENT_REACH: f32 = 3.0;
const ALIGNMENT_REACH_PER_MODULE: f32 = 0.04;
const STEPS_PER_MODULE: f32 = 3.0;
const FEWEST_RIGHT_SPOTS: usize = 23;
const SAME_ALIGNMENT_MODULES: f32 = 1.5;

struct Trio {
    corner: Eye,
    right: Eye,
    below: Eye,
    doubt: f32,
}

pub fn codes_in(field: &Field, shades: &Shades) -> Vec<QrCode> {
    let mut eyes = eyes_in(shades);
    let mut codes = Vec::new();

    while let Some((code, trio)) = next_code(field, shades, &eyes) {
        eyes.retain(|eye| ![trio.corner, trio.right, trio.below].contains(eye));
        codes.push(code);
    }

    codes
}

fn next_code(field: &Field, shades: &Shades, eyes: &[Eye]) -> Option<(QrCode, Trio)> {
    let mut trios = trios_of(eyes);
    trios.sort_by(|one, other| one.doubt.total_cmp(&other.doubt));

    trios.into_iter().take(MOST_TRIOS).find_map(|trio| trio.read(field, shades).map(|code| (code, trio)))
}

fn trios_of(eyes: &[Eye]) -> Vec<Trio> {
    let pairs = |corner: usize| {
        (0..eyes.len())
            .flat_map(move |one| (one + 1..eyes.len()).map(move |other| (one, other)))
            .filter(move |(one, other)| ![*one, *other].contains(&corner))
    };
    let trio = |(corner, (one, other)): (usize, (usize, usize))| Trio::new(eyes[corner], eyes[one], eyes[other]);

    (0..eyes.len()).flat_map(|corner| pairs(corner).map(move |pair| (corner, pair))).filter_map(trio).collect()
}

fn apart(one: Vector, other: Vector) -> f32 {
    (one.x - other.x).hypot(one.y - other.y)
}

impl Trio {
    fn new(corner: Eye, one: Eye, other: Eye) -> Option<Trio> {
        let modules = [corner.module, one.module, other.module];
        let (smallest, largest) =
            (modules.into_iter().fold(f32::MAX, f32::min), modules.into_iter().fold(0.0, f32::max));
        let (first, second) = (apart(corner.at, one.at), apart(corner.at, other.at));
        let off_square = (apart(one.at, other.at) / first.hypot(second) - 1.0).abs();

        let is_possible = largest <= MOST_UNEVEN_MODULES * smallest
            && first.min(second) >= SHORTEST_SIDE_MODULES * smallest
            && first.max(second) <= MOST_UNEVEN_SIDES * first.min(second)
            && off_square <= MOST_OFF_SQUARE;

        if !is_possible {
            return None;
        }

        let turn = (one.at.x - corner.at.x) * (other.at.y - corner.at.y)
            - (one.at.y - corner.at.y) * (other.at.x - corner.at.x);
        let [right, below] = [[other, one], [one, other]][usize::from(turn > 0.0)];
        let doubt = off_square + (first / second - 1.0).abs() + largest / smallest - 1.0 + first / LENGTH_DOUBT;

        Some(Trio { corner, right, below, doubt })
    }

    fn module(&self) -> f32 {
        (self.corner.module + self.right.module + self.below.module) / 3.0
    }

    fn read(&self, field: &Field, shades: &Shades) -> Option<QrCode> {
        let sides = apart(self.corner.at, self.right.at) + apart(self.corner.at, self.below.at);
        let modules = sides / 2.0 / self.module() + EYE_SIDE;
        let guess = ((modules - MODULES_BEFORE_THE_FIRST) / MODULES_PER_VERSION).round() as i32;
        let versions = GUESSES.into_iter().filter_map(|step| usize::try_from(guess + step).ok());

        versions
            .filter(|version| (1..=LARGEST_VERSION).contains(version))
            .find_map(|version| self.read_as(Version(version), field, shades))
    }

    fn read_as(&self, version: Version, field: &Field, shades: &Shades) -> Option<QrCode> {
        let side = version.side() as f32;
        let far = side - EYE_MIDDLE;

        let opposite = Vector {
            x: self.right.at.x + self.below.at.x - self.corner.at.x,
            y: self.right.at.y + self.below.at.y - self.corner.at.y,
        };

        let flat = self.warp(far, (far, opposite))?;

        if !has_timing(&flat, version, shades) {
            return None;
        }

        let inner = side - ALIGNMENT_MIDDLE;
        let alignment = (version.0 > 1).then(|| alignment_near(shades, &flat, inner, self.module())).flatten();
        let bent = alignment.and_then(|at| self.warp(far, (inner, at)));

        bent.into_iter().chain([flat]).find_map(|warp| {
            let is_dark = |x: usize, y: usize| shades.is_dark(warp.at(x as f32 + HALF, y as f32 + HALF));
            let text = version.read(field, is_dark)?;

            Some(QrCode { text, area: area_of(&warp, side) })
        })
    }

    fn warp(&self, far: f32, (fourth, at): (f32, Vector)) -> Option<Warp> {
        let places = [(EYE_MIDDLE, EYE_MIDDLE), (far, EYE_MIDDLE), (EYE_MIDDLE, far), (fourth, fourth)];

        Warp::new(places.map(|(x, y)| Vector { x, y }), [self.corner.at, self.right.at, self.below.at, at])
    }
}

fn has_timing(warp: &Warp, version: Version, shades: &Shades) -> bool {
    let count = version.side() - TIMING_MARGINS;
    let is_right = |index: usize, at: Vector| shades.is_dark(at) == index.is_multiple_of(2);
    let place = |index: usize| index as f32 + TIMING_START;
    let across = (0..count).filter(|index| is_right(*index, warp.at(place(*index), TIMING_MIDDLE))).count();
    let down = (0..count).filter(|index| is_right(*index, warp.at(TIMING_MIDDLE, place(*index)))).count();

    across.min(down) as f32 >= FEWEST_RIGHT_TIMING * count as f32
}

fn alignment_near(shades: &Shades, warp: &Warp, middle: f32, module: f32) -> Option<Vector> {
    let place = warp.at(middle, middle);
    let spots = alignment_spots(warp, middle, place);
    let reach = (module * (ALIGNMENT_REACH + (middle + ALIGNMENT_MIDDLE) * ALIGNMENT_REACH_PER_MODULE)) as i32;
    let step = (module / STEPS_PER_MODULE).max(1.0) as usize;
    let steps = || (-reach..=reach).step_by(step).map(|by| by as f32);
    let places = steps().flat_map(|down| steps().map(move |across| (across, down)));

    let tried: Vec<(usize, Vector)> = places
        .map(|(across, down)| {
            let at = Vector { x: place.x + across, y: place.y + down };
            let is_right = |(spot, is_dark): &&(Vector, bool)| {
                shades.is_dark(Vector { x: at.x + spot.x, y: at.y + spot.y }) == *is_dark
            };

            (spots.iter().filter(is_right).count(), at)
        })
        .collect();

    let best = tried.iter().map(|(right, _)| *right).max().filter(|right| *right >= FEWEST_RIGHT_SPOTS)?;
    let found: Vec<Vector> = tried.into_iter().filter(|(right, _)| *right == best).map(|(_, at)| at).collect();
    let nearest = *found.iter().min_by(|one, other| apart(**one, place).total_cmp(&apart(**other, place)))?;

    Some(middle_of(found.into_iter().filter(|at| apart(*at, nearest) < module * SAME_ALIGNMENT_MODULES)))
}

fn alignment_spots(warp: &Warp, middle: f32, place: Vector) -> Vec<(Vector, bool)> {
    let modules = (-2..=2).flat_map(|down: i32| (-2..=2).map(move |across: i32| (across, down)));

    let spot = |(across, down): (i32, i32)| {
        let at = warp.at(middle + across as f32, middle + down as f32);

        (Vector { x: at.x - place.x, y: at.y - place.y }, across.abs().max(down.abs()) != 1)
    };

    modules.map(spot).collect()
}

fn middle_of(places: impl Iterator<Item = Vector>) -> Vector {
    let (sum, count) = places
        .fold((Vector::default(), 0.0), |(sum, count), at| (Vector { x: sum.x + at.x, y: sum.y + at.y }, count + 1.0));

    Vector { x: sum.x / count, y: sum.y / count }
}

fn area_of(warp: &Warp, side: f32) -> Rect {
    let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)].map(|(x, y)| warp.at(x, y).rounded());

    Rect::around(&corners)
}
