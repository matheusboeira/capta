use std::{iter, rc::Rc};

use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_DELETE,
                NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{HICON, IDI_APPLICATION, LoadIconW, WM_APP},
        },
    },
    core::Result,
};

use super::{
    icons::{self, Icon},
    popup_menu::{CaptionPlace, Entry, Menu, NO_COMMAND, PictureWords},
};
use crate::{
    application::{
        ports::{DeliveryFailure, Receipt},
        update::UpdateFailure,
    },
    domain::{
        geometry::Scale,
        image::Image,
        recent::{CAPTURES_IN_THE_MENU, RECORDINGS_IN_THE_MENU},
        release::{BUILD_NAME, UpdateStatus},
        texts::{PLACEHOLDER, Texts},
    },
};

pub const TRAY_MESSAGE: u32 = WM_APP + 1;
pub const BALLOON_CLICK: u32 = NIN_BALLOONUSERCLICK;
pub const CAPTURE_COMMAND: i32 = 1;
pub const SCREEN_COMMAND: i32 = 2;
pub const WINDOW_COMMAND: i32 = 3;
pub const SETTINGS_COMMAND: i32 = 4;
pub const EXIT_COMMAND: i32 = 5;
pub const UPDATE_COMMAND: i32 = 6;
pub const CAPTURES_COMMAND: i32 = 7;
pub const PASTE_COMMAND: i32 = 8;
pub const OPEN_COMMAND: i32 = 9;
pub const EDIT_VIDEO_COMMAND: i32 = 10;
pub const RECORD_COMMAND: i32 = 11;
pub const VIDEOS_COMMAND: i32 = 12;

const FIRST_DELAYED_COMMAND: i32 = 13;
const CAPTURES: [(i32, Icon); 3] =
    [(CAPTURE_COMMAND, icons::VIEWFINDER), (SCREEN_COMMAND, icons::MONITOR), (WINDOW_COMMAND, icons::WINDOW)];
const DELAYS: [usize; 2] = [3, 5];
const FIRST_RECENT_COMMAND: i32 = FIRST_DELAYED_COMMAND + DELAYS.len() as i32;
const FIRST_RECORDING_COMMAND: i32 = FIRST_RECENT_COMMAND + CAPTURES_IN_THE_MENU as i32;
const ICON_ID: u32 = 1;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const RECORD_ICONS: [Icon; 2] = [icons::RECORD, icons::STOP];

pub struct TrayMenu<'a> {
    pub shortcuts: &'a [String],
    pub recent: &'a [PictureWords],
    pub recordings: &'a [PictureWords],
    pub update: UpdateStatus,
    pub has_image_to_paste: bool,
    pub is_recording: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recent {
    Capture(usize),
    Recording(usize),
}

impl Recent {
    fn command(self) -> i32 {
        match self {
            Recent::Capture(index) => FIRST_RECENT_COMMAND + index as i32,
            Recent::Recording(index) => FIRST_RECORDING_COMMAND + index as i32,
        }
    }
}

struct Balloon<'a> {
    title: &'a str,
    text: String,
    flags: NOTIFY_ICON_INFOTIP_FLAGS,
}

pub fn add(window: HWND, icon: Option<HICON>, tooltip: &str) -> Result<()> {
    let data = NOTIFYICONDATAW {
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY_MESSAGE,
        hIcon: icon.map_or_else(stock_icon, Ok)?,
        szTip: filled(tooltip),
        ..icon_data(window)
    };

    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.ok();

    added.or_else(|_| unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.ok())
}

pub fn retitle(window: HWND, tooltip: &str) {
    let data = NOTIFYICONDATAW { uFlags: NIF_TIP, szTip: filled(tooltip), ..icon_data(window) };
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

pub fn change_icon(window: HWND, icon: HICON) {
    let data = NOTIFYICONDATAW { uFlags: NIF_ICON, hIcon: icon, ..icon_data(window) };
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

fn stock_icon() -> Result<HICON> {
    unsafe { LoadIconW(None, IDI_APPLICATION) }
}

pub fn remove(window: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) };
}

pub fn announce(window: HWND, delivery: &std::result::Result<Receipt, DeliveryFailure>, texts: &'static Texts) -> bool {
    let balloon = match delivery {
        Ok(
            Receipt::Copied
            | Receipt::Pinned
            | Receipt::Scrolling
            | Receipt::Recording
            | Receipt::Dropped
            | Receipt::Opened,
        )
        | Err(DeliveryFailure::Cancelled) => return false,
        Ok(Receipt::Saved(path)) => Balloon {
            title: texts.saved,
            text: path.display().to_string(),
            flags: NIIF_INFO,
        },
        Ok(Receipt::Recorded(path)) => Balloon {
            title: texts.recorded,
            text: path.display().to_string(),
            flags: NIIF_INFO,
        },
        Ok(Receipt::Recovered(path)) => Balloon {
            title: texts.recovered,
            text: path.display().to_string(),
            flags: NIIF_INFO,
        },
        Err(DeliveryFailure::NoMicrophone) => Balloon {
            title: texts.record_without_microphone,
            text: texts.record_without_microphone_hint.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotRecorded) => Balloon {
            title: texts.record_failed,
            text: texts.try_again.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::ClipboardBusy) => Balloon {
            title: texts.copy_failed,
            text: texts.clipboard_busy.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotSaved) => Balloon {
            title: texts.save_failed,
            text: texts.check_folder.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotSavedWhereAsked) => Balloon {
            title: texts.save_failed,
            text: texts.try_again.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotPinned) => Balloon {
            title: texts.pin_failed,
            text: texts.try_again.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotStarted) => Balloon {
            title: texts.scroll_failed,
            text: texts.try_again.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NotRead) => Balloon {
            title: texts.read_failed,
            text: texts.needs_text_language.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::TooWideToRead(widest)) => Balloon {
            title: texts.read_failed,
            text: texts.narrower_area.replace(PLACEHOLDER, &widest.to_string()),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::LinkNotOpened) => Balloon {
            title: texts.codes.not_opened,
            text: texts.try_again.into(),
            flags: NIIF_ERROR,
        },
        Err(DeliveryFailure::NoText) => Balloon {
            title: texts.no_text,
            text: texts.select_text.into(),
            flags: NIIF_INFO,
        },
    };

    show(window, balloon);

    true
}

pub fn announce_failure(window: HWND, title: &'static str, texts: &'static Texts) {
    show(window, Balloon { title, text: texts.try_again.into(), flags: NIIF_ERROR });
}

pub fn announce_taken_hotkeys(window: HWND, warning: &str, texts: &'static Texts) -> bool {
    show(
        window,
        Balloon {
            title: texts.hotkeys_taken,
            text: warning.into(),
            flags: NIIF_WARNING,
        },
    )
}

pub fn announce_up_to_date(window: HWND, texts: &'static Texts) {
    let text = texts.up_to_date.replace(PLACEHOLDER, VERSION);
    show(window, Balloon { title: texts.up_to_date_title, text, flags: NIIF_INFO });
}

pub fn announce_updated(window: HWND, texts: &'static Texts) {
    let text = texts.updated.replace(PLACEHOLDER, VERSION);
    show(window, Balloon { title: texts.updated_title, text, flags: NIIF_INFO });
}

pub fn announce_check_failure(window: HWND, texts: &'static Texts) {
    let text = texts.update_not_downloaded.into();
    show(window, Balloon { title: texts.check_failed_title, text, flags: NIIF_ERROR });
}

pub fn announce_update_failure(window: HWND, failure: UpdateFailure, texts: &'static Texts) {
    let text = match failure {
        UpdateFailure::Download => texts.update_not_downloaded,
        UpdateFailure::Signature => texts.update_not_authentic,
        UpdateFailure::Replacement => texts.update_not_replaced,
    };

    show(
        window,
        Balloon {
            title: texts.update_failed,
            text: text.into(),
            flags: NIIF_ERROR,
        },
    );
}

pub fn menu_for(window: HWND, scale: Scale, texts: &Texts, state: &TrayMenu) -> Result<Menu> {
    let groups = menu(texts, state);

    Menu::with(window, scale, &groups.each_ref().map(Vec::as_slice))
}

pub fn show_in_the_menu(menu: &Menu, texts: &Texts, update: UpdateStatus) -> bool {
    menu.change(&update_answer(texts, update))
}

pub fn show_picture(menu: &Menu, recent: Recent, words: &PictureWords, picture: Image) -> bool {
    menu.change(&recent_entry(recent, words, Some(Rc::new(picture))))
}

fn menu(texts: &Texts, state: &TrayMenu) -> [Vec<Entry>; 6] {
    [
        captures(texts, state.shortcuts),
        videos(texts, state),
        pictures(texts, state.has_image_to_paste),
        recent_captures(texts, state.recent),
        app_entries(texts, state.update),
        vec![Entry::command(EXIT_COMMAND, texts.exit_menu[usize::from(state.is_recording)], icons::POWER)],
    ]
}

fn videos(texts: &Texts, state: &TrayMenu) -> Vec<Entry> {
    let place = usize::from(state.is_recording);
    let shortcut = state.shortcuts.get(CAPTURES.len()).map_or("", String::as_str);

    vec![
        Entry::command(RECORD_COMMAND, &format!("{}\t{shortcut}", texts.record_menu[place]), RECORD_ICONS[place]),
        Entry::command(EDIT_VIDEO_COMMAND, texts.edit_video_menu, icons::PEN),
        recent_recordings(texts, state.recordings),
    ]
}

fn recent_recordings(texts: &Texts, recordings: &[PictureWords]) -> Entry {
    let folder = Entry::command(VIDEOS_COMMAND, texts.videos_menu, icons::FOLDER);

    if recordings.is_empty() {
        return folder;
    }

    Entry::Submenu {
        label: texts.recent_videos_menu.into(),
        icon: icons::RECORD,
        groups: vec![recent_entries(texts.card_again_hint, recordings, Recent::Recording), vec![folder]],
    }
}

fn app_entries(texts: &Texts, update: UpdateStatus) -> Vec<Entry> {
    let version = Entry::Note {
        id: NO_COMMAND,
        label: texts.version_menu.replace(PLACEHOLDER, BUILD_NAME),
        icon: None,
    };

    let settings = Entry::command(SETTINGS_COMMAND, texts.settings_menu, icons::GEAR);

    vec![version, update_entry(texts, update), settings]
}

fn update_entry(texts: &Texts, update: UpdateStatus) -> Entry {
    match update {
        UpdateStatus::Available(_) | UpdateStatus::Checking => update_answer(texts, update),
        UpdateStatus::Unknown | UpdateStatus::Current | UpdateStatus::Unreachable => {
            checking_again(texts.checks_updates)
        }
    }
}

fn update_answer(texts: &Texts, update: UpdateStatus) -> Entry {
    let note = |label: &str, icon: Icon| Entry::Note { id: UPDATE_COMMAND, label: label.into(), icon: Some(icon) };

    match update {
        UpdateStatus::Available(version) => {
            Entry::command(UPDATE_COMMAND, &texts.update_menu.replace(PLACEHOLDER, &version.to_string()), icons::SAVE)
        }
        UpdateStatus::Checking => note(texts.checking_updates, icons::REFRESH),
        UpdateStatus::Current => note(texts.up_to_date_title, icons::CHECK),
        UpdateStatus::Unreachable => checking_again(texts.check_failed_menu),
        UpdateStatus::Unknown => checking_again(texts.checks_updates),
    }
}

fn checking_again(label: &str) -> Entry {
    Entry::Staying {
        id: UPDATE_COMMAND,
        label: label.into(),
        icon: icons::REFRESH,
    }
}

fn captures(texts: &Texts, shortcuts: &[String]) -> Vec<Entry> {
    let named = CAPTURES.into_iter().zip(texts.hotkeys.into_iter().zip(shortcuts));
    let now = named.map(|((id, icon), (name, shortcut))| Entry::command(id, &format!("{name}\t{shortcut}"), icon));

    let delayed = (FIRST_DELAYED_COMMAND..).zip(DELAYS).map(|(id, seconds)| {
        Entry::command(id, &texts.capture_in_menu.replace(PLACEHOLDER, &seconds.to_string()), icons::TIMER)
    });

    now.chain(delayed).collect()
}

fn pictures(texts: &Texts, has_image_to_paste: bool) -> Vec<Entry> {
    let pastes = [
        Entry::Note {
            id: NO_COMMAND,
            label: format!("{}\t{}", texts.paste_menu, texts.nothing_copied),
            icon: Some(icons::PIN),
        },
        Entry::command(PASTE_COMMAND, texts.paste_menu, icons::PIN),
    ];
    let paste = pastes.into_iter().nth(usize::from(has_image_to_paste));

    paste.into_iter().chain([Entry::command(OPEN_COMMAND, texts.open_menu, icons::FOLDER)]).collect()
}

fn recent_captures(texts: &Texts, recent: &[PictureWords]) -> Vec<Entry> {
    if recent.is_empty() {
        return Vec::new();
    }

    let all = Entry::command(CAPTURES_COMMAND, texts.all_captures, icons::RECENT);

    vec![Entry::Submenu {
        label: texts.recent_menu.into(),
        icon: icons::RECENT,
        groups: vec![recent_entries(texts.copy_again_hint, recent, Recent::Capture), vec![all]],
    }]
}

fn recent_entries(hint: &str, recent: &[PictureWords], numbered: fn(usize) -> Recent) -> Vec<Entry> {
    let caption = Entry::Caption { label: hint.into(), place: CaptionPlace::OverTheIcons };
    let pictures = recent.iter().enumerate().map(|(index, words)| recent_entry(numbered(index), words, None));

    iter::once(caption).chain(pictures).collect()
}

fn recent_entry(recent: Recent, words: &PictureWords, picture: Option<Rc<Image>>) -> Entry {
    Entry::Picture { id: recent.command(), words: words.clone(), picture }
}

pub fn delay_of(command: i32) -> Option<usize> {
    let index = usize::try_from(command - FIRST_DELAYED_COMMAND).ok()?;

    DELAYS.get(index).copied()
}

pub fn recent_of(command: i32) -> Option<Recent> {
    let captures = (0..CAPTURES_IN_THE_MENU).map(Recent::Capture);
    let recordings = (0..RECORDINGS_IN_THE_MENU).map(Recent::Recording);

    captures.chain(recordings).find(|recent| recent.command() == command)
}

fn show(window: HWND, balloon: Balloon) -> bool {
    let data = NOTIFYICONDATAW {
        uFlags: NIF_INFO,
        dwInfoFlags: balloon.flags,
        szInfoTitle: filled(balloon.title),
        szInfo: filled(&balloon.text),
        ..icon_data(window)
    };

    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: ICON_ID,
        ..Default::default()
    }
}

fn filled<const LENGTH: usize>(text: &str) -> [u16; LENGTH] {
    let mut buffer = [0; LENGTH];
    let room = LENGTH - 1;

    for (slot, unit) in buffer.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
    }

    buffer
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE},
        core::{PCWSTR, w},
    };

    use super::*;
    use crate::domain::{release::Version, texts::PORTUGUESE};

    const SHORTCUTS: [&str; 5] = ["PrtSc", "Shift+PrtSc", "Alt+PrtSc", "Ctrl+PrtSc", "Ctrl+Alt+PrtSc"];

    #[test]
    #[ignore]
    fn adding_the_icon_again_keeps_it_instead_of_failing() {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();

        let first = add(window, None, "capta test");
        let second = add(window, None, "capta test");
        remove(window);
        unsafe { DestroyWindow(window).unwrap() };

        assert!(first.is_ok());
        assert!(second.is_ok());
    }

    #[test]
    fn each_delayed_command_maps_to_its_seconds_and_others_to_none() {
        assert_eq!(delay_of(FIRST_DELAYED_COMMAND), Some(3));
        assert_eq!(delay_of(FIRST_DELAYED_COMMAND + 1), Some(5));
        assert_eq!(delay_of(CAPTURE_COMMAND), None);
        assert_eq!(delay_of(FIRST_DELAYED_COMMAND + 2), None);
    }

    fn labels(group: &[Entry]) -> Vec<String> {
        group.iter().map(label).collect()
    }

    fn label(entry: &Entry) -> String {
        match entry {
            Entry::Command { label, .. }
            | Entry::Staying { label, .. }
            | Entry::Note { label, .. }
            | Entry::Choice { label, .. }
            | Entry::Caption { label, .. }
            | Entry::Submenu { label, .. }
            | Entry::Steps { label, .. } => label.clone(),
            Entry::Picture { words, .. } => format!("{}\n{}", words.title, words.detail),
        }
    }

    #[test]
    fn the_menu_keeps_captures_videos_pictures_recent_ones_the_app_and_exit_apart() {
        let recent = [recent("Hoje, 14:32", "1920 × 1080, salva")];
        let [captures, videos, pictures, recent, app, leaving] = menu_with(&recent, UpdateStatus::Unknown);

        assert_eq!(
            labels(&captures),
            [
                "Capturar uma área\tPrtSc",
                "Capturar a tela inteira\tShift+PrtSc",
                "Capturar a janela ativa\tAlt+PrtSc",
                "Capturar em 3 s",
                "Capturar em 5 s"
            ]
        );
        assert_eq!(labels(&videos), ["Gravar a tela\tCtrl+PrtSc", "Editar vídeo…", "Abrir a pasta dos vídeos"]);
        assert_eq!(labels(&pictures), ["Fixar a imagem copiada", "Abrir imagem…"]);
        assert_eq!(labels(&recent), ["Capturas recentes"]);
        let version = format!("Versão {BUILD_NAME}");
        assert_eq!(labels(&app), [version, "Procurar atualizações".into(), "Configurações".into()]);
        assert_eq!(labels(&leaving), ["Sair"]);
        assert!(matches!(app[0], Entry::Note { .. }));
    }

    #[test]
    fn the_recent_captures_open_in_their_own_menu_with_their_commands_and_the_window_with_all_of_them() {
        let recent = [recent("Hoje, 14:32", "1920 × 1080, salva"), recent("09/12, 08:05", "640 × 480, cópia")];
        let [_, _, _, recent, _, _] = menu_with(&recent, UpdateStatus::Unknown);

        let Entry::Submenu { groups, .. } = &recent[0] else {
            panic!("the recent captures are not a submenu");
        };

        let commands: Vec<Option<Recent>> = groups[0]
            .iter()
            .map(|entry| match entry {
                Entry::Picture { id, .. } => recent_of(*id),
                _ => None,
            })
            .collect();

        assert_eq!(
            labels(&groups[0]),
            ["Clique para copiar de novo", "Hoje, 14:32\n1920 × 1080, salva", "09/12, 08:05\n640 × 480, cópia"]
        );
        assert_eq!(commands, [None, Some(Recent::Capture(0)), Some(Recent::Capture(1))]);
        assert_eq!(labels(&groups[1]), ["Ver todas as capturas"]);
        assert!(matches!(groups[1][0], Entry::Command { id: CAPTURES_COMMAND, .. }));
    }

    fn recent(title: &str, detail: &str) -> PictureWords {
        PictureWords { title: title.into(), detail: detail.into(), badge: None }
    }

    #[test]
    fn the_recent_recordings_take_the_place_of_the_videos_folder_which_goes_inside_them() {
        let shortcuts = SHORTCUTS.map(String::from);
        let recordings = [
            PictureWords {
                badge: Some("00:42".into()),
                ..recent("Hoje, 14:32", "1280 × 720, 6,1 MB")
            },
            PictureWords {
                badge: Some("01:15".into()),
                ..recent("Hoje, 11:08", "900 × 420, 4,8 MB")
            },
        ];
        let state = TrayMenu {
            shortcuts: &shortcuts,
            recent: &[],
            recordings: &recordings,
            update: UpdateStatus::Unknown,
            has_image_to_paste: false,
            is_recording: false,
        };
        let [_, videos, ..] = menu(&PORTUGUESE, &state);

        let Entry::Submenu { groups, .. } = &videos[2] else {
            panic!("the recent recordings are not a submenu");
        };

        let Entry::Picture { id, words, .. } = &groups[0][2] else {
            panic!("a recording has no picture");
        };

        assert_eq!(labels(&videos), ["Gravar a tela\tCtrl+PrtSc", "Editar vídeo…", "Gravações recentes"]);
        assert_eq!(
            labels(&groups[0]),
            ["Clique para abrir o cartão de novo", "Hoje, 14:32\n1280 × 720, 6,1 MB", "Hoje, 11:08\n900 × 420, 4,8 MB"]
        );
        assert_eq!((recent_of(*id), words.badge.as_deref()), (Some(Recent::Recording(1)), Some("01:15")));
        assert_eq!(labels(&groups[1]), ["Abrir a pasta dos vídeos"]);
        assert!(matches!(groups[1][0], Entry::Command { id: VIDEOS_COMMAND, .. }));
    }

    #[test]
    fn while_recording_the_menu_offers_to_stop_it_and_says_that_leaving_saves_it() {
        let shortcuts = SHORTCUTS.map(String::from);
        let state = TrayMenu {
            shortcuts: &shortcuts,
            recent: &[],
            recordings: &[],
            update: UpdateStatus::Unknown,
            has_image_to_paste: false,
            is_recording: true,
        };
        let [_, videos, _, _, _, leaving] = menu(&PORTUGUESE, &state);

        assert_eq!(label(&videos[0]), "Parar a gravação\tCtrl+PrtSc");
        assert!(matches!(videos[0], Entry::Command { id: RECORD_COMMAND, .. }));
        assert_eq!(labels(&leaving), ["Sair e salvar a gravação"]);
    }

    fn menu_with(recent: &[PictureWords], update: UpdateStatus) -> [Vec<Entry>; 6] {
        menu_holding(recent, update, true)
    }

    fn menu_holding(recent: &[PictureWords], update: UpdateStatus, has_image_to_paste: bool) -> [Vec<Entry>; 6] {
        let shortcuts = SHORTCUTS.map(String::from);
        let state = TrayMenu {
            shortcuts: &shortcuts,
            recent,
            recordings: &[],
            update,
            has_image_to_paste,
            is_recording: false,
        };

        menu(&PORTUGUESE, &state)
    }

    #[test]
    fn pasting_is_offered_only_while_an_image_is_copied_and_opening_always() {
        let [_, _, with_image, _, _, _] = menu_holding(&[], UpdateStatus::Unknown, true);
        let [_, _, without_image, _, _, _] = menu_holding(&[], UpdateStatus::Unknown, false);

        assert!(matches!(with_image[0], Entry::Command { id: PASTE_COMMAND, .. }));
        assert!(matches!(without_image[0], Entry::Note { id: NO_COMMAND, .. }));
        assert_eq!(label(&without_image[0]), "Fixar a imagem copiada\tnenhuma copiada");
        assert!(
            [&with_image, &without_image]
                .iter()
                .all(|group| { matches!(group[1], Entry::Command { id: OPEN_COMMAND, .. }) })
        );
    }

    fn update_entry_for(update: UpdateStatus) -> Entry {
        let [_, _, _, _, app, _] = menu_with(&[], update);

        app.into_iter().nth(1).unwrap()
    }

    #[test]
    fn a_newer_version_takes_the_place_of_the_check_between_the_version_and_the_settings() {
        let update = update_entry_for(UpdateStatus::Available(Version::parse("0.8.0").unwrap()));

        assert_eq!(label(&update), "Atualizar para a versão 0.8.0");
        assert!(matches!(update, Entry::Command { id: UPDATE_COMMAND, .. }));
    }

    #[test]
    fn the_check_can_be_asked_again_after_any_answer_but_not_while_it_runs() {
        for update in [UpdateStatus::Unknown, UpdateStatus::Current, UpdateStatus::Unreachable] {
            assert!(matches!(update_entry_for(update), Entry::Staying { id: UPDATE_COMMAND, .. }));
        }

        let checking = update_entry_for(UpdateStatus::Checking);

        assert_eq!(label(&checking), "Procurando atualizações…");
        assert!(matches!(checking, Entry::Note { id: UPDATE_COMMAND, .. }));
    }

    #[test]
    fn the_open_menu_shows_each_answer_in_the_entry_that_was_clicked() {
        let version = Version::parse("0.10.0").unwrap();
        let answer = |update| update_answer(&PORTUGUESE, update);
        let current = answer(UpdateStatus::Current);
        let unreachable = answer(UpdateStatus::Unreachable);

        assert_eq!(label(&current), "O capta está atualizado");
        assert!(matches!(current, Entry::Note { id: UPDATE_COMMAND, .. }));
        assert_eq!(label(&unreachable), "Falhou. Tentar de novo");
        assert!(matches!(unreachable, Entry::Staying { id: UPDATE_COMMAND, .. }));
        assert!(matches!(answer(UpdateStatus::Available(version)), Entry::Command { id: UPDATE_COMMAND, .. }));
    }

    #[test]
    fn each_command_has_its_own_number() {
        let fixed = [
            CAPTURE_COMMAND,
            SCREEN_COMMAND,
            WINDOW_COMMAND,
            SETTINGS_COMMAND,
            EXIT_COMMAND,
            UPDATE_COMMAND,
            CAPTURES_COMMAND,
            PASTE_COMMAND,
            OPEN_COMMAND,
            EDIT_VIDEO_COMMAND,
            RECORD_COMMAND,
            VIDEOS_COMMAND,
        ];

        assert!(fixed.iter().all(|command| delay_of(*command).is_none() && recent_of(*command).is_none()));
    }

    #[test]
    fn without_recent_captures_their_group_stays_empty() {
        let [_, _, _, recent, _, _] = menu_with(&[], UpdateStatus::Unknown);

        assert!(recent.is_empty());
    }

    #[test]
    fn long_text_is_cut_and_stays_null_terminated() {
        let buffer: [u16; 4] = filled("abcdef");

        assert_eq!(buffer, [97, 98, 99, 0]);
    }
}
