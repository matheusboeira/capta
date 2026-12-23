use std::f32::consts::FRAC_PI_2;

use tiny_skia::{FillRule, GradientStop, LinearGradient, Paint, Path, SpreadMode, Transform};

use super::{
    frame::Frame,
    renderer::{in_bgra_order, push_rounded, traced},
};
use crate::domain::{
    backdrop::{Card, softened},
    geometry::{Point, Rect, Vector},
    shapes::{Color, Lens},
};

const OPAQUE: u32 = 0xFF00_0000;
const OPAQUE_WHITE: u32 = 0xFFFF_FFFF;
const BLACK: Light = [0.0, 0.0, 0.0, 255.0];
const WHITE: Light = [255.0; 4];
const CHANNEL: u32 = 0xFF;
const CHANNEL_SHIFTS: [u32; 4] = [0, 8, 16, 24];
const HALF_A_PIXEL: f32 = 0.5;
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

type Light = [f32; CHANNEL_SHIFTS.len()];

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

        let Some(mut pixmap) = frame.pixmap() else {
            return;
        };

        let transform = Transform::from_translate(-origin.x as f32, -origin.y as f32);
        pixmap.fill_path(&path, &paint, FillRule::EvenOdd, transform, None);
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
        let around = detail.area().inflated(scale.px(OUTLINE_REACH));

        repaint(frame, origin, around, |at, pixel| {
            let (edge, fallen) = (detail.distance(at, 0.0), detail.distance(at, fall));
            let shadow = softened(fallen - width, spread) - softened(fallen, spread);
            let shaded = mixed(pixel, BLACK, shadow * OUTLINE_SHADOW.strength);

            mixed(shaded, WHITE, covered(edge - width) - covered(edge))
        });
    }

    fn paint_glass(&self, frame: &mut Frame, origin: Point) {
        let Lens { glass, scale, .. } = *self.lens;
        let (rim, hairline) = (scale.exact_px(RIM), scale.exact_px(HAIRLINE));

        repaint(frame, origin, glass.area().inflated(scale.px(GLASS_REACH)), |at, pixel| {
            let edge = glass.distance(at, 0.0);

            if covered(edge + rim) == 1.0 {
                return OPAQUE_WHITE;
            }

            let shadows = GLASS_SHADOWS.iter().map(|cast| {
                1.0 - cast.strength * glass.shadow(at, scale.exact_px(cast.fall), scale.exact_px(cast.spread))
            });
            let lined = 1.0 - HAIRLINE_STRENGTH * (covered(edge - hairline) - covered(edge));
            let behind = mixed(pixel, BLACK, 1.0 - shadows.product::<f32>() * lined);

            mixed(behind, WHITE, covered(edge))
        });
    }

    fn paint_detail(&self, frame: &mut Frame, origin: Point, (source, from): (&Frame, Point)) {
        let Lens { detail, glass, scale } = *self.lens;
        let (detail, area, rim) = (detail.area(), glass.area(), scale.exact_px(RIM));

        let Some(shown) = Rect::sized(origin, frame.size()).intersection(area) else {
            return;
        };

        let size = source.size();
        let across = Stretch {
            to: (area.left, area.width()),
            from: (detail.left - from.x, detail.width()),
        };
        let down = Stretch {
            to: (area.top, area.height()),
            from: (detail.top - from.y, detail.height()),
        };
        let columns: Vec<Blend> = (shown.left..shown.right).map(|x| across.blend(x, size.width)).collect();
        let lines: Vec<Vec<Light>> = source
            .pixels()
            .chunks(size.width as usize)
            .map(|line| columns.iter().map(|blend| blend.of(|tap| light_of(line[tap]))).collect())
            .collect();
        let left = (shown.left - origin.x) as usize;

        frame.each_row(shown.top - origin.y..shown.bottom - origin.y, shown.pixel_count() as usize, |row, pixels| {
            let y = shown.top + row;
            let blend = down.blend(y, size.height);

            for (column, pixel) in pixels[left..left + columns.len()].iter_mut().enumerate() {
                let inside = covered(glass.distance(Point { x: shown.left + column as i32, y }, 0.0) + rim);
                *pixel = mixed(*pixel, blend.of(|tap| lines[tap][column]), inside);
            }
        });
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
        let taps = self.sources.map(light);

        std::array::from_fn(|channel| (0..TAPS).map(|tap| taps[tap][channel] * self.shares[tap]).sum())
    }
}

fn light_of(pixel: u32) -> Light {
    CHANNEL_SHIFTS.map(|shift| (pixel >> shift & CHANNEL) as f32)
}

fn pixel_of(light: Light) -> u32 {
    let channels = light.into_iter().zip(CHANNEL_SHIFTS);

    channels.fold(OPAQUE, |pixel, (level, shift)| pixel | (level.round().clamp(0.0, CHANNEL as f32) as u32) << shift)
}

fn mixed(from: u32, to: Light, share: f32) -> u32 {
    let from = light_of(from);

    pixel_of(std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share))
}

fn covered(distance: f32) -> f32 {
    (HALF_A_PIXEL - distance).clamp(0.0, 1.0)
}

fn repaint(frame: &mut Frame, origin: Point, area: Rect, repainted: impl Fn(Point, u32) -> u32 + Sync) {
    if let Some(shown) = Rect::sized(origin, frame.size()).intersection(area) {
        frame.repaint(shown, origin, repainted);
    }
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
