use super::{content::text_in, field::Field};

type Place = (usize, usize);
type Mask = fn(usize, usize) -> bool;

pub const LARGEST_VERSION: usize = 40;

const CHECKS_PER_BLOCK: [[u8; LARGEST_VERSION]; 4] = [
    [
        7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];
const BLOCKS: [[u8; LARGEST_VERSION]; 4] = [
    [
        1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18,
        19, 19, 20, 21, 22, 24, 25,
    ],
    [
        1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31,
        33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40,
        43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48,
        51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];
const LEVELS: [usize; 4] = [1, 0, 3, 2];
const MASKS: [Mask; 8] = [
    |x, y| (x + y).is_multiple_of(2),
    |_, y| y.is_multiple_of(2),
    |x, _| x.is_multiple_of(3),
    |x, y| (x + y).is_multiple_of(3),
    |x, y| (x / 3 + y / 2).is_multiple_of(2),
    |x, y| x * y % 2 + x * y % 3 == 0,
    |x, y| (x * y % 2 + x * y % 3).is_multiple_of(2),
    |x, y| ((x + y) % 2 + x * y % 3).is_multiple_of(2),
];
const FORMATS: u32 = 32;
const FORMAT_CHECK_BITS: u32 = 10;
const FORMAT_GENERATOR: u32 = 0x537;
const FORMAT_MASK: u32 = 0x5412;
const FORMAT_LEVEL_SHIFT: u32 = 3;
const FORMAT_MASK_BITS: u32 = 7;
const MOST_WRONG_FORMAT_BITS: u32 = 3;
const FORMAT_AROUND_THE_EYE: [Place; 15] = [
    (8, 0),
    (8, 1),
    (8, 2),
    (8, 3),
    (8, 4),
    (8, 5),
    (8, 7),
    (8, 8),
    (7, 8),
    (5, 8),
    (4, 8),
    (3, 8),
    (2, 8),
    (1, 8),
    (0, 8),
];
const FORMAT_BITS_BESIDE_THE_RIGHT_EYE: usize = 8;
const TIMING: usize = 6;
const EYE_ROOM: usize = 8;
const FORMAT_LINE: usize = 8;
const VERSION_ROOM: usize = 11;
const FIRST_WITH_ITS_VERSION_WRITTEN: usize = 7;
const ALIGNMENT_REACH: usize = 2;
const BITS_PER_BYTE: usize = 8;

#[derive(Clone, Copy)]
pub struct Version(pub usize);

struct Format {
    level: usize,
    mask: Mask,
}

impl Version {
    pub fn side(self) -> usize {
        4 * self.0 + 17
    }

    pub fn read(self, field: &Field, is_dark: impl Fn(usize, usize) -> bool) -> Option<String> {
        let format = self.format(&is_dark)?;
        let words = self.words(|x, y| is_dark(x, y) ^ (format.mask)(x, y));
        let bytes = self.repaired(field, format.level, &words)?;

        text_in(&bytes, self.0)
    }

    fn format(self, is_dark: impl Fn(usize, usize) -> bool) -> Option<Format> {
        let read = |places: [Place; 15]| {
            (0..).zip(places).fold(0, |bits, (shift, (x, y))| bits | u32::from(is_dark(x, y)) << shift)
        };
        let copies = [read(FORMAT_AROUND_THE_EYE), read(self.second_format())];
        let distance = |format: u32| copies.map(|copy| (format_bits(format) ^ copy).count_ones());
        let nearest = |format: u32| distance(format).into_iter().min().map(|wrong| (wrong, format));
        let (wrong, format) = (0..FORMATS).filter_map(nearest).min()?;

        (wrong <= MOST_WRONG_FORMAT_BITS).then(|| Format {
            level: LEVELS[(format >> FORMAT_LEVEL_SHIFT) as usize],
            mask: MASKS[(format & FORMAT_MASK_BITS) as usize],
        })
    }

    fn second_format(self) -> [Place; 15] {
        let side = self.side();

        std::array::from_fn(|bit| match bit < FORMAT_BITS_BESIDE_THE_RIGHT_EYE {
            true => (side - 1 - bit, FORMAT_LINE),
            false => (FORMAT_LINE, side - FORMAT_AROUND_THE_EYE.len() + bit),
        })
    }

    fn words(self, bit_at: impl Fn(usize, usize) -> bool) -> Vec<u8> {
        let side = self.side();
        let alignments = self.alignments();
        let right_of_the_timing = (TIMING + 2..side).rev().step_by(2);
        let left_of_the_timing = (1..TIMING).rev().step_by(2);
        let columns = right_of_the_timing.chain(left_of_the_timing).enumerate();

        let places = columns.flat_map(|(index, right)| {
            let row = move |step: usize| [side - 1 - step, step][index % 2];

            (0..side).flat_map(move |step| [(right, row(step)), (right - 1, row(step))])
        });

        let bits: Vec<u8> = places
            .filter(|place| !self.is_reserved(*place, &alignments))
            .map(|(x, y)| u8::from(bit_at(x, y)))
            .collect();

        bits.as_chunks::<BITS_PER_BYTE>()
            .0
            .iter()
            .map(|byte| byte.iter().fold(0, |value, bit| value << 1 | bit))
            .collect()
    }

    fn is_reserved(self, (x, y): Place, alignments: &[Place]) -> bool {
        let far = self.side() - EYE_ROOM;
        let is_an_eye = (x <= EYE_ROOM && (y <= EYE_ROOM || y >= far)) || (x >= far && y <= EYE_ROOM);
        let by_the_edge = self.side() - VERSION_ROOM;
        let is_the_version = self.0 >= FIRST_WITH_ITS_VERSION_WRITTEN
            && ((x < TIMING && y >= by_the_edge) || (y < TIMING && x >= by_the_edge));
        let is_near =
            |(across, down): &Place| x.abs_diff(*across) <= ALIGNMENT_REACH && y.abs_diff(*down) <= ALIGNMENT_REACH;

        is_an_eye || x == TIMING || y == TIMING || is_the_version || alignments.iter().any(is_near)
    }

    fn alignments(self) -> Vec<Place> {
        let lines = self.alignment_lines();
        let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
            return Vec::new();
        };
        let is_an_eye = |place: &Place| [(*first, *first), (*first, *last), (*last, *first)].contains(place);

        lines.iter().flat_map(|x| lines.iter().map(move |y| (*x, *y))).filter(|place| !is_an_eye(place)).collect()
    }

    fn alignment_lines(self) -> Vec<usize> {
        let Version(version) = self;

        if version == 1 {
            return Vec::new();
        }

        let count = version / 7 + 2;
        let step = (version * 8 + count * 3 + 5) / (count * 4 - 4) * 2;
        let last = self.side() - 1 - TIMING;

        [TIMING].into_iter().chain((0..count - 1).rev().map(|index| last - index * step)).collect()
    }

    fn repaired(self, field: &Field, level: usize, words: &[u8]) -> Option<Vec<u8>> {
        let blocks = usize::from(BLOCKS[level][self.0 - 1]);
        let checks = usize::from(CHECKS_PER_BLOCK[level][self.0 - 1]);
        let shortest = words.len() / blocks - checks;
        let first_long = blocks - words.len() % blocks;
        let (data, all_checks) = words.split_at(words.len() - checks * blocks);
        let mut bytes = Vec::with_capacity(data.len());

        for block in 0..blocks {
            let own = |words: &[u8]| words.iter().skip(block).step_by(blocks).copied().collect::<Vec<u8>>();
            let last = block.checked_sub(first_long).map(|late| data[shortest * blocks + late]);
            let mut word = own(&data[..shortest * blocks]);
            word.extend(last);
            let length = word.len();
            word.extend(own(all_checks));

            if !field.repair(&mut word, checks) {
                return None;
            }

            bytes.extend(&word[..length]);
        }

        Some(bytes)
    }
}

fn format_bits(format: u32) -> u32 {
    let written = format << FORMAT_CHECK_BITS;
    let divided = |rest: u32, shift: u32| {
        rest ^ [0, FORMAT_GENERATOR << shift][(rest >> (shift + FORMAT_CHECK_BITS) & 1) as usize]
    };

    (written | (0..FORMATS.ilog2()).rev().fold(written, divided)) ^ FORMAT_MASK
}
