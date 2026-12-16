use std::ops::RangeInclusive;

use super::geometry::Rect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub area: Rect,
}

struct Pattern {
    digits: &'static [usize],
    marks: &'static [char],
}

struct Group {
    digits: usize,
    word: usize,
    before: String,
}

const ANY: &[char] = &[];
const DASH: &[char] = &['-'];
const DOT: &[char] = &['.'];
const PLUS: &[char] = &['+'];
const PHONE: &[char] = &['(', '-', '+'];
const AT: char = '@';
const SPACE: char = ' ';
const WALL: char = '\n';
const LONGEST_JOINT: usize = 3;
const LOOKALIKES: [(char, char); 5] = [('O', '0'), ('o', '0'), ('I', '1'), ('l', '1'), ('|', '1')];

const PATTERNS: [Pattern; 19] = [
    Pattern { digits: &[2, 2, 5, 4], marks: ANY },
    Pattern { digits: &[2, 2, 4, 4], marks: PHONE },
    Pattern { digits: &[3, 3, 3, 2], marks: DASH },
    Pattern { digits: &[1, 3, 3, 4], marks: PHONE },
    Pattern { digits: &[4, 4, 4, 4, 4], marks: ANY },
    Pattern { digits: &[4, 4, 4, 4], marks: ANY },
    Pattern { digits: &[4, 6, 5], marks: ANY },
    Pattern { digits: &[2, 5, 4], marks: ANY },
    Pattern { digits: &[2, 4, 4], marks: PHONE },
    Pattern { digits: &[2, 2, 9], marks: ANY },
    Pattern { digits: &[3, 3, 5], marks: DOT },
    Pattern { digits: &[3, 3, 4], marks: PHONE },
    Pattern { digits: &[2, 9], marks: ANY },
    Pattern { digits: &[2, 8], marks: PHONE },
    Pattern { digits: &[9, 2], marks: DASH },
    Pattern { digits: &[5, 4], marks: PHONE },
    Pattern { digits: &[11], marks: ANY },
    Pattern { digits: &[13], marks: PLUS },
    Pattern { digits: &[16], marks: ANY },
];

impl Pattern {
    fn starts(&self, groups: &[Group]) -> bool {
        let Some(groups) = groups.get(..self.digits.len()) else {
            return false;
        };

        let is_marked = |mark: &char| {
            groups[0].before.ends_with(*mark) || groups[1..].iter().any(|group| group.before.contains(*mark))
        };

        groups.iter().map(|group| group.digits).eq(self.digits.iter().copied())
            && groups[1..].iter().all(Group::is_joined)
            && (self.marks.is_empty() || self.marks.iter().any(is_marked))
    }
}

impl Group {
    fn is_joined(&self) -> bool {
        let is_joint = |character: char| !character.is_alphabetic() && !['/', ':', ',', WALL].contains(&character);

        self.before.chars().count() <= LONGEST_JOINT && self.before.chars().all(is_joint)
    }
}

pub fn private_data(lines: &[Vec<Word>]) -> Vec<Rect> {
    lines.iter().flat_map(|line| found_in(line)).collect()
}

fn found_in(line: &[Word]) -> Vec<Rect> {
    let is_address_at = |index: &usize| is_address(&line[*index].text);
    let addresses = (0..line.len()).filter(is_address_at).map(|index| index..=index);
    let words = addresses.chain(numbers_in(line));

    words.filter_map(|words| line[words].iter().map(|word| word.area).reduce(Rect::union)).collect()
}

fn is_address(text: &str) -> bool {
    text.split_once(AT)
        .is_some_and(|(name, host)| name.ends_with(char::is_alphanumeric) && host.starts_with(char::is_alphanumeric))
}

fn numbers_in(line: &[Word]) -> Vec<RangeInclusive<usize>> {
    let groups = groups_in(line);
    let mut found = Vec::new();
    let mut next = 0;

    while next < groups.len() {
        let pattern = PATTERNS.iter().find(|pattern| pattern.starts(&groups[next..]));
        let length = pattern.map_or(1, |pattern| pattern.digits.len());
        found.extend(pattern.map(|_| groups[next].word..=groups[next + length - 1].word));
        next += length;
    }

    found
}

fn groups_in(line: &[Word]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut before = String::new();
    let mut is_in_group = false;

    for (word, character) in characters_of(line) {
        if !character.is_ascii_digit() {
            before.push(character);
            is_in_group = false;
            continue;
        }

        if !is_in_group {
            groups.push(Group { digits: 0, word, before: std::mem::take(&mut before) });
            is_in_group = true;
        }

        if let Some(group) = groups.last_mut() {
            group.digits += 1;
        }
    }

    groups
}

fn characters_of(line: &[Word]) -> Vec<(usize, char)> {
    let mut characters = Vec::new();

    for (index, word) in line.iter().enumerate() {
        let gap = index.checked_sub(1).map(|previous| gap_between(line[previous].area, word.area));
        let text = with_lookalikes_as_digits(&word.text);
        characters.extend(gap.into_iter().chain(text.chars()).map(|character| (index, character)));
    }

    characters
}

fn gap_between(word: Rect, next: Rect) -> char {
    let height = word.height().max(next.height());

    if next.left - word.right > height { WALL } else { SPACE }
}

fn with_lookalikes_as_digits(text: &str) -> String {
    let digit_like = |character: char| LOOKALIKES.iter().find(|(letter, _)| *letter == character);
    let is_number = text.chars().all(|letter| !letter.is_alphabetic() || digit_like(letter).is_some());

    if !is_number {
        return text.into();
    }

    text.chars().map(|character| digit_like(character).map_or(character, |(_, digit)| *digit)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHT: i32 = 16;
    const CHARACTER: i32 = 8;

    fn line(text: &str) -> Vec<Word> {
        let mut left = 0;
        let mut words = Vec::new();

        for part in text.split(' ') {
            let width = CHARACTER * part.chars().count() as i32;
            let area = Rect { left, top: 0, right: left + width, bottom: HEIGHT };
            words.extend((!part.is_empty()).then(|| Word { text: part.into(), area }));
            left += width + CHARACTER;
        }

        words
    }

    fn hidden(text: &str) -> Vec<String> {
        let characters: Vec<char> = text.chars().collect();
        let cut = |area: Rect| characters[(area.left / CHARACTER) as usize..(area.right / CHARACTER) as usize].iter();

        private_data(&[line(text)]).into_iter().map(|area| cut(area).collect()).collect()
    }

    #[test]
    fn each_kind_of_private_data_is_found_whole() {
        for text in [
            "000.000.000-00",
            "12345678901",
            "ana@exemplo.com",
            "ana.souza+loja@exemplo.com.br",
            "(00) 00000-0000",
            "(51) 3222-1234",
            "51 99999-0000",
            "+55 51 99999-0000",
            "+55 (51) 99999-0000",
            "0000 0000 0000 0000",
            "0000000000000000",
            "3782 822463 10005",
            "(555) 123-4567",
            "+1 555 123 4567",
        ] {
            assert_eq!(hidden(text), [text]);
        }
    }

    #[test]
    fn only_the_data_is_taken_from_a_longer_line() {
        assert_eq!(hidden("CPF 123.456.789-00 de Ana"), ["123.456.789-00"]);
        assert_eq!(hidden("Fale com ana@exemplo.com ou (51) 99999-0000"), ["ana@exemplo.com", "(51) 99999-0000"]);
        assert_eq!(hidden("123.456.789-00 (51) 99999-0000"), ["123.456.789-00", "(51) 99999-0000"]);
    }

    #[test]
    fn a_card_right_after_a_year_is_hidden_to_its_last_digit() {
        assert_eq!(hidden("Venc. 12/2028 0000 0000 0000 0000"), ["12/2028 0000 0000 0000 0000"]);
    }

    #[test]
    fn letters_read_in_place_of_digits_still_count() {
        assert_eq!(hidden("O00.0l0.000-00"), ["O00.0l0.000-00"]);
        assert_eq!(hidden("ooo.ooo.ooo-oo"), ["ooo.ooo.ooo-oo"]);
    }

    #[test]
    fn dates_prices_addresses_and_handles_are_left_alone() {
        for text in [
            "16/12/2026 14:02",
            "2026-12-16 14:02:33",
            "R$ 1.234.567,89",
            "192.168.100.10",
            "CEP 01310-100",
            "@anaexemplo no chat",
            "Pedido 4521 de 2026",
            "300 x 330",
            "Teclado sem fio",
            "2024-2025",
            "v0.9.0",
        ] {
            assert_eq!(hidden(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn numbers_in_far_apart_columns_are_not_one_number() {
        assert_eq!(hidden("0000 0000     0000 0000"), Vec::<String>::new());
    }
}
