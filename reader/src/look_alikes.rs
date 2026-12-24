use crate::letters::Letter;

const LOOK_ALIKES: [(&str, &str); 3] = [
    ("асеорхуіјѕАВЕКМНОРСТХУІЈЅ", "aceopxyijsABEKMHOPCTXYIJS"),
    ("ςαοίνρικυΑΒΕΖΗΙΚΜΝΟΡΤΥΧ", "saoivpikuABEZHIKMNOPTYX"),
    ("ร", "s"),
];

pub fn untangled(mut letters: Vec<Letter>) -> Vec<Letter> {
    for word in letters.split_mut(|letter| letter.sign.is_whitespace()) {
        let latin: Vec<char> = word.iter().map(|letter| latin_like(letter.sign)).collect();

        if latin.iter().all(char::is_ascii) && word.iter().any(|letter| is_surely_latin(letter.sign)) {
            word.iter_mut().zip(latin).for_each(|(letter, sign)| letter.sign = sign);
        }
    }

    letters
}

pub fn looks_latin(sign: char) -> bool {
    latin_like(sign) != sign
}

fn latin_like(sign: char) -> char {
    let place = |(others, latin): &(&str, &str)| latin.chars().nth(others.chars().position(|other| other == sign)?);

    LOOK_ALIKES.iter().find_map(place).unwrap_or(sign)
}

fn is_surely_latin(sign: char) -> bool {
    sign.is_ascii_alphabetic() && !LOOK_ALIKES.iter().any(|(_, latin)| latin.contains(sign))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_as(text: &str) -> String {
        let letters = text.chars().map(|sign| Letter { sign, center: 0.0, certainty: 1.0 }).collect();

        untangled(letters).iter().map(|letter| letter.sign).collect()
    }

    #[test]
    fn a_latin_word_loses_the_letters_that_only_look_like_its_own() {
        assert_eq!(read_as("на suрport@exаmple.bg"), "на support@example.bg");
        assert_eq!(read_as("των Wίndοwς 11"), "των Windows 11");
    }

    #[test]
    fn a_word_of_another_alphabet_stays_as_it_was_read() {
        for text in ["се с нас", "сoс", "24Н2", "Windows11の", "ворd"] {
            assert_eq!(read_as(text), text);
        }
    }
}
