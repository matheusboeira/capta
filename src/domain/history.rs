pub struct History<T> {
    done: Vec<T>,
    undone: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        History { done: Vec::new(), undone: Vec::new() }
    }
}

impl<T> History<T> {
    pub fn record(&mut self, item: T) {
        self.done.push(item);
        self.undone.clear();
    }

    pub fn undo(&mut self) -> Option<&T> {
        let item = self.done.pop()?;
        self.undone.push(item);

        self.undone.last()
    }

    pub fn redo(&mut self) -> Option<&T> {
        let item = self.undone.pop()?;
        self.done.push(item);

        self.done.last()
    }

    pub fn items(&self) -> &[T] {
        &self.done
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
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

        assert_eq!(history.undo(), Some(&'b'));
        assert_eq!(history.items(), &['a']);
        assert_eq!(history.redo(), Some(&'b'));
        assert_eq!(history.items(), &['a', 'b']);
        assert!(!history.can_redo());
    }

    #[test]
    fn recording_after_an_undo_forgets_what_was_undone() {
        let mut history = History::default();
        history.record(1);
        history.undo();
        history.record(2);

        assert!(!history.can_redo());
        assert_eq!(history.redo(), None);
        assert_eq!(history.items(), &[2]);
    }
}
