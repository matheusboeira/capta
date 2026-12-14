use crate::domain::settings::{Hotkey, PRINT_SCREEN, Settings};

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
        hotkeys.iter().enumerate().any(|(index, hotkey)| index != self.index && *hotkey == self.to)
    }
}

#[derive(Default)]
pub struct HotkeyRecording {
    slot: Option<(usize, Hotkey)>,
    refused: Option<HotkeyChange>,
}

impl HotkeyRecording {
    pub fn start(&mut self, index: usize, current: Hotkey) {
        self.slot = Some((index, current));
        self.refused = None;
    }

    pub fn current(&self) -> Option<usize> {
        self.slot.map(|(index, _)| index)
    }

    pub fn refuse(&mut self, change: HotkeyChange) {
        self.refused = Some(change);
    }

    pub fn refused(&self) -> Option<HotkeyChange> {
        self.refused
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
        let Some((index, from)) = self.slot.filter(|_| hotkey.is_usable()) else {
            return Recorded::Ignored;
        };

        self.slot = None;

        Recorded::Chosen(HotkeyChange { index, from, to: hotkey })
    }
}

pub fn has_failed(failures: usize, index: usize) -> bool {
    failures & 1 << index != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::{DEFAULT_HOTKEYS, PRINT_SCREEN_HOTKEYS};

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
        let mut recording = recording_second();
        let change = HotkeyChange { index: 1, from: SHIFT_PRINT_SCREEN, to: CONTROL_K };
        recording.refuse(change);

        assert_eq!(recording.refused(), Some(change));

        recording.start(0, PRINT_SCREEN_HOTKEYS[0]);

        assert_eq!(recording.refused(), None);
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
}
