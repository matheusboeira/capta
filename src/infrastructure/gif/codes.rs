const MOST_CODES: u32 = 4_096;
const BUCKET_BITS: u32 = 14;
const BUCKETS: usize = 1 << BUCKET_BITS;
const SCATTERING: u32 = 0x9E37_79B1;
const FREE: u32 = u32::MAX;
const BITS_PER_BYTE: u32 = 8;

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    held: u32,
    count: u32,
}

impl BitWriter {
    fn put(&mut self, code: u32, width: u32) {
        self.held |= code << self.count;
        self.count += width;

        while self.count >= BITS_PER_BYTE {
            self.bytes.push(self.held as u8);
            self.held >>= BITS_PER_BYTE;
            self.count -= BITS_PER_BYTE;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            self.bytes.push(self.held as u8);
        }

        self.bytes
    }
}

struct Strings {
    keys: Vec<u32>,
    codes: Vec<u32>,
    bits: u32,
    next: u32,
    width: u32,
}

impl Strings {
    fn new(bits: u32) -> Strings {
        Strings {
            keys: vec![FREE; BUCKETS],
            codes: vec![0; BUCKETS],
            bits,
            next: (1 << bits) + 2,
            width: bits + 1,
        }
    }

    fn bucket_of(&self, key: u32) -> usize {
        let start = (key.wrapping_mul(SCATTERING) >> (u32::BITS - BUCKET_BITS)) as usize;
        let places = (0..BUCKETS).map(|step| (start + step) % BUCKETS);

        places.into_iter().find(|place| [FREE, key].contains(&self.keys[*place])).unwrap_or(start)
    }

    fn code_in(&self, bucket: usize) -> Option<u32> {
        (self.keys[bucket] != FREE).then(|| self.codes[bucket])
    }

    fn is_full(&self) -> bool {
        self.next == MOST_CODES
    }

    fn add(&mut self, key: u32, bucket: usize) {
        self.keys[bucket] = key;
        self.codes[bucket] = self.next;
        self.width += u32::from(self.next == 1 << self.width);
        self.next += 1;
    }

    fn clear(&mut self) {
        self.keys.fill(FREE);
        self.next = (1 << self.bits) + 2;
        self.width = self.bits + 1;
    }
}

pub fn compressed(places: &[u8], bits: u32) -> Vec<u8> {
    let (clear, end) = (1 << bits, (1 << bits) + 1);
    let mut strings = Strings::new(bits);
    let mut writer = BitWriter::default();
    writer.put(clear, strings.width);

    let Some((first, rest)) = places.split_first() else {
        return writer.finish();
    };

    let mut string = u32::from(*first);

    for place in rest {
        let key = string << BITS_PER_BYTE | u32::from(*place);
        let bucket = strings.bucket_of(key);

        if let Some(longer) = strings.code_in(bucket) {
            string = longer;
            continue;
        }

        writer.put(string, strings.width);
        string = u32::from(*place);

        if strings.is_full() {
            writer.put(clear, strings.width);
            strings.clear();
            continue;
        }

        strings.add(key, bucket);
    }

    writer.put(string, strings.width);
    writer.put(end, strings.width);

    writer.finish()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn expanded(bytes: &[u8], bits: u32) -> Vec<u8> {
        let (clear, end) = (1_usize << bits, (1_usize << bits) + 1);
        let bit = |at: usize| usize::from(bytes[at / 8] >> (at % 8) & 1);
        let (mut strings, mut width, mut at) = (Vec::<Vec<u8>>::new(), bits as usize + 1, 0);
        let (mut places, mut last) = (Vec::new(), Vec::new());

        loop {
            let code = (0..width).fold(0, |code, place| code | bit(at + place) << place);
            at += width;

            if code == end {
                return places;
            }

            if code == clear {
                strings = (0..clear + 2).map(|place| vec![place as u8]).collect();
                width = bits as usize + 1;
                last.clear();
                continue;
            }

            let string = strings.get(code).cloned().unwrap_or_else(|| [last.as_slice(), &last[..1]].concat());

            if !last.is_empty() && strings.len() < MOST_CODES as usize {
                strings.push([last.as_slice(), &string[..1]].concat());
            }

            width = (width + usize::from(strings.len() == 1 << width)).min(12);
            places.extend(&string);
            last = string;
        }
    }

    fn noise(length: u32, colors: u32) -> Vec<u8> {
        (0..length).map(|at| ((at.wrapping_mul(2_654_435_761) >> 11) % colors) as u8).collect()
    }

    #[test]
    fn what_is_compressed_comes_back_also_after_the_codes_run_out() {
        for (places, bits) in [
            (vec![3], 2),
            (vec![0; 50_000], 2),
            (noise(200, 4), 2),
            (noise(60_000, 256), 8),
            ([noise(9_000, 30), vec![7; 9_000]].concat(), 5),
        ] {
            assert!(expanded(&compressed(&places, bits), bits) == places, "{} places, {bits} bits", places.len());
        }
    }

    #[test]
    fn a_flat_picture_takes_almost_nothing() {
        assert!(compressed(&vec![1; 500_000], 2).len() < 2_000);
    }
}
