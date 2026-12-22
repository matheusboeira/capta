use std::thread;

use super::frame::Frame;
use crate::domain::geometry::{Point, Rect};

const WHOLE: i32 = 1000;
const ALL_SHARES: u32 = (WHOLE * WHOLE) as u32;
const OPAQUE: u32 = 0xFF00_0000;
const CHANNEL_SHIFTS: [u32; 3] = [16, 8, 0];
const CHANNEL: u32 = 0xFF;
const MOST_THREADS: usize = 8;
const PIXELS_PER_THREAD: usize = 100_000;

#[derive(Clone, Copy)]
pub struct Zooming {
    pub zoom: i32,
    pub corner: Point,
    pub from: Point,
    pub to: Rect,
    pub origin: Point,
}

struct Share {
    target: usize,
    source: usize,
    weight: u32,
}

pub fn resample(scene: &mut Frame, part: &Frame, zooming: Zooming) {
    let Zooming { zoom, corner, from, to, origin } = zooming;

    if to.is_empty() {
        return;
    }

    let (width, size) = (scene.size().width as usize, part.size());
    let columns = shares((to.left - corner.x)..(to.right - corner.x), zoom, from.x, size.width);
    let source = Source { pixels: part.pixels(), width: size.width as usize, columns };
    let across = (to.left - origin.x) as usize..(to.right - origin.x) as usize;
    let rows = (to.top - origin.y) as usize * width..(to.bottom - origin.y) as usize * width;
    let band = (to.height() as usize).div_ceil(threads_for(to));

    thread::scope(|scope| {
        for (index, rows) in scene.pixels_mut()[rows].chunks_mut(band * width).enumerate() {
            let (source, across) = (&source, across.clone());
            let top = to.top - corner.y + (index * band) as i32;
            let sources = move |row: i32| shares((top + row)..(top + row + 1), zoom, from.y, size.height);

            scope.spawn(move || {
                for (row, pixels) in (0..).zip(rows.chunks_mut(width)) {
                    source.blend_row(&sources(row), &mut pixels[across.clone()]);
                }
            });
        }
    });
}

fn threads_for(area: Rect) -> usize {
    let busy = thread::available_parallelism().map_or(1, usize::from).min(MOST_THREADS);

    (area.pixel_count() as usize).div_ceil(PIXELS_PER_THREAD).clamp(1, busy)
}

struct Source<'a> {
    pixels: &'a [u32],
    width: usize,
    columns: Vec<Share>,
}

impl Source<'_> {
    fn blend_row(&self, rows: &[Share], blended: &mut [u32]) {
        let mut sums = vec![[0_u32; 3]; self.width];
        let mut totals = vec![[0_u32; 3]; blended.len()];

        for row in rows {
            let start = row.source * self.width;
            add_row(&mut sums, &self.pixels[start..start + self.width], row.weight);
        }

        for Share { target, source, weight } in &self.columns {
            let (total, sum) = (&mut totals[*target], sums[*source]);
            *total = std::array::from_fn(|channel| total[channel] + sum[channel] * weight);
        }

        blended.iter_mut().zip(&totals).for_each(|(pixel, total)| *pixel = averaged(*total));
    }
}

fn add_row(sums: &mut [[u32; 3]], pixels: &[u32], weight: u32) {
    for (sum, pixel) in sums.iter_mut().zip(pixels) {
        *sum = std::array::from_fn(|channel| sum[channel] + (pixel >> CHANNEL_SHIFTS[channel] & CHANNEL) * weight);
    }
}

fn averaged(total: [u32; 3]) -> u32 {
    let channels = total.into_iter().zip(CHANNEL_SHIFTS);

    channels.fold(OPAQUE, |pixel, (sum, shift)| pixel | ((sum + ALL_SHARES / 2) / ALL_SHARES) << shift)
}

fn shares(targets: std::ops::Range<i32>, zoom: i32, first: i32, count: i32) -> Vec<Share> {
    let start_of_all = targets.start;

    let shares_of = |target: i32| {
        let (start, end) = (target * WHOLE, (target + 1) * WHOLE);

        (start.div_euclid(zoom)..=(end - 1).div_euclid(zoom)).map(move |source| Share {
            target: (target - start_of_all) as usize,
            source: (source - first).clamp(0, count - 1) as usize,
            weight: (end.min((source + 1) * zoom) - start.max(source * zoom)) as u32,
        })
    };

    targets.flat_map(shares_of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::geometry::Size, infrastructure::frame::tests::frame_of};

    const SIDE: i32 = 60;

    fn noise() -> Frame {
        let pixels: Vec<u32> =
            (0..(SIDE * SIDE) as u32).map(|at| OPAQUE | at.wrapping_mul(2_654_435_761) >> 8).collect();

        frame_of(SIDE, &pixels)
    }

    fn zoomed(zoom: i32, pieces: &[Rect]) -> Vec<u32> {
        let side = SIDE * zoom / WHOLE;
        let mut scene = Frame::blank(Size { width: side, height: side }).unwrap();

        for to in pieces {
            let zooming = Zooming {
                zoom,
                corner: Point::default(),
                from: Point::default(),
                to: *to,
                origin: Point::default(),
            };
            resample(&mut scene, &noise(), zooming);
        }

        scene.pixels().to_vec()
    }

    #[test]
    fn actual_size_and_whole_zooms_repeat_each_pixel() {
        let whole = |side| [Rect { left: 0, top: 0, right: side, bottom: side }];
        let twice = zoomed(2000, &whole(2 * SIDE));
        let source = noise();

        assert_eq!(zoomed(1000, &whole(SIDE)), source.pixels());
        assert_eq!(twice[0..4], [source.pixels()[0], source.pixels()[0], source.pixels()[1], source.pixels()[1]]);
    }

    #[test]
    fn half_the_size_averages_each_block_of_four_pixels() {
        let blocks = frame_of(2, &[0xFF00_0000, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFF00_0000]);
        let mut scene = Frame::blank(Size { width: 1, height: 1 }).unwrap();

        let zooming = Zooming {
            zoom: 500,
            corner: Point::default(),
            from: Point::default(),
            to: scene.bounds(),
            origin: Point::default(),
        };
        resample(&mut scene, &blocks, zooming);

        assert_eq!(scene.pixels(), [0xFF80_8080]);
    }

    #[test]
    fn a_picture_zoomed_piece_by_piece_has_no_seams() {
        for zoom in [330, 670, 1500] {
            let side = SIDE * zoom / WHOLE;
            let whole = Rect { left: 0, top: 0, right: side, bottom: side };
            let middle = side / 2 - 3;
            let pieces = whole.around_hole(Rect { left: middle, top: middle, right: side - 2, bottom: side - 5 });
            let hole = Rect { left: middle, top: middle, right: side - 2, bottom: side - 5 };

            assert_eq!(zoomed(zoom, &[whole]), zoomed(zoom, &[pieces, vec![hole]].concat()), "{zoom}");
        }
    }
}
