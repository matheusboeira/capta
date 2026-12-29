use super::workers;
use crate::domain::geometry::Size;

const ROWS_AT_ONCE: usize = 32;
const THREADS: usize = 8;
const WHOLE: u32 = 256;
const SHARES: u32 = 16;
const HALF: u32 = 1 << (SHARES - 1);

#[derive(Clone, Copy)]
struct Plane {
    across: usize,
    down: usize,
    channels: usize,
}

struct Between {
    first: usize,
    next: usize,
    share: u32,
}

pub fn shrunk(bytes: &[u8], stride: usize, size: Size, by: usize) -> Option<Vec<u8>> {
    let rows = bytes.len() / stride.max(1) * 2 / 3;

    if rows < size.height as usize {
        return None;
    }

    let (lights, colors) = bytes.split_at(rows * stride);
    let [light, color] = planes_of(size);

    Some([light.shrunk(lights, stride, by), color.shrunk(colors, stride, by)].concat())
}

pub fn enlarged(small: &[u8], size: Size, by: usize) -> Vec<u8> {
    let [light, color] = planes_of(size);
    let (lights, colors) = small.split_at(light.divided(by).bytes());
    let mut whole = vec![0; light.bytes() + color.bytes()];
    let (light_rows, color_rows) = whole.split_at_mut(light.bytes());
    light.enlarge(lights, by, light_rows);
    color.enlarge(colors, by, color_rows);

    whole
}

fn planes_of(size: Size) -> [Plane; 2] {
    let (across, down) = (size.width as usize, size.height as usize);

    [Plane { across, down, channels: 1 }, Plane { across: across / 2, down: down / 2, channels: 2 }]
}

impl Plane {
    fn row(self) -> usize {
        self.across * self.channels
    }

    fn bytes(self) -> usize {
        self.row() * self.down
    }

    fn divided(self, by: usize) -> Plane {
        Plane {
            across: self.across.div_ceil(by),
            down: self.down.div_ceil(by),
            ..self
        }
    }

    fn shrunk(self, samples: &[u8], stride: usize, by: usize) -> Vec<u8> {
        let mut small = Vec::with_capacity(self.divided(by).bytes());
        let rows: Vec<&[u8]> = samples.chunks(stride).take(self.down).map(|row| &row[..self.row()]).collect();
        let mut sums = vec![0u32; self.row()];

        for band in rows.chunks(by) {
            sums.fill(0);

            for row in band {
                sums.iter_mut().zip(*row).for_each(|(sum, sample)| *sum += u32::from(*sample));
            }

            for cell in sums.chunks(by * self.channels) {
                let count = (cell.len() / self.channels * band.len()) as u32;
                let sum = |channel: usize| cell.iter().skip(channel).step_by(self.channels).sum::<u32>();
                small.extend((0..self.channels).map(|channel| ((sum(channel) + count / 2) / count) as u8));
            }
        }

        small
    }

    fn enlarge(self, small: &[u8], by: usize, whole: &mut [u8]) {
        let from = self.divided(by);
        let columns: Vec<Between> = (0..self.across).map(|column| Between::of(column, by, from.across)).collect();
        let bands = whole.chunks_mut((ROWS_AT_ONCE * self.row()).max(1)).enumerate();

        workers::share(bands, THREADS, |(band, rows)| {
            let mut line = vec![0u32; from.row()];

            for (row, samples) in (band * ROWS_AT_ONCE..).zip(rows.chunks_mut(self.row())) {
                let Between { first, next, share } = Between::of(row, by, from.down);
                let pairs = small[first * from.row()..][..from.row()].iter().zip(&small[next * from.row()..]);

                for (light, (above, below)) in line.iter_mut().zip(pairs) {
                    *light = u32::from(*above) * (WHOLE - share) + u32::from(*below) * share;
                }

                self.spread(&line, &columns, samples);
            }
        });
    }

    fn spread(self, line: &[u32], columns: &[Between], samples: &mut [u8]) {
        for (cell, Between { first, next, share }) in samples.chunks_mut(self.channels).zip(columns) {
            for (channel, sample) in cell.iter_mut().enumerate() {
                let [left, right] = [first, next].map(|column| line[column * self.channels + channel]);
                *sample = ((left * (WHOLE - share) + right * share + HALF) >> SHARES) as u8;
            }
        }
    }
}

impl Between {
    fn of(target: usize, by: usize, count: usize) -> Between {
        let along = (2 * target + 1).saturating_sub(by);
        let first = along / (2 * by);

        Between {
            first,
            next: (first + 1).min(count - 1),
            share: (along % (2 * by)) as u32 * WHOLE / (2 * by) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { width: 10, height: 6 };

    fn picture(light: impl Fn(usize, usize) -> u8, color: [u8; 2]) -> Vec<u8> {
        let lights = (0..60).map(|index| light(index % 10, index / 10));

        lights.chain(color.repeat(15)).collect()
    }

    #[test]
    fn a_shrunk_picture_has_the_average_of_each_block_also_of_the_narrower_ones_at_the_edge() {
        let small = shrunk(&picture(|x, _| [10, 20, 30, 40, 50][x / 2], [90, 200]), 10, SIZE, 4).unwrap();

        assert_eq!(small, [15, 35, 50, 15, 35, 50, 90, 200, 90, 200]);
    }

    #[test]
    fn the_padding_of_the_rows_stays_out_and_a_picture_that_came_short_is_refused() {
        let plain = picture(|x, y| (x * 7 + y * 11) as u8, [90, 200]);
        let padded: Vec<u8> = plain.chunks(10).flat_map(|row| [row, &[255; 6]].concat()).collect();

        assert_eq!(shrunk(&padded, 16, SIZE, 2), shrunk(&plain, 10, SIZE, 2));
        assert_eq!(shrunk(&plain[..70], 10, SIZE, 2), None);
    }

    #[test]
    fn a_flat_picture_comes_back_the_same_after_any_reduction() {
        let flat = picture(|_, _| 180, [90, 200]);

        for by in 1..=7 {
            assert_eq!(enlarged(&shrunk(&flat, 10, SIZE, by).unwrap(), SIZE, by), flat, "{by}");
        }
    }

    #[test]
    fn an_enlarged_picture_goes_smoothly_from_one_block_to_the_next() {
        let sides = picture(|x, _| [40, 200][x / 5], [128, 128]);
        let small = shrunk(&sides, 10, SIZE, 5).unwrap();
        assert_eq!(small[..2], [40, 200]);
        let row = &enlarged(&small, SIZE, 5)[..10];

        assert!(row.is_sorted() && row[0] == 40 && row[9] == 200);
        assert!((row[4]..=row[5]).contains(&120) && row[5] - row[4] <= 32);
    }

    #[test]
    fn nothing_changes_when_nothing_is_shrunk() {
        let plain = picture(|x, y| (x * 7 + y * 11) as u8, [90, 200]);

        assert_eq!(enlarged(&shrunk(&plain, 10, SIZE, 1).unwrap(), SIZE, 1), plain);
    }
}
