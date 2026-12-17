use super::letter_grid::{PlacedText, letter_width};

const FEWEST_NUMBERS: usize = 3;
const NUMBERS_PERCENT: usize = 80;
const NUMBER_SLACK: f32 = 0.6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Margin {
    pub number: String,
    pub has_text: bool,
}

pub fn split_numbers(words: Vec<PlacedText>) -> (Vec<PlacedText>, Vec<PlacedText>) {
    let Some(edge) = numbers_edge(&words) else {
        return (Vec::new(), words);
    };

    let (numbers, code): (Vec<PlacedText>, Vec<PlacedText>) = words.into_iter().partition(|word| word.right <= edge);

    if code.is_empty() { (code, numbers) } else { (numbers, code) }
}

fn numbers_edge(words: &[PlacedText]) -> Option<f32> {
    let slack = NUMBER_SLACK * letter_width(words)?;
    let numbers: Vec<&PlacedText> = words.iter().filter(|word| is_number(word)).collect();
    let lined_up = |edge: f32| numbers.iter().filter(|number| (number.right - edge).abs() <= slack).count();
    let column = numbers.iter().max_by_key(|number| lined_up(number.right))?;
    let edge = column.right + slack;
    let before_edge = words.iter().filter(|word| word.right <= edge).count();
    let lined_up = lined_up(column.right);

    (lined_up >= FEWEST_NUMBERS && lined_up * 100 >= before_edge * NUMBERS_PERCENT).then_some(edge)
}

fn is_number(word: &PlacedText) -> bool {
    word.text.chars().all(|letter| letter.is_ascii_digit())
}

pub fn complete_numbers(margins: &mut [Margin]) {
    complete_between(margins);
    complete_at_the_ends(margins);
}

fn complete_between(margins: &mut [Margin]) {
    let numbered = numbered(margins);

    for (place, (row, number)) in numbered.iter().enumerate() {
        let counts_on = |(other, next): &&(usize, usize)| *next == number + other - row;
        let last = numbered[place + 1..].iter().find(counts_on).map_or(*row, |(other, _)| *other);

        for (between, margin) in margins.iter_mut().enumerate().take(last).skip(row + 1) {
            margin.number = (number + between - row).to_string();
        }
    }
}

fn complete_at_the_ends(margins: &mut [Margin]) {
    let numbered = numbered(margins);

    let Some((first, number)) = numbered.first().copied() else {
        return;
    };

    if numbered.iter().any(|(row, other)| *other != number + row - first) {
        return;
    }

    for (row, margin) in margins.iter_mut().enumerate().filter(|(_, margin)| margin.has_text) {
        margin.number = (number + row).saturating_sub(first).to_string();
    }
}

fn numbered(margins: &[Margin]) -> Vec<(usize, usize)> {
    let rows = margins.iter().enumerate();

    rows.filter_map(|(row, margin)| Some((row, margin.number.parse::<u32>().ok()? as usize))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completed(rows: &[(&str, bool)]) -> Vec<String> {
        let margin_of = |(number, has_text): &(&str, bool)| Margin { number: number.to_string(), has_text: *has_text };
        let mut margins: Vec<Margin> = rows.iter().map(margin_of).collect();
        complete_numbers(&mut margins);

        margins.into_iter().map(|margin| margin.number).collect()
    }

    fn word(text: &str, left: f32) -> PlacedText {
        let right = left + 10.0 * text.len() as f32;

        PlacedText { text: text.to_owned(), left, top: 0.0, right, bottom: 10.0 }
    }

    #[test]
    fn a_number_not_read_or_read_wrong_is_counted_from_its_neighbors() {
        let rows = [("69", true), ("79", true), ("71", true), ("", false), ("73", true), ("", true), ("", false)];

        assert_eq!(completed(&rows), ["69", "70", "71", "72", "73", "74", ""]);
    }

    #[test]
    fn folded_and_wrapped_lines_keep_the_numbers_they_show() {
        let folded = [("7", true), ("12", true), ("", true), ("13", true), ("", true)];

        assert_eq!(completed(&folded), ["7", "12", "", "13", ""]);
    }

    #[test]
    fn only_a_column_of_numbers_at_the_left_is_taken_from_the_text() {
        let lines = ["57", "58", "59"].into_iter().flat_map(|number| [word(number, 10.0), word("return", 70.0)]);
        let (numbers, code) = split_numbers(lines.collect());
        let in_the_code = ["57", "58", "59"].into_iter().flat_map(|number| [word("return", 10.0), word(number, 90.0)]);

        assert_eq!((numbers.len(), code.len()), (3, 3));
        assert!(split_numbers(in_the_code.collect()).0.is_empty());
    }
}
