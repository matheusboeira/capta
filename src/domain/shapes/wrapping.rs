use std::ops::Range;

use crate::domain::letters::{letter_before, letter_ends};

pub type Row = Range<usize>;

pub fn breaks_within(content: &str, limit: i32, width: &dyn Fn(&str) -> i32) -> Vec<usize> {
    let lines = rows_of(content, &[]);

    lines
        .into_iter()
        .flat_map(|line| {
            let breaks = breaks_in_line(&content[line.clone()], limit, width);

            breaks.into_iter().map(move |at| line.start + at)
        })
        .collect()
}

pub fn rows_of(content: &str, breaks: &[usize]) -> Vec<Row> {
    let line_ends = content.match_indices('\n').map(|(at, _)| (at, at + 1));
    let mut ends: Vec<(usize, usize)> = line_ends.chain(breaks.iter().map(|at| (*at, *at))).collect();
    ends.sort_unstable();
    ends.push((content.len(), content.len()));
    let starts = [0].into_iter().chain(ends.iter().map(|(_, next)| *next));

    starts.zip(ends.iter()).map(|(start, (end, _))| start..*end).collect()
}

pub fn wrapped(content: &str, breaks: &[usize]) -> String {
    let rows = rows_of(content, breaks).into_iter();

    rows.map(|row| shown_part(content, breaks, &row)).collect::<Vec<_>>().join("\n")
}

pub fn last_stop(content: &str, breaks: &[usize], row: &Row) -> usize {
    let words = &content[row.clone()];
    let shown = shown_part(content, breaks, row);

    if !breaks.contains(&row.end) {
        return row.end;
    }

    row.start + [letter_before(words, words.len()), shown.len()][usize::from(shown.len() < words.len())]
}

fn shown_part<'a>(content: &'a str, breaks: &[usize], row: &Row) -> &'a str {
    let words = &content[row.clone()];

    [words, words.trim_end()][usize::from(breaks.contains(&row.end))]
}

fn breaks_in_line(line: &str, limit: i32, width: &dyn Fn(&str) -> i32) -> Vec<usize> {
    let mut breaks = Vec::new();
    let mut start = 0;

    while width(line[start..].trim_end()) > limit {
        start += fitting(&line[start..], limit, width);

        if start == line.len() {
            break;
        }

        breaks.push(start);
    }

    breaks
}

fn fitting(rest: &str, limit: i32, width: &dyn Fn(&str) -> i32) -> usize {
    let last_that_fits = |ends: Vec<usize>| {
        let count = ends.partition_point(|end| width(rest[..*end].trim_end()) <= limit);

        count.checked_sub(1).map(|last| ends[last])
    };

    let first_letter = letter_ends(rest).next().unwrap_or(rest.len());

    last_that_fits(word_starts(rest)).or_else(|| last_that_fits(letter_ends(rest).collect())).unwrap_or(first_letter)
}

fn word_starts(rest: &str) -> Vec<usize> {
    let letters = rest.char_indices().skip(1).zip(rest.chars());
    let starts = letters.filter(|((_, letter), before)| before.is_whitespace() && !letter.is_whitespace());

    starts.map(|((at, _), _)| at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ten_per_letter(words: &str) -> i32 {
        words.chars().count() as i32 * 10
    }

    fn folded(content: &str, limit: i32) -> String {
        wrapped(content, &breaks_within(content, limit, &ten_per_letter))
    }

    #[test]
    fn a_long_line_goes_down_between_words_and_keeps_its_own_breaks() {
        assert_eq!(folded("um dois três", 1000), "um dois três");
        assert_eq!(folded("um dois três", 70), "um dois\ntrês");
        assert_eq!(folded("um dois três", 60), "um\ndois\ntrês");
        assert_eq!(folded("um dois\ntrês quatro", 70), "um dois\ntrês\nquatro");
        assert_eq!(folded("", 70), "");
    }

    #[test]
    fn a_word_wider_than_the_limit_is_cut_between_letters() {
        assert_eq!(folded("ver paralelepípedo", 50), "ver\nparal\nelepí\npedo");
        assert_eq!(folded("abc", 1), "a\nb\nc");
        assert_eq!(folded("  abcdef", 40), "\nabcd\nef");
    }

    #[test]
    fn spaces_at_the_end_never_make_a_row() {
        assert_eq!(folded("um dois   ", 70), "um dois   ");
        assert_eq!(folded("um dois   três", 70), "um dois\ntrês");
    }

    #[test]
    fn every_place_of_the_text_belongs_to_one_row() {
        let content = "um dois\ntrês";
        let breaks = breaks_within(content, 40, &ten_per_letter);
        let rows = rows_of(content, &breaks);

        assert_eq!(rows, [0..3, 3..7, 8..13]);
        assert_eq!(rows.iter().map(|row| last_stop(content, &breaks, row)).collect::<Vec<_>>(), [2, 7, 13]);
        assert_eq!(last_stop("abcd", &[2], &(0..2)), 1);
        assert_eq!(rows_of("a\n", &[]), [0..1, 2..2]);
    }
}
