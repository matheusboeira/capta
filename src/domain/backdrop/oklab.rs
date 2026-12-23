use crate::domain::{bright_colors::shade_of, shapes::Color};

const CHANNEL_MAX: f32 = 255.0;
const CURVED_ABOVE: f32 = 0.040_45;
const LINEAR_SLOPE: f32 = 12.92;
const CURVE_SCALE: f32 = 1.055;
const CURVE_OFFSET: f32 = 0.055;
const CURVE_POWER: f32 = 2.4;
const CHROMA_STEP: f32 = 0.005;
const PAST_THE_RANGE: f32 = 0.0005;
const SAMPLES: usize = 20_000;
const SECTORS: usize = 24;
const FULL_TURN: f32 = 360.0;
const LEAST_CHROMA: f32 = 0.04;
const LEAST_COLORED_SHARE: usize = 400;

const TO_CONES: [[f32; 3]; 3] =
    [[0.412_22, 0.536_33, 0.051_45], [0.211_9, 0.680_7, 0.107_4], [0.088_3, 0.281_72, 0.629_98]];
const FROM_CONES: [[f32; 3]; 3] =
    [[0.210_45, 0.793_62, -0.004_07], [1.978, -2.428_59, 0.450_59], [0.025_9, 0.782_77, -0.808_68]];
const TO_ROOTS: [[f32; 3]; 3] = [[1.0, 0.396_34, 0.215_8], [1.0, -0.105_56, -0.063_85], [1.0, -0.089_48, -1.291_49]];
const TO_LIGHT: [[f32; 3]; 3] =
    [[4.076_74, -3.307_71, 0.230_97], [-1.268_44, 2.609_76, -0.341_32], [-0.004_2, -0.703_42, 1.707_61]];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab([f32; 3]);

impl Oklab {
    pub fn of(color: Color) -> Oklab {
        let light = [color.red, color.green, color.blue].map(light_of);

        Oklab(turned(FROM_CONES, turned(TO_CONES, light).map(f32::cbrt)))
    }

    pub fn mixed(self, other: Oklab, share: f32) -> Oklab {
        let [lightness, green_red, blue_yellow] = self.0;
        let [other_lightness, other_green_red, other_blue_yellow] = other.0;
        let between = |from: f32, to: f32| from + (to - from) * share;

        Oklab([
            between(lightness, other_lightness),
            between(green_red, other_green_red),
            between(blue_yellow, other_blue_yellow),
        ])
    }

    pub fn color(self) -> Color {
        let [red, green, blue] = self.light().map(|light| shade_of(light.max(0.0)));

        Color { red, green, blue }
    }

    fn toned(lightness: f32, chroma: f32, hue: f32) -> Oklab {
        let (sine, cosine) = hue.to_radians().sin_cos();

        Oklab([lightness, chroma * cosine, chroma * sine])
    }

    fn light(self) -> [f32; 3] {
        turned(TO_LIGHT, turned(TO_ROOTS, self.0).map(|root| root.powi(3)))
    }

    fn is_shown_whole(self) -> bool {
        self.light().iter().all(|light| (-PAST_THE_RANGE..=1.0 + PAST_THE_RANGE).contains(light))
    }

    fn chroma(self) -> f32 {
        self.0[1].hypot(self.0[2])
    }

    fn sector(self) -> usize {
        (hue_at([self.0[1], self.0[2]]) / FULL_TURN * SECTORS as f32) as usize % SECTORS
    }
}

pub fn tone(lightness: f32, chroma: f32, hue: f32) -> Color {
    let steps = (chroma / CHROMA_STEP).ceil() as i32;
    let weaker = (0..=steps).map(|step| Oklab::toned(lightness, chroma - step as f32 * CHROMA_STEP, hue));
    let shown = weaker.into_iter().find(|tone| tone.is_shown_whole());

    shown.unwrap_or(Oklab::toned(lightness, 0.0, hue)).color()
}

pub fn main_hue(pixels: &[u32]) -> Option<f32> {
    let step = (pixels.len() / SAMPLES) | 1;
    let sampled = pixels.len().div_ceil(step);
    let tones = pixels.iter().step_by(step).map(|pixel| Oklab::of(Color::from_bgra(*pixel)));
    let mut sums = [[0.0_f32; 2]; SECTORS];
    let mut colored = 0;

    for tone in tones.filter(|tone| tone.chroma() >= LEAST_CHROMA) {
        let sum = &mut sums[tone.sector()];
        *sum = [sum[0] + tone.0[1] / tone.chroma(), sum[1] + tone.0[2] / tone.chroma()];
        colored += 1;
    }

    let around = |sector: usize| {
        let near = [sector + SECTORS - 1, sector, sector + 1].map(|near| sums[near % SECTORS]);

        [near.iter().map(|sum| sum[0]).sum(), near.iter().map(|sum| sum[1]).sum()]
    };

    let strongest = (0..SECTORS).map(around).max_by(|one, other| length(*one).total_cmp(&length(*other)))?;

    (colored * LEAST_COLORED_SHARE >= sampled && colored > 0).then(|| hue_at(strongest))
}

fn length([across, down]: [f32; 2]) -> f32 {
    across.hypot(down)
}

fn hue_at([green_red, blue_yellow]: [f32; 2]) -> f32 {
    blue_yellow.atan2(green_red).to_degrees().rem_euclid(FULL_TURN)
}

fn light_of(channel: u8) -> f32 {
    let shade = f32::from(channel) / CHANNEL_MAX;

    match shade > CURVED_ABOVE {
        true => ((shade + CURVE_OFFSET) / CURVE_SCALE).powf(CURVE_POWER),
        false => shade / LINEAR_SLOPE,
    }
}

fn turned(by: [[f32; 3]; 3], values: [f32; 3]) -> [f32; 3] {
    by.map(|row| row.iter().zip(values).map(|(factor, value)| factor * value).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::PALETTE;

    const WHITE: u32 = 0xFFFF_FFFF;
    const BLUE: u32 = 0xFF1E_88E5;

    fn hex(lightness: f32, chroma: f32, hue: f32) -> String {
        tone(lightness, chroma, hue).hex()
    }

    #[test]
    fn a_color_comes_back_from_oklab_as_it_was() {
        for color in PALETTE {
            assert_eq!(Oklab::of(color).color(), color);
        }
    }

    #[test]
    fn halfway_between_two_colors_is_bright_instead_of_muddy() {
        let middle = Oklab::of(PALETTE[1]).mixed(Oklab::of(PALETTE[3]), 0.5).color();

        assert_eq!(Oklab::of(PALETTE[1]).mixed(Oklab::of(PALETTE[3]), 0.0).color(), PALETTE[1]);
        assert!(middle.green > 170, "{middle:?}");
    }

    #[test]
    fn a_tone_too_strong_for_the_screen_loses_strength_and_keeps_its_lightness() {
        let strong = tone(0.55, 0.4, 152.0);
        let Oklab([lightness, ..]) = Oklab::of(strong);

        assert!((lightness - 0.55).abs() < 0.01, "{strong:?} {lightness}");
        assert_eq!(hex(1.0, 0.0, 0.0), "#FFFFFF");
    }

    #[test]
    fn the_main_hue_is_the_one_with_most_color_and_grays_have_none() {
        let mut page = vec![WHITE; 1000];
        assert_eq!(main_hue(&page), None);

        page[..40].fill(BLUE);
        page[40..50].fill(0xFFE5_3935);
        let hue = main_hue(&page).unwrap();

        assert!((240.0..265.0).contains(&hue), "{hue}");
        assert_eq!(main_hue(&[]), None);
    }
}
