const LIGHTS: u32 = 1 << 16;
const SIGN: u32 = 1 << 15;
const FRACTION_BITS: u32 = 10;
const FRACTIONS: f32 = 1024.0;
const EXPONENT_MASK: u32 = 0x1F;
const EXPONENT_BIAS: i32 = 15;
const SMALLEST_LIGHT: f32 = 1.0 / 16_777_216.0;
const OPAQUE: u32 = 0xFF00_0000;
const BRIGHTEST_SHADE: f32 = 255.0;
const LINEAR_UP_TO: f32 = 0.003_130_8;
const LINEAR_SLOPE: f32 = 12.92;
const CURVE_SCALE: f32 = 1.055;
const CURVE_OFFSET: f32 = 0.055;
const CURVE_POWER: f32 = 1.0 / 2.4;

pub type HalfPixel = [u16; 4];

pub struct Shades(Vec<u8>);

impl Shades {
    pub fn with_white_at(white: f32) -> Shades {
        Shades((0..LIGHTS).map(|half| shade_of(light_of(half) / white)).collect())
    }

    pub fn bgra(&self, [red, green, blue, _]: HalfPixel) -> u32 {
        let [red, green, blue] = [red, green, blue].map(|half| u32::from(self.0[usize::from(half)]));

        OPAQUE | red << 16 | green << 8 | blue
    }
}

fn light_of(half: u32) -> f32 {
    if half & SIGN != 0 {
        return 0.0;
    }

    let exponent = (half >> FRACTION_BITS & EXPONENT_MASK) as i32;
    let fraction = (half & (FRACTIONS as u32 - 1)) as f32;

    match exponent {
        0 => fraction * SMALLEST_LIGHT,
        _ => (1.0 + fraction / FRACTIONS) * 2.0_f32.powi(exponent - EXPONENT_BIAS),
    }
}

pub fn shade_of(light: f32) -> u8 {
    let light = light.min(1.0);

    let shade = match light <= LINEAR_UP_TO {
        true => light * LINEAR_SLOPE,
        false => CURVE_SCALE * light.powf(CURVE_POWER) - CURVE_OFFSET,
    };

    (shade * BRIGHTEST_SHADE).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: u16 = 0x3C00;
    const BRIGHTEST: u16 = 0x7BFF;
    const MINUS_ONE: u16 = 0xBC00;

    fn light_shown_as(shade: u8) -> f32 {
        let shade = f32::from(shade) / BRIGHTEST_SHADE;

        match shade <= LINEAR_UP_TO * LINEAR_SLOPE {
            true => shade / LINEAR_SLOPE,
            false => ((shade + CURVE_OFFSET) / CURVE_SCALE).powf(1.0 / CURVE_POWER),
        }
    }

    fn half_nearest_to(light: f32) -> u16 {
        let away = |half: &u16| (light_of(u32::from(*half)) - light).abs();

        (0..=BRIGHTEST).min_by(|one, other| away(one).total_cmp(&away(other))).unwrap()
    }

    #[test]
    fn every_shade_comes_back_whatever_the_brightness_of_white() {
        for white in [1.0, 2.5, 6.0] {
            let shades = Shades::with_white_at(white);

            for shade in (0..=u8::MAX).step_by(5) {
                let half = half_nearest_to(light_shown_as(shade) * white);

                assert_eq!(shades.0[usize::from(half)], shade, "white at {white}");
            }
        }
    }

    #[test]
    fn what_shines_more_than_white_is_white_and_what_has_no_light_is_black() {
        let shades = Shades::with_white_at(2.0);

        assert_eq!(shades.bgra([BRIGHTEST; 4]), 0xFFFF_FFFF);
        assert_eq!(shades.bgra([MINUS_ONE, 0, 0, 0]), 0xFF00_0000);
    }

    #[test]
    fn each_channel_goes_to_its_place() {
        let shades = Shades::with_white_at(1.0);

        assert_eq!(shades.bgra([ONE, 0, 0, ONE]), 0xFFFF_0000);
        assert_eq!(shades.bgra([0, ONE, 0, ONE]), 0xFF00_FF00);
        assert_eq!(shades.bgra([0, 0, ONE, ONE]), 0xFF00_00FF);
    }
}
