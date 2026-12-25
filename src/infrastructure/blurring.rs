use std::iter;

use super::frame::each_band;
use crate::domain::geometry::Rect;

const PASSES: i32 = 3;
const OPAQUE: u32 = 0xFF00_0000;
const CHANNEL: u32 = 0xFF;
const CHANNEL_SHIFTS: [u32; 3] = [0, 8, 16];
const LANE_BITS: u32 = 21;
const LANE_SHIFTS: [u32; 3] = [0, LANE_BITS, 2 * LANE_BITS];
const LANE: u64 = (1 << LANE_BITS) - 1;
const SHARE_BITS: u32 = 32;

#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub pixels: &'a [u32],
    pub width: i32,
}

#[derive(Clone, Copy)]
pub struct Blurring {
    pub area: Rect,
    pub radius: i32,
}

struct Plane {
    pixels: Vec<u32>,
    width: usize,
}

struct Averaging {
    half: u64,
    share: u32,
}

pub fn blurred(source: Source<'_>, blurring: Blurring, wanted: Rect) -> Vec<u32> {
    let Blurring { area, radius } = blurring;

    let Some(shown) = wanted.intersection(area) else {
        return Vec::new();
    };

    if radius == 0 {
        return cut(source, shown);
    }

    let window = shown.inflated(PASSES * radius).intersection(area).unwrap_or(shown);
    let mut plane = Plane {
        pixels: source.blurred_across(window, radius),
        width: window.width() as usize,
    };
    let mut spare = vec![0; plane.pixels.len()];

    for _ in 0..PASSES {
        plane.down(radius, &mut spare);
        std::mem::swap(&mut plane.pixels, &mut spare);
    }

    if shown == window {
        return plane.pixels;
    }

    let source = Source { pixels: &plane.pixels, width: window.width() };

    cut(source, shown.translated(window.origin().opposite()))
}

impl Source<'_> {
    fn blurred_across(self, window: Rect, radius: i32) -> Vec<u32> {
        let width = window.width() as usize;
        let mut pixels = vec![0; window.pixel_count() as usize];

        each_band(&mut pixels, width, PASSES as usize * window.pixel_count() as usize, |first, band| {
            let mut lanes = Vec::with_capacity(width + 2 * radius as usize);

            for (row, blurred) in (window.top + first..).zip(band.chunks_exact_mut(width)) {
                let start = (row * self.width + window.left) as usize;
                blurred.copy_from_slice(&self.pixels[start..start + width]);
                (0..PASSES).for_each(|_| blur_line(blurred, &mut lanes, radius));
            }
        });

        pixels
    }
}

impl Plane {
    fn row(&self, index: i32) -> &[u32] {
        let last = (self.pixels.len() / self.width) as i32 - 1;
        let start = index.clamp(0, last) as usize * self.width;

        &self.pixels[start..start + self.width]
    }

    fn down(&self, radius: i32, blurred: &mut [u32]) {
        let averaging = Averaging::over(radius);

        each_band(blurred, self.width, self.pixels.len(), |first, band| {
            let mut sums = vec![0; self.width];

            for row in first - radius..=first + radius {
                sums.iter_mut().zip(self.row(row)).for_each(|(sum, pixel)| *sum += spread(*pixel));
            }

            for (row, blurred) in (first..).zip(band.chunks_exact_mut(self.width)) {
                blurred.iter_mut().zip(&sums).for_each(|(pixel, sum)| *pixel = averaging.of(*sum));
                let moves = self.row(row + radius + 1).iter().zip(self.row(row - radius));

                for (sum, (entering, leaving)) in sums.iter_mut().zip(moves) {
                    *sum = *sum + spread(*entering) - spread(*leaving);
                }
            }
        });
    }
}

fn cut(source: Source<'_>, part: Rect) -> Vec<u32> {
    let width = part.width() as usize;
    let mut pixels = Vec::with_capacity(part.pixel_count() as usize);

    for row in part.top..part.bottom {
        let start = (row * source.width + part.left) as usize;
        pixels.extend_from_slice(&source.pixels[start..start + width]);
    }

    pixels
}

impl Averaging {
    fn over(radius: i32) -> Averaging {
        let span = (2 * radius + 1) as u64;

        Averaging { half: span / 2, share: ((1 << SHARE_BITS) / span + 1) as u32 }
    }

    fn of(&self, sum: u64) -> u32 {
        let channel = |lane: u32| ((((sum >> lane & LANE) + self.half) * u64::from(self.share)) >> SHARE_BITS) as u32;

        CHANNEL_SHIFTS.iter().zip(LANE_SHIFTS).fold(OPAQUE, |pixel, (shift, lane)| pixel | channel(lane) << shift)
    }
}

fn blur_line(line: &mut [u32], lanes: &mut Vec<u64>, radius: i32) {
    let (averaging, span) = (Averaging::over(radius), 2 * radius as usize + 1);
    let beyond = |edge: Option<&u32>| iter::repeat_n(spread(edge.copied().unwrap_or(OPAQUE)), radius as usize);
    lanes.clear();
    lanes.extend(beyond(line.first()));
    lanes.extend(line.iter().map(|pixel| spread(*pixel)));
    lanes.extend(beyond(line.last()));
    let moves = lanes[span..].iter().zip(&*lanes).map(|(entering, leaving)| (*entering, *leaving));
    let mut sum: u64 = lanes[..span].iter().sum();

    for (pixel, (entering, leaving)) in line.iter_mut().zip(moves.chain(iter::once((0, 0)))) {
        *pixel = averaging.of(sum);
        sum = sum + entering - leaving;
    }
}

fn spread(pixel: u32) -> u64 {
    CHANNEL_SHIFTS
        .iter()
        .zip(LANE_SHIFTS)
        .fold(0, |lanes, (shift, lane)| lanes | u64::from(pixel >> shift & CHANNEL) << lane)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: i32 = 24;
    const WHOLE: Rect = Rect { left: 0, top: 0, right: SIDE, bottom: SIDE };
    const RADIUS: i32 = 2;

    fn checkerboard() -> Vec<u32> {
        let cell = |index: i32| [0xFF00_0000, 0xFFFF_FFFF][((index % SIDE / 2 + index / SIDE / 2) % 2) as usize];

        (0..SIDE * SIDE).map(cell).collect()
    }

    fn blurred_part(pixels: &[u32], area: Rect, wanted: Rect) -> Vec<u32> {
        blurred(Source { pixels, width: SIDE }, Blurring { area, radius: RADIUS }, wanted)
    }

    fn part_of(pixels: &[u32], width: i32, part: Rect) -> Vec<u32> {
        let rows = (part.top..part.bottom).map(|row| (row * width + part.left) as usize);

        rows.flat_map(|start| pixels[start..start + part.width() as usize].to_vec()).collect()
    }

    #[test]
    fn the_quick_average_is_the_rounded_one_for_every_sum() {
        for radius in [1, 2, 3, 7, 16, 60, 200, 1000] {
            let (averaging, span) = (Averaging::over(radius), (2 * radius + 1) as u64);
            let is_exact = |sum: u64| u64::from(averaging.of(sum) & CHANNEL) == (sum + span / 2) / span;

            assert!((0..=u64::from(CHANNEL) * span).all(is_exact), "{radius}");
        }
    }

    #[test]
    fn a_large_area_blurred_on_several_threads_matches_its_small_pieces() {
        let side = 640;
        let pixels: Vec<u32> = (0..(side * side) as u32).map(|index| index.wrapping_mul(2_654_435_761) >> 8).collect();
        let whole = Rect { left: 0, top: 0, right: side, bottom: side };
        let blurring = Blurring { area: whole, radius: 9 };
        let source = Source { pixels: &pixels, width: side };
        let at_once = blurred(source, blurring, whole);

        for top in (0..side).step_by(80) {
            let piece = Rect { top, bottom: top + 80, ..whole };

            assert!(blurred(source, blurring, piece) == part_of(&at_once, side, piece), "{top}");
        }
    }

    #[test]
    fn no_radius_leaves_the_picture_as_it_is() {
        let pixels: Vec<u32> = (0..(SIDE * SIDE) as u32).map(|index| OPAQUE | (index * 7)).collect();
        let whole = Rect { left: 0, top: 0, right: SIDE, bottom: SIDE };
        let source = Source { pixels: &pixels, width: SIDE };

        assert_eq!(blurred(source, Blurring { area: whole, radius: 0 }, whole), pixels);
    }

    #[test]
    fn a_plain_area_stays_the_same_color() {
        let plain = vec![0xFF1E_7F03; (SIDE * SIDE) as usize];

        assert!(blurred_part(&plain, WHOLE, WHOLE).iter().all(|pixel| *pixel == 0xFF1E_7F03));
    }

    #[test]
    fn a_fine_checkerboard_turns_close_to_its_average_gray() {
        let board = checkerboard();
        let middle = Rect { left: 8, top: 8, right: 16, bottom: 16 };
        let gray_channels = |pixel: &u32| CHANNEL_SHIFTS.map(|shift| (pixel >> shift & CHANNEL).abs_diff(0x80));

        assert!(blurred_part(&board, WHOLE, middle).iter().flat_map(gray_channels).all(|distance| distance < 0x20));
    }

    #[test]
    fn a_part_outside_the_area_gives_no_pixels() {
        let board = checkerboard();
        let corner = Rect { left: 0, top: 0, right: 4, bottom: 4 };
        let beside = Rect { left: 6, top: 0, right: 10, bottom: 4 };

        assert!(blurred_part(&board, corner, beside).is_empty());
    }

    #[test]
    fn a_piece_blurred_alone_matches_that_piece_of_the_whole_area() {
        let board = checkerboard();
        let area = Rect { left: 2, top: 3, right: 22, bottom: 20 };
        let piece = Rect { left: 9, top: 4, right: 15, bottom: 12 };
        let whole = blurred_part(&board, area, area);
        let piece_of_whole = part_of(&whole, area.width(), piece.translated(area.origin().opposite()));

        assert_eq!(blurred_part(&board, area, piece), piece_of_whole);
    }

    #[test]
    fn nothing_outside_the_area_leaks_into_it() {
        let mut pixels = vec![0xFF00_0000; (SIDE * SIDE) as usize];
        let area = Rect { left: 4, top: 4, right: 12, bottom: 12 };
        pixels[(SIDE * SIDE / 2 + SIDE / 2) as usize..].fill(0xFFFF_FFFF);

        assert!(blurred_part(&pixels, area, area).iter().all(|pixel| *pixel == 0xFF00_0000));
    }

    #[test]
    fn every_blurred_pixel_is_opaque() {
        let see_through = vec![0x0012_3456; (SIDE * SIDE) as usize];

        assert!(blurred_part(&see_through, WHOLE, WHOLE).iter().all(|pixel| pixel & OPAQUE == OPAQUE));
    }
}
