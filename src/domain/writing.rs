use std::ops::Range;

use super::{
    input::Modifiers,
    letters::{letter_before, word_before},
};

pub const BACKSPACE: u16 = 0x08;

const WORD_BACKSPACE: u16 = 0x7F;
const CARRIAGE_RETURN: u16 = 0x0D;
const FIRST_HALVES: Range<u16> = 0xD800..0xDC00;
const LONGEST_PASTE: usize = 5000;
const TAB: &str = "    ";

pub type Reach = fn(&str, usize) -> usize;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Typing,
    Erasing,
    Pasting,
}

#[derive(Clone, Default)]
struct Page {
    content: String,
    caret: usize,
    anchor: usize,
}

#[derive(Default)]
pub struct Writing {
    page: Page,
    done: Vec<Page>,
    undone: Vec<Page>,
    last_change: Option<Change>,
    first_half: Option<u16>,
}

impl Writing {
    pub fn over(content: &str) -> Writing {
        let end = content.len();

        Writing {
            page: Page { content: content.to_owned(), caret: end, anchor: end },
            ..Writing::default()
        }
    }

    pub fn content(&self) -> &str {
        &self.page.content
    }

    pub fn caret(&self) -> usize {
        self.page.caret
    }

    pub fn marked(&self) -> Range<usize> {
        let Page { caret, anchor, .. } = self.page;

        caret.min(anchor)..caret.max(anchor)
    }

    pub fn marked_words(&self) -> &str {
        &self.page.content[self.marked()]
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn type_unit(&mut self, unit: u16) {
        match unit {
            BACKSPACE => self.erase(letter_before),
            WORD_BACKSPACE => self.erase(word_before),
            CARRIAGE_RETURN => self.put("\n", Change::Typing),
            _ => self.type_letter(unit),
        }
    }

    pub fn paste(&mut self, words: &str) {
        let lines = words.replace("\r\n", "\n").replace('\r', "\n").replace('\t', TAB);
        let kept = lines.chars().filter(|letter| *letter == '\n' || !letter.is_control());

        self.put(&kept.take(LONGEST_PASTE).collect::<String>(), Change::Pasting);
    }

    pub fn erase(&mut self, reach: Reach) {
        if self.marked().is_empty() {
            self.page.anchor = reach(&self.page.content, self.page.caret);
        }

        let marked = self.marked();

        if marked.is_empty() {
            return;
        }

        self.page.anchor = self.page.caret;
        self.keep_step(Change::Erasing, "");
        self.replace(marked, "");
    }

    pub fn go(&mut self, to: usize, modifiers: Modifiers) {
        self.page.caret = to;
        self.last_change = None;

        if !modifiers.is_shift {
            self.page.anchor = to;
        }
    }

    pub fn mark(&mut self, range: Range<usize>) {
        self.last_change = None;
        self.page.anchor = range.start;
        self.page.caret = range.end;
    }

    pub fn undo(&mut self) -> bool {
        let Some(page) = self.done.pop() else {
            return false;
        };

        self.undone.push(std::mem::replace(&mut self.page, page));
        self.last_change = None;

        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(page) = self.undone.pop() else {
            return false;
        };

        self.done.push(std::mem::replace(&mut self.page, page));
        self.last_change = None;

        true
    }

    fn type_letter(&mut self, unit: u16) {
        let first_half = self.first_half.take();

        if FIRST_HALVES.contains(&unit) {
            self.first_half = Some(unit);
            return;
        }

        let typed = char::decode_utf16(first_half.into_iter().chain([unit])).filter_map(Result::ok);

        self.put(&typed.filter(|letter| !letter.is_control()).collect::<String>(), Change::Typing);
    }

    fn put(&mut self, words: &str, change: Change) {
        if words.is_empty() {
            return;
        }

        self.keep_step(change, words);
        self.replace(self.marked(), words);
    }

    fn replace(&mut self, range: Range<usize>, words: &str) {
        let end = range.start + words.len();
        self.page.content.replace_range(range, words);
        self.page.caret = end;
        self.page.anchor = end;
    }

    fn keep_step(&mut self, change: Change, words: &str) {
        let starts_a_word = words.contains(char::is_whitespace);
        let goes_on = change != Change::Pasting && self.last_change == Some(change) && !starts_a_word;

        if !goes_on {
            self.done.push(self.page.clone());
        }

        self.undone.clear();
        self.last_change = Some(change);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::letters::{letter_after, word_after};

    const PLAIN: Modifiers = Modifiers { is_control: false, is_shift: false };
    const SHIFT: Modifiers = Modifiers { is_control: false, is_shift: true };

    fn typed(writing: &mut Writing, text: &str) {
        text.encode_utf16().for_each(|unit| writing.type_unit(unit));
    }

    #[test]
    fn typing_handles_enter_backspace_and_control_keys() {
        let mut writing = Writing::default();
        let units = "ab".encode_utf16().chain([CARRIAGE_RETURN, u16::from(b'c'), BACKSPACE, 0x01, 0xE9]);
        units.for_each(|unit| writing.type_unit(unit));

        assert_eq!(writing.content(), "ab\né");
    }

    #[test]
    fn an_emoji_comes_in_two_halves_and_leaves_in_one_backspace() {
        let mut writing = Writing::default();
        typed(&mut writing, "a👍🏽");
        assert_eq!(writing.content(), "a👍🏽");

        writing.type_unit(BACKSPACE);
        assert_eq!(writing.content(), "a");

        writing.type_unit(0xD83D);
        typed(&mut writing, "b");
        assert_eq!(writing.content(), "ab");
    }

    #[test]
    fn letters_go_where_the_caret_is_and_over_what_is_marked() {
        let mut writing = Writing::over("Confrir até sexta");
        writing.go(4, PLAIN);
        typed(&mut writing, "e");
        assert_eq!((writing.content(), writing.caret()), ("Conferir até sexta", 5));

        writing.mark(14..19);
        assert_eq!(writing.marked_words(), "sexta");

        typed(&mut writing, "terça");
        assert_eq!(writing.content(), "Conferir até terça");

        writing.go(0, SHIFT);
        assert_eq!(writing.marked(), 0..writing.content().len());
    }

    #[test]
    fn erasing_takes_a_letter_a_word_or_what_is_marked() {
        let mut writing = Writing::over("um dois três");
        writing.type_unit(WORD_BACKSPACE);
        assert_eq!(writing.content(), "um dois ");

        writing.go(0, PLAIN);
        writing.erase(letter_after);
        assert_eq!(writing.content(), "m dois ");

        writing.erase(word_after);
        assert_eq!(writing.content(), "dois ");

        writing.mark(1..3);
        writing.type_unit(BACKSPACE);
        assert_eq!((writing.content(), writing.caret()), ("ds ", 1));

        writing.go(0, PLAIN);
        writing.type_unit(BACKSPACE);
        assert_eq!(writing.content(), "ds ");
    }

    #[test]
    fn undo_takes_back_one_word_at_a_time_and_redo_brings_it_again() {
        let mut writing = Writing::default();
        typed(&mut writing, "Conferir este gráfico");
        assert!(writing.undo());
        assert_eq!(writing.content(), "Conferir este");

        assert!(writing.undo() && writing.redo());
        assert_eq!(writing.content(), "Conferir este");

        typed(&mut writing, "s");
        assert!(!writing.redo());
        assert!(writing.undo() && writing.undo() && writing.undo());
        assert_eq!(writing.content(), "");
        assert!(!writing.undo());
    }

    #[test]
    fn a_paste_is_one_step_and_brings_no_control_letters() {
        let mut writing = Writing::over("ab");
        writing.go(1, PLAIN);
        writing.paste("1\r\n2\t3\u{7}");
        assert_eq!(writing.content(), "a1\n2    3b");

        writing.paste("");
        writing.undo();
        assert_eq!((writing.content(), writing.caret()), ("ab", 1));

        writing.paste(&"x".repeat(LONGEST_PASTE + 10));
        assert_eq!(writing.content().len(), LONGEST_PASTE + 2);
    }
}
