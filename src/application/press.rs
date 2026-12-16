use std::cell::Cell;

pub struct Press<T>(Cell<Option<T>>);

impl<T> Default for Press<T> {
    fn default() -> Press<T> {
        Press(Cell::new(None))
    }
}

impl<T: Copy + PartialEq> Press<T> {
    pub fn start(&self, on: Option<T>) {
        self.0.set(on);
    }

    pub fn cancel(&self) {
        self.0.set(None);
    }

    pub fn finish(&self, on: Option<T>) -> Option<T> {
        let started = self.0.take();

        on.filter(|on| started == Some(*on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_counts_once_and_only_when_it_ends_where_it_started() {
        let press = Press::default();
        press.start(Some('a'));

        assert_eq!(press.finish(Some('a')), Some('a'));
        assert_eq!(press.finish(Some('a')), None);

        press.start(Some('a'));

        assert_eq!(press.finish(Some('b')), None);
        assert_eq!(press.finish(Some('a')), None);
    }

    #[test]
    fn a_press_that_left_the_window_is_forgotten() {
        let press = Press::default();
        press.start(Some('a'));
        press.cancel();

        assert_eq!(press.finish(Some('a')), None);
    }
}
