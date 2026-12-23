use std::rc::Rc;

use super::{chrome::TypingChrome, ports::TextMeasure};
use crate::domain::{
    geometry::{Point, Rect},
    input::{Cursor, Key, Modifiers},
    layers::{Layer, is_same},
    letters::{letter_after, letter_before, word_after, word_at, word_before},
    shapes::Text,
    writing::Writing,
};

const EXTENDING: Modifiers = Modifiers { is_control: false, is_shift: true };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextPart {
    Words,
    Edge,
    Side,
}

impl TextPart {
    pub fn cursor(self) -> Cursor {
        match self {
            TextPart::Words => Cursor::TextBeam,
            TextPart::Edge => Cursor::Move,
            TextPart::Side => Cursor::ResizeHorizontal,
        }
    }
}

struct Hold {
    part: TextPart,
    from: Point,
    start: Text,
}

pub struct TextEditing {
    measure: Rc<dyn TextMeasure>,
    text: Option<Text>,
    writing: Writing,
    reopened: Option<Layer>,
    hold: Option<Hold>,
    is_caret_hidden: bool,
    beat: u32,
}

impl TextEditing {
    pub fn new(measure: Rc<dyn TextMeasure>) -> TextEditing {
        TextEditing {
            measure,
            text: None,
            writing: Writing::default(),
            reopened: None,
            hold: None,
            is_caret_hidden: false,
            beat: 0,
        }
    }

    pub fn text(&self) -> Option<&Text> {
        self.text.as_ref()
    }

    pub fn writing(&self) -> Option<&Writing> {
        self.text.as_ref().map(|_| &self.writing)
    }

    pub fn is_typing(&self) -> bool {
        self.text.is_some()
    }

    pub fn is_reopened(&self, layer: &Layer) -> bool {
        is_same(Some(layer), self.reopened.as_ref())
    }

    pub fn frame(&self) -> Option<Rect> {
        self.text.as_ref().map(Text::editing_box)
    }

    pub fn beat(&self) -> Option<u32> {
        self.text.as_ref().map(|_| self.beat)
    }

    pub fn look(&self) -> Option<TypingChrome> {
        let text = self.text.as_ref()?;
        let measure = self.measure();
        let frame = text.editing_box();
        let has_caret = !text.has_marks() && !self.is_caret_hidden;

        Some(TypingChrome {
            frame,
            grip: Rect::sized(grip_of(frame), Default::default()),
            caret: has_caret.then(|| text.caret(self.writing.caret(), &measure)),
            ink: text.ink(),
        })
    }

    pub fn start(&mut self, text: Text, room: i32) {
        self.writing = Writing::over(text.content());
        self.text = Some(text);
        self.edit(|text| text.fit(room));
    }

    pub fn reopen(&mut self, layer: Layer, text: Text, room: i32) {
        self.start(text, room);
        self.reopened = Some(layer);
    }

    pub fn finish(&mut self) -> Option<(Text, Option<Layer>)> {
        self.hold = None;
        self.writing = Writing::default();
        self.edit(|_| {});
        let text = self.text.take()?;

        Some((text, self.reopened.take()))
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut Text)) {
        self.show_caret();
        let measure = Rc::clone(&self.measure);
        let measure = |words: &str, height: i32| measure.measure(words, height);

        if let Some(text) = &mut self.text {
            change(text);
            text.lay_out(&measure);
            text.mark(self.writing.marked(), &measure);
        }
    }

    pub fn write(&mut self, change: impl FnOnce(&mut Writing)) {
        change(&mut self.writing);
        let content = self.writing.content().to_owned();
        self.edit(|text| text.write(&content));
    }

    pub fn undo(&mut self) -> bool {
        let is_undone = self.writing.undo();
        self.write(|_| {});

        is_undone
    }

    pub fn press_key(&mut self, key: Key, modifiers: Modifiers) -> bool {
        if let Some(place) = self.place_after(key, modifiers) {
            self.write(|writing| writing.go(place, modifiers));
            return true;
        }

        match (key, modifiers.is_control) {
            (Key::Delete, false) => self.write(|writing| writing.erase(letter_after)),
            (Key::Delete, true) => self.write(|writing| writing.erase(word_after)),
            (Key::A, true) => self.mark_everything(),
            _ => return false,
        }

        true
    }

    pub fn part_at(&self, at: Point, reach: i32) -> Option<TextPart> {
        let text = self.text.as_ref()?;
        let frame = text.editing_box();
        let grip = grip_of(frame);

        if at.is_near_segment(grip, grip, reach) {
            return Some(TextPart::Side);
        }

        if text.words_box().contains(at) {
            return Some(TextPart::Words);
        }

        frame.inflated(reach).contains(at).then_some(TextPart::Edge)
    }

    pub fn held(&self) -> Option<TextPart> {
        self.hold.as_ref().map(|hold| hold.part)
    }

    pub fn hold(&mut self, part: TextPart, at: Point, modifiers: Modifiers) {
        self.hold = self.text.clone().map(|start| Hold { part, from: at, start });

        if part == TextPart::Words {
            self.go_near(at, modifiers);
        }
    }

    pub fn pull(&mut self, at: Point, room: impl FnOnce(Point) -> i32) {
        let Some(Hold { part, from, start }) = &self.hold else {
            return;
        };

        match part {
            TextPart::Words => self.go_near(at, EXTENDING),
            TextPart::Edge => {
                let moved = start.moved(at.translated(from.opposite()));

                self.edit(|text| {
                    *text = moved;
                    text.fit(room(text.at()));
                });
            }
            TextPart::Side => self.edit(|text| text.widen((at.x - text.at().x).min(room(text.at())))),
        }
    }

    pub fn let_go(&mut self) -> bool {
        self.hold.take().is_some()
    }

    pub fn go_near(&mut self, at: Point, modifiers: Modifiers) {
        let place = self.text.as_ref().map(|text| text.place_near(at, &self.measure()));

        if let Some(place) = place {
            self.write(|writing| writing.go(place, modifiers));
        }
    }

    pub fn mark_the_word(&mut self, at: Point) {
        let letter = self.text.as_ref().map(|text| text.letter_at(at, &self.measure()));

        if let Some(letter) = letter {
            self.write(|writing| writing.mark(word_at(writing.content(), letter)));
        }
    }

    pub fn mark_everything(&mut self) {
        self.write(|writing| writing.mark(0..writing.content().len()));
    }

    pub fn blink(&mut self) {
        self.is_caret_hidden = !self.is_caret_hidden;
    }

    fn show_caret(&mut self) {
        self.is_caret_hidden = false;
        self.beat = self.beat.wrapping_add(1);
    }

    fn place_after(&self, key: Key, modifiers: Modifiers) -> Option<usize> {
        let text = self.text.as_ref()?;
        let (content, caret, marked) = (self.writing.content(), self.writing.caret(), self.writing.marked());
        let leaves_the_marked = !marked.is_empty() && modifiers == Modifiers::default();
        let (row_start, row_end) = text.row_ends(caret);

        let place = match (key, modifiers.is_control) {
            (Key::Left, _) if leaves_the_marked => marked.start,
            (Key::Right, _) if leaves_the_marked => marked.end,
            (Key::Left, false) => letter_before(content, caret),
            (Key::Right, false) => letter_after(content, caret),
            (Key::Left, true) => word_before(content, caret),
            (Key::Right, true) => word_after(content, caret),
            (Key::Up, _) => text.place_in_the_row(caret, -1, &self.measure()),
            (Key::Down, _) => text.place_in_the_row(caret, 1, &self.measure()),
            (Key::Home, false) => row_start,
            (Key::End, false) => row_end,
            (Key::Home, true) => 0,
            (Key::End, true) => content.len(),
            _ => return None,
        };

        Some(place)
    }

    fn measure(&self) -> impl Fn(&str, i32) -> crate::domain::geometry::Size {
        |words, height| self.measure.measure(words, height)
    }
}

fn grip_of(frame: Rect) -> Point {
    Point { x: frame.right, y: frame.center().y }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Size,
        shapes::{Font, PALETTE, Shape},
    };

    const PLAIN: Modifiers = Modifiers { is_control: false, is_shift: false };
    const CONTROL: Modifiers = Modifiers { is_control: true, is_shift: false };
    const FONT: Font = Font { color: PALETTE[0], height: 20 };
    const REACH: i32 = 6;

    struct TenPerCharacter;

    impl TextMeasure for TenPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            let lines = text.split('\n');
            let width = lines.clone().map(|line| line.chars().count() as i32 * 10).max().unwrap_or_default();

            Size { width, height: lines.count() as i32 * height }
        }
    }

    fn open(content: &str) -> TextEditing {
        let mut editing = TextEditing::new(Rc::new(TenPerCharacter));
        editing.start(Text::new(Point::default(), FONT), 1000);
        typed(&mut editing, content);

        editing
    }

    fn typed(editing: &mut TextEditing, content: &str) {
        let typed = content.replace('\n', "\r");
        editing.write(|writing| typed.encode_utf16().for_each(|unit| writing.type_unit(unit)));
    }

    fn content(editing: &TextEditing) -> &str {
        editing.text().unwrap().content()
    }

    fn at(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn typing_grows_the_box_and_finishing_hands_back_the_text_and_the_layer_it_reopened() {
        let mut editing = open("abc");
        let grown = editing.frame().unwrap();
        let (typed, original) = editing.finish().unwrap();
        let layer: Layer = Rc::new(typed.clone());
        editing.reopen(Rc::clone(&layer), typed, 1000);

        assert!(grown.width() >= 30);
        assert!(original.is_none());
        assert!(editing.is_reopened(&layer) && editing.is_typing());
        assert!(is_same(editing.finish().unwrap().1.as_ref(), Some(&layer)));
        assert!(!editing.is_typing() && editing.look().is_none() && editing.beat().is_none());
    }

    #[test]
    fn the_keys_walk_through_the_text_and_erase_where_the_caret_is() {
        let mut editing = open("um dois\ntres");

        for (key, modifiers, letter, wanted) in [
            (Key::Home, PLAIN, "1", "um dois\n1tres"),
            (Key::Up, PLAIN, "2", "u2m dois\n1tres"),
            (Key::End, PLAIN, "3", "u2m dois3\n1tres"),
            (Key::Left, CONTROL, "4", "u2m 4dois3\n1tres"),
            (Key::Home, CONTROL, "5", "5u2m 4dois3\n1tres"),
            (Key::End, CONTROL, "6", "5u2m 4dois3\n1tres6"),
        ] {
            assert!(editing.press_key(key, modifiers));
            typed(&mut editing, letter);
            assert_eq!(content(&editing), wanted);
        }

        editing.press_key(Key::A, CONTROL);
        editing.press_key(Key::Left, PLAIN);
        editing.press_key(Key::Delete, PLAIN);
        assert_eq!(content(&editing), "u2m 4dois3\n1tres6");

        editing.press_key(Key::Delete, CONTROL);
        assert_eq!(content(&editing), "4dois3\n1tres6");
        assert!(!editing.press_key(Key::B, PLAIN) && !editing.press_key(Key::S, CONTROL));
    }

    #[test]
    fn a_press_puts_the_caret_and_a_drag_from_it_marks() {
        let mut editing = open("um dois");
        editing.hold(TextPart::Words, at(31, 5), PLAIN);
        editing.pull(at(69, 5), |_| 1000);
        assert_eq!(editing.writing().unwrap().marked_words(), "dois");
        assert_eq!((editing.look().unwrap().caret, editing.text().unwrap().has_marks()), (None, true));

        assert!(editing.let_go() && !editing.let_go());
        editing.mark_the_word(at(5, 5));
        assert_eq!(editing.writing().unwrap().marked_words(), "um");
    }

    #[test]
    fn the_edge_moves_the_text_and_its_side_changes_how_wide_it_is() {
        let mut editing = open("um dois tres");
        let frame = editing.frame().unwrap();

        assert_eq!(editing.part_at(at(50, 10), REACH), Some(TextPart::Words));
        assert_eq!(editing.part_at(at(50, -5), REACH), Some(TextPart::Edge));
        assert_eq!(editing.part_at(at(frame.right + 2, 10), REACH), Some(TextPart::Side));
        assert_eq!(editing.part_at(at(50, -20), REACH), None);

        editing.hold(TextPart::Side, at(frame.right, 10), PLAIN);
        editing.pull(at(75, 10), |_| 1000);
        editing.let_go();
        assert_eq!(editing.text().unwrap().bounds(), Rect { left: 0, top: 0, right: 70, bottom: 40 });

        editing.hold(TextPart::Edge, at(0, -4), PLAIN);
        editing.pull(at(500, 0), |_| 60);
        assert_eq!(editing.text().unwrap().bounds(), Rect { left: 500, top: 4, right: 540, bottom: 64 });

        editing.pull(at(20, 6), |_| 1000);
        assert_eq!(editing.text().unwrap().bounds(), Rect { left: 20, top: 10, right: 90, bottom: 50 });
    }

    #[test]
    fn the_caret_blinks_and_comes_back_at_the_next_letter() {
        let mut editing = open("a");
        let beat = editing.beat();
        editing.blink();
        assert_eq!(editing.look().unwrap().caret, None);
        assert_eq!(editing.beat(), beat);

        typed(&mut editing, "b");
        assert_eq!(editing.look().unwrap().caret, Some(Rect { left: 20, top: 0, right: 20, bottom: 20 }));
        assert_ne!(editing.beat(), beat);
        assert!(editing.undo() && !editing.undo());
        assert_eq!(content(&editing), "");
    }
}
