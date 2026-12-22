const PREFIX: &str = "xn--";
const BASE: u32 = 36;
const LEAST_THRESHOLD: u32 = 1;
const MOST_THRESHOLD: u32 = 26;
const SKEW: u32 = 38;
const DAMPING: u32 = 700;
const FIRST_BIAS: u32 = 72;
const FIRST_LETTER: u32 = 0x80;
const DIGITS_BEFORE_ZERO: u32 = 26;

pub fn unfolded(label: &str) -> String {
    label.strip_prefix(PREFIX).and_then(decoded).unwrap_or_else(|| label.into())
}

fn decoded(folded: &str) -> Option<String> {
    let (plain, coded) = folded.rsplit_once('-').unwrap_or(("", folded));
    let mut letters: Vec<char> = plain.chars().collect();
    let (mut letter, mut place, mut bias) = (FIRST_LETTER, 0_u32, FIRST_BIAS);
    let mut digits = coded.chars().map(value_of);

    while let Some(first) = digits.next() {
        let before = place;
        place = place.checked_add(distance(first?, &mut digits, bias)?)?;
        let count = letters.len() as u32 + 1;
        bias = next_bias(place - before, count, before == 0);
        letter = letter.checked_add(place / count)?;
        place %= count;
        letters.insert(place as usize, char::from_u32(letter)?);
        place += 1;
    }

    Some(letters.into_iter().collect())
}

fn distance(first: u32, digits: &mut impl Iterator<Item = Option<u32>>, bias: u32) -> Option<u32> {
    let (mut digit, mut distance, mut weight, mut step) = (first, 0_u32, 1_u32, BASE);

    loop {
        distance = distance.checked_add(digit.checked_mul(weight)?)?;
        let threshold = step.saturating_sub(bias).clamp(LEAST_THRESHOLD, MOST_THRESHOLD);

        if digit < threshold {
            return Some(distance);
        }

        weight = weight.checked_mul(BASE - threshold)?;
        step += BASE;
        digit = digits.next()??;
    }
}

fn next_bias(distance: u32, count: u32, is_first: bool) -> u32 {
    let mut left = distance / [2, DAMPING][usize::from(is_first)];
    left += left / count;
    let mut steps = 0;

    while left > (BASE - LEAST_THRESHOLD) * MOST_THRESHOLD / 2 {
        left /= BASE - LEAST_THRESHOLD;
        steps += BASE;
    }

    steps + (BASE - LEAST_THRESHOLD + 1) * left / (left + SKEW)
}

fn value_of(digit: char) -> Option<u32> {
    match digit {
        'a'..='z' => Some(digit as u32 - 'a' as u32),
        '0'..='9' => Some(digit as u32 - '0' as u32 + DIGITS_BEFORE_ZERO),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_name_shows_its_own_letters() {
        for (folded, name) in [
            ("xn--bcher-kva", "bücher"),
            ("xn--po-sia", "pão"),
            ("xn--e1afmkfd", "пример"),
            ("xn--mgbh0fb", "مثال"),
            ("exemplo", "exemplo"),
            ("xn--99999999", "xn--99999999"),
        ] {
            assert_eq!(unfolded(folded), name);
        }
    }
}
