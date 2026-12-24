use std::{collections::HashMap, ops::Range};

use crate::{
    area::Area,
    picture::{CHANNELS, Picture},
};

const FAINTEST_PERCENT: u32 = 35;
const EDGE_ROWS: f32 = 0.2;

pub struct Ink {
    left: usize,
    top: usize,
    width: usize,
    marks: Vec<bool>,
}

impl Ink {
    pub fn of(picture: &Picture, area: Area) -> Ink {
        let (left, top) = (area.left as usize, area.top as usize);
        let width = (area.right.ceil() as usize).min(picture.width) - left;
        let rows = top..(area.bottom.ceil() as usize).min(picture.height);
        let colors: Vec<_> = rows.flat_map(|y| (left..left + width).map(move |x| picture.color(x, y))).collect();
        let paper = commonest(&colors);
        let distances: Vec<u8> = colors.iter().map(|color| distance(*color, paper)).collect();
        let farthest = distances.iter().max().copied().unwrap_or_default();
        let is_marked = |distance: &u8| u32::from(*distance) * 100 > u32::from(farthest) * FAINTEST_PERCENT;
        let marks = distances.iter().map(is_marked).collect();

        Ink { left, top, width, marks }.without_the_lines_around()
    }

    pub fn widest_gap(&self, between: Range<f32>) -> Option<Range<f32>> {
        let columns: Vec<usize> = self.columns(&between).filter(|column| !self.is_column_marked(*column)).collect();
        let gaps = columns.chunk_by(|one, next| one + 1 == *next);
        let widest = gaps.max_by_key(|gap| gap.len())?;

        Some((self.left + widest[0]) as f32..(self.left + widest[0] + widest.len()) as f32)
    }

    pub fn outline(&self, across: Range<f32>) -> Option<Area> {
        let columns: Vec<usize> = self.columns(&across).filter(|column| self.is_column_marked(*column)).collect();
        let (first, last) = (*columns.first()?, *columns.last()?);
        let is_row_marked = |row: &usize| self.marks[row * self.width..][first..=last].contains(&true);
        let top = (0..self.height()).find(is_row_marked)?;
        let bottom = (0..self.height()).rev().find(is_row_marked)? + 1;

        Some(Area {
            left: (self.left + first) as f32,
            top: (self.top + top) as f32,
            right: (self.left + last + 1) as f32,
            bottom: (self.top + bottom) as f32,
        })
    }

    pub fn marked_columns(&self) -> impl Iterator<Item = f32> {
        (0..self.width).filter(|column| self.is_column_marked(*column)).map(|column| (self.left + column) as f32)
    }

    fn columns(&self, across: &Range<f32>) -> Range<usize> {
        let column = |x: f32| (x.max(0.0) as usize).saturating_sub(self.left).min(self.width);

        column(across.start)..column(across.end.ceil())
    }

    fn is_column_marked(&self, column: usize) -> bool {
        (0..self.height()).any(|row| self.marks[row * self.width + column])
    }

    fn height(&self) -> usize {
        self.marks.len() / self.width.max(1)
    }

    fn without_the_lines_around(mut self) -> Ink {
        let (width, height) = (self.width.max(1), self.height());
        let edge = (height as f32 * EDGE_ROWS) as usize;
        let is_blank = |row: &usize| !self.marks[row * width..(row + 1) * width].contains(&true);
        let above = (0..edge).find(is_blank).unwrap_or(0);
        let below = (height - edge..height).rev().find(is_blank).unwrap_or(height);
        self.marks[..above * width].fill(false);
        self.marks[below * width..].fill(false);

        self
    }
}

fn commonest(colors: &[[u8; CHANNELS]]) -> [u8; CHANNELS] {
    let mut amounts: HashMap<[u8; CHANNELS], usize> = HashMap::new();
    colors.iter().for_each(|color| *amounts.entry(*color).or_default() += 1);

    amounts.into_iter().max_by_key(|(color, amount)| (*amount, *color)).map_or([0; CHANNELS], |(color, _)| color)
}

fn distance(one: [u8; CHANNELS], other: [u8; CHANNELS]) -> u8 {
    one.iter().zip(other).map(|(one, other)| one.abs_diff(other)).max().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::tests::painted;

    const WHOLE: Area = Area { left: 0.0, top: 0.0, right: 40.0, bottom: 20.0 };

    fn two_words() -> Picture {
        painted(40, 20, |x, y| u8::from((5..15).contains(&y) && ((4..12).contains(&x) || (20..30).contains(&x))) * 200)
    }

    #[test]
    fn the_widest_gap_between_two_words_ends_where_they_begin() {
        let ink = Ink::of(&two_words(), WHOLE);

        assert_eq!(ink.widest_gap(8.0..25.0), Some(12.0..20.0));
        assert_eq!(ink.widest_gap(5.0..11.0), None);
    }

    #[test]
    fn the_outline_of_a_word_is_as_tight_as_its_ink() {
        let ink = Ink::of(&two_words(), WHOLE);

        assert_eq!(ink.outline(0.0..16.0), Some(Area { left: 4.0, top: 5.0, right: 12.0, bottom: 15.0 }));
        assert_eq!(ink.outline(13.0..19.0), None);
    }

    #[test]
    fn what_hangs_from_the_line_above_is_left_out() {
        let picture = painted(40, 20, |x, y| u8::from(y < 2 || (6..15).contains(&y) && (4..30).contains(&x)) * 200);

        assert_eq!(Ink::of(&picture, WHOLE).outline(0.0..40.0).map(|area| area.top), Some(6.0));
    }
}
