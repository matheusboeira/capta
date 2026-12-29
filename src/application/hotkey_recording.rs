use std::array;

use crate::domain::{
    settings::{DELETE, HOTKEY_COUNT, Hotkey, Hotkeys, NO_HOTKEY, PRINT_SCREEN, PRINT_SCREEN_HOTKEYS, Settings},
    texts::{OTHER_PLACEHOLDER, PLACEHOLDER, Texts},
};

const PLAIN_PRINT_SCREEN: Hotkey = PRINT_SCREEN_HOTKEYS[0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keystroke {
    Escape,
    Modifier,
    Press(Hotkey),
    Release(Hotkey),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorded {
    Ignored,
    Cancelled,
    Chosen(HotkeyChange),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyChange {
    pub index: usize,
    pub from: Hotkey,
    pub to: Hotkey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taker {
    SnippingTool,
    Capta(usize),
    AnotherProgram,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub hotkey: Hotkey,
    pub by: Taker,
}

impl Taken {
    fn from(hotkey: Hotkey, index: usize, hotkeys: &Hotkeys) -> Taken {
        let other_row = hotkeys.iter().enumerate().position(|(row, used)| row != index && *used == hotkey);

        let by = match other_row {
            Some(row) => Taker::Capta(row),
            None if hotkey == PLAIN_PRINT_SCREEN => Taker::SnippingTool,
            None => Taker::AnotherProgram,
        };

        Taken { hotkey, by }
    }

    pub fn is_by_windows(self) -> bool {
        self.by == Taker::SnippingTool
    }

    pub fn warning(self, label: &str, texts: &Texts) -> String {
        match self.by {
            Taker::SnippingTool => texts.taken_by_windows.into(),
            Taker::Capta(row) => {
                texts.taken_by_capta.replace(PLACEHOLDER, label).replace(OTHER_PLACEHOLDER, texts.hotkeys[row])
            }
            Taker::AnotherProgram => texts.taken_by_a_program.replace(PLACEHOLDER, label),
        }
    }
}

impl HotkeyChange {
    pub fn apply(self, settings: &mut Settings) {
        settings.hotkeys[self.index] = self.to;
    }

    pub fn reverted(self) -> HotkeyChange {
        HotkeyChange { from: self.to, to: self.from, ..self }
    }

    pub fn is_refused(self, failures: usize) -> bool {
        has_failed(failures, self.index)
    }

    pub fn is_taken(self, hotkeys: &[Hotkey]) -> bool {
        let is_used = |(index, hotkey): (usize, &Hotkey)| index != self.index && *hotkey == self.to;

        self.to != NO_HOTKEY && hotkeys.iter().enumerate().any(is_used)
    }
}

#[derive(Default)]
pub struct HotkeyRecording {
    slot: Option<(usize, Hotkey)>,
    refused: Option<HotkeyChange>,
    had_a_lone_letter: bool,
}

impl HotkeyRecording {
    pub fn start(&mut self, index: usize, current: Hotkey) {
        self.slot = Some((index, current));
        self.refused = None;
        self.had_a_lone_letter = false;
    }

    pub fn wants_a_modifier(&self) -> bool {
        self.had_a_lone_letter && self.slot.is_some()
    }

    pub fn current(&self) -> Option<usize> {
        self.slot.map(|(index, _)| index)
    }

    pub fn refuse(&mut self, change: HotkeyChange) {
        self.refused = Some(change);
    }

    pub fn forget_the_refused(&mut self) {
        self.refused = None;
    }

    pub fn refused_print_screen(&self) -> Option<HotkeyChange> {
        self.refused.filter(|change| change.to == PLAIN_PRINT_SCREEN && self.slot.is_none())
    }

    pub fn taken(&self, failures: usize, hotkeys: &Hotkeys) -> [Option<Taken>; HOTKEY_COUNT] {
        array::from_fn(|index| {
            let refused = self.refused.filter(|change| change.index == index).map(|change| change.to);
            let failed = has_failed(failures, index).then_some(hotkeys[index]);

            let taken = refused.or(failed).filter(|_| self.current() != Some(index));

            taken.map(|hotkey| Taken::from(hotkey, index, hotkeys))
        })
    }

    pub fn stop(&mut self) -> bool {
        self.slot.take().is_some()
    }

    pub fn take(&mut self, keystroke: Keystroke) -> Recorded {
        match keystroke {
            Keystroke::Escape => self.cancel(),
            Keystroke::Modifier => Recorded::Ignored,
            Keystroke::Press(hotkey) => self.choose(hotkey),
            Keystroke::Release(hotkey) if hotkey.key == PRINT_SCREEN => self.choose(hotkey),
            Keystroke::Release(_) => Recorded::Ignored,
        }
    }

    fn cancel(&mut self) -> Recorded {
        [Recorded::Ignored, Recorded::Cancelled][usize::from(self.stop())]
    }

    fn choose(&mut self, hotkey: Hotkey) -> Recorded {
        let is_erasing = hotkey.key == DELETE && hotkey.is_held_with_nothing();
        let to = [hotkey, NO_HOTKEY][usize::from(is_erasing)];

        let Some((index, from)) = self.slot.filter(|_| is_erasing || hotkey.is_usable()) else {
            self.had_a_lone_letter = self.slot.is_some();
            return Recorded::Ignored;
        };

        self.slot = None;

        Recorded::Chosen(HotkeyChange { index, from, to })
    }
}

pub fn has_failed(failures: usize, index: usize) -> bool {
    failures & 1 << index != 0
}

pub fn taken_warning(
    failures: usize,
    hotkeys: &Hotkeys,
    label: impl Fn(Hotkey) -> String,
    texts: &Texts,
) -> Option<String> {
    let named = texts.hotkeys.into_iter().zip(*hotkeys).enumerate();
    let taken: Vec<_> = named.filter(|(index, _)| has_failed(failures, *index)).map(|(_, named)| named).collect();
    let has_print_screen = taken.iter().any(|(_, hotkey)| *hotkey == PLAIN_PRINT_SCREEN);
    let advice = [texts.change_taken_hotkeys, texts.free_print_screen][usize::from(has_print_screen)];
    let lines = taken.iter().map(|(action, hotkey)| format!("{action}: {}", label(*hotkey)));

    (!taken.is_empty()).then(|| lines.chain([advice.into()]).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        settings::{DEFAULT_HOTKEYS, Language},
        texts::texts,
    };

    const LONGEST_NOTIFICATION: usize = 255;
    const LETTER_K: u16 = 0x4B;
    const SHIFT_KEY: u16 = 0x10;

    const CONTROL_K: Hotkey = Hotkey {
        key: LETTER_K,
        is_control: true,
        is_alt: false,
        is_shift: false,
    };
    const PLAIN_K: Hotkey = Hotkey {
        key: LETTER_K,
        is_control: false,
        is_alt: false,
        is_shift: false,
    };
    const SHIFT_RELEASED: Hotkey = Hotkey {
        key: SHIFT_KEY,
        is_control: true,
        is_alt: false,
        is_shift: true,
    };
    const SHIFT_PRINT_SCREEN: Hotkey = PRINT_SCREEN_HOTKEYS[1];

    fn recording_second() -> HotkeyRecording {
        let mut recording = HotkeyRecording::default();
        recording.start(1, SHIFT_PRINT_SCREEN);

        recording
    }

    #[test]
    fn a_hotkey_another_row_already_uses_is_taken_and_its_own_is_not() {
        let to_whole_screen = HotkeyChange {
            index: 0,
            from: PRINT_SCREEN_HOTKEYS[0],
            to: SHIFT_PRINT_SCREEN,
        };

        let unchanged = HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to: SHIFT_PRINT_SCREEN };
        let free = HotkeyChange { index: 2, from: PRINT_SCREEN_HOTKEYS[2], to: CONTROL_K };

        assert!(to_whole_screen.is_taken(&PRINT_SCREEN_HOTKEYS));
        assert!(!unchanged.is_taken(&PRINT_SCREEN_HOTKEYS));
        assert!(!free.is_taken(&PRINT_SCREEN_HOTKEYS));
    }

    #[test]
    fn a_refused_change_is_kept_until_the_next_recording_starts() {
        let mut recording = HotkeyRecording::default();
        recording.refuse(HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to: CONTROL_K });

        let taken = Taken { hotkey: CONTROL_K, by: Taker::AnotherProgram };

        assert_eq!(recording.taken(0, &PRINT_SCREEN_HOTKEYS), [None, Some(taken), None, None, None]);

        recording.start(0, PRINT_SCREEN_HOTKEYS[0]);

        assert_eq!(recording.taken(0, &PRINT_SCREEN_HOTKEYS), [None; HOTKEY_COUNT]);
    }

    #[test]
    fn a_hotkey_windows_did_not_give_is_taken_until_its_row_records_another() {
        let [area, screen, window, record, pause] = DEFAULT_HOTKEYS;
        let mut recording = HotkeyRecording::default();
        let by_a_program = |hotkey| Some(Taken { hotkey, by: Taker::AnotherProgram });
        let taken = [by_a_program(area), None, by_a_program(window), by_a_program(record), by_a_program(pause)];

        assert_eq!(recording.taken(0b11101, &DEFAULT_HOTKEYS), taken);

        recording.refuse(HotkeyChange { index: 2, from: window, to: screen });

        let by_the_second_row = Some(Taken { hotkey: screen, by: Taker::Capta(1) });

        assert_eq!(recording.taken(0b0100, &DEFAULT_HOTKEYS), [None, None, by_the_second_row, None, None]);

        recording.start(2, window);

        assert_eq!(recording.taken(0b1100, &DEFAULT_HOTKEYS), [None, None, None, by_a_program(record), None]);
    }

    #[test]
    fn each_taker_has_its_own_words() {
        let texts = texts(Language::Portuguese);
        let words = |by| Taken { hotkey: CONTROL_K, by }.warning("Ctrl+K", texts);

        assert_eq!(words(Taker::SnippingTool), "PrtSc é da Ferramenta de Captura");
        assert_eq!(words(Taker::Capta(1)), "Ctrl+K já é de Capturar a tela inteira");
        assert_eq!(words(Taker::AnotherProgram), "Ctrl+K está em uso por outro programa");
    }

    #[test]
    fn only_a_print_screen_that_no_row_of_capta_uses_belongs_to_the_snipping_tool() {
        let print_screen = PRINT_SCREEN_HOTKEYS[0];
        let mut recording = HotkeyRecording::default();
        let change = HotkeyChange { index: 1, from: DEFAULT_HOTKEYS[1], to: print_screen };
        recording.refuse(change);

        assert!(recording.taken(0, &DEFAULT_HOTKEYS)[1].unwrap().is_by_windows());
        assert_eq!(recording.taken(0, &PRINT_SCREEN_HOTKEYS)[1].unwrap().by, Taker::Capta(0));
        assert_eq!(recording.refused_print_screen(), Some(change));

        recording.forget_the_refused();

        assert_eq!(recording.refused_print_screen(), None);
    }

    #[test]
    fn delete_alone_leaves_the_row_without_a_hotkey_and_with_ctrl_it_is_one() {
        let delete = Hotkey { key: DELETE, ..NO_HOTKEY };
        let with_control = Hotkey { is_control: true, ..delete };
        let chosen = |hotkey| recording_second().take(Keystroke::Press(hotkey));
        let change = |to| Recorded::Chosen(HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to });

        assert_eq!(chosen(delete), change(NO_HOTKEY));
        assert_eq!(chosen(with_control), change(with_control));
    }

    #[test]
    fn two_rows_can_be_without_a_hotkey() {
        let hotkeys = [NO_HOTKEY, SHIFT_PRINT_SCREEN, CONTROL_K, NO_HOTKEY];
        let change = HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to: NO_HOTKEY };

        assert!(!change.is_taken(&hotkeys));
    }

    #[test]
    fn a_letter_pressed_alone_asks_for_ctrl_or_alt_until_the_recording_ends() {
        let mut recording = recording_second();
        let at_first = recording.wants_a_modifier();
        recording.take(Keystroke::Press(PLAIN_K));
        let after_a_letter = recording.wants_a_modifier();
        recording.take(Keystroke::Press(CONTROL_K));

        assert_eq!([at_first, after_a_letter, recording.wants_a_modifier()], [false, true, false]);
    }

    #[test]
    fn a_usable_key_ends_the_recording_with_the_change_to_make() {
        let mut recording = recording_second();

        assert_eq!(
            recording.take(Keystroke::Press(CONTROL_K)),
            Recorded::Chosen(HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to: CONTROL_K })
        );
        assert_eq!(recording.current(), None);
    }

    #[test]
    fn modifiers_and_keys_without_ctrl_or_alt_keep_waiting() {
        let mut recording = recording_second();

        assert_eq!(recording.take(Keystroke::Modifier), Recorded::Ignored);
        assert_eq!(recording.take(Keystroke::Press(PLAIN_K)), Recorded::Ignored);
        assert_eq!(recording.take(Keystroke::Release(SHIFT_RELEASED)), Recorded::Ignored);
        assert_eq!(recording.current(), Some(1));
    }

    #[test]
    fn print_screen_counts_when_it_is_let_go_because_windows_sends_no_press_for_it() {
        let mut recording = recording_second();
        let print_screen = PRINT_SCREEN_HOTKEYS[0];

        assert_eq!(
            recording.take(Keystroke::Release(print_screen)),
            Recorded::Chosen(HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to: print_screen })
        );
    }

    #[test]
    fn escape_cancels_once_and_then_is_ignored() {
        let mut recording = recording_second();

        assert_eq!(recording.take(Keystroke::Escape), Recorded::Cancelled);
        assert_eq!(recording.take(Keystroke::Escape), Recorded::Ignored);
        assert_eq!(recording.take(Keystroke::Press(CONTROL_K)), Recorded::Ignored);
    }

    #[test]
    fn a_refused_change_is_undone_by_its_reverse() {
        let change = HotkeyChange { index: 1, from: DEFAULT_HOTKEYS[1], to: CONTROL_K };
        let mut settings = Settings::default();
        change.apply(&mut settings);

        assert_eq!(settings.hotkeys[1], CONTROL_K);
        assert!(change.is_refused(0b010));
        assert!(!change.is_refused(0b101));

        change.reverted().apply(&mut settings);

        assert_eq!(settings.hotkeys, DEFAULT_HOTKEYS);
    }

    #[test]
    fn every_taken_hotkey_is_named_in_the_warning() {
        let texts = texts(Language::Portuguese);
        let warning_of =
            |failures| taken_warning(failures, &DEFAULT_HOTKEYS, |hotkey| hotkey.compact_label("K"), texts);

        assert_eq!(warning_of(0b0000), None);
        assert_eq!(
            warning_of(0b1100).unwrap(),
            "Capturar a janela ativa: Ctrl+Shift+K\nGravar a tela ou parar: Ctrl+Shift+K\nClique para trocar."
        );
    }

    #[test]
    fn a_taken_print_screen_says_where_windows_frees_it() {
        let texts = texts(Language::Portuguese);
        let label = |hotkey: Hotkey| hotkey.compact_label("PrtSc");
        let warning_of = |failures| taken_warning(failures, &PRINT_SCREEN_HOTKEYS, label, texts).unwrap();

        assert!(warning_of(0b0101).starts_with("Capturar uma área: PrtSc\nCapturar a janela ativa: Alt+PrtSc\n"));
        assert!(warning_of(0b0101).ends_with(texts.free_print_screen));
        assert!(warning_of(0b0110).ends_with(texts.change_taken_hotkeys));
    }

    #[test]
    fn the_longest_warning_fits_in_a_notification() {
        for language in [Language::Portuguese, Language::English] {
            let label = |hotkey: Hotkey| hotkey.compact_label("PrtSc");
            let warning = taken_warning(0b1111, &PRINT_SCREEN_HOTKEYS, label, texts(language)).unwrap();

            assert!(warning.encode_utf16().count() <= LONGEST_NOTIFICATION, "{warning}");
        }
    }
}
