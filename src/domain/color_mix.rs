use super::shapes::{Color, hue_of};

pub const CODE_DIGITS: usize = 6;

const CHANNEL_MAX: f32 = 255.0;
const SIXTH_OF_A_TURN: f32 = 60.0;
const SIXTHS: f32 = 6.0;
const RED_START: f32 = 5.0;
const GREEN_START: f32 = 3.0;
const BLUE_START: f32 = 1.0;
const HEXADECIMAL: u32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorMix {
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
}

impl ColorMix {
    pub fn of(color: Color) -> ColorMix {
        let channels = [color.red, color.green, color.blue].map(|channel| f32::from(channel) / CHANNEL_MAX);
        let brightness = channels.into_iter().fold(0.0, f32::max);
        let chroma = brightness - channels.into_iter().fold(1.0, f32::min);

        ColorMix {
            hue: hue_of(channels, brightness, chroma),
            saturation: if brightness == 0.0 { 0.0 } else { chroma / brightness },
            brightness,
        }
    }

    pub fn color(self) -> Color {
        let channel = |start: f32| {
            let turn = (start + self.hue / SIXTH_OF_A_TURN) % SIXTHS;
            let lack = turn.min(4.0 - turn).clamp(0.0, 1.0);

            (CHANNEL_MAX * self.brightness * (1.0 - self.saturation * lack)).round() as u8
        };

        Color {
            red: channel(RED_START),
            green: channel(GREEN_START),
            blue: channel(BLUE_START),
        }
    }

    pub fn pure(self) -> Color {
        ColorMix { saturation: 1.0, brightness: 1.0, ..self }.color()
    }
}

pub fn color_written(digits: &str) -> Option<Color> {
    let is_whole = digits.len() == CODE_DIGITS && digits.chars().all(|digit| digit.is_digit(HEXADECIMAL));

    u32::from_str_radix(digits, HEXADECIMAL).ok().filter(|_| is_whole).map(Color::from_bgra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::PALETTE;

    #[test]
    fn every_color_comes_back_from_its_mix() {
        let grays = (0..=255).map(|level| Color { red: level, green: level, blue: level });
        let mixed = (0..0x100_0000).step_by(4099).map(Color::from_bgra);

        for color in PALETTE.into_iter().chain(grays).chain(mixed) {
            assert_eq!(ColorMix::of(color).color(), color);
        }
    }

    #[test]
    fn the_pure_color_keeps_only_the_hue_and_a_whole_turn_is_red_again() {
        let teal = ColorMix { hue: 180.0, saturation: 0.2, brightness: 0.4 };

        assert_eq!(teal.pure().hex(), "#00FFFF");
        assert_eq!(ColorMix { hue: 360.0, ..teal }.pure().hex(), "#FF0000");
    }

    #[test]
    fn a_code_is_a_color_only_with_its_six_digits() {
        assert_eq!(color_written("1a73E8").map(Color::hex).as_deref(), Some("#1A73E8"));
        assert_eq!(["1a73e", "1a73e8f", "+a73e8", "xyzxyz", ""].map(color_written), [None; 5]);
    }
}
