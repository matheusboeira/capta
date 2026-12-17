use crate::domain::{
    geometry::{Rect, Size},
    image::Image,
};

const FAINTEST_PERCENT: u32 = 35;
const PAPER_SAMPLES: usize = 10_000;
const CHANNEL_SHIFTS: [u32; 3] = [16, 8, 0];
const CHANNEL: u32 = 0xFF;

pub struct Ink {
    pub size: Size,
    marks: Vec<bool>,
}

impl Ink {
    pub fn of(image: &Image) -> Ink {
        let paper = paper_of(image);
        let distances: Vec<u8> = image.bgra_pixels.iter().map(|pixel| distance(*pixel, paper)).collect();
        let farthest = distances.iter().max().copied().unwrap_or_default();
        let faintest = (u32::from(farthest) * FAINTEST_PERCENT / 100) as u8;

        Ink {
            size: Size { width: image.width, height: image.height },
            marks: distances.into_iter().map(|distance| distance > faintest).collect(),
        }
    }

    pub fn without_rules_over(mut self, widest: i32, tallest: i32) -> Ink {
        let Size { width, height } = self.size;
        let (across, down) = (width as usize, height as usize);
        let rows = (0..down).map(|y| self.long_runs((y * across..(y + 1) * across).step_by(1), widest));
        let columns = (0..across).map(|x| self.long_runs((x..down * across).step_by(across), tallest));
        let rules: Vec<usize> = rows.chain(columns).flatten().collect();

        rules.into_iter().for_each(|at| self.marks[at] = false);

        self
    }

    pub fn is_marked(&self, x: i32, y: i32) -> bool {
        (0..self.size.width).contains(&x)
            && (0..self.size.height).contains(&y)
            && self.marks[(y * self.size.width + x) as usize]
    }

    pub fn amount_in(&self, area: Rect) -> usize {
        (area.top..area.bottom).map(|y| (area.left..area.right).filter(|x| self.is_marked(*x, y)).count()).sum()
    }

    pub fn outline_in(&self, area: Rect) -> Option<Rect> {
        let is_row_marked = |y: &i32| (area.left..area.right).any(|x| self.is_marked(x, *y));
        let is_column_marked = |x: &i32| (area.top..area.bottom).any(|y| self.is_marked(*x, y));
        let top = (area.top..area.bottom).find(is_row_marked)?;
        let bottom = (area.top..area.bottom).rev().find(is_row_marked)? + 1;
        let left = (area.left..area.right).find(is_column_marked)?;
        let right = (area.left..area.right).rev().find(is_column_marked)? + 1;

        Some(Rect { left, top, right, bottom })
    }

    fn long_runs(&self, line: impl Iterator<Item = usize>, longest: i32) -> Vec<usize> {
        let mut rules = Vec::new();
        let mut run = Vec::new();

        for at in line {
            if self.marks[at] {
                run.push(at);
                continue;
            }

            keep_long(&mut run, &mut rules, longest);
        }

        keep_long(&mut run, &mut rules, longest);

        rules
    }
}

fn keep_long(run: &mut Vec<usize>, rules: &mut Vec<usize>, longest: i32) {
    if run.len() as i32 > longest {
        rules.extend_from_slice(run);
    }

    run.clear();
}

pub fn paper_of(image: &Image) -> u32 {
    let step = (image.bgra_pixels.len() / PAPER_SAMPLES).max(1);
    let mut samples: Vec<u32> = image.bgra_pixels.iter().step_by(step).copied().collect();
    samples.sort_unstable();

    samples.chunk_by(u32::eq).max_by_key(|same| same.len()).map_or(0, |same| same[0])
}

fn distance(pixel: u32, paper: u32) -> u8 {
    let channel_of = |color: u32, shift: u32| (color >> shift & CHANNEL) as u8;

    CHANNEL_SHIFTS
        .map(|shift| channel_of(pixel, shift).abs_diff(channel_of(paper, shift)))
        .into_iter()
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: u32 = 0xFF1E_1E1E;
    const LETTER: u32 = 0xFFD4_D4D4;
    const HIGHLIGHT: u32 = 0xFF2A_2D2E;

    fn ink(rows: &[[u32; 4]]) -> Ink {
        Ink::of(&Image {
            width: 4,
            height: rows.len() as i32,
            bgra_pixels: rows.concat(),
        })
    }

    #[test]
    fn a_highlighted_line_is_not_ink() {
        let ink = ink(&[[PAPER, LETTER, PAPER, PAPER], [HIGHLIGHT, HIGHLIGHT, LETTER, HIGHLIGHT], [PAPER; 4]]);

        assert_eq!(
            ink.outline_in(Rect { left: 0, top: 0, right: 4, bottom: 3 }),
            Some(Rect { left: 1, top: 0, right: 3, bottom: 2 })
        );
    }

    #[test]
    fn long_rules_are_dropped_and_letters_stay() {
        let guide = [LETTER, PAPER, LETTER, PAPER];
        let ink = ink(&[guide, guide, [LETTER, PAPER, PAPER, PAPER]]).without_rules_over(4, 2);

        assert!(!ink.is_marked(0, 0) && !ink.is_marked(0, 2) && ink.is_marked(2, 1));
        assert!(!ink.is_marked(-1, 0) && !ink.is_marked(0, 3));
    }
}
