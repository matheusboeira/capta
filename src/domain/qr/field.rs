const PRIMITIVE: u32 = 0x11D;
const ORDER: usize = 255;
const BYTE: u32 = 0x100;

pub struct Field {
    powers: [u8; 2 * ORDER],
    logarithms: [u8; ORDER + 1],
}

struct Locator {
    terms: Vec<u8>,
    errors: usize,
}

impl Field {
    pub fn new() -> Field {
        let (mut powers, mut logarithms) = ([0; 2 * ORDER], [0; ORDER + 1]);
        let mut power = 1;

        for exponent in 0..ORDER {
            powers[exponent] = power as u8;
            powers[exponent + ORDER] = power as u8;
            logarithms[power as usize] = exponent as u8;
            power <<= 1;
            power ^= [0, PRIMITIVE][usize::from(power >= BYTE)];
        }

        Field { powers, logarithms }
    }

    fn times(&self, one: u8, other: u8) -> u8 {
        if one == 0 || other == 0 {
            return 0;
        }

        self.powers[usize::from(self.logarithms[usize::from(one)]) + usize::from(self.logarithms[usize::from(other)])]
    }

    fn inverse(&self, value: u8) -> u8 {
        self.powers[ORDER - usize::from(self.logarithms[usize::from(value)])]
    }

    fn value_at(&self, terms: &[u8], x: u8) -> u8 {
        terms.iter().rev().fold(0, |sum, term| self.times(sum, x) ^ term)
    }

    pub fn repair(&self, word: &mut [u8], checks: usize) -> bool {
        let syndrome = |place: usize| word.iter().fold(0, |sum, byte| self.times(sum, self.powers[place]) ^ byte);
        let syndromes: Vec<u8> = (0..checks).map(syndrome).collect();

        if syndromes.iter().all(|syndrome| *syndrome == 0) {
            return true;
        }

        self.locator(&syndromes).is_some_and(|locator| self.correct(word, &locator, &syndromes))
    }

    fn locator(&self, syndromes: &[u8]) -> Option<Locator> {
        let (mut terms, mut previous) = (vec![1], vec![1]);
        let (mut errors, mut steps, mut last_gap) = (0, 1, 1);

        for place in 0..syndromes.len() {
            let term = |index: usize| terms.get(index).copied().unwrap_or(0);
            let missing = |gap, index| gap ^ self.times(term(index), syndromes[place - index]);
            let gap = (1..=errors).fold(syndromes[place], missing);

            if gap == 0 {
                steps += 1;
                continue;
            }

            let before = terms.clone();
            let scale = self.times(gap, self.inverse(last_gap));
            self.add_shifted(&mut terms, &previous, steps, scale);

            if 2 * errors > place {
                steps += 1;
                continue;
            }

            errors = place + 1 - errors;
            (previous, last_gap, steps) = (before, gap, 1);
        }

        (errors <= syndromes.len() / 2).then_some(Locator { terms, errors })
    }

    fn add_shifted(&self, terms: &mut Vec<u8>, added: &[u8], by: usize, scale: u8) {
        terms.resize(terms.len().max(added.len() + by), 0);
        terms[by..].iter_mut().zip(added).for_each(|(term, added)| *term ^= self.times(scale, *added));
    }

    fn correct(&self, word: &mut [u8], locator: &Locator, syndromes: &[u8]) -> bool {
        let terms = &locator.terms;
        let product = |place: usize| {
            let known = place.min(terms.len() - 1);

            (0..=known).fold(0, |sum, index| sum ^ self.times(terms[index], syndromes[place - index]))
        };
        let evaluator: Vec<u8> = (0..syndromes.len()).map(product).collect();
        let slope: Vec<u8> = terms.iter().skip(1).step_by(2).flat_map(|term| [*term, 0]).collect();
        let mut corrected = 0;

        for (place, byte) in word.iter_mut().rev().enumerate() {
            let root = self.powers[(ORDER - place % ORDER) % ORDER];

            if self.value_at(terms, root) != 0 {
                continue;
            }

            let steepness = self.value_at(&slope, root);

            if steepness == 0 {
                return false;
            }

            let size = self.times(self.value_at(&evaluator, root), self.inverse(steepness));
            *byte ^= self.times(self.powers[place % ORDER], size);
            corrected += 1;
        }

        corrected == locator.errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORD: [u8; 26] = [
        32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17, 196, 35, 39, 119, 235, 215, 231, 226,
        93, 23,
    ];
    const CHECKS: usize = 10;

    #[test]
    fn a_word_is_repaired_up_to_half_as_many_errors_as_it_has_checks() {
        let field = Field::new();
        let mut spoiled = WORD;
        [0, 5, 11, 19, 25].into_iter().for_each(|place: usize| spoiled[place] ^= 0x5A);

        assert!(field.repair(&mut WORD.clone(), CHECKS));
        assert!(field.repair(&mut spoiled, CHECKS));
        assert_eq!(spoiled, WORD);
    }

    #[test]
    fn a_word_with_too_many_errors_is_refused() {
        let mut spoiled = WORD;
        (0..9).for_each(|place| spoiled[place * 2] ^= 0x31 + place as u8);

        assert!(!Field::new().repair(&mut spoiled, CHECKS));
    }
}
