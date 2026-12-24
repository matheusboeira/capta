const NOTHING: usize = 0;
const SPACE: char = ' ';
const LAST_LATIN: char = '\u{24F}';

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    pub sign: char,
    pub center: f32,
    pub certainty: f32,
}

impl Letter {
    pub fn is_foreign(&self) -> bool {
        self.sign > LAST_LATIN && self.sign.is_alphabetic()
    }
}

pub struct Alphabet {
    signs: Vec<char>,
}

impl Alphabet {
    pub fn of(letters: &str) -> Alphabet {
        Alphabet {
            signs: letters.lines().filter_map(|line| line.chars().next()).collect(),
        }
    }

    pub fn classes(&self) -> usize {
        self.signs.len() + 2
    }

    pub fn letters_in(&self, chances: &[f32], step_width: f32) -> Vec<Letter> {
        let likeliest: Vec<(usize, f32)> = chances.chunks(self.classes()).map(likeliest).collect();
        let runs = likeliest.chunk_by(|one, next| one.0 == next.0);

        let starts = runs.scan(0, |start, run| {
            *start += run.len();
            let certainty = run.iter().map(|(_, chance)| *chance).fold(0.0, f32::max);
            Some((run[0].0, *start as f32 - run.len() as f32 / 2.0, certainty))
        });

        starts
            .filter(|(class, ..)| *class != NOTHING)
            .map(|(class, middle, certainty)| Letter {
                sign: self.sign_of(class),
                center: middle * step_width,
                certainty,
            })
            .collect()
    }

    fn sign_of(&self, class: usize) -> char {
        self.signs.get(class - 1).copied().unwrap_or(SPACE)
    }
}

fn likeliest(chances: &[f32]) -> (usize, f32) {
    let best = chances.iter().enumerate().max_by(|one, other| one.1.total_cmp(other.1));

    best.map_or((NOTHING, 0.0), |(class, chance)| (class, *chance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_seen_in_a_row_counts_once_and_one_seen_again_after_nothing_twice() {
        let alphabet = Alphabet { signs: vec!['a', 'b'] };
        let classes = [1, 1, 0, 1, 2, 3, 0, 0];
        let chances: Vec<f32> =
            classes.iter().flat_map(|seen| (0..4).map(move |class| f32::from(class == *seen))).collect();
        let letters = alphabet.letters_in(&chances, 10.0);
        let signs: String = letters.iter().map(|letter| letter.sign).collect();
        let centers: Vec<f32> = letters.iter().map(|letter| letter.center).collect();

        assert_eq!(signs, "aab ");
        assert_eq!(centers, [10.0, 35.0, 45.0, 55.0]);
    }

    #[test]
    fn a_letter_is_as_sure_as_its_surest_sight() {
        let alphabet = Alphabet { signs: vec!['a'] };
        let letters = alphabet.letters_in(&[0.3, 0.6, 0.1, 0.1, 0.9, 0.0, 0.8, 0.2, 0.0], 1.0);

        assert_eq!(letters, [Letter { sign: 'a', center: 1.0, certainty: 0.9 }]);
    }

    #[test]
    fn the_alphabet_has_what_the_languages_near_portuguese_write() {
        let signs = Alphabet::of(include_str!("../models/letters.txt")).signs;

        for sign in "aZ09ãõçéíóúâêôàüñ¿ßäöøåæœșțğışłżźćř€£$|{}[]\\~^`_".chars() {
            assert!(signs.contains(&sign), "{sign}");
        }
    }
}
