use std::thread;

use crate::domain::geometry::Size;

const OPAQUE: u32 = 0xFF00_0000;
const PRECISION: i32 = 16;
const HALF: i32 = 1 << (PRECISION - 1);
const DARKEST: i32 = 16;
const NO_COLOR: i32 = 128;
const LIGHT: i32 = 76_309;
const RED_OF_V: i32 = 117_489;
const GREEN_OF_U: i32 = -13_975;
const GREEN_OF_V: i32 = -34_925;
const BLUE_OF_U: i32 = 138_438;
const BRIGHTEST: i32 = 255;
const MOST_THREADS: usize = 8;

pub fn bgra_from(bytes: &[u8], stride: usize, size: Size) -> Vec<u32> {
    let (width, height) = (size.width as usize, size.height as usize);
    let mut pixels = vec![OPAQUE; width * height];
    let rows = bytes.len() / stride * 2 / 3;
    let (lights, colors) = bytes.split_at(rows * stride);

    if width == 0 || rows < height {
        return pixels;
    }

    let threads = thread::available_parallelism().map_or(1, usize::from).min(MOST_THREADS);
    let band = height.div_ceil(threads);

    thread::scope(|scope| {
        for (index, painted) in pixels.chunks_mut(band * width).enumerate() {
            scope.spawn(move || {
                for (row, pixels) in (index * band..).zip(painted.chunks_mut(width)) {
                    paint_row(&lights[row * stride..][..width], &colors[row / 2 * stride..], pixels);
                }
            });
        }
    });

    pixels
}

fn paint_row(lights: &[u8], colors: &[u8], pixels: &mut [u32]) {
    let pairs = pixels.chunks_mut(2).zip(lights.chunks(2)).zip(colors.as_chunks::<2>().0);

    for ((pixels, lights), [u, v]) in pairs {
        let (u, v) = (i32::from(*u) - NO_COLOR, i32::from(*v) - NO_COLOR);
        let tint = [RED_OF_V * v, GREEN_OF_U * u + GREEN_OF_V * v, BLUE_OF_U * u];

        for (pixel, light) in pixels.iter_mut().zip(lights) {
            let light = (i32::from(*light) - DARKEST) * LIGHT + HALF;
            let [red, green, blue] = tint.map(|tint| ((light + tint) >> PRECISION).clamp(0, BRIGHTEST) as u32);
            *pixel = OPAQUE | red << 16 | green << 8 | blue;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: u32 = 0xFFFF_FFFF;
    const BLACK: u32 = 0xFF00_0000;

    #[test]
    fn the_colors_of_a_full_hd_video_come_back() {
        let of = |light: u8, u: u8, v: u8| {
            bgra_from(&[light, light, light, light, u, v], 2, Size { width: 2, height: 2 })[0]
        };

        assert_eq!(of(235, 128, 128), WHITE);
        assert_eq!(of(16, 128, 128), BLACK);
        assert_eq!(of(126, 128, 128), 0xFF80_8080);
        assert_eq!(of(63, 102, 240), 0xFFFF_0100);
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
