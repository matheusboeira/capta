mod content;
mod eyes;
mod field;
mod search;
mod shades;
mod symbol;
mod warp;

use self::{
    field::Field,
    search::codes_in,
    shades::{Brightness, Shades},
};
use super::{geometry::Rect, image::Image};

const THRESHOLDS: [fn(&Brightness) -> Shades; 2] = [Shades::by_the_whole, Shades::by_the_surroundings];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCode {
    pub text: String,
    pub area: Rect,
}

pub fn read_codes(image: &Image) -> Vec<QrCode> {
    let field = Field::new();
    let brightness = Brightness::of(image);
    let ways = [brightness.inverted(), brightness];
    let [light_on_dark, dark_on_light] = &ways;
    let tries = THRESHOLDS.iter().flat_map(|threshold| [threshold(dark_on_light), threshold(light_on_dark)]);

    tries.map(|shades| codes_in(&field, &shades)).find(|codes| !codes.is_empty()).unwrap_or_default()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::domain::geometry::Point;

    pub const LINK: [u64; 25] = [
        0x1fda77f, 0x104b141, 0x174655d, 0x175df5d, 0x175b75d, 0x105c841, 0x1fd557f, 0x13400, 0x117eef9, 0x1f0569a,
        0xff2eec, 0x19938a6, 0x66baef, 0x1700f12, 0x26433c, 0x199636, 0x1cf6ffc, 0x11110, 0x1fd3d50, 0x104a91d,
        0x17559fd, 0x1744ce7, 0x17443ca, 0x104947e, 0x1fd6ec7,
    ];
    const PAYMENT: [u64; 49] = [
        0x1fcc96827817f,
        0x1049aa7e05741,
        0x175930976a35d,
        0x175b34f02d25d,
        0x17593bfed985d,
        0x1058edc60dc41,
        0x1fd555555557f,
        0x19df45f2300,
        0x17cd3f7e0167c,
        0x1e30c2e2598f2,
        0x18648f1ea7641,
        0x1a340c015a278,
        0x1865d6f02b1c7,
        0x3854c0058262,
        0x5f7969fb5e9d,
        0x92f48a13a079,
        0x14fcd39a09905,
        0x121076b948aea,
        0xee11a3607809,
        0x16bd8ea84623b,
        0x4eb4b50ad147,
        0x17b504a9d0242,
        0x11f86cfe0edf5,
        0x1d113cc5f2b19,
        0xd5433d6cd15d,
        0xf18a8c65b31a,
        0xdfcf67c8ddf5,
        0x15117ed3d0b8b,
        0x5e7890c3a67,
        0x324bbf2592ea,
        0x1ed08d02a7fc9,
        0x4aa7f1d3285a,
        0x1949f56205b75,
        0x13a40e336ab08,
        0x195cd4f02637b,
        0x1a3c429d70089,
        0x1454332a05377,
        0x785449043306,
        0x8c2641a0fd61,
        0xe053cd5f4021,
        0x1c57957ec3ffd,
        0x1416c64b31a,
        0x1fc29fd4a6559,
        0x105aecc53e119,
        0x175172fce97f7,
        0x175580637b3fb,
        0x175c4e99b5e08,
        0x1049f4b939d59,
        0x1fdca2120b187,
    ];
    const PAYMENT_TEXT: &str = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d3-a456-426655440000520400005303986540525.005802BR5913Padaria Teste6008SAO PAULO62070503***6304ABCD";
    const MODULE: i32 = 3;
    const WIDTH: i32 = 400;
    pub const PAPER: u32 = 0xFFFF_FFFF;
    const INK: u32 = 0xFF00_0000;

    pub fn screen(codes: &[(&[u64], Point)], [paper, ink]: [u32; 2]) -> Image {
        let mut bgra_pixels = vec![paper; (WIDTH * WIDTH) as usize];

        for (rows, at) in codes {
            let side = rows.len() as i32;
            let is_dark = |x: i32, y: i32| rows[y as usize] >> (side - 1 - x) & 1 == 1;
            let dark = (0..side * MODULE).flat_map(|y| (0..side * MODULE).map(move |x| (x, y)));

            for (x, y) in dark.filter(|(x, y)| is_dark(x / MODULE, y / MODULE)) {
                bgra_pixels[((at.y + y) * WIDTH + at.x + x) as usize] = ink;
            }
        }

        Image { width: WIDTH, height: WIDTH, bgra_pixels }
    }

    #[test]
    fn a_code_on_the_screen_is_read_with_its_place() {
        let codes = read_codes(&screen(&[(&LINK, Point { x: 40, y: 60 })], [PAPER, INK]));

        assert_eq!(
            codes,
            [QrCode {
                text: "https://exemplo.com".into(),
                area: Rect { left: 40, top: 60, right: 115, bottom: 135 }
            }]
        );
    }

    #[test]
    fn two_codes_and_a_long_one_with_its_text_in_blocks_are_read_together() {
        let places = [(&LINK[..], Point { x: 20, y: 20 }), (&PAYMENT[..], Point { x: 180, y: 160 })];
        let mut texts: Vec<String> =
            read_codes(&screen(&places, [PAPER, INK])).into_iter().map(|code| code.text).collect();
        texts.sort();

        assert_eq!(texts, [PAYMENT_TEXT, "https://exemplo.com"]);
    }

    #[test]
    fn a_light_code_on_a_dark_screen_is_read_too() {
        let codes = read_codes(&screen(&[(&LINK, Point { x: 40, y: 60 })], [0xFF1E_1E1E, 0xFFF0_F0F0]));

        assert_eq!(codes[0].text, "https://exemplo.com");
    }

    #[test]
    fn a_code_with_a_stain_on_it_is_still_read_and_a_ruined_one_is_not() {
        let stained = |stain: u64| {
            let mut rows = LINK;
            rows[10..14].iter_mut().for_each(|row| *row &= !stain);

            read_codes(&screen(&[(&rows, Point { x: 40, y: 60 })], [PAPER, INK]))
        };

        assert_eq!(stained(0x3F << 10).len(), 1);
        assert_eq!(stained(u64::MAX), []);
    }

    #[test]
    fn a_screen_with_no_code_gives_nothing() {
        assert_eq!(read_codes(&screen(&[], [PAPER, INK])), []);
    }
}
