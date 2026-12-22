const BITS_PER_BYTE: usize = 8;
const MODE_BITS: usize = 4;
const LETTERS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
const LETTER_BITS: usize = 6;
const LETTER_PAIR_BITS: usize = 11;
const DIGIT_BITS: [usize; 4] = [0, 4, 7, 10];
const DIGITS_TOGETHER: usize = 3;
const DIGIT_COUNT_BITS: [usize; 3] = [10, 12, 14];
const LETTER_COUNT_BITS: [usize; 3] = [9, 11, 13];
const BYTE_COUNT_BITS: [usize; 3] = [8, 16, 16];
const FIRST_MEDIUM_VERSION: usize = 10;
const FIRST_LARGE_VERSION: usize = 27;
const PLACE_IN_A_SERIES_BITS: usize = 16;

const END: u32 = 0;
const DIGITS: u32 = 1;
const LETTERS_AND_DIGITS: u32 = 2;
const PIECE_OF_A_SERIES: u32 = 3;
const BYTES: u32 = 4;
const PRODUCT: u32 = 5;
const ALPHABET: u32 = 7;
const INDUSTRY: u32 = 9;

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn left(&self) -> usize {
        self.bytes.len() * BITS_PER_BYTE - self.at
    }

    fn take(&mut self, count: usize) -> Option<u32> {
        if count > self.left() {
            return None;
        }

        let places = self.at..self.at + count;
        self.at += count;
        let bit = |place: usize| self.bytes[place / BITS_PER_BYTE] >> (BITS_PER_BYTE - 1 - place % BITS_PER_BYTE) & 1;

        Some(places.fold(0, |value, place| value << 1 | u32::from(bit(place))))
    }

    fn take_digits(&mut self, count: usize, text: &mut Vec<u8>) -> Option<()> {
        let mut left = count;

        while left > 0 {
            let together = left.min(DIGITS_TOGETHER);
            let value = self.take(DIGIT_BITS[together])?;
            text.extend(format!("{value:0together$}").bytes());
            left -= together;
        }

        Some(())
    }

    fn take_letters(&mut self, count: usize, text: &mut Vec<u8>) -> Option<()> {
        for _ in 0..count / 2 {
            let pair = self.take(LETTER_PAIR_BITS)? as usize;
            text.push(*LETTERS.get(pair / LETTERS.len())?);
            text.push(LETTERS[pair % LETTERS.len()]);
        }

        if !count.is_multiple_of(2) {
            text.push(*LETTERS.get(self.take(LETTER_BITS)? as usize)?);
        }

        Some(())
    }

    fn take_bytes(&mut self, count: usize, text: &mut Vec<u8>) -> Option<()> {
        for _ in 0..count {
            text.push(self.take(BITS_PER_BYTE)? as u8);
        }

        Some(())
    }

    fn skip_the_alphabet(&mut self) -> Option<()> {
        let more_bytes = (self.take(BITS_PER_BYTE)? as u8).leading_ones() as usize;

        self.take(more_bytes * BITS_PER_BYTE).map(|_| ())
    }
}

pub fn text_in(bytes: &[u8], version: usize) -> Option<String> {
    let reach = usize::from(version >= FIRST_MEDIUM_VERSION) + usize::from(version >= FIRST_LARGE_VERSION);
    let mut bits = Bits { bytes, at: 0 };
    let mut text = Vec::new();

    while bits.left() >= MODE_BITS {
        match bits.take(MODE_BITS)? {
            END => break,
            DIGITS => {
                let count = bits.take(DIGIT_COUNT_BITS[reach])? as usize;
                bits.take_digits(count, &mut text)?;
            }
            LETTERS_AND_DIGITS => {
                let count = bits.take(LETTER_COUNT_BITS[reach])? as usize;
                bits.take_letters(count, &mut text)?;
            }
            BYTES => {
                let count = bits.take(BYTE_COUNT_BITS[reach])? as usize;
                bits.take_bytes(count, &mut text)?;
            }
            PIECE_OF_A_SERIES => _ = bits.take(PLACE_IN_A_SERIES_BITS)?,
            ALPHABET => bits.skip_the_alphabet()?,
            INDUSTRY => _ = bits.take(BITS_PER_BYTE)?,
            PRODUCT => {}
            _ => return None,
        }
    }

    (!text.is_empty()).then(|| decoded(text))
}

fn decoded(text: Vec<u8>) -> String {
    String::from_utf8(text).unwrap_or_else(|error| error.as_bytes().iter().map(|byte| char::from(*byte)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed(pieces: &[(u32, usize)]) -> Vec<u8> {
        let bits: Vec<u32> =
            pieces.iter().flat_map(|(value, count)| (0..*count).rev().map(move |place| value >> place & 1)).collect();

        bits.chunks(BITS_PER_BYTE)
            .map(|byte| (0..).zip(byte).fold(0, |value, (place, bit)| value | (*bit as u8) << (7 - place)))
            .collect()
    }

    #[test]
    fn digits_letters_and_bytes_follow_one_another_in_the_same_code() {
        let digits = [(DIGITS, 4), (5, 10), (12, 10), (34, 7)];
        let letters = [(LETTERS_AND_DIGITS, 4), (3, 9), (10 * 45 + 11, 11), (44, 6)];
        let bytes = [(ALPHABET, 4), (26, 8), (BYTES, 4), (3, 8), (0xC3, 8), (0xA9, 8), (0x21, 8), (END, 4)];

        assert_eq!(text_in(&packed(&[&digits[..], &letters, &bytes].concat()), 1).unwrap(), "01234AB:é!");
    }

    #[test]
    fn text_that_is_not_utf_8_is_read_as_latin_letters() {
        let bytes = packed(&[(BYTES, 4), (3, 8), (0x6E, 8), (0xE3, 8), (0x6F, 8), (END, 4)]);

        assert_eq!(text_in(&bytes, 1).unwrap(), "não");
    }

    #[test]
    fn a_code_cut_short_or_of_an_unknown_kind_gives_nothing() {
        assert_eq!(text_in(&packed(&[(BYTES, 4), (200, 8), (0x21, 8)]), 1), None);
        assert_eq!(text_in(&packed(&[(8, 4), (1, 8)]), 1), None);
        assert_eq!(text_in(&[0, 0], 1), None);
    }
}
