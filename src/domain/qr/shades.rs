use crate::domain::{geometry::Vector, image::Image};

const WEIGHTS: [(u32, u32); 3] = [(16, 77), (8, 150), (0, 29)];
const ALL_WEIGHTS: u32 = 256;
const CHANNEL: u32 = 0xFF;
const SHADES: usize = 256;
const NEARBY_SHARE: usize = 8;
const SHORTEST_REACH: usize = 12;
const LONGEST_REACH: usize = 120;
const CLEARLY_DARKER: u32 = 6;

pub struct Brightness {
    width: usize,
    height: usize,
    values: Vec<u8>,
}

impl Brightness {
    pub fn of(image: &Image) -> Brightness {
        let brightness_of = |pixel: &u32| {
            let sum: u32 = WEIGHTS.iter().map(|(shift, weight)| (pixel >> shift & CHANNEL) * weight).sum();

            (sum / ALL_WEIGHTS) as u8
        };

        Brightness {
            width: image.width as usize,
            height: image.height as usize,
            values: image.bgra_pixels.iter().map(brightness_of).collect(),
        }
    }

    pub fn inverted(&self) -> Brightness {
        Brightness {
            values: self.values.iter().map(|value| u8::MAX - value).collect(),
            ..*self
        }
    }

    fn sums(&self) -> Vec<u32> {
        let stride = self.width + 1;
        let mut sums = vec![0; stride * (self.height + 1)];

        for (row, values) in self.values.chunks_exact(self.width.max(1)).enumerate() {
            let mut sum = 0;

            for (column, value) in values.iter().enumerate() {
                sum += u32::from(*value);
                sums[(row + 1) * stride + column + 1] = sums[row * stride + column + 1] + sum;
            }
        }

        sums
    }

    fn split(&self) -> usize {
        let mut counts = [0_u32; SHADES];
        self.values.iter().for_each(|value| counts[usize::from(*value)] += 1);
        let all = self.values.len() as f64;
        let total: f64 = (0..).zip(counts).map(|(shade, count)| f64::from(shade) * f64::from(count)).sum();
        let (mut darker, mut darker_sum, mut widest, mut split) = (0.0, 0.0, 0.0, SHADES / 2);

        for (shade, count) in counts.into_iter().enumerate() {
            darker += f64::from(count);
            darker_sum += shade as f64 * f64::from(count);
            let lighter = all - darker;
            let apart = darker_sum / darker.max(1.0) - (total - darker_sum) / lighter.max(1.0);
            let spread = darker * lighter * apart * apart;

            if spread > widest {
                (widest, split) = (spread, shade);
            }
        }

        split
    }
}

pub struct Shades {
    pub width: usize,
    pub height: usize,
    dark: Vec<bool>,
}

impl Shades {
    pub fn by_the_whole(brightness: &Brightness) -> Shades {
        let split = brightness.split();

        Shades {
            width: brightness.width,
            height: brightness.height,
            dark: brightness.values.iter().map(|value| usize::from(*value) <= split).collect(),
        }
    }

    pub fn by_the_surroundings(brightness: &Brightness) -> Shades {
        let Brightness { width, height, ref values } = *brightness;
        let sums = brightness.sums();
        let reach = (width.min(height) / NEARBY_SHARE).clamp(SHORTEST_REACH, LONGEST_REACH);
        let around = |at: usize, side: usize| (at.saturating_sub(reach), (at + reach + 1).min(side));
        let mut dark = Vec::with_capacity(values.len());

        for (y, row) in values.chunks_exact(width.max(1)).enumerate() {
            let (top, bottom) = around(y, height);
            let (above, below) = (&sums[top * (width + 1)..], &sums[bottom * (width + 1)..]);

            dark.extend(row.iter().enumerate().map(|(x, value)| {
                let (left, right) = around(x, width);
                let sum = (below[right] - below[left]) - (above[right] - above[left]);

                (u32::from(*value) + CLEARLY_DARKER) * ((bottom - top) * (right - left)) as u32 <= sum
            }));
        }

        Shades { width, height, dark }
    }

    pub fn row(&self, y: usize) -> &[bool] {
        &self.dark[y * self.width..][..self.width]
    }

    pub fn is_dark(&self, at: Vector) -> bool {
        let (x, y) = (at.x.floor(), at.y.floor());
        let is_inside = x >= 0.0 && y >= 0.0 && x < self.width as f32 && y < self.height as f32;

        is_inside && self.dark[y as usize * self.width + x as usize]
    }
}
