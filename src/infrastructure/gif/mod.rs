mod codes;
mod palette;

use std::io::{Result, Write};

use codes::compressed;
use palette::Palette;

use crate::domain::geometry::{Point, Rect, Size};

const SIGNATURE: &[u8] = b"GIF89a";
const NO_SHARED_COLORS: [u8; 3] = [0x70, 0, 0];
const REPEATS_FOREVER: &[u8] = b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00";
const KEPT_UNDER_THE_NEXT: [u8; 4] = [0x21, 0xF9, 4, 0b101];
const PICTURE: u8 = 0x2C;
const OWN_COLORS: u8 = 0x80;
const END: u8 = 0x3B;
const LARGEST_BLOCK: usize = 255;
const FEWEST_BITS: u32 = 2;
const MOST_BITS: u32 = 8;
const SHORTEST_DELAY: u32 = 2;
const TOLERANCE: u32 = 4;
const NOTHING: u32 = 0;
const OPAQUE: u32 = 0xFF00_0000;
const COLOR: u32 = 0x00FF_FFFF;
const CHANNEL_SHIFTS: [u32; 3] = [16, 8, 0];
const CHANNEL: u32 = 0xFF;

struct Waiting {
    picture: Vec<u8>,
    since: u32,
}

pub struct GifWriter<W: Write> {
    file: W,
    size: Size,
    shown: Vec<u32>,
    palette: Palette,
    waiting: Option<Waiting>,
}

impl<W: Write> GifWriter<W> {
    pub fn new(mut file: W, size: Size) -> Result<GifWriter<W>> {
        let sides = [size.width, size.height].map(|side| (side as u16).to_le_bytes()).concat();
        file.write_all(&[SIGNATURE, &sides, &NO_SHARED_COLORS, REPEATS_FOREVER].concat())?;

        Ok(GifWriter {
            file,
            size,
            shown: vec![NOTHING; (size.width * size.height) as usize],
            palette: Palette::new(),
            waiting: None,
        })
    }

    pub fn add(&mut self, pixels: &[u32], at: u32) -> Result<()> {
        let Some(area) = self.changed_area(pixels) else {
            return Ok(());
        };

        self.write_the_waiting(at)?;
        let changes = self.keep_changes(pixels, area);
        let picture = self.picture_of(area, &changes);
        self.waiting = Some(Waiting { picture, since: at });

        Ok(())
    }

    pub fn finish(mut self, at: u32) -> Result<()> {
        self.write_the_waiting(at)?;
        self.file.write_all(&[END])?;

        self.file.flush()
    }

    fn write_the_waiting(&mut self, until: u32) -> Result<()> {
        let Some(Waiting { picture, since }) = self.waiting.take() else {
            return Ok(());
        };

        let delay = until.saturating_sub(since).max(SHORTEST_DELAY) as u16;
        self.file.write_all(&KEPT_UNDER_THE_NEXT)?;
        self.file.write_all(&delay.to_le_bytes())?;

        self.file.write_all(&picture)
    }

    fn changed_area(&self, pixels: &[u32]) -> Option<Rect> {
        let width = self.size.width as usize;
        let rows = pixels.chunks_exact(width).zip(self.shown.chunks_exact(width));

        let changed_in = |(top, (new, old)): (i32, (&[u32], &[u32]))| {
            let mut pairs = new.iter().zip(old);
            let is_changed = |(new, old): (&u32, &u32)| differs(*new, *old);
            let left = pairs.clone().position(is_changed)? as i32;
            let right = pairs.rposition(is_changed)? as i32 + 1;

            Some(Rect { left, top, right, bottom: top + 1 })
        };

        (0..).zip(rows).filter_map(changed_in).reduce(Rect::union)
    }

    fn keep_changes(&mut self, pixels: &[u32], area: Rect) -> Vec<Option<u32>> {
        let width = self.size.width as usize;
        let across = area.left as usize..area.right as usize;
        let mut changes = Vec::with_capacity(area.pixel_count() as usize);

        for row in area.top as usize..area.bottom as usize {
            let new = &pixels[row * width..][across.clone()];
            let old = &mut self.shown[row * width..][across.clone()];

            changes.extend(new.iter().zip(old).map(|(new, old)| {
                let is_changed = differs(*new, *old);
                *old = [*old, new | OPAQUE][usize::from(is_changed)];

                is_changed.then_some(*new)
            }));
        }

        changes
    }

    fn picture_of(&mut self, area: Rect, changes: &[Option<u32>]) -> Vec<u8> {
        let mut colors = self.palette.choose(changes.iter().flatten().copied());
        let see_through = colors.len() as u8;
        let bits = (usize::BITS - colors.len().leading_zeros()).clamp(FEWEST_BITS, MOST_BITS);
        let place_of = |change: &Option<u32>| change.map_or(see_through, |pixel| self.palette.place_of(pixel));
        let places: Vec<u8> = changes.iter().map(place_of).collect();
        let Point { x, y } = area.origin();
        let place = [x, y, area.width(), area.height()].map(|side| (side as u16).to_le_bytes()).concat();
        colors.resize(1 << bits, [0; 3]);
        let mut picture = vec![see_through, 0, PICTURE];
        picture.extend(place);
        picture.push(OWN_COLORS | (bits - 1) as u8);
        picture.extend(colors.concat());
        picture.push(bits as u8);

        for block in compressed(&places, bits).chunks(LARGEST_BLOCK) {
            picture.push(block.len() as u8);
            picture.extend(block);
        }

        picture.push(0);

        picture
    }
}

fn differs(new: u32, old: u32) -> bool {
    let is_far = |shift: u32| (new >> shift & CHANNEL).abs_diff(old >> shift & CHANNEL) > TOLERANCE;

    old == NOTHING || (new ^ old) & COLOR != 0 && CHANNEL_SHIFTS.into_iter().any(is_far)
}

#[cfg(test)]
pub mod tests {
    use super::{codes::tests::expanded, *};

    pub struct Shown {
        pub pixels: Vec<u32>,
        pub delay: u32,
        pub area: Rect,
    }

    fn pair(bytes: &[u8]) -> i32 {
        i32::from(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub fn played(gif: &[u8]) -> (Size, Vec<Shown>) {
        let size = Size { width: pair(&gif[6..]), height: pair(&gif[8..]) };
        let mut at = SIGNATURE.len() + 7 + REPEATS_FOREVER.len();
        let mut pixels = vec![0; (size.width * size.height) as usize];
        let mut shown = Vec::new();

        while gif[at] != END {
            let (delay, see_through) = (pair(&gif[at + 4..]) as u32, gif[at + 6]);
            let [left, top, width, height] = [9, 11, 13, 15].map(|place| pair(&gif[at + place..]));
            let count = 2 << (gif[at + 17] & 7);
            let colors: Vec<&[u8]> = gif[at + 18..].chunks(3).take(count).collect();
            at += 18 + 3 * count;
            let bits = u32::from(gif[at]);
            at += 1;
            let mut coded = Vec::new();

            while gif[at] != 0 {
                let length = usize::from(gif[at]);
                coded.extend(&gif[at + 1..=at + length]);
                at += length + 1;
            }

            at += 1;

            for (index, place) in (0..).zip(expanded(&coded, bits)).filter(|(_, place)| *place != see_through) {
                let color = colors[usize::from(place)];
                let spot = (top + index / width) * size.width + left + index % width;
                pixels[spot as usize] = u32::from_be_bytes([0xFF, color[0], color[1], color[2]]);
            }

            let area = Rect::sized(Point { x: left, y: top }, Size { width, height });
            shown.push(Shown { pixels: pixels.clone(), delay, area });
        }

        (size, shown)
    }

    const SIZE: Size = Size { width: 20, height: 10 };
    const PAPER: u32 = 0xFFF4_F6F9;
    const INK: u32 = 0xFFE5_3935;

    fn with_a_dot(x: usize, y: usize) -> Vec<u32> {
        let mut pixels = vec![PAPER; 200];
        pixels[y * 20 + x] = INK;

        pixels
    }

    fn gif_of(pictures: &[(Vec<u32>, u32)], end: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut gif = GifWriter::new(&mut bytes, SIZE).unwrap();
        pictures.iter().for_each(|(pixels, at)| gif.add(pixels, *at).unwrap());
        gif.finish(end).unwrap();

        bytes
    }

    #[test]
    fn each_picture_comes_back_at_its_time_and_writes_only_the_part_that_changed() {
        let gif = gif_of(&[(vec![PAPER; 200], 0), (with_a_dot(3, 4), 7), (with_a_dot(8, 6), 13)], 30);
        let (size, shown) = played(&gif);

        assert_eq!((size, shown.len()), (SIZE, 3));
        assert_eq!(shown.iter().map(|picture| picture.delay).collect::<Vec<_>>(), [7, 6, 17]);
        assert_eq!(shown[1].area, Rect { left: 3, top: 4, right: 4, bottom: 5 });
        assert_eq!(shown[2].area, Rect { left: 3, top: 4, right: 9, bottom: 7 });
        assert_eq!(shown[2].pixels, with_a_dot(8, 6));
    }

    #[test]
    fn a_still_screen_is_one_picture_that_lasts_until_the_end() {
        let barely_changed = vec![PAPER - 0x02_0303; 200];
        let (_, shown) = played(&gif_of(&[(vec![PAPER; 200], 0), (barely_changed, 7), (vec![PAPER; 200], 13)], 800));

        assert_eq!((shown.len(), shown[0].delay), (1, 800));
    }

    #[test]
    fn a_slow_fade_is_followed_even_when_each_step_is_too_small_to_see() {
        let gray = |step: u32| vec![0xFF00_0000 | ((0x10 + step) * 0x01_0101); 200];
        let steps: Vec<(Vec<u32>, u32)> = (0..40).map(|step| (gray(step), step * 7)).collect();
        let (_, shown) = played(&gif_of(&steps, 300));

        assert!((shown.last().unwrap().pixels[0] & CHANNEL).abs_diff(0x10 + 39) <= TOLERANCE);
    }
}
