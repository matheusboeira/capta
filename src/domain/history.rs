use std::mem;

pub struct History<T> {
    current: T,
    past: Vec<T>,
    future: Vec<T>,
}

impl<T: Default> Default for History<T> {
    fn default() -> Self {
        History { current: T::default(), past: Vec::new(), future: Vec::new() }
    }
}

impl<T> History<T> {
    pub fn starting_at(current: T) -> History<T> {
        History { current, past: Vec::new(), future: Vec::new() }
    }

    pub fn current(&self) -> &T {
        &self.current
    }

    pub fn record(&mut self, next: T) {
        self.past.push(mem::replace(&mut self.current, next));
        self.future.clear();
    }

    pub fn amend(&mut self, next: T) {
        self.current = next;
        self.future.clear();
    }

    pub fn undo(&mut self) {
        let Some(previous) = self.past.pop() else {
            return;
        };

        self.future.push(mem::replace(&mut self.current, previous));
    }

    pub fn redo(&mut self) {
        let Some(next) = self.future.pop() else {
            return;
        };

        self.past.push(mem::replace(&mut self.current, next));
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_back_and_forth() {
        let mut history = History::default();
        history.record('a');
        history.record('b');
        history.undo();

        assert_eq!(history.current(), &'a');

        history.redo();

        assert_eq!(history.current(), &'b');
        assert!(!history.can_redo());
    }

    #[test]
    fn recording_after_an_undo_forgets_what_was_undone() {
        let mut history = History::default();
        history.record(1);
        history.undo();
        history.record(2);
        history.redo();

        assert!(!history.can_redo());
        assert_eq!(history.current(), &2);
    }

    #[test]
    fn undoing_past_the_start_keeps_the_first_state() {
        let mut history: History<i32> = History::default();
        history.undo();

        assert!(!history.can_undo());
        assert_eq!(history.current(), &0);
    }
}
