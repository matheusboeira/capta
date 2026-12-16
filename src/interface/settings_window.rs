use std::{cell::RefCell, env::current_exe, path::Path, rc::Rc};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::HDC,
        UI::{
            Input::KeyboardAndMouse::{
                ReleaseCapture, SetCapture, SetFocus, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
                VK_SPACE, VK_TAB, VK_UP,
            },
            WindowsAndMessaging::{
                DestroyWindow, FindWindowW, MB_ICONERROR, MSG, MessageBoxW, SendMessageW, SetWindowTextW, WA_INACTIVE,
                WM_ACTIVATE, WM_CAPTURECHANGED, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
                WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETTINGCHANGE,
                WM_SYSKEYDOWN, WM_SYSKEYUP,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use super::{
    CaptureKit,
    app_window::{self, PAUSE_HOTKEYS, RESUME_HOTKEYS},
    dialog,
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, is_theme_change, low_word, point_from},
    settings_painter::{Highlight, SettingsPainter, palette_for},
    text_field::{self, TEXT_CHANGED, TextField},
    window_state::{self, Message},
};
use crate::{
    application::{
        hotkey_recording::{HotkeyChange, HotkeyRecording, Keystroke, Recorded},
        page::{Control, Piece, Tab, area_of, control_at, controls},
        press::Press,
        settings_input::{Pointer, PointerChange, next_focus},
        settings_page::{About, PageState, Refusal, client_size, pieces, quality_at},
        update::UpdateFailure,
    },
    domain::{
        geometry::{Point, Rect, Scale},
        settings::{DEFAULT_FILE_NAME, DEFAULT_HOTKEYS, Field, Moment, Settings, file_name, nudged_quality},
        texts::{Texts, texts},
    },
    infrastructure::{
        explorer, folder_picker,
        fonts::{Fonts, HEADING_FACE},
        keys, other_copies,
        screenshots::{default_folder, now},
        startup,
        theme::{self, Theme},
        tray,
    },
};

const CLASS_NAME: PCWSTR = w!("capta.settings");
const FILE_NAME_LIMIT: usize = 120;
const EDIT_INSET: i32 = 10;
const STEP_DOWN: i32 = -1;
const STEP_UP: i32 = 1;

struct SettingsWindow {
    app_window: HWND,
    field: TextField,
    kit: Rc<CaptureKit>,
    heading_fonts: Fonts,
    press: Press<Control>,
    view: RefCell<View>,
}

struct View {
    texts: &'static Texts,
    scale: Scale,
    theme: Theme,
    tab: Tab,
    settings: Settings,
    starts_with_windows: bool,
    pointer: Pointer,
    focused: Option<Control>,
    is_sliding: bool,
    recording: HotkeyRecording,
    example_moment: Moment,
    default_folder: String,
    about: About,
}

pub fn register_class() -> Result<()> {
    dialog::register_procedure(CLASS_NAME, settings_proc)
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>) -> Result<()> {
    if dialog::bring_forward(CLASS_NAME) {
        return Ok(());
    }

    let texts = kit.texts();
    let window = dialog::create_window(CLASS_NAME, texts.settings_title)?;
    let attached = attach(window, app_window, kit, texts);

    if attached.is_err() {
        let _ = unsafe { DestroyWindow(window) };
        return attached;
    }

    dialog::show(window);

    Ok(())
}

pub fn refresh() {
    if let Ok(window) = unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) } {
        dialog::invalidate(window);
    }
}

pub fn forward_key(message: &MSG) -> bool {
    text_field::forward_key(message, CLASS_NAME)
}

fn attach(window: HWND, app_window: HWND, kit: Rc<CaptureKit>, texts: &'static Texts) -> Result<()> {
    let field = TextField::create(window, FILE_NAME_LIMIT)?;
    let settings = kit.settings.load();
    field.write(&settings.file_name);

    let view = View {
        texts,
        scale: dialog::scale_of(window),
        theme: theme::system_theme(),
        tab: Tab::General,
        settings,
        starts_with_windows: startup::is_on(),
        pointer: Pointer::default(),
        focused: None,
        is_sliding: false,
        recording: HotkeyRecording::default(),
        example_moment: now(),
        default_folder: default_folder().map(|path| path.display().to_string()).unwrap_or_default(),
        about: About::default(),
    };

    let state = SettingsWindow {
        app_window,
        field,
        kit,
        heading_fonts: Fonts::new(HEADING_FACE)?,
        press: Press::default(),
        view: RefCell::new(view),
    };

    window_state::attach(window, state);

    let Some(state) = window_state::state_of::<SettingsWindow>(window) else {
        return Err(Error::empty());
    };

    state.fit(window);
    dialog::paint_title_bar(window, state.view.borrow().theme);

    Ok(())
}

unsafe extern "system" fn settings_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    window_state::dispatch(message, |state: &SettingsWindow| state.handle(window, id, wparam, lparam))
}

impl SettingsWindow {
    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT => self.paint(window),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => self.pointer_moved(window, point_from(lparam)),
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONDOWN => self.press(window, point_from(lparam)),
            WM_LBUTTONUP => self.release(window, point_from(lparam)),
            WM_CAPTURECHANGED => {
                self.stop_sliding(window);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if self.is_recording() => self.record(window, pressed(key_of(wparam))),
            WM_KEYUP | WM_SYSKEYUP if self.is_recording() => self.record(window, released(key_of(wparam))),
            WM_KEYDOWN => self.key(window, key_of(wparam)),
            WM_ACTIVATE if low_word(wparam.0) == WA_INACTIVE => self.stop_recording(window),
            WM_DESTROY => self.stop_recording(window),
            WM_CTLCOLOREDIT => return Some(text_field::color_for(HDC(wparam.0 as _), self.view.borrow().theme)),
            WM_COMMAND if wparam.0 >> 16 == TEXT_CHANGED => self.file_name_changed(window),
            WM_DPICHANGED => self.rescale(window, low_word(wparam.0), lparam),
            WM_SETTINGCHANGE if is_theme_change(lparam) => self.follow_theme(window),
            _ => return None,
        }

        Some(LRESULT(0))
    }

    fn pieces(&self) -> Vec<Piece> {
        let view = self.view.borrow();
        let folder = view.settings.folder.as_ref().map(|path| path.display().to_string());
        let folder = folder.unwrap_or_else(|| view.default_folder.clone());
        let stem = file_name(&view.settings.file_name, view.example_moment);
        let preview = format!("{stem}.{}", view.settings.format.extension());
        let hotkeys = view.settings.hotkeys.map(keys::keycaps);
        let refused = view.recording.refused();
        let refusal = refused.map(|change| Refusal { index: change.index, hotkey: keys::label(change.to) });

        let about = About {
            last_check: app_window::last_check(self.app_window),
            ..view.about.clone()
        };

        let state = PageState {
            tab: view.tab,
            settings: &view.settings,
            starts_with_windows: view.starts_with_windows,
            folder: &folder,
            preview: &preview,
            hotkeys: &hotkeys,
            recording: view.recording.current(),
            refusal,
            update: app_window::update_status(self.app_window),
            about: &about,
        };

        pieces(&state, view.texts, view.scale, self.kit.chrome_fonts.as_ref())
    }

    fn paint(&self, window: HWND) {
        let pieces = self.pieces();
        let view = self.view.borrow();

        let painter = SettingsPainter {
            fonts: &self.kit.chrome_fonts,
            heading_fonts: &self.heading_fonts,
            scale: view.scale,
            thumbnails: &[],
            palette: palette_for(view.theme),
        };

        let highlight = Highlight { hovered: view.pointer.hovered(), focused: view.focused };
        dialog::paint(window, &painter, &pieces, &highlight, client_size(view.scale));
    }

    fn fit(&self, window: HWND) {
        dialog::fit(window, client_size(self.view.borrow().scale));
        self.place_the_field();
    }

    fn place_the_field(&self) {
        let slot = area_of(&self.pieces(), Control::FileName);
        let scale = self.view.borrow().scale;
        self.field.show(slot.is_some());

        if let Some(slot) = slot {
            let inset = scale.px(EDIT_INSET);
            let text = Rect { left: slot.left + inset, right: slot.right - inset, ..slot };
            self.field.place(text, &self.kit.chrome_fonts, scale);
        }
    }

    fn pointer_moved(&self, window: HWND, at: Point) {
        if self.view.borrow().is_sliding {
            self.slide(window, at.x);
            return;
        }

        self.hover(window, at);
    }

    fn press(&self, window: HWND, at: Point) {
        self.view.borrow_mut().focused = None;
        let pressed = control_at(&self.pieces(), at);
        self.press.start(pressed);

        if pressed != Some(Control::JpegQuality) {
            return;
        }

        self.view.borrow_mut().is_sliding = true;
        unsafe { SetCapture(window) };
        self.slide(window, at.x);
    }

    fn slide(&self, window: HWND, x: i32) {
        let Some(slider) = area_of(&self.pieces(), Control::JpegQuality) else {
            return;
        };

        let quality = quality_at(slider, x, self.view.borrow().scale);
        self.view.borrow_mut().settings.jpeg_quality = quality;
        dialog::invalidate(window);
    }

    fn release(&self, window: HWND, at: Point) {
        if self.stop_sliding(window) {
            return;
        }

        self.click(window, at);
    }

    fn stop_sliding(&self, window: HWND) -> bool {
        let was_sliding = std::mem::take(&mut self.view.borrow_mut().is_sliding);

        if was_sliding {
            let _ = unsafe { ReleaseCapture() };
            let quality = self.view.borrow().settings.jpeg_quality;
            self.change(window, |settings| settings.jpeg_quality = quality);
        }

        was_sliding
    }

    fn nudge(&self, window: HWND, steps: i32) {
        if self.view.borrow().focused != Some(Control::JpegQuality) {
            return;
        }

        self.change(window, |settings| settings.jpeg_quality = nudged_quality(settings.jpeg_quality, steps));
    }

    fn hover(&self, window: HWND, at: Point) {
        let over = control_at(&self.pieces(), at);
        let change = self.view.borrow_mut().pointer.moved_over(over);
        self.follow_pointer(window, change);
    }

    fn leave(&self, window: HWND) {
        self.press.cancel();
        let change = self.view.borrow_mut().pointer.left();
        self.follow_pointer(window, change);
    }

    fn follow_pointer(&self, window: HWND, change: PointerChange) {
        if change.asks_for_leave_notice && ask_for_leave_notice(window).is_err() {
            self.view.borrow_mut().pointer.missed_leave_notice();
        }

        if change.repaints {
            dialog::invalidate(window);
        }
    }

    fn click(&self, window: HWND, at: Point) {
        self.stop_recording(window);

        let Some(control) = self.press.finish(control_at(&self.pieces(), at)) else {
            return;
        };

        self.activate(window, control);
    }

    fn key(&self, window: HWND, key: VIRTUAL_KEY) {
        match key {
            VK_ESCAPE => {
                let _ = unsafe { DestroyWindow(window) };
            }
            VK_TAB => self.move_focus(window, dialog::focus_step()),
            VK_RETURN | VK_SPACE => self.activate_focused(window),
            VK_LEFT | VK_DOWN => self.nudge(window, STEP_DOWN),
            VK_RIGHT | VK_UP => self.nudge(window, STEP_UP),
            _ => {}
        }
    }

    fn activate_focused(&self, window: HWND) {
        let Some(control) = self.view.borrow().focused else {
            return;
        };

        self.activate(window, control);
    }

    fn move_focus(&self, window: HWND, step: isize) {
        let order = controls(&self.pieces());
        let is_typing = self.field.has_focus();
        let current = [self.view.borrow().focused, Some(Control::FileName)][usize::from(is_typing)];
        let Some(control) = next_focus(&order, current, step) else {
            return;
        };

        self.view.borrow_mut().focused = Some(control);
        let target = [window, self.field.edit][usize::from(control == Control::FileName)];
        let _ = unsafe { SetFocus(Some(target)) };
        dialog::invalidate(window);
    }

    fn activate(&self, window: HWND, control: Control) {
        match control {
            Control::Tab(tab) => self.choose_tab(window, tab),
            Control::Language(language) => self.change(window, |settings| settings.language = language),
            Control::ChecksUpdates => {
                self.change(window, |settings| settings.checks_updates = !settings.checks_updates)
            }
            Control::CheckUpdates => app_window::check_updates_now(self.app_window),
            Control::InstallUpdate => app_window::install_available_update(self.app_window),
            Control::ShowsCopy => self.change(window, |settings| settings.shows_copy = !settings.shows_copy),
            Control::Notifies => self.change(window, |settings| settings.notifies = !settings.notifies),
            Control::RemembersArea => {
                self.change(window, |settings| settings.remembers_area = !settings.remembers_area)
            }
            Control::ShowsLoupe => self.change(window, |settings| settings.shows_loupe = !settings.shows_loupe),
            Control::CapturesCursor => {
                self.change(window, |settings| settings.captures_cursor = !settings.captures_cursor)
            }
            Control::DetectsElements => {
                self.change(window, |settings| settings.detects_elements = !settings.detects_elements)
            }
            Control::AllCaptures => app_window::open_captures(self.app_window),
            Control::KeepsCopies => self.toggle_keeping_copies(window),
            Control::AsksWhereToSave => {
                self.change(window, |settings| settings.asks_where_to_save = !settings.asks_where_to_save)
            }
            Control::Startup => self.toggle_startup(window),
            Control::Folder => self.pick_folder(window),
            Control::Format(format) => self.change(window, |settings| settings.format = format),
            Control::JpegQuality => {}
            Control::ShrinksZoomed => {
                self.change(window, |settings| settings.shrinks_zoomed = !settings.shrinks_zoomed)
            }
            Control::ColorFormat(format) => self.change(window, |settings| settings.color_format = format),
            Control::FileName => self.field.take_focus(),
            Control::AddToken(token) => self.field.insert(token.text()),
            Control::ChangeHotkey(index) => self.start_recording(window, index),
            Control::Reset(field) => self.reset(control, || self.restore(window, field)),
            Control::ResetStartup => self.reset(control, || self.toggle_startup(window)),
            Control::ShowThisCopy => {
                let _ = explorer::select_in_folder(Path::new(&self.view.borrow().about.this_copy));
            }
            Control::UpdateOlderCopy => self.update_older_copy(window),
            Control::PrintScreen
            | Control::CloseWindow
            | Control::CaptureNow
            | Control::Search
            | Control::Filter(_)
            | Control::DeleteAll
            | Control::Capture(_)
            | Control::CaptureAction(..) => {}
        }
    }

    fn about_for(&self, tab: Tab) -> About {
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

    fn update_older_copy(&self, window: HWND) {
        let Some(older) = self.view.borrow().about.older_copy.clone() else {
            return;
        };

        if other_copies::update(Path::new(&older.path)).is_err() {
            tray::announce_update_failure(self.app_window, UpdateFailure::Replacement, self.view.borrow().texts);
        }

        let about = self.about_for(Tab::About);
        self.view.borrow_mut().about = about;
        dialog::invalidate(window);
    }

    fn is_recording(&self) -> bool {
        self.view.borrow().recording.current().is_some()
    }

    fn start_recording(&self, window: HWND, index: usize) {
        let current = self.view.borrow().settings.hotkeys[index];
        self.view.borrow_mut().recording.start(index, current);

        unsafe {
            SendMessageW(self.app_window, PAUSE_HOTKEYS, None, None);
            let _ = SetFocus(Some(window));
        }

        dialog::invalidate(window);
    }

    fn stop_recording(&self, window: HWND) {
        if self.view.borrow_mut().recording.stop() {
            self.recording_stopped(window);
        }
    }

    fn recording_stopped(&self, window: HWND) {
        self.resume_hotkeys();
        dialog::invalidate(window);
    }

    fn resume_hotkeys(&self) -> usize {
        unsafe { SendMessageW(self.app_window, RESUME_HOTKEYS, None, None) }.0 as usize
    }

    fn record(&self, window: HWND, keystroke: Keystroke) {
        let recorded = self.view.borrow_mut().recording.take(keystroke);

        match recorded {
            Recorded::Ignored => {}
            Recorded::Cancelled => self.recording_stopped(window),
            Recorded::Chosen(change) => self.change_hotkey(window, change),
        }
    }

    fn change_hotkey(&self, window: HWND, change: HotkeyChange) {
        let is_taken = change.is_taken(&self.view.borrow().settings.hotkeys);

        if is_taken {
            self.view.borrow_mut().recording.refuse(change);
            self.recording_stopped(window);
            return;
        }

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
        let about = self.about_for(tab);
        self.view.borrow_mut().tab = tab;
        self.view.borrow_mut().about = about;

        if self.field.has_focus() {
            let _ = unsafe { SetFocus(Some(window)) };
        }

        self.place_the_field();
        dialog::invalidate(window);
    }

    fn reset(&self, reset: Control, restore: impl FnOnce()) {
        let after = next_focus(&controls(&self.pieces()), Some(reset), 1);
        restore();
        let mut view = self.view.borrow_mut();

        if view.focused == Some(reset) {
            view.focused = after;
        }
    }

    fn restore(&self, window: HWND, field: Field) {
        match field {
            Field::Hotkey(index) => self.reset_hotkey(window, index),
            Field::FileName => self.field.write(DEFAULT_FILE_NAME),
            Field::KeepsCopies => self.toggle_keeping_copies(window),
            _ => self.change(window, |settings| *settings = settings.with_default(field)),
        }
    }

    fn reset_hotkey(&self, window: HWND, index: usize) {
        let from = self.view.borrow().settings.hotkeys[index];
        self.change_hotkey(window, HotkeyChange { index, from, to: DEFAULT_HOTKEYS[index] });
    }

    fn toggle_keeping_copies(&self, window: HWND) {
        self.change(window, |settings| settings.keeps_copies = !settings.keeps_copies);
        self.kit.kept_copies.tidy();
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut Settings)) {
        let (saved, texts) = {
            let mut view = self.view.borrow_mut();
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

        self.view.borrow_mut().starts_with_windows = startup::is_on();
        dialog::invalidate(window);
    }

    fn pick_folder(&self, window: HWND) {
        let Some(folder) = folder_picker::pick_folder(window) else {
            return;
        };

        self.change(window, |settings| settings.folder = Some(folder));
    }

    fn file_name_changed(&self, window: HWND) {
        let typed = self.field.text();

        if typed == self.view.borrow().settings.file_name {
            return;
        }

        self.change(window, |settings| settings.file_name = typed);
    }

    fn follow_theme(&self, window: HWND) {
        let theme = theme::system_theme();
        self.view.borrow_mut().theme = theme;
        dialog::paint_title_bar(window, theme);
        dialog::invalidate(window);
        self.field.repaint();
    }

    fn rescale(&self, window: HWND, dpi: u32, lparam: LPARAM) {
        self.view.borrow_mut().scale = Scale::from_dpi(dpi as i32);
        dialog::take_suggested_place(window, lparam);
        self.place_the_field();
        dialog::invalidate(window);
    }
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

#[cfg(test)]
pub mod tests {
    use std::{
        path::{Path, PathBuf},
        sync::mpsc::{self, Receiver},
    };

    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PM_REMOVE, PeekMessageW, PostMessageW};

    use super::*;
    use crate::{
        application::{
            delivery::Destinations,
            ports::{
                AreaMemory, CaptureMemory, ChoiceMemory, DeliveryFailure, Destination, ElementFinder, FoundElement,
                Lines, Receipt, SettingsNotSaved, SettingsStore, WordReader,
            },
        },
        domain::{image::Image, toolbar::LastChoices},
        infrastructure::{fonts::CHROME_FACE, kept_copies::KeptCopies},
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

        fn forget_captures(&self, _files: &[PathBuf]) {}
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

    struct NoWords;

    impl WordReader for NoWords {
        fn read(&self, _picture: Image) -> Receiver<Lines> {
            mpsc::channel().1
        }
    }

    struct Nowhere;

    impl Destination for Nowhere {
        fn deliver(&self, _image: &Image, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
            Err(DeliveryFailure::NotSaved)
        }
    }

    pub fn kit() -> CaptureKit {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        CaptureKit {
            settings: Rc::new(DefaultSettings),
            recent_areas: Rc::new(NoArea),
            recent_captures: Rc::new(NoArea),
            kept_copies: Rc::new(KeptCopies::new(Rc::new(NoArea), Rc::new(DefaultSettings))),
            last_choices: Rc::new(NoArea),
            elements: Rc::new(NoElements),
            words: Rc::new(NoWords),
            destinations: Destinations {
                clipboard: Rc::new(Nowhere),
                text: Rc::new(Nowhere),
                file: Rc::new(Nowhere),
                color: Rc::new(Nowhere),
                pins: Rc::new(Nowhere),
                scrolling: Rc::new(Nowhere),
            },
            clipboard_as_is: Rc::new(Nowhere),
            previews: Rc::new(Nowhere),
            previews_to_draw: Rc::new(Nowhere),
            drawings: Rc::new(Nowhere),
            file_drag: Rc::new(Nowhere),
            text_fonts: Rc::clone(&fonts),
            chrome_fonts: fonts,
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

    #[test]
    fn the_file_name_shows_from_its_first_letter_once_the_field_is_placed() {
        let _ = register_class();
        let kit = kit();
        let texts = kit.texts();
        let window = dialog::create_window(CLASS_NAME, texts.settings_title).unwrap();
        attach(window, HWND::default(), Rc::new(kit), texts).unwrap();
        let state = window_state::state_of::<SettingsWindow>(window).unwrap();
        state.choose_tab(window, Tab::Saving);
        let first_letter = unsafe { SendMessageW(state.field.edit, POSITION_OF_LETTER, Some(WPARAM(0)), None) };
        unsafe { DestroyWindow(window).unwrap() };

        assert!(point_from(LPARAM(first_letter.0)).x >= 0);
    }

    #[test]
    fn only_a_press_that_starts_in_the_window_chooses_a_tab() {
        let _ = register_class();
        let kit = kit();
        let texts = kit.texts();
        let window = dialog::create_window(CLASS_NAME, texts.settings_title).unwrap();
        attach(window, HWND::default(), Rc::new(kit), texts).unwrap();
        let state = window_state::state_of::<SettingsWindow>(window).unwrap();
        let saving = area_of(&state.pieces(), Control::Tab(Tab::Saving)).unwrap().center();
        let at = LPARAM((saving.y << 16 | saving.x) as isize);
        let send = |id: u32| unsafe { SendMessageW(window, id, None, Some(at)) };

        send(WM_LBUTTONUP);
        let after_the_release = state.view.borrow().tab;
        send(WM_LBUTTONDOWN);
        send(WM_LBUTTONUP);
        let after_the_click = state.view.borrow().tab;
        unsafe { DestroyWindow(window).unwrap() };

        assert_eq!([after_the_release, after_the_click], [Tab::General, Tab::Saving]);
    }

    #[test]
    #[ignore]
    fn the_pointer_leaving_the_window_does_not_flood_its_messages() {
        register_class().unwrap();
        let kit = kit();
        let texts = kit.texts();
        let window = dialog::create_window(CLASS_NAME, texts.settings_title).unwrap();
        attach(window, HWND::default(), Rc::new(kit), texts).unwrap();
        dispatch_pending();

        unsafe { PostMessageW(Some(window), WM_MOUSEMOVE, WPARAM(0), LPARAM(0)).unwrap() };
        let dispatched = dispatch_pending();
        unsafe { DestroyWindow(window).unwrap() };

        assert!(dispatched < MESSAGE_LIMIT);
    }
}
