use std::{
    cell::{OnceCell, RefCell},
    env::current_exe,
    path::Path,
    rc::Rc,
    sync::Arc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::HDC,
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VIRTUAL_KEY, VK_ESCAPE},
            WindowsAndMessaging::{
                FindWindowW, KillTimer, MB_ICONERROR, MSG, MessageBoxW, PostMessageW, SendMessageW, SetTimer,
                SetWindowTextW, WA_INACTIVE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY,
                WM_DPICHANGED, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_SETTINGCHANGE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
            },
        },
    },
    core::{HSTRING, PCWSTR, Result, w},
};

use super::{
    CaptureKit,
    app_window::{self, PAUSE_HOTKEYS, RESUME_HOTKEYS},
    dialog::{self, Content},
    messages::{is_theme_change, low_word, point_from},
    text_field::{self, FOCUS_LOST, FOCUS_TAKEN, TEXT_CHANGED, TextField},
    window_state::Message,
};
use crate::{
    application::{
        hotkey_recording::{HotkeyChange, HotkeyRecording, Keystroke, Recorded, Taken},
        page::{Control, Piece, Tab, area_of},
        ports::TextMeasure,
        reader_page,
        settings_page::{About, HotkeyWarning, PageState, client_size, pieces, value_at},
        update::UpdateFailure,
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        reader_parts::PartStatus,
        settings::{
            DEFAULT_FILE_NAME, DEFAULT_HOTKEYS, Field, Language, Moment, Settings, Slider, Startup, Switch, file_name,
            with_tokens_of,
        },
        texts::{Texts, texts},
    },
    infrastructure::{
        explorer, folder_picker, keys, other_copies,
        screenshots::{default_folder, now},
        startup, theme, tray,
        video_file::default_recordings_folder,
    },
};

const CLASS: &str = "capta.settings";
const CLASS_NAME: PCWSTR = w!("capta.settings");
const FILE_NAME_LIMIT: usize = 120;
const EDIT_INSET: i32 = 10;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const READER_TIMER: usize = 1;
const READER_REFRESH_MS: u32 = 100;

struct SettingsWindow {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    field: OnceCell<TextField>,
    view: RefCell<View>,
}

struct View {
    texts: &'static Texts,
    tab: Tab,
    settings: Settings,
    startup: Startup,
    asking: Option<Switch>,
    kept_copies: usize,
    sliding: Option<Slider>,
    recording: HotkeyRecording,
    hotkey_failures: usize,
    example_moment: Moment,
    default_folder: String,
    default_video_folder: String,
    about: About,
}

pub fn register_class() -> Result<()> {
    dialog::register_class::<SettingsWindow>(CLASS_NAME)
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>, tab: Tab) -> Result<()> {
    if dialog::bring_forward(CLASS_NAME) {
        return Ok(());
    }

    let (title, fonts) = (kit.texts().settings_title, Rc::clone(&kit.chrome_fonts));

    dialog::open(CLASS_NAME, title, SettingsWindow::new(app_window, kit, tab), fonts)
}

pub fn refresh() {
    if let Ok(window) = unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) } {
        let _ = unsafe { PostMessageW(Some(window), WM_TIMER, WPARAM(READER_TIMER), LPARAM(0)) };
    }
}

pub fn forward_key(message: &MSG) -> bool {
    text_field::forward_key(message, CLASS)
}

impl Content for SettingsWindow {
    fn size(&self, scale: Scale) -> Size {
        client_size(scale)
    }

    fn opened(&self, window: HWND) {
        if let Ok(field) = TextField::create(window, FILE_NAME_LIMIT) {
            let _ = self.field.set(field);
        }

        self.write_the_file_name();
        self.place_the_field(dialog::scale_of(window));
        self.look_for_the_card();
        self.resume_hotkeys();
    }

    fn pieces(&self, scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
        let view = self.view.borrow();
        let folder = view.settings.folder.as_ref().map(|path| path.display().to_string());
        let folder = folder.unwrap_or_else(|| view.default_folder.clone());
        let video_folder = view.settings.video_folder.as_ref().map(|path| path.display().to_string());
        let video_folder = video_folder.unwrap_or_else(|| view.default_video_folder.clone());
        let stem = file_name(&view.settings.file_name, view.example_moment);
        let preview = format!("{stem}.{}", view.settings.format.extension());
        let hotkeys = view.settings.hotkeys.map(keys::keycaps);
        let taken = view.recording.taken(view.hotkey_failures, &view.settings.hotkeys);

        let warning = |taken: Taken| HotkeyWarning {
            text: taken.warning(&keys::label(taken.hotkey), view.texts),
            is_by_windows: taken.is_by_windows(),
        };

        let about = About {
            last_check: app_window::last_check(self.app_window),
            ..view.about.clone()
        };

        let state = PageState {
            tab: view.tab,
            settings: &view.settings,
            startup: view.startup,
            asking: view.asking,
            kept_copies: view.kept_copies,
            folder: &folder,
            video_folder: &video_folder,
            preview: &preview,
            hotkeys: &hotkeys,
            recording: view.recording.current(),
            wants_a_modifier: view.recording.wants_a_modifier(),
            taken: taken.map(|taken| taken.map(warning)),
            update: app_window::update_status(self.app_window),
            installation: app_window::installation(self.app_window),
            about: &about,
            reader: &self.reader_statuses(view.tab),
            card: self.kit.card.found(),
        };

        pieces(&state, view.texts, scale, measure)
    }

    fn typing(&self) -> Option<Control> {
        self.is_typing().then_some(Control::FileName)
    }

    fn focused(&self, window: HWND, control: Control) {
        match control {
            Control::FileName => self.with_field(TextField::take_focus),
            _ => leave_the_field(window),
        }
    }

    fn nudge(&self, window: HWND, control: Control, steps: i32) {
        if let Some(slider) = control.slider() {
            self.change(window, |settings| {
                let value = slider.value_in(settings);
                *value = slider.nudged(*value, steps);
            });
        }
    }

    fn activate(&self, window: HWND, control: Control) {
        let asked = self.stop_asking(window);

        match control {
            Control::Tab(tab) => self.choose_tab(window, tab),
            Control::Language(language) => self.choose_language(window, language),
            Control::Switch(switch) if self.asks_before(switch, asked) => self.ask(window, switch),
            Control::Switch(Switch::KeepsCopies) => self.toggle_keeping_copies(window),
            Control::Switch(Switch::KeepsDrawings) => self.toggle_keeping_drawings(window),
            Control::Switch(switch) => self.change(window, |settings| toggle(settings.switched(switch))),
            Control::CheckUpdates => app_window::check_updates_now(self.app_window),
            Control::InstallUpdate => app_window::install_available_update(self.app_window),
            Control::AllCaptures => app_window::open_captures(self.app_window),
            Control::Startup => self.toggle_startup(window),
            Control::Folder => self.pick_folder(window),
            Control::Format(format) => self.change(window, |settings| settings.format = format),
            Control::JpegQuality | Control::SmallerShare => {}
            Control::ColorFormat(format) => self.change(window, |settings| settings.color_format = format),
            Control::VideoQuality(quality) => self.change(window, |settings| settings.video_quality = quality),
            Control::VideoRate(rate) => self.change(window, |settings| settings.video_rate = rate),
            Control::VideoFormat(format) => self.change(window, |settings| settings.video_format = format),
            Control::VideoEncoder(encoder) => self.change(window, |settings| settings.video_encoder = encoder),
            Control::VideoFolder => self.pick_video_folder(window),
            Control::FileName => self.with_field(TextField::take_focus),
            Control::AddToken(token) => {
                let language = self.view.borrow().settings.language;
                self.with_field(|field| field.insert(token.text(language)))
            }
            Control::ChangeHotkey(index) => self.start_recording(window, index),
            Control::Reset(field) => self.restore(window, field),
            Control::OpenStartupSetting => explorer::open_startup_setting(),
            Control::FreePrintScreen => explorer::open_print_screen_setting(),
            Control::ShowThisCopy => {
                let this_copy = self.view.borrow().about.this_copy.clone();
                explorer::select_in_folder(Path::new(&this_copy));
            }
            Control::UpdateOlderCopy => self.update_older_copy(window),
            Control::ReaderPart(part) => {
                reader_page::press(self.kit.reader.as_ref(), part);
                self.follow_the_reader(window);
            }
            Control::PrintScreen
            | Control::CloseWindow
            | Control::CaptureNow
            | Control::Search
            | Control::ClearSearch
            | Control::ShowAllAgain
            | Control::UndoDelete
            | Control::Filter(_)
            | Control::DeleteAll
            | Control::Capture(_)
            | Control::CaptureAction(..) => {}
        }
    }

    fn handle(&self, message: Message) -> Option<LRESULT> {
        let Message { window, id, wparam, lparam } = message;

        match id {
            WM_KEYDOWN | WM_SYSKEYDOWN if self.is_recording() => return self.record(window, pressed(key_of(wparam))),
            WM_KEYUP | WM_SYSKEYUP if self.is_recording() => return self.record(window, released(key_of(wparam))),
            WM_KEYDOWN if key_of(wparam) == VK_ESCAPE && self.stop_asking(window).is_some() => return HANDLED,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.stop_asking_unless_answered(window, point_from(lparam));
                self.start_sliding(window, point_from(lparam));
            }
            WM_MOUSEMOVE if self.view.borrow().sliding.is_some() => return self.slide(window, point_from(lparam).x),
            WM_LBUTTONUP => {
                self.stop_sliding(window);
                self.stop_recording(window);
            }
            WM_CAPTURECHANGED => self.stop_sliding(window),
            WM_ACTIVATE if low_word(wparam.0) == WA_INACTIVE => {
                self.stop_asking(window);
                self.stop_recording(window);
            }
            WM_ACTIVATE => self.see_what_windows_changed(window),
            WM_DESTROY => self.stop_recording(window),
            WM_COMMAND if wparam.0 >> 16 == TEXT_CHANGED => self.file_name_changed(window),
            WM_COMMAND if [FOCUS_TAKEN, FOCUS_LOST].contains(&(wparam.0 >> 16)) => dialog::invalidate(window),
            WM_CTLCOLOREDIT => return Some(text_field::color_for_a_name(HDC(wparam.0 as _), theme::system_theme())),
            WM_TIMER if wparam.0 == READER_TIMER => self.follow_the_reader(window),
            WM_DPICHANGED => self.place_the_field(Scale::from_dpi(low_word(wparam.0) as i32)),
            WM_SETTINGCHANGE if is_theme_change(lparam) => self.with_field(TextField::repaint),
            _ => {}
        }

        None
    }
}

impl SettingsWindow {
    fn new(app_window: HWND, kit: Rc<CaptureKit>, tab: Tab) -> SettingsWindow {
        let view = View {
            texts: kit.texts(),
            tab,
            settings: kit.settings.load(),
            startup: startup::state(),
            asking: None,
            kept_copies: 0,
            sliding: None,
            recording: HotkeyRecording::default(),
            hotkey_failures: 0,
            example_moment: now(),
            default_folder: default_folder().map(|path| path.display().to_string()).unwrap_or_default(),
            default_video_folder: default_recordings_folder()
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
            about: about_for(tab),
        };

        SettingsWindow {
            app_window,
            kit,
            field: OnceCell::new(),
            view: RefCell::new(view),
        }
    }

    fn with_field(&self, act: impl FnOnce(TextField)) {
        if let Some(field) = self.field.get() {
            act(*field);
        }
    }

    fn is_typing(&self) -> bool {
        self.field.get().is_some_and(|field| field.has_focus())
    }

    fn slot_of(&self, control: Control, scale: Scale) -> Option<Rect> {
        area_of(&self.pieces(scale, self.kit.chrome_fonts.as_ref()), control)
    }

    fn place_the_field(&self, scale: Scale) {
        let slot = self.slot_of(Control::FileName, scale);
        self.with_field(|field| field.show(slot.is_some()));

        if let Some(slot) = slot {
            let inset = scale.px(EDIT_INSET);
            let text = Rect { left: slot.left + inset, right: slot.right - inset, ..slot };
            self.with_field(|field| field.place(text, &self.kit.chrome_fonts, scale));
        }
    }

    fn start_sliding(&self, window: HWND, at: Point) {
        let scale = dialog::scale_of(window);
        let sliders = [Control::JpegQuality, Control::SmallerShare];
        let grabbed =
            sliders.into_iter().find(|control| self.slot_of(*control, scale).is_some_and(|slot| slot.contains(at)));

        let Some(slider) = grabbed.and_then(Control::slider) else {
            return;
        };

        self.view.borrow_mut().sliding = Some(slider);
        unsafe { SetCapture(window) };
        self.slide(window, at.x);
    }

    fn slide(&self, window: HWND, x: i32) -> Option<LRESULT> {
        let scale = dialog::scale_of(window);
        let slider = self.view.borrow().sliding?;
        let slot = self.slot_of(slider_control(slider), scale)?;
        *slider.value_in(&mut self.view.borrow_mut().settings) = value_at(slot, x, slider, scale);
        dialog::invalidate(window);

        HANDLED
    }

    fn stop_sliding(&self, window: HWND) {
        let Some(slider) = self.view.borrow_mut().sliding.take() else {
            return;
        };

        let _ = unsafe { ReleaseCapture() };
        let value = *slider.value_in(&mut self.view.borrow_mut().settings);
        self.change(window, |settings| *slider.value_in(settings) = value);
    }

    fn update_older_copy(&self, window: HWND) {
        let Some(older) = self.view.borrow().about.older_copy.clone() else {
            return;
        };

        if other_copies::update(Path::new(&older.path)).is_err() {
            let texts = self.view.borrow().texts;
            tray::announce_update_failure(self.app_window, UpdateFailure::Replacement, texts);
        }

        let about = about_for(Tab::About);
        self.view.borrow_mut().about = about;
        dialog::invalidate(window);
    }

    fn is_recording(&self) -> bool {
        self.view.borrow().recording.current().is_some()
    }

    fn start_recording(&self, window: HWND, index: usize) {
        let current = self.view.borrow().settings.hotkeys[index];
        self.view.borrow_mut().recording.start(index, current);

        unsafe { SendMessageW(self.app_window, PAUSE_HOTKEYS, None, None) };
        leave_the_field(window);
        dialog::invalidate(window);
    }

    fn stop_recording(&self, window: HWND) {
        if self.view.borrow_mut().recording.stop() {
            self.renew_hotkeys(window);
        }
    }

    fn renew_hotkeys(&self, window: HWND) {
        self.resume_hotkeys();
        dialog::invalidate(window);
    }

    fn resume_hotkeys(&self) -> usize {
        let failures = unsafe { SendMessageW(self.app_window, RESUME_HOTKEYS, None, None) }.0 as usize;
        self.view.borrow_mut().hotkey_failures = failures;

        failures
    }

    fn see_what_windows_changed(&self, window: HWND) {
        self.view.borrow_mut().startup = startup::state();
        dialog::invalidate(window);

        if !self.is_recording() {
            self.try_taken_hotkeys_again(window);
        }
    }

    fn try_taken_hotkeys_again(&self, window: HWND) {
        let refused = self.view.borrow().recording.refused_print_screen();

        if let Some(change) = refused {
            self.change_hotkey(window, change);
        }

        if self.view.borrow().hotkey_failures != 0 {
            self.renew_hotkeys(window);
        }
    }

    fn record(&self, window: HWND, keystroke: Keystroke) -> Option<LRESULT> {
        let recorded = self.view.borrow_mut().recording.take(keystroke);

        match recorded {
            Recorded::Ignored => {}
            Recorded::Cancelled => self.renew_hotkeys(window),
            Recorded::Chosen(change) => self.change_hotkey(window, change),
        }

        HANDLED
    }

    fn change_hotkey(&self, window: HWND, change: HotkeyChange) {
        let is_taken = change.is_taken(&self.view.borrow().settings.hotkeys);

        if is_taken {
            self.view.borrow_mut().recording.refuse(change);
            self.renew_hotkeys(window);
            return;
        }

        self.view.borrow_mut().recording.forget_the_refused();
        self.change(window, |settings| change.apply(settings));

        if !change.is_refused(self.resume_hotkeys()) {
            return;
        }

        self.view.borrow_mut().recording.refuse(change);
        self.change(window, |settings| change.reverted().apply(settings));
        self.resume_hotkeys();
    }

    fn choose_tab(&self, window: HWND, tab: Tab) {
        self.stop_recording(window);
        let about = about_for(tab);
        self.view.borrow_mut().tab = tab;
        self.view.borrow_mut().about = about;
        self.view.borrow_mut().recording.forget_the_refused();

        if self.is_typing() {
            leave_the_field(window);
        }

        self.place_the_field(dialog::scale_of(window));
        self.look_for_the_card();
        self.follow_the_reader(window);
    }

    fn look_for_the_card(&self) {
        if self.view.borrow().tab == Tab::Recording {
            self.kit.card.look(Arc::new(refresh));
        }
    }

    fn reader_statuses(&self, tab: Tab) -> Vec<PartStatus> {
        if tab != Tab::Text {
            return Vec::new();
        }

        self.kit.reader.statuses()
    }

    fn follow_the_reader(&self, window: HWND) {
        let tab = self.view.borrow().tab;

        if self.reader_statuses(tab).iter().any(|status| status.is_downloading()) {
            unsafe { SetTimer(Some(window), READER_TIMER, READER_REFRESH_MS, None) };
        } else {
            let _ = unsafe { KillTimer(Some(window), READER_TIMER) };
        }

        dialog::invalidate(window);
    }

    fn restore(&self, window: HWND, field: Field) {
        match field {
            Field::Hotkey(index) => self.reset_hotkey(window, index),
            Field::FileName => {
                self.change(window, |settings| settings.file_name = DEFAULT_FILE_NAME.into());
                self.write_the_file_name();
            }
            _ => self.change(window, |settings| *settings = settings.with_default(field)),
        }
    }

    fn reset_hotkey(&self, window: HWND, index: usize) {
        let from = self.view.borrow().settings.hotkeys[index];
        self.view.borrow_mut().recording = HotkeyRecording::default();
        self.change_hotkey(window, HotkeyChange { index, from, to: DEFAULT_HOTKEYS[index] });
    }

    fn choose_language(&self, window: HWND, language: Language) {
        self.change(window, |settings| settings.language = language);
        self.write_the_file_name();
    }

    fn write_the_file_name(&self) {
        let name = {
            let settings = &self.view.borrow().settings;
            with_tokens_of(settings.language, &settings.file_name)
        };

        self.with_field(|field| field.write(&name));
    }

    fn asks_before(&self, switch: Switch, asked: Option<Switch>) -> bool {
        let is_on = *self.view.borrow_mut().settings.switched(switch);

        let loses_something = match switch {
            Switch::KeepsCopies => self.kit.kept_copies.count() > 0,
            Switch::KeepsDrawings => true,
            _ => false,
        };

        is_on && loses_something && asked != Some(switch)
    }

    fn ask(&self, window: HWND, switch: Switch) {
        let kept_copies = self.kit.kept_copies.count();
        let mut view = self.view.borrow_mut();
        view.asking = Some(switch);
        view.kept_copies = kept_copies;
        dialog::invalidate(window);
    }

    fn stop_asking(&self, window: HWND) -> Option<Switch> {
        let asked = self.view.borrow_mut().asking.take()?;
        dialog::invalidate(window);

        Some(asked)
    }

    fn stop_asking_unless_answered(&self, window: HWND, at: Point) {
        let asking = self.view.borrow().asking;
        let answer = asking.and_then(|switch| self.slot_of(Control::Switch(switch), dialog::scale_of(window)));

        if !answer.is_some_and(|slot| slot.contains(at)) {
            self.stop_asking(window);
        }
    }

    fn toggle_keeping_copies(&self, window: HWND) {
        self.change(window, |settings| toggle(&mut settings.keeps_copies));
        let (keeps_copies, texts) = {
            let view = self.view.borrow();
            (view.settings.keeps_copies, view.texts)
        };

        if !keeps_copies && !self.kit.kept_copies.send_to_the_recycle_bin() {
            app_window::announce_failure(self.app_window, texts.copies_not_recycled, texts);
        }
    }

    fn toggle_keeping_drawings(&self, window: HWND) {
        self.change(window, |settings| toggle(&mut settings.keeps_drawings));
        self.kit.kept_copies.finish_writing();
        self.kit.kept_drawings.tidy();
        self.kit.video.edits.tidy();
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut Settings)) {
        let (saved, texts) = {
            let mut view = self.view.borrow_mut();
            view.settings = self.kit.settings.load();
            change(&mut view.settings);
            view.texts = texts(view.settings.language);
            (self.kit.settings.save(&view.settings), view.texts)
        };

        self.retitle(window, texts);
        dialog::invalidate(window);

        if saved.is_err() {
            let message = HSTRING::from(texts.settings_not_saved);
            unsafe { MessageBoxW(Some(window), &message, &HSTRING::from(texts.settings_title), MB_ICONERROR) };
        }
    }

    fn retitle(&self, window: HWND, texts: &'static Texts) {
        let _ = unsafe { SetWindowTextW(window, &HSTRING::from(texts.settings_title)) };
        tray::retitle(self.app_window, &self.kit.tray_tooltip());
    }

    fn toggle_startup(&self, window: HWND) {
        if startup::toggle().is_err() {
            let texts = self.view.borrow().texts;
            app_window::announce_failure(self.app_window, texts.startup_failed, texts);
        }

        self.view.borrow_mut().startup = startup::state();
        dialog::invalidate(window);
    }

    fn pick_folder(&self, window: HWND) {
        let Some(folder) = folder_picker::pick_folder(window) else {
            return;
        };

        self.change(window, |settings| settings.folder = Some(folder));
    }

    fn pick_video_folder(&self, window: HWND) {
        let Some(folder) = folder_picker::pick_folder(window) else {
            return;
        };

        self.change(window, |settings| settings.video_folder = Some(folder));
    }

    fn file_name_changed(&self, window: HWND) {
        let Some(typed) = self.field.get().map(|field| field.text()) else {
            return;
        };

        let typed = with_tokens_of(Language::English, &typed);

        if typed == with_tokens_of(Language::English, &self.view.borrow().settings.file_name) {
            return;
        }

        self.change(window, |settings| settings.file_name = typed);
    }
}

fn leave_the_field(window: HWND) {
    let _ = unsafe { SetFocus(Some(window)) };
}

fn toggle(is_on: &mut bool) {
    *is_on = !*is_on;
}

fn pressed(key: VIRTUAL_KEY) -> Keystroke {
    match key {
        VK_ESCAPE => Keystroke::Escape,
        _ if keys::is_modifier(key.0) => Keystroke::Modifier,
        _ => Keystroke::Press(keys::held_with(key.0)),
    }
}

fn released(key: VIRTUAL_KEY) -> Keystroke {
    Keystroke::Release(keys::held_with(key.0))
}

fn key_of(wparam: WPARAM) -> VIRTUAL_KEY {
    VIRTUAL_KEY(wparam.0 as u16)
}

fn slider_control(slider: Slider) -> Control {
    match slider {
        Slider::JpegQuality => Control::JpegQuality,
        Slider::SmallerShare => Control::SmallerShare,
    }
}

fn about_for(tab: Tab) -> About {
    if tab != Tab::About {
        return About::default();
    }

    About {
        last_check: None,
        now: now(),
        this_copy: current_exe().map(|path| path.display().to_string()).unwrap_or_default(),
        older_copy: other_copies::older_copy(),
    }
}

#[cfg(test)]
pub mod tests {
    use std::{
        cell::Cell,
        fs,
        path::{Path, PathBuf},
        sync::mpsc::{self, Receiver},
    };

    use windows::Win32::{
        Foundation::LPARAM,
        UI::{
            Input::KeyboardAndMouse::{VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_WNDPROC, IsWindow, PM_REMOVE,
                PeekMessageW, SetWindowLongPtrW, WINDOW_EX_STYLE, WS_POPUP,
            },
        },
    };

    use super::*;
    use crate::{
        application::{
            delivery::Destinations,
            hotkey_recording::Taker,
            page::{Look, TextStyle, controls},
            ports::{
                AreaMemory, CaptureMemory, CardSurvey, ChoiceMemory, CodeOutlet, CodeReader, DeliveryFailure,
                Destination, ElementFinder, FoundElement, Lines, ReaderInstaller, Receipt, SettingsNotSaved,
                SettingsStore, Wake, WordReader,
            },
        },
        domain::{
            graphics_card::GraphicsCard,
            image::Image,
            picture::Picture,
            qr::QrCode,
            reader_parts::READER,
            settings::{ImageFormat, PRINT_SCREEN_HOTKEYS, Token},
            toolbar::LastChoices,
        },
        infrastructure::{
            fonts::{BUTTON_FACE, CHROME_FACE, CODE_FACE, Fonts},
            kept_copies::KeptCopies,
            kept_drawings::KeptDrawings,
            recent_recordings::tests::no_recordings,
            text_reader::TextCopy,
        },
        interface::{CardFonts, video_editor_window::tests::kit_keeping_edits_in, window_state::Procedure},
    };

    const MESSAGE_LIMIT: usize = 1000;
    const POSITION_OF_LETTER: u32 = 0x00D6;

    struct DefaultSettings;

    impl SettingsStore for DefaultSettings {
        fn load(&self) -> Settings {
            Settings::default()
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    struct NoArea;

    impl AreaMemory for NoArea {
        fn recall(&self) -> Vec<Rect> {
            Vec::new()
        }

        fn remember(&self, _area: Rect) {}
    }

    impl CaptureMemory for NoArea {
        fn recall_captures(&self) -> Vec<PathBuf> {
            Vec::new()
        }

        fn remember_capture(&self, _file: &Path) {}
    }

    impl ChoiceMemory for NoArea {
        fn recall_choices(&self) -> LastChoices {
            LastChoices::default()
        }

        fn remember_choices(&self, _choices: LastChoices) {}
    }

    struct NoElements;

    impl ElementFinder for NoElements {
        fn start(&self, _screen: &[u32], _area: Rect) {}

        fn look_for(&self, _at: Point, _window: Rect) {}

        fn found(&self) -> Option<FoundElement> {
            None
        }

        fn touching(&self, _area: Rect) -> Vec<Rect> {
            Vec::new()
        }
    }

    struct NoCodes;

    impl CodeReader for NoCodes {
        fn read(&self, _picture: Image) -> Receiver<Vec<QrCode>> {
            mpsc::channel().1
        }
    }

    struct NoReader;

    impl ReaderInstaller for NoReader {
        fn statuses(&self) -> Vec<PartStatus> {
            Vec::new()
        }

        fn download(&self, _part: usize) {}

        fn cancel(&self) {}

        fn remove(&self, _part: usize) {}
    }

    struct NoCard;

    impl CardSurvey for NoCard {
        fn look(&self, _wake: Wake) {}

        fn found(&self) -> Option<GraphicsCard> {
            None
        }
    }

    struct NoWords;

    impl WordReader for NoWords {
        fn read(&self, _picture: Image) -> Receiver<Vec<Lines>> {
            mpsc::channel().1
        }
    }

    struct Nowhere;

    impl Destination for Nowhere {
        fn deliver(&self, _picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
            Err(DeliveryFailure::NotSaved)
        }
    }

    impl CodeOutlet for Nowhere {
        fn take(&self, _text: &str) -> std::result::Result<Receipt, DeliveryFailure> {
            Err(DeliveryFailure::LinkNotOpened)
        }
    }

    fn no_drawings() -> KeptDrawings {
        let folder = std::env::temp_dir().join("capta-test-no-drawings");

        KeptDrawings::in_folder(folder, Rc::new(NoArea), Rc::new(DefaultSettings))
    }

    fn copies_in(folder: PathBuf) -> KeptCopies {
        let copies = KeptCopies::new(Rc::new(NoArea), Rc::new(DefaultSettings), Rc::new(no_drawings()));

        copies.in_folder(folder, |files| files.iter().all(|file| fs::remove_file(file).is_ok()))
    }

    pub fn kit() -> CaptureKit {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        CaptureKit {
            settings: Rc::new(DefaultSettings),
            recent_areas: Rc::new(NoArea),
            recent_captures: Rc::new(NoArea),
            recent_recordings: Rc::new(no_recordings()),
            kept_copies: Rc::new(copies_in(std::env::temp_dir().join("capta-test-no-copies"))),
            kept_drawings: Rc::new(no_drawings()),
            video: kit_keeping_edits_in(std::env::temp_dir().join("capta-test-no-edits")),
            last_choices: Rc::new(NoArea),
            elements: Rc::new(NoElements),
            words: Rc::new(NoWords),
            codes: Rc::new(NoCodes),
            reader: Rc::new(NoReader),
            card: Rc::new(NoCard),
            text: Rc::new(TextCopy::new(HWND::default(), Rc::new(DefaultSettings))),
            destinations: Destinations {
                clipboard: Rc::new(Nowhere),
                text: Rc::new(Nowhere),
                file: Rc::new(Nowhere),
                color: Rc::new(Nowhere),
                pins: Rc::new(Nowhere),
                scrolling: Rc::new(Nowhere),
                recording: Rc::new(Nowhere),
                code_copy: Rc::new(Nowhere),
                browser: Rc::new(Nowhere),
            },
            clipboard_as_is: Rc::new(Nowhere),
            pins_as_is: Rc::new(Nowhere),
            previews: Rc::new(Nowhere),
            previews_to_draw: Rc::new(Nowhere),
            drawings: Rc::new(Nowhere),
            file_drag: Rc::new(Nowhere),
            text_fonts: Rc::clone(&fonts),
            chrome_fonts: fonts,
            card_fonts: CardFonts {
                code: Rc::new(Fonts::new(CODE_FACE).unwrap()),
                strong: Rc::new(Fonts::new(BUTTON_FACE).unwrap()),
            },
        }
    }

    fn dispatch_pending() -> usize {
        let mut message = MSG::default();
        let mut dispatched = 0;

        while dispatched < MESSAGE_LIMIT && unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
            dispatched += 1;
        }

        dispatched
    }

    #[derive(Default)]
    pub struct SharedSettings(pub RefCell<Settings>);

    impl SettingsStore for SharedSettings {
        fn load(&self) -> Settings {
            self.0.borrow().clone()
        }

        fn save(&self, settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            self.0.replace(settings.clone());

            Ok(())
        }
    }

    struct Bench {
        window: HWND,
        content: &'static SettingsWindow,
        store: Rc<SharedSettings>,
    }

    impl Bench {
        fn new(settings: Settings, tab: Tab) -> Bench {
            Bench::over(HWND::default(), settings, tab)
        }

        fn over(app_window: HWND, settings: Settings, tab: Tab) -> Bench {
            let store = Rc::new(SharedSettings(RefCell::new(settings)));
            let kit = Rc::new(CaptureKit { settings: store.clone(), ..kit() });

            Bench::with(app_window, kit, store, tab)
        }

        fn with(app_window: HWND, kit: Rc<CaptureKit>, store: Rc<SharedSettings>, tab: Tab) -> Bench {
            let _ = register_class();
            let fonts = Rc::clone(&kit.chrome_fonts);
            let content = SettingsWindow::new(app_window, kit, tab);
            let window = dialog::create(CLASS_NAME, "capta", content, fonts).unwrap();
            let content = dialog::content_of::<SettingsWindow>(window).unwrap();

            Bench { window, content, store }
        }

        fn pieces(&self) -> Vec<Piece> {
            self.content.pieces(dialog::scale_of(self.window), self.content.kit.chrome_fonts.as_ref())
        }

        fn center_of(&self, control: Control) -> LPARAM {
            let center = area_of(&self.pieces(), control).unwrap().center();

            LPARAM((center.y << 16 | center.x) as isize)
        }

        fn key(&self, key: VIRTUAL_KEY) {
            unsafe { SendMessageW(self.window, WM_KEYDOWN, Some(WPARAM(key.0 as usize)), None) };
        }

        fn tab_from(&self, from: Option<Control>, to: Control) {
            let order = controls(&self.pieces());
            let place = |control: Control| order.iter().position(|candidate| *candidate == control).unwrap();
            let presses = from.map_or(place(to) + 1, |from| (place(to) + order.len() - place(from)) % order.len());

            for _ in 0..presses {
                self.key(VK_TAB);
            }
        }
    }

    unsafe extern "system" fn without_the_window_hotkey(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            RESUME_HOTKEYS => LRESULT(0b0100),
            _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
    }

    pub fn app_window_with(procedure: Procedure) -> HWND {
        let (kind, plain) = (w!("STATIC"), WINDOW_EX_STYLE::default());
        let window =
            unsafe { CreateWindowExW(plain, kind, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap() };

        unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, procedure as usize as isize) };

        window
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = unsafe { DestroyWindow(self.window) };
        }
    }

    #[test]
    fn the_file_name_shows_from_its_first_letter_once_the_field_is_placed() {
        let bench = Bench::new(Settings::default(), Tab::Saving);
        let edit = bench.content.field.get().unwrap().edit;
        let first_letter = unsafe { SendMessageW(edit, POSITION_OF_LETTER, Some(WPARAM(0)), None) };

        assert!(point_from(LPARAM(first_letter.0)).x >= 0);
    }

    #[test]
    fn only_a_press_that_starts_in_the_window_chooses_a_tab() {
        let bench = Bench::new(Settings::default(), Tab::General);
        let at = bench.center_of(Control::Tab(Tab::Saving));
        let send = |id: u32| unsafe { SendMessageW(bench.window, id, None, Some(at)) };

        send(WM_LBUTTONUP);
        let after_the_release = bench.content.view.borrow().tab;
        send(WM_LBUTTONDOWN);
        send(WM_LBUTTONUP);

        assert_eq!([after_the_release, bench.content.view.borrow().tab], [Tab::General, Tab::Saving]);
    }

    #[derive(Default)]
    pub struct OnePart {
        pub status: Cell<Option<PartStatus>>,
        times_asked: Cell<usize>,
    }

    impl ReaderInstaller for OnePart {
        fn statuses(&self) -> Vec<PartStatus> {
            self.times_asked.set(self.times_asked.get() + 1);

            vec![self.status.get().unwrap_or(PartStatus::Missing)]
        }

        fn download(&self, _part: usize) {
            self.status.set(Some(PartStatus::Downloading(43)));
        }

        fn cancel(&self) {
            self.status.set(None);
        }

        fn remove(&self, _part: usize) {
            self.status.set(None);
        }
    }

    #[test]
    fn the_text_tab_follows_a_download_until_it_ends_and_the_others_never_ask() {
        let reader = Rc::new(OnePart::default());
        let kit = Rc::new(CaptureKit { reader: reader.clone(), ..kit() });
        let bench = Bench::with(HWND::default(), kit, Rc::default(), Tab::General);
        let shows = |state: &str| {
            bench.pieces().iter().any(|piece| matches!(&piece.look, Look::Text(text, _) if text == state))
        };
        let tick = || unsafe { SendMessageW(bench.window, WM_TIMER, Some(WPARAM(READER_TIMER)), None) };
        let is_following = || unsafe { KillTimer(Some(bench.window), READER_TIMER) }.is_ok();
        bench.pieces();
        let asked_before = reader.times_asked.get();
        bench.content.activate(bench.window, Control::Tab(Tab::Text));
        let at_rest = is_following();
        bench.content.activate(bench.window, Control::ReaderPart(READER));
        let downloading = (shows("Baixando, 43%"), is_following());
        reader.status.set(Some(PartStatus::Installed));
        tick();

        assert_eq!((asked_before, at_rest), (0, false));
        assert_eq!(downloading, (true, true));
        assert_eq!((shows("Pronto"), is_following()), (true, false));
    }

    #[test]
    fn a_switch_keeps_what_another_window_changed() {
        let bench = Bench::new(Settings::default(), Tab::General);
        bench.store.0.borrow_mut().hotkeys = PRINT_SCREEN_HOTKEYS;
        bench.content.activate(bench.window, Control::Switch(Switch::Notifies));

        assert_eq!(bench.store.load().hotkeys, PRINT_SCREEN_HOTKEYS);
        assert!(!bench.store.load().notifies);
    }

    fn bench_with_copies(name: &str, copies: usize) -> (Bench, PathBuf) {
        let folder = std::env::temp_dir().join(format!("capta-test-asking-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        (0..copies).for_each(|copy| fs::write(folder.join(format!("{copy}.png")), b"picture").unwrap());
        let store = Rc::new(SharedSettings::default());
        let kept_copies = Rc::new(copies_in(folder.clone()));
        let kit = Rc::new(CaptureKit { settings: store.clone(), kept_copies, ..kit() });

        (Bench::with(HWND::default(), kit, store, Tab::Capturing), folder)
    }

    #[test]
    fn copies_go_only_after_the_second_press_and_anything_else_forgets_the_question() {
        let (bench, folder) = bench_with_copies("copies", 2);
        let copies = Control::Switch(Switch::KeepsCopies);
        let press = |control| bench.content.activate(bench.window, control);
        let asking = || bench.content.view.borrow().asking;
        let files = || fs::read_dir(&folder).unwrap().count();
        press(copies);
        let first = (asking(), bench.store.load().keeps_copies, files());
        press(Control::Switch(Switch::CapturesCursor));
        let forgotten = asking();
        press(copies);
        bench.key(VK_ESCAPE);
        let after_escape = (asking(), unsafe { IsWindow(Some(bench.window)) }.as_bool());
        press(copies);
        unsafe { SendMessageW(bench.window, WM_LBUTTONDOWN, None, Some(LPARAM(0))) };
        let after_a_press_elsewhere = asking();
        press(copies);
        unsafe { SendMessageW(bench.window, WM_LBUTTONDOWN, None, Some(bench.center_of(copies))) };
        unsafe { SendMessageW(bench.window, WM_LBUTTONUP, None, Some(bench.center_of(copies))) };
        let confirmed = (asking(), bench.store.load().keeps_copies, files());
        press(copies);
        let _ = fs::remove_dir_all(&folder);

        assert_eq!(first, (Some(Switch::KeepsCopies), true, 2));
        assert_eq!([forgotten, after_escape.0, after_a_press_elsewhere], [None; 3]);
        assert!(after_escape.1);
        assert_eq!(confirmed, (None, false, 0));
        assert_eq!((asking(), bench.store.load().keeps_copies), (None, true));
    }

    #[test]
    fn with_no_copy_kept_the_switch_turns_off_at_once_and_the_drawings_always_ask() {
        let (bench, folder) = bench_with_copies("nothing", 0);
        bench.content.activate(bench.window, Control::Switch(Switch::KeepsCopies));
        let copies = (bench.content.view.borrow().asking, bench.store.load().keeps_copies);
        bench.content.activate(bench.window, Control::Switch(Switch::KeepsDrawings));
        let drawings = (bench.content.view.borrow().asking, bench.store.load().keeps_drawings);
        let _ = fs::remove_dir_all(&folder);

        assert_eq!(copies, (None, false));
        assert_eq!(drawings, (Some(Switch::KeepsDrawings), true));
    }

    #[test]
    fn the_file_name_shows_the_tokens_of_the_language_and_is_kept_as_it_was() {
        let bench = Bench::new(Settings::default(), Tab::Saving);
        let shown = || bench.content.field.get().unwrap().text();
        let in_portuguese = shown();
        bench.content.activate(bench.window, Control::AddToken(Token::Time));
        let added = (shown(), bench.store.load().file_name);
        bench.content.activate(bench.window, Control::Reset(Field::FileName));
        bench.content.activate(bench.window, Control::Language(Language::English));

        assert_eq!(in_portuguese, "Captura {data} {hora}");
        assert_eq!(added, ("Captura {data} {hora}{hora}".into(), "Captura {date} {time}{time}".into()));
        assert_eq!((shown().as_str(), bench.store.load().file_name.as_str()), (DEFAULT_FILE_NAME, DEFAULT_FILE_NAME));
    }

    #[test]
    fn opening_on_the_about_tab_already_says_where_this_copy_is() {
        let bench = Bench::new(Settings::default(), Tab::About);

        assert!(!bench.content.view.borrow().about.this_copy.is_empty());
    }

    #[test]
    fn enter_in_the_file_name_presses_nothing_else() {
        let bench = Bench::new(Settings::default(), Tab::Saving);
        bench.tab_from(None, Control::Switch(Switch::AsksWhereToSave));
        bench.content.with_field(TextField::take_focus);
        bench.key(VK_RETURN);
        let typing = bench.store.load();
        leave_the_field(bench.window);
        bench.key(VK_RETURN);

        assert_eq!(typing, Settings::default());
        assert!(!bench.store.load().asks_where_to_save);
    }

    #[test]
    fn the_arrows_change_the_quality_and_its_reset_hands_the_focus_over() {
        let settings = Settings {
            format: ImageFormat::Jpeg,
            jpeg_quality: 70,
            ..Settings::default()
        };
        let bench = Bench::new(settings, Tab::Saving);
        let reset = Control::Reset(Field::JpegQuality);
        bench.tab_from(None, Control::JpegQuality);
        bench.key(VK_LEFT);
        let nudged = bench.store.load().jpeg_quality;
        bench.tab_from(Some(Control::JpegQuality), reset);
        bench.key(VK_RETURN);
        let restored = bench.store.load().jpeg_quality;
        bench.key(VK_RIGHT);

        assert_eq!([nudged, restored, bench.store.load().jpeg_quality], [65, 90, 95]);
    }

    #[test]
    fn dragging_the_quality_saves_it_once_the_button_is_released() {
        let settings = Settings { format: ImageFormat::Jpeg, ..Settings::default() };
        let bench = Bench::new(settings, Tab::Saving);
        let at = bench.center_of(Control::JpegQuality);
        let send = |id: u32, at: LPARAM| unsafe { SendMessageW(bench.window, id, None, Some(at)) };

        send(WM_LBUTTONDOWN, at);
        send(WM_MOUSEMOVE, LPARAM(at.0 & !0xFFFF));
        let while_dragging = bench.store.load().jpeg_quality;
        send(WM_LBUTTONUP, LPARAM(at.0 & !0xFFFF));

        assert_eq!([while_dragging, bench.store.load().jpeg_quality], [90, 10]);
    }

    #[test]
    fn a_reset_hotkey_takes_the_refusal_away() {
        let bench = Bench::new(Settings { hotkeys: PRINT_SCREEN_HOTKEYS, ..Settings::default() }, Tab::Hotkeys);
        let [from, to] = [PRINT_SCREEN_HOTKEYS[0], PRINT_SCREEN_HOTKEYS[1]];
        bench.content.change_hotkey(bench.window, HotkeyChange { index: 0, from, to });
        let taken = || bench.content.view.borrow().recording.taken(0, &PRINT_SCREEN_HOTKEYS);
        let refused = taken();
        bench.content.activate(bench.window, Control::Reset(Field::Hotkey(0)));

        assert_eq!(refused, [Some(Taken { hotkey: to, by: Taker::Capta(1) }), None, None, None, None]);
        assert_eq!(taken(), [None; 5]);
        assert_eq!(bench.store.load().hotkeys[0], DEFAULT_HOTKEYS[0]);
    }

    fn is_warning(piece: &Piece) -> bool {
        matches!(piece.look, Look::Text(_, TextStyle::Warning))
    }

    #[test]
    fn a_hotkey_taken_before_the_window_opens_is_marked_at_once() {
        let app_window = app_window_with(without_the_window_hotkey);
        let bench = Bench::over(app_window, Settings::default(), Tab::Hotkeys);
        let warnings: Vec<_> = bench.pieces().into_iter().filter(is_warning).map(|piece| piece.look).collect();
        let _ = unsafe { DestroyWindow(app_window) };

        assert!(
            matches!(&warnings[..], [Look::Text(warning, _)] if warning.ends_with("W está em uso por outro programa"))
        );
    }

    #[test]
    fn a_taken_hotkey_is_tried_again_when_the_window_comes_back() {
        let bench = Bench::new(Settings::default(), Tab::Hotkeys);
        let failures = || bench.content.view.borrow().hotkey_failures;
        let come_back = || unsafe { SendMessageW(bench.window, WM_ACTIVATE, Some(WPARAM(1)), None) };
        bench.content.view.borrow_mut().hotkey_failures = 0b0100;
        let marked = bench.pieces().into_iter().filter(is_warning).count();

        bench.content.view.borrow_mut().recording.start(0, DEFAULT_HOTKEYS[0]);
        come_back();
        let while_recording = failures();
        bench.content.view.borrow_mut().recording.stop();
        come_back();

        assert_eq!([marked, while_recording, failures()], [1, 0b0100, 0]);
        assert!(!bench.pieces().iter().any(is_warning));
    }

    #[test]
    #[ignore]
    fn the_pointer_leaving_the_window_does_not_flood_its_messages() {
        let bench = Bench::new(Settings::default(), Tab::General);
        dispatch_pending();

        unsafe { PostMessageW(Some(bench.window), WM_MOUSEMOVE, WPARAM(0), LPARAM(0)).unwrap() };

        assert!(dispatch_pending() < MESSAGE_LIMIT);
    }
}
