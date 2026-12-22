use std::thread;

use crate::domain::geometry::{Rect, Size};

const OPAQUE: u32 = 0xFF00_0000;
const PRECISION: i32 = 16;
const HALF: i32 = 1 << (PRECISION - 1);
const DARKEST: i32 = 16;
const NO_COLOR: i32 = 128;
const LIGHT: i32 = 76_309;
const BRIGHTEST: i32 = 255;
const RED_GREEN_BLUE: [u32; 3] = [16, 8, 0];
const PIXELS_PER_COLOR: i32 = 4;
const MOST_THREADS: usize = 8;
const TALLEST_IN_BT_601: i32 = 576;
const SHARPER_BETWEEN_BLOCKS: u64 = 4;
const BT_601: Formula = Formula {
    red_of_v: 104_597,
    green_of_u: -25_675,
    green_of_v: -53_279,
    blue_of_u: 132_201,
    to_light: [16_829, 33_039, 6_416],
    to_u: [-9_714, -19_071, 28_785],
    to_v: [28_785, -24_104, -4_681],
};
const BT_709: Formula = Formula {
    red_of_v: 117_489,
    green_of_u: -13_975,
    green_of_v: -34_925,
    blue_of_u: 138_438,
    to_light: [11_966, 40_254, 4_064],
    to_u: [-6_596, -22_189, 28_785],
    to_v: [28_785, -26_145, -2_640],
};

struct Formula {
    red_of_v: i32,
    green_of_u: i32,
    green_of_v: i32,
    blue_of_u: i32,
    to_light: [i32; 3],
    to_u: [i32; 3],
    to_v: [i32; 3],
}

impl Formula {
    fn of_a_video(size: Size) -> &'static Formula {
        [&BT_709, &BT_601][usize::from(size.height <= TALLEST_IN_BT_601)]
    }

    fn tint_of(&self, u: i32, v: i32) -> [i32; 3] {
        [self.red_of_v * v, self.green_of_u * u + self.green_of_v * v, self.blue_of_u * u]
    }

    fn light_of(&self, pixel: u32) -> u8 {
        (DARKEST + ((weighed(channels(pixel), self.to_light) + HALF) >> PRECISION)) as u8
    }

    fn color_of(&self, block: [u32; 4]) -> [u8; 2] {
        let add = |sum: [i32; 3], pixel: [i32; 3]| std::array::from_fn(|channel| sum[channel] + pixel[channel]);
        let sum = block.map(channels).into_iter().fold([0; 3], add);
        let whole = PIXELS_PER_COLOR << PRECISION;

        [self.to_u, self.to_v].map(|weights| (NO_COLOR + (weighed(sum, weights) + whole / 2).div_euclid(whole)) as u8)
    }
}

pub fn bgra_from(bytes: &[u8], stride: usize, size: Size) -> Vec<u32> {
    let (width, height) = (size.width as usize, size.height as usize);
    let mut pixels = vec![OPAQUE; width * height];
    let rows = bytes.len() / stride * 2 / 3;
    let (lights, colors) = bytes.split_at(rows * stride);

    if width == 0 || rows < height {
        return pixels;
    }

    let formula = Formula::of_a_video(size);
    let band = height.div_ceil(threads_to_use());

    thread::scope(|scope| {
        for (index, painted) in pixels.chunks_mut(band * width).enumerate() {
            scope.spawn(move || {
                for (row, pixels) in (index * band..).zip(painted.chunks_mut(width)) {
                    paint_row(&lights[row * stride..][..width], &colors[row / 2 * stride..], pixels, formula);
                }
            });
        }
    });

    pixels
}

fn paint_row(lights: &[u8], colors: &[u8], pixels: &mut [u32], formula: &Formula) {
    let pairs = pixels.chunks_mut(2).zip(lights.chunks(2)).zip(colors.as_chunks::<2>().0);

    for ((pixels, lights), [u, v]) in pairs {
        let (u, v) = (i32::from(*u) - NO_COLOR, i32::from(*v) - NO_COLOR);
        let tint = formula.tint_of(u, v);

        for (pixel, light) in pixels.iter_mut().zip(lights) {
            let light = (i32::from(*light) - DARKEST) * LIGHT + HALF;
            let [red, green, blue] = tint.map(|tint| ((light + tint) >> PRECISION).clamp(0, BRIGHTEST) as u32);
            *pixel = OPAQUE | red << 16 | green << 8 | blue;
        }
    }
}

pub fn packed(bytes: &[u8], stride: usize, size: Size) -> Vec<u8> {
    let (width, height) = (size.width as usize, size.height as usize);
    let rows = bytes.len() / stride * 2 / 3;

    if rows < height {
        return [vec![DARKEST as u8; width * height], vec![NO_COLOR as u8; width * height / 2]].concat();
    }

    let shown = (0..height).chain(rows..rows + height / 2);

    shown.map(|row| &bytes[row * stride..][..width]).collect::<Vec<_>>().concat()
}

pub fn even(area: Rect) -> Rect {
    Rect {
        left: area.left & !1,
        top: area.top & !1,
        right: (area.right + 1) & !1,
        bottom: (area.bottom + 1) & !1,
    }
}

pub fn write_over(packed: &mut [u8], size: Size, area: Rect, pixels: &[u32]) {
    let (width, across) = (size.width as usize, area.width() as usize);
    let (left, top) = (area.left as usize, area.top as usize);
    let (lights, colors) = packed.split_at_mut(width * size.height as usize);
    let formula = Formula::of_a_video(size);

    for (row, line) in (top..).zip(pixels.chunks(across)) {
        for (light, pixel) in lights[row * width + left..].iter_mut().zip(line) {
            *light = formula.light_of(*pixel);
        }
    }

    for (row, lines) in (top / 2..).zip(pixels.chunks_exact(2 * across)) {
        let (above, below) = lines.split_at(across);
        let blocks = above.as_chunks::<2>().0.iter().zip(below.as_chunks::<2>().0);

        for (color, (above, below)) in colors[row * width + left..].as_chunks_mut::<2>().0.iter_mut().zip(blocks) {
            *color = formula.color_of([above[0], above[1], below[0], below[1]]);
        }
    }
}

pub fn doubled(pixels: &[u32], size: Size) -> Vec<u8> {
    let (width, height) = (size.width as usize, size.height as usize);
    let across = width / 2;
    let formula = Formula::of_a_video(size);
    let mut packed = vec![0; width * height * 3 / 2];

    if across == 0 || height < 2 {
        return packed;
    }

    let (lights, colors) = packed.split_at_mut(width * height);
    let rows = (height / 2).div_ceil(threads_to_use());
    let bands =
        pixels.chunks(rows * across).zip(lights.chunks_mut(2 * rows * width)).zip(colors.chunks_mut(rows * width));

    thread::scope(|scope| {
        for ((pixels, lights), colors) in bands {
            scope.spawn(move || {
                let targets = lights.chunks_mut(2 * width).zip(colors.chunks_mut(width));

                for (row, (lights, colors)) in pixels.chunks(across).zip(targets) {
                    double_row(row, lights, colors, formula);
                }
            });
        }
    });

    packed
}

fn double_row(row: &[u32], lights: &mut [u8], colors: &mut [u8], formula: &Formula) {
    let (above, below) = lights.split_at_mut(lights.len() / 2);
    let targets = above.as_chunks_mut::<2>().0.iter_mut().zip(colors.as_chunks_mut::<2>().0);

    for (pixel, (light, color)) in row.iter().zip(targets) {
        *light = [formula.light_of(*pixel); 2];
        *color = formula.color_of([*pixel; 4]);
    }

    below.copy_from_slice(above);
}

pub fn is_doubled(packed: &[u8], size: Size) -> bool {
    let width = size.width as usize;
    let rows = || packed[..width * size.height as usize].chunks(width);
    let inside: u64 = rows().map(contrast_of_pairs).sum();
    let between: u64 = rows().map(|row| contrast_of_pairs(&row[1..])).sum();

    inside * SHARPER_BETWEEN_BLOCKS < between
}

fn contrast_of_pairs(row: &[u8]) -> u64 {
    row.as_chunks::<2>().0.iter().map(|[one, other]| u64::from(one.abs_diff(*other))).sum()
}

fn threads_to_use() -> usize {
    thread::available_parallelism().map_or(1, usize::from).min(MOST_THREADS)
}

fn channels(pixel: u32) -> [i32; 3] {
    RED_GREEN_BLUE.map(|shift| (pixel >> shift) as i32 & BRIGHTEST)
}

fn weighed([red, green, blue]: [i32; 3], weights: [i32; 3]) -> i32 {
    red * weights[0] + green * weights[1] + blue * weights[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Point;

    const WHITE: u32 = 0xFFFF_FFFF;
    const BLACK: u32 = 0xFF00_0000;
    const FULL_HD: Size = Size { width: 2, height: 1_080 };
    const SMALL: Size = Size { width: 2, height: 576 };
    const RED: u32 = 0xFFE5_3935;

    fn seen_in(size: Size, [light, u, v]: [u8; 3]) -> u32 {
        let lights = vec![light; (size.width * size.height) as usize];
        let colors = [u, v].repeat((size.height / 2) as usize);

        bgra_from(&[lights, colors].concat(), 2, size)[0]
    }

    fn farthest_channel(one: u32, other: u32) -> i32 {
        let apart = channels(one).into_iter().zip(channels(other)).map(|(one, other)| (one - other).abs());

        apart.max().unwrap()
    }

    #[test]
    fn the_colors_of_a_full_hd_video_come_back() {
        assert_eq!(seen_in(FULL_HD, [235, 128, 128]), WHITE);
        assert_eq!(seen_in(FULL_HD, [16, 128, 128]), BLACK);
        assert_eq!(seen_in(FULL_HD, [126, 128, 128]), 0xFF80_8080);
        assert_eq!(seen_in(FULL_HD, [63, 102, 240]), 0xFFFF_0100);
    }

    #[test]
    fn a_video_up_to_576_tall_has_the_colors_windows_wrote_in_it() {
        assert!(farthest_channel(seen_in(SMALL, [109, 101, 204]), RED) <= 2);
        assert!(farthest_channel(seen_in(Size { height: 578, ..SMALL }, [96, 109, 204]), RED) <= 2);
    }

    #[test]
    fn what_is_written_over_a_picture_is_seen_in_its_color_and_the_rest_stays() {
        for size in [Size { width: 8, height: 576 }, Size { width: 8, height: 1_080 }] {
            let mut packed = vec![128; (size.width * size.height * 3 / 2) as usize];
            let area = Rect { left: 2, top: 4, right: 6, bottom: 8 };
            write_over(&mut packed, size, area, &[RED; 16]);
            let seen = bgra_from(&packed, 8, size);

            for (index, pixel) in (0..).zip(&seen) {
                let at = Point { x: index % size.width, y: index / size.width };
                let wanted = [0xFF82_8282, RED][usize::from(area.contains(at))];

                assert!(farthest_channel(*pixel, wanted) <= 2, "{at:?} {pixel:08X}");
            }
        }
    }

    #[test]
    fn a_doubled_picture_shows_each_pixel_as_a_block_in_its_own_color() {
        let colors = [RED, WHITE, 0xFF1E_88E5, 0xFF43_A047, BLACK, 0xFFFB_C02D];
        let (across, down) = (6, 300);
        let source: Vec<u32> = (0..across * down).map(|index| colors[(index + index / across) % 6]).collect();
        let size = Size { width: 2 * across as i32, height: 2 * down as i32 };
        let seen = bgra_from(&doubled(&source, size), 2 * across, size);

        for (index, pixel) in seen.iter().enumerate() {
            let (x, y) = (index % (2 * across), index / (2 * across));

            assert!(farthest_channel(*pixel, source[y / 2 * across + x / 2]) <= 3, "{x} {y} {pixel:08X}");
        }

        assert!(doubled(&[], Size { width: 0, height: 0 }).is_empty());
    }

    #[test]
    fn a_doubled_picture_is_told_from_a_plain_one_also_after_the_compression_moved_its_lights() {
        let size = Size { width: 64, height: 32 };
        let letters =
            |across: usize| (0..across * 16).map(|index| [BLACK, WHITE][index * 7 / 3 % 2]).collect::<Vec<_>>();
        let mut twice = doubled(&letters(32), size);
        twice.iter_mut().enumerate().for_each(|(index, light)| *light += (index * 5 % 3) as u8);
        let mut plain = vec![128; 64 * 32 * 3 / 2];
        write_over(&mut plain, size, Rect::sized(Point::default(), size), &letters(128));

        assert!(is_doubled(&twice, size));
        assert!(!is_doubled(&plain, size));
        assert!(!is_doubled(&[128; 64 * 32 * 3 / 2], size));
    }

    #[test]
    fn a_packed_picture_leaves_the_padding_out() {
        let (light, color, padding) = ([200, 200, 1, 1], [90, 110, 1, 1], [1; 4]);
        let bytes = [light, light, padding, padding, color, padding].concat();

        assert_eq!(packed(&bytes, 4, Size { width: 2, height: 2 }), [200, 200, 200, 200, 90, 110]);
    }

    #[test]
    fn a_packed_picture_that_came_short_is_black() {
        let short = packed(&[235; 6], 2, Size { width: 2, height: 4 });

        assert_eq!(short, [[16; 4], [16; 4], [128; 4]].concat());
    }

    #[test]
    fn an_area_is_widened_to_whole_blocks_of_color() {
        let area = Rect { left: 3, top: 4, right: 7, bottom: 9 };

        assert_eq!(even(area), Rect { left: 2, top: 4, right: 8, bottom: 10 });
    }

    #[test]
    fn the_padding_of_the_rows_and_the_rows_left_over_stay_out() {
        let size = Size { width: 3, height: 3 };
        let (light, padding) = (235, 16);
        let row = [light, light, light, padding];
        let bytes = [[row; 3].concat(), vec![padding; 4], vec![128; 8]].concat();

        assert_eq!(bgra_from(&bytes, 4, size), vec![WHITE; 9]);
    }

    #[test]
    fn a_picture_that_came_short_is_black() {
        assert_eq!(bgra_from(&[235; 6], 2, Size { width: 2, height: 4 }), vec![BLACK; 8]);
    }
}
