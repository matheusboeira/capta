const FIRST_SIGN: usize = ' ' as usize;
const OTHER_SIGNS: f32 = 560.0;
const SIGN_WIDTHS: [u16; 95] = [
    280, 280, 360, 560, 560, 890, 670, 190, 330, 330, 390, 580, 280, 330, 280, 280, 560, 560, 560, 560, 560, 560, 560,
    560, 560, 560, 280, 280, 580, 580, 580, 560, 1020, 670, 670, 720, 720, 670, 610, 780, 720, 280, 500, 670, 560, 830,
    720, 780, 670, 780, 720, 670, 610, 720, 670, 940, 670, 670, 610, 280, 280, 280, 470, 560, 330, 560, 560, 500, 560,
    560, 280, 560, 560, 220, 220, 500, 220, 830, 560, 560, 560, 560, 330, 500, 280, 560, 500, 720, 500, 500, 500, 330,
    260, 330, 580,
];

pub fn mean_letter_width(text: &str) -> f32 {
    let widths: Vec<f32> = text.chars().map(sign_width).collect();

    widths.iter().sum::<f32>() / widths.len().max(1) as f32
}

fn sign_width(sign: char) -> f32 {
    let place = (sign as usize).checked_sub(FIRST_SIGN);

    place.and_then(|place| SIGN_WIDTHS.get(place)).map_or(OTHER_SIGNS, |width| f32::from(*width))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_letters_make_a_narrower_word_and_unknown_ones_count_as_common() {
        assert!(mean_letter_width("illi") < 0.4 * mean_letter_width("menu"));
        assert_eq!(sign_width('W'), 940.0);
        assert_eq!(
            (sign_width('~'), sign_width('\u{7F}'), sign_width('ã'), sign_width('\t')),
            (580.0, 560.0, 560.0, 560.0)
        );
    }
}
