use std::{
    f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2},
    ops::Range,
};

use tiny_skia::{FillRule, GradientStop, LinearGradient, Paint, Path, SpreadMode, Transform};

use super::{
    frame::Frame,
    renderer::{in_bgra_order, push_rounded, traced},
};
use crate::domain::{
    backdrop::{Card, FARTHEST_SPREADS, softened},
    geometry::{Point, Rect, Vector},
    shapes::{Color, Lens},
};

const OPAQUE: u32 = 0xFF00_0000;
const BLACK: Light = [0.0, 0.0, 0.0, 255.0];
const WHITE: Light = [255.0; 4];
const HALF_A_PIXEL: f32 = 0.5;
const HALF_A_SHADE: f32 = 0.5;
const RIM: f32 = 3.0;
const HAIRLINE: f32 = 1.0;
const HAIRLINE_STRENGTH: f32 = 0.1;
const OUTLINE: f32 = 1.25;
const OUTLINE_REACH: i32 = 6;
const OUTLINE_SHADOW: Cast = Cast { fall: 0.8, spread: 0.9, strength: 0.55 };
const GLASS_SHADOWS: [Cast; 2] =
    [Cast { fall: 11.0, spread: 13.0, strength: 0.34 }, Cast { fall: 1.6, spread: 2.4, strength: 0.22 }];
const GLASS_REACH: i32 = 46;
const BEAMS: [Beam; 2] = [
    Beam {
        color: Color { red: 0xFF, green: 0xFF, blue: 0xFF },
        opacities: [26, 71],
    },
    Beam {
        color: Color { red: 0x0F, green: 0x17, blue: 0x2A },
        opacities: [13, 46],
    },
];
const STEPS_ON_A_CORNER: usize = 12;
const TAPS: usize = 4;
const COST_OF_A_SHADE: usize = 8;

type Light = [f32; 4];

struct Cast {
    fall: f32,
    spread: f32,
    strength: f32,
}

struct Beam {
    color: Color,
    opacities: [u8; 2],
}

struct Stretch {
    to: (i32, i32),
    from: (i32, i32),
}

struct Surroundings {
    card: Card,
    reach: i32,
    untouched: Rect,
}

#[derive(Clone, Copy, Default)]
struct Shading {
    black: f32,
    white: f32,
}

struct Lines<'a> {
    colors: &'a [u32],
    columns: &'a [Blend],
    held: [Option<usize>; TAPS],
    lines: [Vec<Light>; TAPS],
}

struct Blend {
    sources: [usize; TAPS],
    shares: [f32; TAPS],
}

pub struct Magnifying<'a> {
    lens: &'a Lens,
    beam: &'static Beam,
}

impl Magnifying<'_> {
    pub fn new(lens: &Lens, is_on_light: bool) -> Magnifying<'_> {
        Magnifying { lens, beam: &BEAMS[usize::from(is_on_light)] }
    }

    pub fn source_in(&self, picture: Rect) -> Option<Rect> {
        self.lens.detail.area().intersection(picture)
    }

    pub fn paint(&self, frame: &mut Frame, origin: Point, source: (&Frame, Point)) {
        self.paint_beam(frame, origin);
        self.paint_outline(frame, origin);
        self.paint_glass(frame, origin);
        self.paint_detail(frame, origin, source);
    }

    fn paint_beam(&self, frame: &mut Frame, origin: Point) {
        let (Some(path), Some(paint)) = (self.beam_path(), self.beam_paint()) else {
            return;
        };

        let around = self.lens.detail.area().union(self.lens.glass.area());

        let Some(shown) = Rect::sized(origin, frame.size()).intersection(around) else {
            return;
        };

        let rows = shown.top - origin.y..shown.bottom - origin.y;

        frame.each_strip(rows, shown.pixel_count() as usize, |top, pixmap| {
            let transform = Transform::from_translate(-origin.x as f32, (-origin.y - top) as f32);
            pixmap.fill_path(&path, &paint, FillRule::EvenOdd, transform, None);
        });
    }

    fn beam_path(&self) -> Option<Path> {
        let Lens { detail, glass, .. } = self.lens;
        let mut path = traced(wrapped([rim_of(*detail), rim_of(*glass)].concat()))?;
        path.close();

        for (hole, radius) in [(detail.area(), detail.radius()), (glass.area().deflated(1), glass.radius() - 1)] {
            let [from, _, to, _] = hole.corners().map(Vector::from);
            push_rounded(&mut path, from, to, radius as f32);
        }

        path.finish()
    }

    fn beam_paint(&self) -> Option<Paint<'static>> {
        let Lens { detail, glass, .. } = self.lens;
        let [start, end] = [detail, glass].map(|card| Vector::from(card.area().center()));
        let [near, far] = self.beam.opacities.map(|opacity| in_bgra_order(self.beam.color, opacity));

        let shader = LinearGradient::new(
            tiny_skia::Point::from_xy(start.x, start.y),
            tiny_skia::Point::from_xy(end.x, end.y),
            vec![GradientStop::new(0.0, near), GradientStop::new(1.0, far)],
            SpreadMode::Pad,
            Transform::identity(),
        )?;

        Some(Paint { shader, anti_alias: true, ..Paint::default() })
    }

    fn paint_outline(&self, frame: &mut Frame, origin: Point) {
        let Lens { detail, scale, .. } = *self.lens;
        let width = scale.exact_px(OUTLINE);
        let (fall, spread) = (scale.exact_px(OUTLINE_SHADOW.fall), scale.exact_px(OUTLINE_SHADOW.spread));
        let untouched = middle_of(detail, width + fall + FARTHEST_SPREADS * spread);

        shade(frame, origin, Surroundings { card: detail, reach: scale.px(OUTLINE_REACH), untouched }, |at| {
            let (edge, fallen) = (detail.distance(at, 0.0), detail.distance(at, fall));
            let shadow = softened(fallen - width, spread) - softened(fallen, spread);

            Shading {
                black: shadow * OUTLINE_SHADOW.strength,
                white: covered(edge - width) - covered(edge),
            }
        });
    }

    fn paint_glass(&self, frame: &mut Frame, origin: Point) {
        let Lens { glass, scale, .. } = *self.lens;
        let (rim, hairline) = (scale.exact_px(RIM), scale.exact_px(HAIRLINE));
        let untouched = middle_of(glass, rim);

        shade(frame, origin, Surroundings { card: glass, reach: scale.px(GLASS_REACH), untouched }, |at| {
            let edge = glass.distance(at, 0.0);
            let shadows = GLASS_SHADOWS.iter().map(|cast| {
                1.0 - cast.strength * glass.shadow(at, scale.exact_px(cast.fall), scale.exact_px(cast.spread))
            });
            let lined = 1.0 - HAIRLINE_STRENGTH * (covered(edge - hairline) - covered(edge));

            Shading {
                black: 1.0 - shadows.product::<f32>() * lined,
                white: covered(edge),
            }
        });
    }

    fn paint_detail(&self, frame: &mut Frame, origin: Point, (source, from): (&Frame, Point)) {
        let Lens { detail, glass, scale } = *self.lens;
        let (detail, area, rim) = (detail.area(), glass.area(), scale.exact_px(RIM));

        let Some(shown) = Rect::sized(origin, frame.size()).intersection(area) else {
            return;
        };

        let (size, colors, width) = (source.size(), source.pixels(), frame.size().width as usize);
        let across = Stretch {
            to: (area.left, area.width()),
            from: (detail.left - from.x, detail.width()),
        };
        let down = Stretch {
            to: (area.top, area.height()),
            from: (detail.top - from.y, detail.height()),
        };
        let columns: Vec<Blend> = (shown.left..shown.right).map(|x| across.blend(x, size.width)).collect();
        let left = (shown.left - origin.x) as usize;
        let solid = middle_of(glass, rim);

        frame.each_piece(shown.top - origin.y..shown.bottom - origin.y, shown.pixel_count() as usize, |top, piece| {
            let mut lines = Lines::new(colors, &columns);

            for (y, pixels) in (origin.y + top..).zip(piece.chunks_mut(width)) {
                let blend = down.blend(y, size.height);
                let lights = lines.blended(&blend, size.width as usize);

                for ((x, light), pixel) in (shown.left..).zip(lights).zip(&mut pixels[left..]) {
                    let at = Point { x, y };

                    *pixel = match solid.contains(at) {
                        true => pixel_of(light),
                        false => mixed(*pixel, light, covered(glass.distance(at, 0.0) + rim)),
                    };
                }
            }
        });
    }
}

impl<'a> Lines<'a> {
    fn new(colors: &'a [u32], columns: &'a [Blend]) -> Lines<'a> {
        Lines {
            colors,
            columns,
            held: [None; TAPS],
            lines: Default::default(),
        }
    }

    fn blended(&mut self, down: &Blend, width: usize) -> impl Iterator<Item = Light> {
        down.sources.iter().for_each(|row| self.read(*row, width));

        let [first, second, third, fourth] = down.sources.map(|row| &self.lines[row % TAPS]);
        let taps = first.iter().zip(second).zip(third).zip(fourth);

        taps.map(|(((first, second), third), fourth)| down.sum_of([*first, *second, *third, *fourth]))
    }

    fn read(&mut self, row: usize, width: usize) {
        if self.held[row % TAPS].replace(row) == Some(row) {
            return;
        }

        let colors = &self.colors[row * width..][..width];
        let line = &mut self.lines[row % TAPS];
        line.clear();
        line.extend(self.columns.iter().map(|blend| blend.of(|tap| light_of(colors[tap]))));
    }
}

impl Surroundings {
    fn area(&self) -> Rect {
        self.card.area().inflated(self.reach)
    }

    fn alike(&self) -> Rect {
        self.card.area().deflated(self.card.radius() + self.reach)
    }
}

impl Stretch {
    fn blend(&self, target: i32, count: i32) -> Blend {
        let share = (target as f32 + HALF_A_PIXEL - self.to.0 as f32) / self.to.1 as f32;
        let place = self.from.0 as f32 + share * self.from.1 as f32 - HALF_A_PIXEL;

        Blend::at(place.floor() as i32, place - place.floor(), count)
    }
}

impl Blend {
    fn at(first: i32, along: f32, count: i32) -> Blend {
        let (squared, cubed) = (along * along, along * along * along);

        Blend {
            sources: std::array::from_fn(|tap| (first - 1 + tap as i32).clamp(0, count - 1) as usize),
            shares: [
                -0.5 * cubed + squared - 0.5 * along,
                1.5 * cubed - 2.5 * squared + 1.0,
                -1.5 * cubed + 2.0 * squared + 0.5 * along,
                0.5 * cubed - 0.5 * squared,
            ],
        }
    }

    fn of(&self, light: impl Fn(usize) -> Light) -> Light {
        self.sum_of(self.sources.map(light))
    }

    fn sum_of(&self, taps: [Light; TAPS]) -> Light {
        let [first, second, third, fourth] = taps;
        let [one, two, three, four] = self.shares;

        std::array::from_fn(|channel| {
            first[channel] * one + second[channel] * two + third[channel] * three + fourth[channel] * four
        })
    }
}

fn light_of(pixel: u32) -> Light {
    pixel.to_le_bytes().map(f32::from)
}

fn pixel_of(light: Light) -> u32 {
    u32::from_le_bytes(light.map(|level| (level + HALF_A_SHADE) as u8)) | OPAQUE
}

fn mixed(from: u32, to: Light, share: f32) -> u32 {
    let from = light_of(from);

    pixel_of(std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share))
}

fn covered(distance: f32) -> f32 {
    (HALF_A_PIXEL - distance).clamp(0.0, 1.0)
}

fn shade(frame: &mut Frame, origin: Point, around: Surroundings, shading: impl Fn(Point) -> Shading + Sync) {
    let (whole, alike) = (Rect::sized(origin, frame.size()), around.alike());
    let (width, bands) = (frame.size().width as usize, around.area().without(&[around.untouched]));

    for band in bands.into_iter().filter_map(|band| band.intersection(whole)) {
        let (left, rows) = ((band.left - origin.x) as usize, band.top - origin.y..band.bottom - origin.y);

        frame.each_piece(rows, COST_OF_A_SHADE * band.pixel_count() as usize, |top, piece| {
            let mut shades = vec![Shading::default(); band.width() as usize];

            for (y, pixels) in (origin.y + top..).zip(piece.chunks_mut(width)) {
                if y == origin.y + top || y <= alike.top || y >= alike.bottom {
                    shade_row(&mut shades, Point { x: band.left, y }, alike.left..alike.right, &shading);
                }

                for (pixel, shade) in pixels[left..].iter_mut().zip(&shades) {
                    *pixel = mixed(mixed(*pixel, BLACK, shade.black), WHITE, shade.white);
                }
            }
        });
    }
}

fn shade_row(shades: &mut [Shading], from: Point, alike: Range<i32>, shading: impl Fn(Point) -> Shading) {
    let mut last = Shading::default();

    for (x, shade) in (from.x..).zip(shades) {
        if x == from.x || x <= alike.start || x >= alike.end {
            last = shading(Point { x, y: from.y });
        }

        *shade = last;
    }
}

fn middle_of(card: Card, edge: f32) -> Rect {
    let inset = card.radius() as f32 * (1.0 - FRAC_1_SQRT_2) + edge + HALF_A_PIXEL;

    card.area().deflated(inset.ceil() as i32 + 1)
}

fn rim_of(card: Card) -> Vec<Vector> {
    let radius = card.radius() as f32;
    let [from, _, to, _] = card.area().corners().map(Vector::from);
    let centers = [
        (to.x - radius, to.y - radius),
        (from.x + radius, to.y - radius),
        (from.x + radius, from.y + radius),
        (to.x - radius, from.y + radius),
    ];

    let corner = |(quarter, (x, y)): (usize, (f32, f32))| {
        (0..=STEPS_ON_A_CORNER).map(move |step| {
            let turn = FRAC_PI_2 * (quarter as f32 + step as f32 / STEPS_ON_A_CORNER as f32);

            Vector { x: x + radius * turn.cos(), y: y + radius * turn.sin() }
        })
    };

    centers.into_iter().enumerate().flat_map(corner).collect()
}

fn wrapped(mut points: Vec<Vector>) -> Vec<Vector> {
    points.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.y.total_cmp(&other.y)));
    let there = half_wrapped(points.iter().copied());
    let back = half_wrapped(points.iter().rev().copied());

    [there, back].concat()
}

fn half_wrapped(points: impl Iterator<Item = Vector>) -> Vec<Vector> {
    let mut kept: Vec<Vector> = Vec::new();

    for point in points {
        while matches!(kept.as_slice(), [.., before, last] if !turns(*before, *last, point)) {
            kept.pop();
        }

        kept.push(point);
    }

    kept.pop();

    kept
}

fn turns(from: Vector, by: Vector, to: Vector) -> bool {
    (by.x - from.x) * (to.y - from.y) - (by.y - from.y) * (to.x - from.x) > 0.0
}
