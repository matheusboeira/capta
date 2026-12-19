use crate::domain::geometry::Rect;

const PASSES: i32 = 3;
const OPAQUE: u32 = 0xFF00_0000;
const CHANNEL: u32 = 0xFF;
const CHANNEL_SHIFTS: [u32; 3] = [0, 8, 16];
const LANE_BITS: u32 = 21;
const LANE_SHIFTS: [u32; 3] = [0, LANE_BITS, 2 * LANE_BITS];
const LANE: u64 = (1 << LANE_BITS) - 1;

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

pub fn blurred(source: Source<'_>, blurring: Blurring, wanted: Rect) -> Vec<u32> {
    let Blurring { area, radius } = blurring;

    let Some(shown) = wanted.intersection(area) else {
        return Vec::new();
    };

    let window = shown.inflated(PASSES * radius).intersection(area).unwrap_or(shown);
    let plane = Plane::of(source, window);
    let across = (0..PASSES).fold(plane, |plane, _| plane.across(radius));
    let down = (0..PASSES).fold(across, |plane, _| plane.down(radius));

    down.part(shown.translated(window.origin().opposite()))
}

impl Plane {
    fn of(source: Source<'_>, window: Rect) -> Plane {
        let width = window.width() as usize;
        let start_of = |row: i32| (row * source.width + window.left) as usize;
        let rows = (window.top..window.bottom).flat_map(|row| &source.pixels[start_of(row)..start_of(row) + width]);

        Plane { pixels: rows.copied().collect(), width }
    }

    fn row(&self, index: i32) -> &[u32] {
        let last = (self.pixels.len() / self.width) as i32 - 1;
        let start = index.clamp(0, last) as usize * self.width;

        &self.pixels[start..start + self.width]
    }

    fn across(&self, radius: i32) -> Plane {
        let mut pixels = Vec::with_capacity(self.pixels.len());
        self.pixels.chunks_exact(self.width).for_each(|row| pixels.extend(box_blurred(row, radius)));

        Plane { pixels, width: self.width }
    }

    fn down(&self, radius: i32) -> Plane {
        let span = span_of(radius);
        let height = (self.pixels.len() / self.width) as i32;
        let first = (-radius..=radius).fold(vec![0; self.width], |sums, index| added(sums, self.row(index)));
        let mut pixels = Vec::with_capacity(self.pixels.len());

        (0..height).fold(first, |sums, index| {
            pixels.extend(sums.iter().map(|sum| averaged(*sum, span)));
            let moves = self.row(index + radius + 1).iter().zip(self.row(index - radius));

            sums.into_iter()
                .zip(moves)
                .map(|(sum, (entering, leaving))| sum + spread(*entering) - spread(*leaving))
                .collect()
        });

        Plane { pixels, width: self.width }
    }

    fn part(&self, inner: Rect) -> Vec<u32> {
        let rows = (inner.top..inner.bottom).map(|row| row as usize * self.width);
        let (left, right) = (inner.left as usize, inner.right as usize);

        rows.flat_map(|start| &self.pixels[start + left..start + right]).copied().collect()
    }
}

fn added(sums: Vec<u64>, row: &[u32]) -> Vec<u64> {
    sums.into_iter().zip(row).map(|(sum, pixel)| sum + spread(*pixel)).collect()
}

fn box_blurred(line: &[u32], radius: i32) -> impl Iterator<Item = u32> {
    let last = line.len() as i32 - 1;
    let at = move |index: i32| spread(line[index.clamp(0, last) as usize]);
    let span = span_of(radius);
    let first_sum: u64 = (-radius..=radius).map(at).sum();

    let sums = (0..=last).scan(first_sum, move |sum, index| {
        let current = *sum;
        *sum = *sum + at(index + radius + 1) - at(index - radius);

        Some(current)
    });

    sums.map(move |sum| averaged(sum, span))
}

fn span_of(radius: i32) -> u64 {
    (2 * radius + 1) as u64
}

fn spread(pixel: u32) -> u64 {
    CHANNEL_SHIFTS
        .iter()
        .zip(LANE_SHIFTS)
        .fold(0, |lanes, (shift, lane)| lanes | u64::from(pixel >> shift & CHANNEL) << lane)
}

fn averaged(sum: u64, span: u64) -> u32 {
    let channel = |lane: u32| (((sum >> lane & LANE) + span / 2) / span) as u32;

    CHANNEL_SHIFTS.iter().zip(LANE_SHIFTS).fold(OPAQUE, |pixel, (shift, lane)| pixel | channel(lane) << shift)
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
