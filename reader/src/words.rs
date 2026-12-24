use std::ops::{Range, RangeInclusive};

use crate::{
    area::Area, ink::Ink, letters::Letter, picture::Picture, read_line::ReadLine, right_to_left::in_reading_order,
};

const SURE_SPACE: f32 = 0.45;
const SURE_FULL_WIDTH_SPACE: f32 = 1.0;
const SAME_ROW: f32 = 0.2;
const FULL_WIDTH: [RangeInclusive<char>; 2] = ['\u{2E80}'..='\u{9FFF}', '\u{FF00}'..='\u{FF60}'];

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub row: usize,
    pub area: Area,
    pub text: String,
}

pub fn words_in_rows(picture: &Picture, lines: &[ReadLine]) -> Vec<Word> {
    let mut lines: Vec<&ReadLine> = lines.iter().collect();
    lines.sort_by(|one, other| one.area.middle().total_cmp(&other.area.middle()));
    let is_same_row = |one: &&ReadLine, next: &&ReadLine| {
        next.area.middle() < one.area.middle() + SAME_ROW * one.area.height().min(next.area.height())
    };
    let rows = lines.chunk_by(is_same_row).enumerate();

    rows.flat_map(|(row, lines)| {
        let mut lines = lines.to_vec();
        lines.sort_by(|one, other| one.area.left.total_cmp(&other.area.left));
        let words = lines.into_iter().flat_map(|line| words_of(&Ink::of(picture, line.area), line));

        in_reading_order(words.map(move |word| Word { row, ..word }).collect())
    })
    .collect()
}

fn words_of(ink: &Ink, line: &ReadLine) -> Vec<Word> {
    let letters: Vec<Letter> = line.letters.iter().filter(|letter| !letter.sign.is_whitespace()).copied().collect();
    let is_parted = |one: &Letter, next: &Letter| {
        let has_space = line
            .letters
            .iter()
            .any(|letter| letter.sign.is_whitespace() && (one.center..next.center).contains(&letter.center));

        let sure_space = sure_space(one, next) * line.area.height();

        has_space || gap_between(ink, line, one, next).is_some_and(|gap| gap.end - gap.start >= sure_space)
    };
    let words: Vec<&[Letter]> = letters.chunk_by(|one, next| !is_parted(one, next)).collect();
    let mut left = line.area.left;

    words
        .iter()
        .enumerate()
        .filter_map(|(index, word)| {
            let gap = words.get(index + 1).map(|next| parting(ink, line, &word[word.len() - 1], &next[0]));
            let (right, next_left) = gap.map_or((line.area.right, line.area.right), |gap| (gap.start, gap.end));
            let across = std::mem::replace(&mut left, next_left)..right;

            word_in(ink, line, across, word)
        })
        .collect()
}

fn sure_space(one: &Letter, next: &Letter) -> f32 {
    let is_full_width = |letter: &Letter| FULL_WIDTH.iter().any(|range| range.contains(&letter.sign));

    if is_full_width(one) || is_full_width(next) { SURE_FULL_WIDTH_SPACE } else { SURE_SPACE }
}

fn word_in(ink: &Ink, line: &ReadLine, across: Range<f32>, letters: &[Letter]) -> Option<Word> {
    let whole = Area { left: across.start, right: across.end, ..line.area };

    (!letters.is_empty()).then(|| Word {
        row: 0,
        area: ink.outline(across).unwrap_or(whole),
        text: letters.iter().map(|letter| letter.sign).collect(),
    })
}

fn parting(ink: &Ink, line: &ReadLine, one: &Letter, next: &Letter) -> Range<f32> {
    let middle = line.area.left + (one.center + next.center) / 2.0;

    gap_between(ink, line, one, next).unwrap_or(middle..middle)
}

fn gap_between(ink: &Ink, line: &ReadLine, one: &Letter, next: &Letter) -> Option<Range<f32>> {
    ink.widest_gap(line.area.left + one.center..line.area.left + next.center)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::tests::painted;

    const INKED: [Range<usize>; 3] = [4..12, 18..26, 40..48];

    fn line(top: f32, letters: &[(char, f32)]) -> ReadLine {
        ReadLine {
            area: Area { left: 0.0, top, right: 60.0, bottom: top + 20.0 },
            letters: letters
                .iter()
                .map(|(sign, center)| Letter { sign: *sign, center: *center, certainty: 1.0 })
                .collect(),
        }
    }

    fn written() -> Picture {
        painted(60, 60, |x, y| u8::from((5..15).contains(&(y % 20)) && INKED.iter().any(|run| run.contains(&x))) * 200)
    }

    fn read(lines: &[ReadLine]) -> Vec<(usize, String, f32, f32)> {
        let words = words_in_rows(&written(), lines);

        words.into_iter().map(|word| (word.row, word.text, word.area.left, word.area.right)).collect()
    }

    #[test]
    fn words_end_where_their_ink_does_and_a_wide_gap_parts_them_without_a_space() {
        let words = read(&[line(0.0, &[('a', 8.0), (' ', 15.0), ('b', 22.0), ('c', 44.0)])]);

        assert_eq!(words, [(0, "a".into(), 4.0, 12.0), (0, "b".into(), 18.0, 26.0), (0, "c".into(), 40.0, 48.0)]);
    }

    #[test]
    fn the_blank_side_of_a_full_width_sign_is_not_a_space() {
        let words = read(&[line(0.0, &[('存', 8.0), ('，', 22.0), ('请', 44.0)])]);

        assert_eq!(words.iter().map(|word| word.1.as_str()).collect::<Vec<_>>(), ["存，请"]);
    }

    #[test]
    fn letters_close_together_with_no_space_stay_in_one_word() {
        let words = read(&[line(0.0, &[('a', 8.0), ('b', 22.0)])]);

        assert_eq!(words.iter().map(|word| word.1.as_str()).collect::<Vec<_>>(), ["ab"]);
    }

    #[test]
    fn lines_are_told_from_the_top_and_those_at_the_same_height_from_the_left() {
        let halved =
            |left: f32, right: f32, line: ReadLine| ReadLine { area: Area { left, right, ..line.area }, ..line };
        let words = read(&[
            line(40.0, &[('z', 8.0)]),
            halved(30.0, 60.0, line(1.0, &[('b', 14.0)])),
            halved(0.0, 30.0, line(0.0, &[('a', 8.0)])),
        ]);
        let told: Vec<_> = words.iter().map(|(row, text, ..)| (*row, text.as_str())).collect();

        assert_eq!(told, [(0, "a"), (0, "b"), (1, "z")]);
    }
}
