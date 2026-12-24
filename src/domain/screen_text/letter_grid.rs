use std::{collections::BTreeMap, f32::consts::TAU, ops::RangeInclusive};

use super::{common_font::mean_letter_width, ink::Ink};
use crate::domain::geometry::Rect;

const LAST_LATIN_LETTER: char = '\u{24F}';
const NARROWEST_LETTER: f32 = 3.0;
const SHORTEST_MEASURED: usize = 4;
const FEWEST_MEASURED: usize = 3;
const WIDEST_SPREAD: f32 = 0.1;
const MOST_OF_THE_SPREAD_AS_COMMON_TEXT: f32 = 0.75;
const LEAST_AGREEMENT: f32 = 0.65;
const SIDE_BEARINGS: f32 = 0.15;
const EDGE_SLACK: f32 = 0.15;
const WIDTH_SEARCH: RangeInclusive<i32> = -80..=160;
const WIDTH_STEP: f32 = 0.0005;
const STEP_COST: f32 = 0.0005;
const PHASES: usize = 24;
const PHASE_WEIGHTS: [(usize, u32); 5] = [(PHASES - 2, 1), (PHASES - 1, 2), (0, 3), (1, 2), (2, 1)];
const ASCENT: f32 = 1.75;
const TALLEST_LETTER: f32 = 1.5;
const DESCENT: f32 = 0.85;

#[derive(Clone, Debug)]
pub struct PlacedText {
    pub text: String,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl PlacedText {
    pub fn middle(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }

    pub fn lowered(self, by: f32) -> PlacedText {
        PlacedText { top: self.top + by, bottom: self.bottom + by, ..self }
    }

    pub fn has_letters(&self) -> bool {
        self.text.contains(char::is_alphanumeric)
    }

    fn is_foreign(&self) -> bool {
        self.text.contains(|letter: char| letter.is_alphabetic() && letter > LAST_LATIN_LETTER)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LetterGrid {
    pub width: f32,
    pub origin: f32,
    pub pitch: f32,
}

impl LetterGrid {
    pub fn fitted(words: &[PlacedText]) -> Option<LetterGrid> {
        let rough = letter_width(words).filter(|width| *width >= NARROWEST_LETTER)?;
        let starts = starts_alike(words);
        let width_at = |step: i32| rough * (1.0 + step as f32 * WIDTH_STEP);
        let likelihood = |step: &i32| agreement(&starts, width_at(*step)) - step.abs() as f32 * STEP_COST;
        let width = width_at(WIDTH_SEARCH.max_by(|one, other| likelihood(one).total_cmp(&likelihood(other)))?);

        (agreement(&starts, width) >= LEAST_AGREEMENT).then_some(LetterGrid { width, origin: 0.0, pitch: 0.0 })
    }

    pub fn aligned_to(self, ink: &Ink, left: f32) -> LetterGrid {
        let mut amounts = [0_u32; PHASES];

        for x in left as i32..ink.size.width {
            let phase = ((x as f32 + 0.5) / self.width).fract() * PHASES as f32;
            let column = Rect { left: x, top: 0, right: x + 1, bottom: ink.size.height };
            amounts[phase as usize % PHASES] += ink.amount_in(column) as u32;
        }

        let around = |phase: &usize| -> u32 {
            PHASE_WEIGHTS.iter().map(|(by, weight)| amounts[(phase + by) % PHASES] * weight).sum()
        };
        let emptiest = (0..PHASES).min_by_key(around).unwrap_or(0);
        let edge = (emptiest as f32 + 0.5) / PHASES as f32 * self.width;

        LetterGrid {
            origin: edge + ((left - edge) / self.width + 2.0 * EDGE_SLACK).floor() * self.width,
            ..self
        }
    }

    pub fn first_cell(&self, left: f32) -> i32 {
        ((left - self.origin) / self.width + EDGE_SLACK).floor() as i32
    }

    pub fn last_cell(&self, right: f32) -> i32 {
        ((right - self.origin) / self.width - EDGE_SLACK).floor() as i32
    }

    pub fn left_of(&self, cell: i32) -> f32 {
        self.origin + cell as f32 * self.width
    }

    pub fn area(&self, cell: i32, cells: i32, baseline: f32) -> Rect {
        let descent = (DESCENT * self.width).min(self.pitch - TALLEST_LETTER * self.width);

        Rect {
            left: self.left_of(cell).round() as i32,
            top: (baseline - ASCENT * self.width).round() as i32,
            right: self.left_of(cell + cells).round() as i32,
            bottom: (baseline + descent).round() as i32,
        }
    }

    pub fn core_of(&self, cell: i32, baseline: f32) -> Rect {
        let area = self.area(cell, 1, baseline);
        let edge = (EDGE_SLACK * self.width).round() as i32;

        Rect { left: area.left + edge, right: area.right - edge, ..area }
    }
}

pub fn has_one_letter_width(words: &[PlacedText]) -> bool {
    let foreign = words.iter().filter(|word| word.is_foreign()).count();

    2 * foreign <= words.len() && are_equally_wide(words)
}

fn are_equally_wide(words: &[PlacedText]) -> bool {
    let widths = measured_widths(words);
    let as_common_text: Vec<f32> =
        measured(words).map(|word| letter_width_in(word) / mean_letter_width(&word.text)).collect();
    let limit = WIDEST_SPREAD.min(MOST_OF_THE_SPREAD_AS_COMMON_TEXT * spread(&as_common_text));

    widths.len() >= FEWEST_MEASURED && spread(&widths) < limit
}

fn spread(values: &[f32]) -> f32 {
    let count = values.len() as f32;
    let mean = values.iter().sum::<f32>() / count;
    let variance = values.iter().map(|value| (value - mean).powi(2)).sum::<f32>() / count;

    variance.sqrt() / mean
}

pub fn letter_width(words: &[PlacedText]) -> Option<f32> {
    median(&measured_widths(words))
}

pub fn median(values: &[f32]) -> Option<f32> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);

    sorted.get(sorted.len() / 2).copied()
}

fn measured_widths(words: &[PlacedText]) -> Vec<f32> {
    measured(words).map(letter_width_in).collect()
}

fn measured(words: &[PlacedText]) -> impl Iterator<Item = &PlacedText> {
    words.iter().filter(|word| word.text.chars().count() >= SHORTEST_MEASURED)
}

fn letter_width_in(word: &PlacedText) -> f32 {
    (word.right - word.left) / (word.text.chars().count() as f32 - SIDE_BEARINGS)
}

fn starts_alike(words: &[PlacedText]) -> Vec<Vec<f32>> {
    let mut starts: BTreeMap<Option<char>, Vec<f32>> = BTreeMap::new();

    for word in words {
        let symbol = word.text.chars().next().filter(|letter| !letter.is_alphanumeric());
        starts.entry(symbol).or_default().push(word.left);
    }

    starts.into_iter().filter(|(symbol, lefts)| symbol.is_none() || lefts.len() > 1).map(|(_, lefts)| lefts).collect()
}

fn agreement(starts: &[Vec<f32>], width: f32) -> f32 {
    let agreeing: f32 = starts.iter().map(|alike| agreeing(alike, width)).sum();

    agreeing / starts.iter().map(Vec::len).sum::<usize>().max(1) as f32
}

fn agreeing(starts: &[f32], width: f32) -> f32 {
    let (across, up) = starts.iter().fold((0.0, 0.0), |(across, up), start| {
        let angle = TAU * start / width;

        (across + angle.cos(), up + angle.sin())
    });

    across.hypot(up)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_open_with_a_quote_help_to_fit_the_grid() {
        let read = words(&[
            ("\"name\":", 36.0, 70.0),
            ("\"capture-tool\",", 124.0, 157.0),
            ("\"version\":", 36.0, 103.0),
            ("\"0.9.2\",", 157.0, 80.0),
            ("'private\":", 37.0, 102.0),
            ("true,", 155.0, 49.0),
            ("'scripts\":", 39.0, 100.0),
            ("\"build\":", 58.0, 81.0),
            ("\"vite", 157.0, 50.0),
            ("build\",", 222.0, 70.0),
            ("\"test\":", 58.0, 70.0),
            ("\"vitest", 146.0, 72.0),
            ("run", 233.0, 29.0),
            ("--coverage\"", 277.0, 116.0),
            ("\"react\":", 58.0, 81.0),
        ]);
        let width = LetterGrid::fitted(&read).unwrap().width;

        assert!((width - 11.0).abs() < 0.05, "{width}");
    }

    fn words(widths: &[(&str, f32, f32)]) -> Vec<PlacedText> {
        let place = |(text, left, width): &(&str, f32, f32)| PlacedText {
            text: text.to_string(),
            left: *left,
            top: 0.0,
            right: left + width,
            bottom: 10.0,
        };

        widths.iter().map(place).collect()
    }

    #[test]
    fn words_of_same_width_letters_give_the_width_of_one_letter() {
        let code = words(&[("return", 40.0, 59.0), ("false", 110.0, 49.0), ("else", 180.0, 39.0)]);

        assert!(has_one_letter_width(&code));
        assert!((LetterGrid::fitted(&code).unwrap().width - 10.0).abs() < 0.05);
    }

    #[test]
    fn common_text_has_no_grid() {
        let text =
            words(&[("mimosa", 12.0, 66.0), ("lilli", 87.0, 22.0), ("cores", 117.0, 41.0), ("tela", 163.0, 24.0)]);

        assert!(!has_one_letter_width(&text));
        assert!(LetterGrid::fitted(&text).is_none());
    }

    #[test]
    fn common_text_whose_words_happen_to_be_alike_has_no_grid() {
        let links = [("Contato", 12.0, 43.0), ("Equipe", 80.0, 39.0), ("Preços", 140.0, 38.0), ("Sobre", 200.0, 33.0)];
        let code = [("Contato", 12.0, 69.0), ("Equipe", 92.0, 59.0), ("Preços", 162.0, 59.0), ("Sobre", 232.0, 49.0)];

        assert!(!has_one_letter_width(&words(&links)));
        assert!(has_one_letter_width(&words(&code)));
    }

    #[test]
    fn text_in_another_alphabet_is_not_code_but_code_with_a_comment_in_it_is() {
        let russian = [("настройки", 40.0, 89.0), ("текста", 140.0, 59.0), ("экран", 210.0, 49.0)];
        let code = [("return", 40.0, 59.0), ("false;", 110.0, 59.0), ("//", 180.0, 19.0), ("экран", 210.0, 49.0)];

        assert!(!has_one_letter_width(&words(&russian)));
        assert!(has_one_letter_width(&words(&code)));
    }

    #[test]
    fn a_word_with_no_width_has_no_grid() {
        assert!(LetterGrid::fitted(&words(&[("return", 40.0, 0.0)])).is_none());
        assert!(LetterGrid::fitted(&[]).is_none());
    }
}
