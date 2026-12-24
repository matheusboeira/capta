use std::ops::RangeInclusive;

use crate::words::Word;

const RIGHT_TO_LEFT: [RangeInclusive<char>; 3] =
    ['\u{590}'..='\u{8FF}', '\u{FB1D}'..='\u{FDFF}', '\u{FE70}'..='\u{FEFC}'];
const BRACKETS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('«', '»')];

pub fn in_reading_order(words: Vec<Word>) -> Vec<Word> {
    let backwards = words.iter().filter(|word| has_backward_letters(&word.text)).count();

    if backwards == 0 {
        return words;
    }

    let is_backward_row = backwards * 2 > words.iter().filter(|word| has_letters(&word.text)).count();
    let is_backward =
        |word: &Word| has_backward_letters(&word.text) || is_backward_row && !has_forward_signs(&word.text);
    let runs = words.chunk_by(|one, next| is_backward(one) == is_backward(next));
    let runs = runs.map(|run| if is_backward(&run[0]) { read_backwards(run) } else { run.to_vec() });

    if is_backward_row { runs.rev().flatten().collect() } else { runs.flatten().collect() }
}

fn read_backwards(words: &[Word]) -> Vec<Word> {
    words.iter().rev().map(|word| Word { text: backwards(&word.text), ..word.clone() }).collect()
}

fn backwards(text: &str) -> String {
    let signs: Vec<char> = text.chars().collect();
    let runs = signs.chunk_by(|one, next| is_forward(*one) && is_forward(*next));

    runs.rev().flatten().map(|sign| mirrored(*sign)).collect()
}

fn mirrored(sign: char) -> char {
    let other = |(open, close): &(char, char)| match sign {
        _ if sign == *open => Some(*close),
        _ if sign == *close => Some(*open),
        _ => None,
    };

    BRACKETS.iter().find_map(other).unwrap_or(sign)
}

fn has_letters(text: &str) -> bool {
    text.contains(char::is_alphabetic)
}

fn has_backward_letters(text: &str) -> bool {
    text.contains(|sign: char| sign.is_alphabetic() && RIGHT_TO_LEFT.iter().any(|range| range.contains(&sign)))
}

fn has_forward_signs(text: &str) -> bool {
    text.contains(is_forward)
}

fn is_forward(sign: char) -> bool {
    sign.is_ascii_alphabetic() || sign.is_numeric()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::Area;

    fn read(seen: &str) -> String {
        let area = Area { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
        let words = seen.split(' ').map(|text| Word { row: 0, area, text: text.to_owned() }).collect();
        let words: Vec<String> = in_reading_order(words).into_iter().map(|word| word.text).collect();

        words.join(" ")
    }

    fn seen(text: &str) -> String {
        text.chars().rev().collect()
    }

    #[test]
    fn arabic_is_told_from_the_right_with_its_latin_words_and_numbers_as_they_are() {
        let first = "يتوفر تحديث";

        assert_eq!(read(&format!("{} Windows 11 {}", seen("الآن"), seen(first))), format!("{first} Windows 11 الآن"));
        assert_eq!(read(&seen("تعذر فتح الملف.")), "تعذر فتح الملف.");
        assert_eq!(read(&format!("({}) (24)", seen("ملف"))), "(24) (ملف)");
    }

    #[test]
    fn an_arabic_word_in_a_latin_line_is_turned_in_its_place() {
        assert_eq!(read(&format!("the word {} (file)", seen("ملف"))), "the word ملف (file)");
    }

    #[test]
    fn a_line_with_no_arabic_stays_as_it_is() {
        assert_eq!(read("b) Olá, Ana (24)"), "b) Olá, Ana (24)");
    }
}
