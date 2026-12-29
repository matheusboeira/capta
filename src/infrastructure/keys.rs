use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyNameTextW, GetKeyState, HOT_KEY_MODIFIERS, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    MapVirtualKeyW, VIRTUAL_KEY, VK_CANCEL, VK_CONTROL, VK_DELETE, VK_DIVIDE, VK_DOWN, VK_END, VK_HOME, VK_INSERT,
    VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_NEXT, VK_NUMLOCK, VK_PRIOR, VK_RCONTROL, VK_RIGHT,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_UP,
};

use crate::domain::settings::{Hotkey, PRINT_SCREEN};

const PRINT_SCREEN_NAME: &str = "PrtSc";
const NAME_LENGTH: usize = 64;
const SCAN_CODE_SHIFT: u32 = 16;
const EXTENDED_BIT: u32 = 1 << 24;

const EXTENDED_KEYS: [VIRTUAL_KEY; 13] = [
    VK_INSERT, VK_DELETE, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_NUMLOCK, VK_DIVIDE,
    VK_CANCEL,
];

const MODIFIER_KEYS: [VIRTUAL_KEY; 11] = [
    VK_SHIFT,
    VK_CONTROL,
    VK_MENU,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

pub fn label(hotkey: Hotkey) -> String {
    hotkey.label(&key_name(hotkey.key))
}

pub fn compact_label(hotkey: Hotkey) -> String {
    hotkey.compact_label(&key_name(hotkey.key))
}

pub fn keycaps(hotkey: Hotkey) -> Vec<String> {
    hotkey.keycaps(&key_name(hotkey.key))
}

pub fn held_with(key: u16) -> Hotkey {
    Hotkey {
        key,
        is_control: is_held(VK_CONTROL),
        is_alt: is_held(VK_MENU),
        is_shift: is_held(VK_SHIFT),
    }
}

pub fn is_modifier(key: u16) -> bool {
    MODIFIER_KEYS.contains(&VIRTUAL_KEY(key))
}

pub fn modifiers_of(hotkey: Hotkey) -> HOT_KEY_MODIFIERS {
    let flags = [(hotkey.is_control, MOD_CONTROL), (hotkey.is_alt, MOD_ALT), (hotkey.is_shift, MOD_SHIFT)];

    flags.into_iter().filter(|(is_held, _)| *is_held).fold(MOD_NOREPEAT, |modifiers, (_, flag)| modifiers | flag)
}

fn key_name(key: u16) -> String {
    if key == PRINT_SCREEN {
        return PRINT_SCREEN_NAME.into();
    }

    let scan_code = unsafe { MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) } << SCAN_CODE_SHIFT;
    let extended = [0, EXTENDED_BIT][usize::from(EXTENDED_KEYS.contains(&VIRTUAL_KEY(key)))];
    let mut name = [0u16; NAME_LENGTH];
    let length = unsafe { GetKeyNameTextW((scan_code | extended) as i32, &mut name) } as usize;

    match length {
        0 => format!("#{key}"),
        _ => String::from_utf16_lossy(&name[..length]),
    }
}

fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0.into()) < 0 }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_SCROLL;

    use super::*;
    use crate::domain::settings::{DEFAULT_HOTKEYS, PRINT_SCREEN_HOTKEYS};

    #[test]
    fn the_default_hotkeys_read_as_letters_and_the_older_ones_as_print_screen() {
        assert_eq!(
            DEFAULT_HOTKEYS.map(label),
            ["Ctrl + Shift + S", "Ctrl + Shift + A", "Ctrl + Shift + W", "Ctrl + Shift + G", "Ctrl + Alt + G"]
        );
        assert_eq!(
            PRINT_SCREEN_HOTKEYS[..3].iter().map(|hotkey| label(*hotkey)).collect::<Vec<_>>(),
            ["PrtSc", "Shift + PrtSc", "Alt + PrtSc"]
        );
        assert_eq!(PRINT_SCREEN_HOTKEYS[3..], DEFAULT_HOTKEYS[3..]);
    }

    #[test]
    fn control_break_is_not_named_after_scroll_lock() {
        assert_ne!(key_name(VK_CANCEL.0), key_name(VK_SCROLL.0));
    }

    #[test]
    fn modifiers_become_hotkey_flags_without_repeat() {
        let hotkey = Hotkey { key: 0x41, is_control: true, is_alt: true, is_shift: false };

        assert_eq!(modifiers_of(hotkey), MOD_NOREPEAT | MOD_CONTROL | MOD_ALT);
        assert!(is_modifier(VK_LSHIFT.0) && !is_modifier(0x41));
    }
}
