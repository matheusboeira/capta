#![windows_subsystem = "windows"]

mod area;
mod extras;
mod finder;
mod ink;
mod letters;
mod look_alikes;
mod operations;
mod parts;
mod picture;
mod read_line;
mod recognizer;
mod right_to_left;
mod script;
mod words;

use std::{
    env,
    error::Error,
    io::{self, Read, Write},
    path::PathBuf,
};

use extras::Extras;
use finder::Finder;
use parts::parts_of;
use picture::Picture;
use recognizer::Recognizer;
use words::{Word, words_in_rows};

type Failure = Box<dyn Error + Send + Sync>;

fn main() -> Result<(), Failure> {
    let extras = Extras::at(env::args_os().skip(1).map(PathBuf::from));

    answer_each_picture(extras, io::stdin().lock(), io::stdout().lock())
}

fn answer_each_picture(extras: Extras, mut pictures: impl Read, mut answers: impl Write) -> Result<(), Failure> {
    let finder = Finder::new()?;
    let recognizer = Recognizer::new(extras)?;

    while let Some(picture) = Picture::received_from(&mut pictures)? {
        let found = finder.lines_in(&picture)?;
        let parts: Vec<_> = found.into_iter().flat_map(|line| parts_of(&picture, line)).collect();
        let lines = recognizer.read_all(&picture, &parts)?;
        answers.write_all(told(&words_in_rows(&picture, &lines)).as_bytes())?;
        answers.flush()?;
    }

    Ok(())
}

fn told(words: &[Word]) -> String {
    let each = words.iter().map(|Word { row, area, text }| {
        format!("{row} {} {} {} {} {text}\n", area.left, area.top, area.right, area.bottom)
    });

    std::iter::once(format!("{}\n", words.len())).chain(each).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::Area;

    fn no_extras() -> Extras {
        Extras::at(std::iter::empty())
    }

    #[test]
    fn an_answer_says_how_many_words_there_are_and_where_each_one_is() {
        let area = Area { left: 4.0, top: 2.5, right: 40.0, bottom: 14.0 };
        let word = Word { row: 3, area, text: "Olá,".into() };

        assert_eq!(told(&[word]), "1\n3 4 2.5 40 14 Olá,\n");
        assert_eq!(told(&[]), "0\n");
    }

    #[test]
    fn a_picture_with_no_text_is_answered_with_no_words() {
        let blank = [40_u32.to_le_bytes().as_slice(), &20_u32.to_le_bytes(), &[255; 40 * 20 * 4]].concat();
        let mut answers = Vec::new();
        answer_each_picture(no_extras(), [blank.clone(), blank].concat().as_slice(), &mut answers).unwrap();

        assert_eq!(String::from_utf8(answers).unwrap(), "0\n0\n");
    }
}
