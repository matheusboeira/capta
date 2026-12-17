use std::f32::consts::TAU;

use super::ink::Ink;
use crate::domain::geometry::Rect;

const NARROWEST_LETTER: f32 = 3.0;
const SHORTEST_MEASURED: usize = 4;
const FEWEST_MEASURED: usize = 3;
const WIDEST_SPREAD: f32 = 0.07;
const LEAST_AGREEMENT: f32 = 0.65;
const SIDE_BEARINGS: f32 = 0.15;
const EDGE_SLACK: f32 = 0.15;
const WIDTH_SEARCH: i32 = 80;
const WIDTH_STEP: f32 = 0.0005;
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
        let starts: Vec<f32> =
            words.iter().filter(|word| word.text.starts_with(char::is_alphanumeric)).map(|word| word.left).collect();
        let widths = (-WIDTH_SEARCH..=WIDTH_SEARCH).map(|step| rough * (1.0 + step as f32 * WIDTH_STEP));
        let (agreement, width) =
            widths.map(|width| (agreement(&starts, width), width)).max_by(|one, other| one.0.total_cmp(&other.0))?;

        (agreement >= LEAST_AGREEMENT).then_some(LetterGrid { width, origin: 0.0, pitch: 0.0 })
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
    let widths = measured_widths(words);

    median(&widths).is_some_and(|middle| {
        let mean = widths.iter().sum::<f32>() / widths.len() as f32;
        let variance = widths.iter().map(|width| (width - mean).powi(2)).sum::<f32>() / widths.len() as f32;

        widths.len() >= FEWEST_MEASURED && variance.sqrt() <= WIDEST_SPREAD * middle
    })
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
    let measured = words.iter().map(|word| (word, word.text.chars().count()));

    measured
        .filter(|(_, letters)| *letters >= SHORTEST_MEASURED)
        .map(|(word, letters)| (word.right - word.left) / (letters as f32 - SIDE_BEARINGS))
        .collect()
}

fn agreement(starts: &[f32], width: f32) -> f32 {
    let (across, up) = starts.iter().fold((0.0, 0.0), |(across, up), start| {
        let angle = TAU * start / width;

        (across + angle.cos(), up + angle.sin())
    });

    across.hypot(up) / starts.len().max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_word_with_no_width_has_no_grid() {
        assert!(LetterGrid::fitted(&words(&[("return", 40.0, 0.0)])).is_none());
        assert!(LetterGrid::fitted(&[]).is_none());
    }
}
