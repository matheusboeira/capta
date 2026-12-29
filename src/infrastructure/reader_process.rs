use std::{
    io::{self, BufRead, BufReader, ErrorKind, Write},
    process::{ChildStdin, ChildStdout, Command, Stdio},
};

use super::reader_parts::ReaderParts;
use crate::domain::{image::Image, screen_text::letter_grid::PlacedText};

pub struct ReaderProcess {
    pictures: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl ReaderProcess {
    pub fn installed() -> Option<ReaderProcess> {
        let parts = ReaderParts::new();
        let mut reader = Command::new(parts.installed_reader()?);
        reader.args(parts.installed_extras());

        ReaderProcess::started(reader)
    }

    fn started(mut reader: Command) -> Option<ReaderProcess> {
        let reader = reader.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;

        Some(ReaderProcess {
            pictures: reader.stdin?,
            answers: BufReader::new(reader.stdout?),
        })
    }

    pub fn rows_in(&mut self, image: &Image) -> io::Result<Vec<Vec<PlacedText>>> {
        self.pictures.write_all(&sent(image))?;
        self.pictures.flush()?;

        rows_told_in(&mut self.answers)
    }
}

fn sent(image: &Image) -> Vec<u8> {
    let sides = [image.width as u32, image.height as u32];

    sides.iter().chain(&image.bgra_pixels).flat_map(|number| number.to_le_bytes()).collect()
}

fn rows_told_in(answers: &mut impl BufRead) -> io::Result<Vec<Vec<PlacedText>>> {
    let count: usize = line_from(answers)?.parse().map_err(|_| ErrorKind::InvalidData)?;
    let mut words = Vec::new();

    for _ in 0..count {
        words.push(word_told_as(&line_from(answers)?).ok_or(ErrorKind::InvalidData)?);
    }

    let rows = words.chunk_by(|one, next| one.0 == next.0);

    Ok(rows.map(|row| row.iter().map(|(_, word)| word.clone()).collect()).collect())
}

fn line_from(answers: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    answers.read_line(&mut line)?;

    Ok(line.trim_end_matches('\n').to_owned())
}

fn word_told_as(line: &str) -> Option<(usize, PlacedText)> {
    let mut parts = line.splitn(6, ' ');
    let row = parts.next()?.parse().ok()?;
    let mut side = || parts.next()?.parse().ok();
    let [left, top, right, bottom] = [side()?, side()?, side()?, side()?];

    Some((row, PlacedText { text: parts.next()?.to_owned(), left, top, right, bottom }))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn a_reader_that_dies() -> ReaderProcess {
        let mut reader = Command::new("cmd.exe");
        reader.args(["/c", "exit"]);

        ReaderProcess::started(reader).unwrap()
    }

    fn told(answer: &str) -> io::Result<Vec<Vec<String>>> {
        let rows = rows_told_in(&mut answer.as_bytes())?;

        Ok(rows.into_iter().map(|row| row.into_iter().map(|word| word.text).collect()).collect())
    }

    #[test]
    fn a_picture_is_sent_with_its_sides_before_its_pixels() {
        let image = Image { width: 1, height: 2, bgra_pixels: vec![0xFF01_0203, 5] };

        assert_eq!(sent(&image), [1, 0, 0, 0, 2, 0, 0, 0, 3, 2, 1, 255, 5, 0, 0, 0]);
    }

    #[test]
    fn the_words_come_back_in_their_rows() {
        let answer = "3\n0 4 2.5 40 14 Olá,\n0 44 2 60 14 Ana!\n2 4 30 9 41 }\n1\n";

        assert_eq!(told(answer).unwrap(), [vec!["Olá,", "Ana!"], vec!["}"]]);
        assert!(told("0\n").unwrap().is_empty());
    }

    #[test]
    fn an_answer_cut_short_is_a_failure_and_not_half_of_the_text() {
        for wrong in ["", "2\n0 4 2 40 14 Olá\n", "1\n0 4 2 forty 14 Olá\n"] {
            assert!(told(wrong).is_err(), "{wrong}");
        }
    }
}
