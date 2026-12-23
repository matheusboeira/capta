use std::ops::Range;

const JOINER: char = '\u{200D}';
const ACCENTS: Range<char> = '\u{0300}'..'\u{0370}';

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Space,
    Word,
    Sign,
}

pub fn is_emoji_part(letter: char) -> bool {
    matches!(letter, JOINER | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}')
}

pub fn letter_ends(text: &str) -> impl Iterator<Item = usize> {
    let befores = text.chars();
    let starts = text.char_indices().skip(1).zip(befores);
    let apart = starts.filter(|((_, letter), before)| !is_attached(*letter) && *before != JOINER);

    apart.map(|((index, _), _)| index).chain((!text.is_empty()).then_some(text.len()))
}

pub fn letter_after(text: &str, at: usize) -> usize {
    at + letter_ends(&text[at..]).next().unwrap_or_default()
}

pub fn letter_before(text: &str, at: usize) -> usize {
    letter_ends(&text[..at]).filter(|end| *end < at).last().unwrap_or_default()
}

pub fn word_after(text: &str, at: usize) -> usize {
    let is_on_a_space = text[at..].starts_with(char::is_whitespace);
    let end = [run_after(text, at), at][usize::from(is_on_a_space)];

    text.len() - text[end..].trim_start().len()
}

pub fn word_before(text: &str, at: usize) -> usize {
    run_before(text, text[..at].trim_end().len())
}

pub fn word_at(text: &str, at: usize) -> Range<usize> {
    let is_on_a_letter = text[at..].starts_with(|letter: char| !letter.is_whitespace());
    let within = [letter_before(text, at), at][usize::from(is_on_a_letter)];

    run_before(text, letter_after(text, within))..run_after(text, within)
}

fn is_attached(letter: char) -> bool {
    is_emoji_part(letter) || ACCENTS.contains(&letter)
}

fn run_after(text: &str, at: usize) -> usize {
    let rest = &text[at..];
    let kind = rest.chars().next().map(kind_of);

    at + rest.find(|letter| Some(kind_of(letter)) != kind).unwrap_or(rest.len())
}

fn run_before(text: &str, at: usize) -> usize {
    let before = &text[..at];
    let kind = before.chars().next_back().map(kind_of);

    before.trim_end_matches(|letter| Some(kind_of(letter)) == kind).len()
}

fn kind_of(letter: char) -> Kind {
    let is_of_a_word = letter.is_alphanumeric() || letter == '_' || ACCENTS.contains(&letter);

    match (letter.is_whitespace(), is_of_a_word) {
        (true, _) => Kind::Space,
        (false, true) => Kind::Word,
        (false, false) => Kind::Sign,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THUMB: &str = "a\u{1F44D}\u{1F3FD}b";
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}!";
    const HEART: &str = "\u{2764}\u{FE0F}";

    #[test]
    fn a_step_never_lands_inside_an_accent_or_an_emoji() {
        assert_eq!(letter_ends("ae\u{301}b").collect::<Vec<_>>(), [1, 4, 5]);
        assert_eq!(letter_ends(THUMB).collect::<Vec<_>>(), [1, 9, 10]);
        assert_eq!(letter_after(FAMILY, 0), FAMILY.len() - 1);
        assert_eq!(letter_before(HEART, HEART.len()), 0);
        assert_eq!((letter_before("ab", 0), letter_after("ab", 2)), (0, 2));
        assert_eq!(letter_ends("").next(), None);
    }

    #[test]
    fn a_word_jump_stops_at_the_start_of_each_word() {
        let text = "Conferir, até\nsexta";
        let forward = std::iter::successors(Some(0), |at| Some(word_after(text, *at)).filter(|next| next != at));
        let backward =
            std::iter::successors(Some(text.len()), |at| Some(word_before(text, *at)).filter(|next| next != at));

        assert_eq!(forward.collect::<Vec<_>>(), [0, 8, 10, 15, 20]);
        assert_eq!(backward.collect::<Vec<_>>(), [20, 15, 10, 8, 0]);
    }

    #[test]
    fn the_word_under_a_place_leaves_out_the_spaces_and_the_signs_around_it() {
        let text = "ver, sexta  já";

        assert_eq!(&text[word_at(text, 1)], "ver");
        assert_eq!(&text[word_at(text, 3)], ",");
        assert_eq!(&text[word_at(text, 7)], "sexta");
        assert_eq!(&text[word_at(text, 10)], "sexta");
        assert_eq!(&text[word_at(text, text.len())], "já");
        assert_eq!(word_at("", 0), 0..0);
    }
}
