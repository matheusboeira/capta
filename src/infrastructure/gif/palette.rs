use std::mem;

const MOST_COLORS: usize = 255;
const SHADES: usize = 1 << 18;
const KEPT_BITS: u32 = 6;
const DROPPED_BITS: u32 = 2;
const CHANNEL_SHIFTS: [u32; 3] = [16, 8, 0];
const CHANNEL: u32 = 0xFF;

#[derive(Clone, Copy, Default)]
struct Tally {
    count: u32,
    sums: [u32; 3],
}

#[derive(Clone, Copy)]
struct Shade {
    key: usize,
    count: f64,
    mean: [f64; 3],
}

impl Shade {
    fn new(key: usize, Tally { count, sums }: Tally) -> Shade {
        let count = f64::from(count);

        Shade { key, count, mean: sums.map(|sum| f64::from(sum) / count) }
    }
}

#[derive(Clone, Copy)]
struct Axis {
    channel: usize,
    middle: f64,
    spread: f64,
}

impl Axis {
    fn of(shades: &[Shade], channel: usize) -> Axis {
        let middle = mean_of(shades, channel);
        let distance = |shade: &Shade| shade.count * (shade.mean[channel] - middle).powi(2);

        Axis { channel, middle, spread: shades.iter().map(distance).sum() }
    }

    fn wider(self, other: Axis) -> Axis {
        [self, other][usize::from(other.spread > self.spread)]
    }
}

fn mean_of(shades: &[Shade], channel: usize) -> f64 {
    let count: f64 = shades.iter().map(|shade| shade.count).sum();
    let sum: f64 = shades.iter().map(|shade| shade.count * shade.mean[channel]).sum();

    sum / count
}

struct Group {
    shades: Vec<Shade>,
    axis: Axis,
}

impl Group {
    fn new(shades: Vec<Shade>) -> Group {
        let [red, green, blue] = [0, 1, 2].map(|channel| Axis::of(&shades, channel));

        Group { shades, axis: red.wider(green).wider(blue) }
    }

    fn halves(self) -> Vec<Group> {
        let Axis { channel, middle, .. } = self.axis;
        let (low, high): (Vec<Shade>, Vec<Shade>) =
            self.shades.into_iter().partition(|shade| shade.mean[channel] <= middle);

        if low.is_empty() || high.is_empty() {
            return vec![Group {
                shades: [low, high].concat(),
                axis: Axis { spread: 0.0, ..self.axis },
            }];
        }

        vec![Group::new(low), Group::new(high)]
    }

    fn color(&self) -> [u8; 3] {
        [0, 1, 2].map(|channel| mean_of(&self.shades, channel).round() as u8)
    }
}

pub struct Palette {
    tallies: Vec<Tally>,
    places: Vec<u8>,
}

impl Palette {
    pub fn new() -> Palette {
        Palette {
            tallies: vec![Tally::default(); SHADES],
            places: vec![0; SHADES],
        }
    }

    pub fn choose(&mut self, pixels: impl Iterator<Item = u32>) -> Vec<[u8; 3]> {
        let groups = groups_of(self.shades_in(pixels));

        for (place, group) in groups.iter().enumerate() {
            group.shades.iter().for_each(|shade| self.places[shade.key] = place as u8);
        }

        groups.iter().map(Group::color).collect()
    }

    pub fn place_of(&self, pixel: u32) -> u8 {
        self.places[key_of(pixel)]
    }

    fn shades_in(&mut self, pixels: impl Iterator<Item = u32>) -> Vec<Shade> {
        let mut seen = Vec::new();

        for pixel in pixels {
            let key = key_of(pixel);
            let Tally { count, sums } = self.tallies[key];

            if count == 0 {
                seen.push(key);
            }

            self.tallies[key] = Tally {
                count: count + 1,
                sums: std::array::from_fn(|channel| sums[channel] + (pixel >> CHANNEL_SHIFTS[channel] & CHANNEL)),
            };
        }

        seen.into_iter().map(|key| Shade::new(key, mem::take(&mut self.tallies[key]))).collect()
    }
}

fn key_of(pixel: u32) -> usize {
    CHANNEL_SHIFTS
        .into_iter()
        .fold(0, |key, shift| key << KEPT_BITS | ((pixel >> shift & CHANNEL) >> DROPPED_BITS) as usize)
}

fn groups_of(shades: Vec<Shade>) -> Vec<Group> {
    let mut groups = vec![Group::new(shades)];

    while groups.len() < MOST_COLORS {
        let spread = |index: &usize| groups[*index].axis.spread;
        let widest = (0..groups.len()).max_by(|one, other| spread(one).total_cmp(&spread(other)));

        let Some(widest) = widest.filter(|index| spread(index) > 0.0) else {
            break;
        };

        let group = groups.swap_remove(widest);
        groups.extend(group.halves());
    }

    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen_as(palette: &Palette, colors: &[[u8; 3]], pixel: u32) -> [u8; 3] {
        colors[usize::from(palette.place_of(pixel))]
    }

    #[test]
    fn a_picture_of_few_colors_keeps_each_one() {
        let pixels = [0xFF1F_1F1F, 0xFFE5_3935, 0xFFFF_FFFF, 0xFF1F_1F1F];
        let mut palette = Palette::new();
        let colors = palette.choose(pixels.into_iter());

        assert_eq!(colors.len(), 3);
        assert_eq!(seen_as(&palette, &colors, pixels[1]), [0xE5, 0x39, 0x35]);
        assert_eq!(seen_as(&palette, &colors, pixels[0]), [0x1F; 3]);
    }

    #[test]
    fn a_picture_of_every_gray_and_many_colors_fits_in_255_close_ones() {
        let pixels: Vec<u32> = (0..40_000_u32).map(|at| at.wrapping_mul(2_654_435_761) >> 8).collect();
        let mut palette = Palette::new();
        let colors = palette.choose(pixels.iter().copied());
        let distance = |pixel: u32| {
            let seen = seen_as(&palette, &colors, pixel);

            (0..3).map(|channel| seen[channel].abs_diff((pixel >> CHANNEL_SHIFTS[channel]) as u8)).max().unwrap()
        };

        assert_eq!(colors.len(), MOST_COLORS);
        assert!(pixels.iter().map(|pixel| distance(*pixel)).max().unwrap() < 48);
    }

    #[test]
    fn the_next_picture_starts_from_no_color_at_all() {
        let mut palette = Palette::new();
        palette.choose([0xFFFF_FFFF; 9].into_iter());

        assert_eq!(palette.choose([0xFF00_0000; 2].into_iter()), [[0; 3]]);
    }
}
