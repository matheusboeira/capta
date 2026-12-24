use crate::{area::Area, ink::Ink, letters::Letter, look_alikes::looks_latin};

const LEAST_CERTAINTY: f32 = 0.85;
const EVEN_CHANCE: f32 = 0.5;
const REACH_OF_A_LETTER: f32 = 0.5;
const WIDEST_UNREAD: f32 = 0.3;

pub struct ReadLine {
    pub area: Area,
    pub letters: Vec<Letter>,
}

impl ReadLine {
    pub fn is_whole(&self, ink: &Ink) -> bool {
        self.certainty() >= LEAST_CERTAINTY && self.unread_in(ink) <= WIDEST_UNREAD * self.area.height()
    }

    pub fn is_foreign(&self) -> bool {
        let has_foreign_pair = self.letters.windows(2).any(|pair| pair.iter().all(Letter::is_foreign));
        let has_foreign = self.letters.iter().any(|letter| letter.is_foreign() && !looks_latin(letter.sign));
        let has_latin = self.letters.iter().any(|letter| letter.sign.is_alphabetic() && !letter.is_foreign());

        self.certainty() >= LEAST_CERTAINTY && (has_foreign_pair || has_foreign && !has_latin)
    }

    pub fn certainty(&self) -> f32 {
        self.weight() / self.written().count().max(1) as f32 + EVEN_CHANCE
    }

    pub fn weight(&self) -> f32 {
        self.written().map(|letter| letter.certainty - EVEN_CHANCE).sum()
    }

    fn unread_in(&self, ink: &Ink) -> f32 {
        let reach = REACH_OF_A_LETTER * self.area.height();
        let read: Vec<f32> = self.written().map(|letter| self.area.left + letter.center).collect();

        ink.marked_columns().filter(|column| read.iter().all(|center| (column - center).abs() > reach)).count() as f32
    }

    fn written(&self) -> impl Iterator<Item = &Letter> {
        self.letters.iter().filter(|letter| !letter.sign.is_whitespace())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::picture::{Picture, tests::painted};

    const AREA: Area = Area { left: 0.0, top: 0.0, right: 100.0, bottom: 20.0 };

    pub fn line(text: &str, certainty: f32) -> ReadLine {
        let letters = text.chars().enumerate();
        let letters = letters.map(|(at, sign)| Letter { sign, center: 10.0 * at as f32 + 5.0, certainty });

        ReadLine { area: AREA, letters: letters.collect() }
    }

    fn written_until(right: usize) -> Picture {
        painted(100, 20, |x, y| u8::from((5..15).contains(&y) && x < right && x % 10 > 2) * 200)
    }

    fn is_whole(line: &ReadLine, right: usize) -> bool {
        line.is_whole(&Ink::of(&written_until(right), AREA))
    }

    #[test]
    fn a_line_is_whole_when_its_letters_are_sure_and_cover_the_ink() {
        assert!(is_whole(&line("casa bela", 0.99), 90));
        assert!(!is_whole(&line("casa bela", 0.7), 90));
        assert!(!is_whole(&line("casa", 0.99), 90));
        assert!(!is_whole(&line("", 0.0), 90));
    }

    #[test]
    fn spaces_neither_cover_the_ink_nor_make_a_line_surer() {
        let mut blank = line("ca       ", 0.7);
        blank.letters.iter_mut().filter(|letter| letter.sign == ' ').for_each(|letter| letter.certainty = 1.0);

        assert!((blank.certainty() - 0.7).abs() < 0.001);
        assert!(!is_whole(&line("ca       ", 0.99), 90));
    }

    #[test]
    fn a_line_is_foreign_only_with_sure_letters_that_are_not_latin() {
        assert!(line("Привет", 0.95).is_foreign());
        assert!(line("Windows 11 更新", 0.95).is_foreign());
        assert!(!line("Привет", 0.6).is_foreign());
        assert!(!line("maçã → 3 ✓", 0.99).is_foreign());
    }

    #[test]
    fn an_icon_read_as_a_letter_does_not_make_a_latin_line_foreign() {
        assert!(!line("三 Menu 品", 0.99).is_foreign());
        assert!(line("1.980円", 0.99).is_foreign());
        assert!(line("是", 0.99).is_foreign());
    }

    #[test]
    fn a_letter_alone_that_looks_latin_is_latin() {
        assert!(!line("о", 0.99).is_foreign());
        assert!(line("я", 0.99).is_foreign());
        assert!(line("он", 0.99).is_foreign());
    }
}
