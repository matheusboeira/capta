use std::{
    fs,
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::{letters::Letter, look_alikes::untangled, read_line::ReadLine, script::Script};

const SURE: f32 = 0.98;

pub struct Extras {
    extras: Vec<Extra>,
    latest: AtomicUsize,
}

struct Extra {
    path: PathBuf,
    script: OnceLock<Option<Script>>,
}

impl Extras {
    pub fn at(paths: impl Iterator<Item = PathBuf>) -> Extras {
        Extras {
            extras: paths.map(|path| Extra { path, script: OnceLock::new() }).collect(),
            latest: AtomicUsize::new(0),
        }
    }

    pub fn read_again(&self, line: ReadLine, read: impl Fn(&Script) -> Option<Vec<Letter>>) -> ReadLine {
        let latest = self.latest.load(Ordering::Relaxed);
        let mut surest = line;

        for index in (latest..self.extras.len()).chain(0..latest) {
            let Some(letters) = self.extras[index].script().and_then(&read) else {
                continue;
            };

            let again = ReadLine { letters: untangled(letters), ..surest };

            if !again.is_foreign() || again.weight() <= surest.weight() {
                continue;
            }

            surest = again;

            if surest.certainty() >= SURE {
                self.latest.store(index, Ordering::Relaxed);
                break;
            }
        }

        surest
    }
}

impl Extra {
    fn script(&self) -> Option<&Script> {
        self.script.get_or_init(|| Script::packed_in(&fs::read(&self.path).ok()?).ok()).as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_line::tests::line;

    fn two_extras() -> Extras {
        let opened = || Extra {
            path: PathBuf::new(),
            script: OnceLock::from(Script::latin().ok()),
        };

        Extras {
            extras: vec![opened(), opened()],
            latest: AtomicUsize::new(0),
        }
    }

    fn read(extras: &Extras, readings: [(&str, f32); 2]) -> (String, usize) {
        let next = AtomicUsize::new(0);
        let answer = |_: &Script| {
            let (text, certainty) = readings[next.fetch_add(1, Ordering::Relaxed)];
            Some(line(text, certainty).letters)
        };
        let read = extras.read_again(line("Hpnet", 0.7), answer);

        (read.letters.iter().map(|letter| letter.sign).collect(), next.into_inner())
    }

    #[test]
    fn the_surest_extra_wins_and_one_that_only_reads_latin_never_does() {
        let extras = two_extras();

        assert_eq!(read(&extras, [("Πривет", 0.86), ("Привет", 0.95)]).0, "Привет");
        assert_eq!(read(&extras, [("Привет", 0.95), ("Πривет", 0.86)]).0, "Привет");
        assert_eq!(read(&extras, [("Hpnвet", 0.5), ("Hpnbet", 0.99)]).0, "Hpnet");
    }

    #[test]
    fn a_sure_extra_ends_the_search_and_is_the_first_one_tried_next() {
        let extras = two_extras();

        assert_eq!(read(&extras, [("Hpnet", 0.9), ("Привет", 0.99)]), ("Привет".into(), 2));
        assert_eq!(extras.latest.load(Ordering::Relaxed), 1);
        assert_eq!(read(&extras, [("Привет", 0.99), ("", 0.0)]), ("Привет".into(), 1));
    }

    #[test]
    fn an_extra_that_cannot_be_opened_is_left_out() {
        let broken = ["Cargo.toml", "missing.pack"].map(PathBuf::from);

        assert_eq!(read(&Extras::at(broken.into_iter()), [("Привет", 0.99); 2]), ("Hpnet".into(), 0));
    }
}
