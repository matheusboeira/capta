use super::montage::Millis;

pub const GIF_FRAMES_PER_SECOND: i64 = 15;

const LONGEST_SECONDS: Millis = 60;
const MILLISECONDS_PER_SECOND: Millis = 1_000;
const WIDEST: i32 = 960;
const WHOLE: i32 = 1_000;

pub fn fits_a_gif(length: Millis) -> bool {
    length / MILLISECONDS_PER_SECOND <= LONGEST_SECONDS
}

pub fn gif_zoom(width: i32, is_doubled: bool) -> i32 {
    let as_on_screen = [width, width / 2][usize::from(is_doubled)];

    as_on_screen.min(WIDEST) * WHOLE / width.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_makes_a_gif_until_its_clock_passes_one_minute() {
        assert!(fits_a_gif(8_000) && fits_a_gif(60_900));
        assert!(!fits_a_gif(61_000));
    }

    #[test]
    fn a_gif_is_never_larger_than_the_screen_nor_wider_than_960_pixels() {
        assert_eq!([640, 960, 1_280, 1_920].map(|width| gif_zoom(width, false)), [1_000, 1_000, 750, 500]);
        assert_eq!(gif_zoom(1_366, false) * 1_366 / 1_000, 958);
    }

    #[test]
    fn a_doubled_recording_goes_back_to_the_size_it_had_on_the_screen() {
        assert_eq!(gif_zoom(1_280, true), 500);
        assert_eq!(gif_zoom(2_560, true) * 2_560 / 1_000, 960);
    }
}
