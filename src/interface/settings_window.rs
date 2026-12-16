use std::{
    cell::RefCell,
    env::current_exe,
    path::{Path, PathBuf},
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::{
                BeginPaint, BitBlt, DC_BRUSH, EndPaint, GetStockObject, HDC, InvalidateRect, PAINTSTRUCT, SRCCOPY,
                SetBkColor, SetDCBrushColor, SetTextColor,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
            Input::KeyboardAndMouse::{
                GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT,
                VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, FindWindowW, GetParent, GetWindowTextLengthW, GetWindowTextW,
                IDC_ARROW, LoadCursorW, MB_ICONERROR, MSG, MessageBoxW, MoveWindow, RegisterClassExW, SW_HIDE,
                SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowPos,
                SetWindowTextW, ShowWindow, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_CAPTURECHANGED,
                WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETFONT, WM_SETTINGCHANGE, WM_SYSKEYDOWN,
                WM_SYSKEYUP, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED,
                WS_SYSMENU, WS_TABSTOP,
            },
        },
    },
    core::{BOOL, Error, HSTRING, PCWSTR, Result, w},
};

use super::{
    CaptureKit,
    app_window::{self, PAUSE_HOTKEYS, RESUME_HOTKEYS},
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, is_theme_change, low_word, point_from},
    settings_painter::{Highlight, SettingsPainter, palette_for},
    window_state::{self, Message},
};
use crate::{
    application::{
        hotkey_recording::{HotkeyChange, HotkeyRecording, Keystroke, Recorded},
        ports::TextMeasure,
        settings_input::{Pointer, PointerChange, next_focus},
        settings_page::{
            About, CaptureAction, Control, PageState, Piece, RecentCapture, Refusal, Tab, area_of, client_size,
            control_at, controls, pieces, quality_at, thumbnail_size,
        },
        update::UpdateFailure,
    },
    domain::{
        geometry::{Point, Scale},
        image::Image,
        recent::{moment_label, size_label},
        settings::{DEFAULT_FILE_NAME, DEFAULT_HOTKEYS, Field, Moment, Settings, Token, file_name, nudged_quality},
        texts::{Texts, texts},
    },
    infrastructure::{
        app_icon::executable_icon,
        explorer, folder_picker,
        fonts::{Fonts, HEADING_FACE},
        frame::Frame,
        gdi::colorref,
        keys, other_copies,
        saved_captures::{self, SavedCapture},
        screen_areas,
        screenshots::{default_folder, now},
        startup,
        theme::{self, Theme},
        tray,
    },
};

const CLASS_NAME: PCWSTR = w!("capta.settings");
const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);
const EDIT_STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CHILD.0 | WS_TABSTOP.0 | AUTO_SCROLL_SIDEWAYS);
const AUTO_SCROLL_SIDEWAYS: u32 = 0x0080;
const SET_TEXT_LIMIT: u32 = 0x00C5;
const SELECT_TEXT: u32 = 0x00B1;
const REPLACE_SELECTION: u32 = 0x00C2;
const READ_SELECTION: u32 = 0x00B0;
const TEXT_CHANGED: u32 = 0x0300;
const FILE_NAME_LIMIT: usize = 120;
const EDIT_TEXT_SIZE: i32 = 13;
const EDIT_INSET: i32 = 10;
const LEAVING_KEYS: [VIRTUAL_KEY; 3] = [VK_TAB, VK_ESCAPE, VK_RETURN];
const FOCUS_STEPS: [isize; 2] = [1, -1];
const STEP_DOWN: i32 = -1;
const STEP_UP: i32 = 1;

struct SettingsWindow {
    app_window: HWND,
    edit: HWND,
    kit: Rc<CaptureKit>,
    heading_fonts: Fonts,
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
    recent: RecentShelf,
    about: About,
}

#[derive(Default)]
struct RecentShelf {
    files: Vec<PathBuf>,
    captures: Vec<RecentCapture>,
    thumbnails: Vec<Option<Image>>,
}

pub fn register_class() -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(settings_proc),
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        hIcon: executable_icon().unwrap_or_default(),
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>) -> Result<()> {
    if let Ok(existing) = unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) } {
        unsafe {
            let _ = ShowWindow(existing, SW_RESTORE);
            let _ = SetForegroundWindow(existing);
        }

        return Ok(());
    }

    let texts = kit.texts();
    let window = create_window(texts)?;
    let attached = attach(window, app_window, kit, texts);

    if attached.is_err() {
        let _ = unsafe { DestroyWindow(window) };
        return attached;
    }

    show(window);

    Ok(())
}

pub fn refresh() {
    if let Ok(window) = unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) } {
        SettingsWindow::invalidate(window);
    }
}

pub fn forward_key(message: &MSG) -> bool {
    let is_leaving_key = LEAVING_KEYS.contains(&VIRTUAL_KEY(message.wParam.0 as u16));

    if message.message != WM_KEYDOWN || !is_leaving_key {
        return false;
    }

    let Ok(parent) = (unsafe { GetParent(message.hwnd) }) else {
        return false;
    };

    if unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) } != Ok(parent) {
        return false;
    }

    unsafe { SendMessageW(parent, WM_KEYDOWN, Some(message.wParam), Some(message.lParam)) };

    true
}

fn create_window(texts: &Texts) -> Result<HWND> {
    let work = screen_areas::work_area_under_cursor().unwrap_or_default();
    let center = Point {
        x: (work.left + work.right) / 2,
        y: (work.top + work.bottom) / 2,
    };

    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            &HSTRING::from(texts.settings_title),
            STYLE,
            center.x,
            center.y,
            0,
            0,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

fn attach(window: HWND, app_window: HWND, kit: Rc<CaptureKit>, texts: &'static Texts) -> Result<()> {
    let edit = create_edit(window)?;
    let settings = kit.settings.load();
    let file_name_text = HSTRING::from(settings.file_name.as_str());

    let view = View {
        texts,
        scale: Scale::from_dpi(unsafe { GetDpiForWindow(window) } as i32),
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
        recent: RecentShelf::default(),
        about: About::default(),
    };

    let state = SettingsWindow {
        app_window,
        edit,
        kit,
        heading_fonts: Fonts::new(HEADING_FACE)?,
        view: RefCell::new(view),
    };

    unsafe {
        SendMessageW(edit, SET_TEXT_LIMIT, Some(WPARAM(FILE_NAME_LIMIT)), None);
        SetWindowTextW(edit, &file_name_text)?;
    }

    caret_to_the_end(edit);

    window_state::attach(window, state);

    let Some(state) = window_state::state_of::<SettingsWindow>(window) else {
        return Err(Error::empty());
    };

    state.fit(window);
    paint_title_bar(window, state.view.borrow().theme);

    Ok(())
}

fn create_edit(parent: HWND) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            PCWSTR::null(),
            EDIT_STYLE,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

fn caret_to_the_end(edit: HWND) {
    let end = unsafe { GetWindowTextLengthW(edit) } as usize;
    unsafe { SendMessageW(edit, SELECT_TEXT, Some(WPARAM(end)), Some(LPARAM(end as isize))) };
}

fn scroll_to_the_caret_from_the_start(edit: HWND) {
    let (mut start, mut end) = (0_u32, 0_u32);
    let places = (WPARAM(&raw mut start as usize), LPARAM(&raw mut end as isize));

    unsafe {
        SendMessageW(edit, READ_SELECTION, Some(places.0), Some(places.1));
        SendMessageW(edit, SELECT_TEXT, Some(WPARAM(0)), Some(LPARAM(0)));
        SendMessageW(edit, SELECT_TEXT, Some(WPARAM(start as usize)), Some(LPARAM(end as isize)));
    }
}

fn paint_title_bar(window: HWND, theme: Theme) {
    let is_dark = BOOL::from(theme == Theme::Dark);
    let size = size_of::<BOOL>() as u32;
    let _ = unsafe { DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const is_dark).cast(), size) };
}

fn show(window: HWND) {
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }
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
            WM_CTLCOLOREDIT => return Some(self.color_field(HDC(wparam.0 as _))),
            WM_COMMAND if wparam.0 >> 16 == TEXT_CHANGED as usize => self.file_name_changed(window),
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
            captures: &view.recent.captures,
            update: app_window::update_status(self.app_window),
            about: &about,
        };

        pieces(&state, view.texts, view.scale, self.kit.chrome_fonts.as_ref())
    }

    fn paint(&self, window: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let pieces = self.pieces();
        let view = self.view.borrow();
        let size = client_size(view.scale);
        let painter = SettingsPainter {
            fonts: &self.kit.chrome_fonts,
            heading_fonts: &self.heading_fonts,
            scale: view.scale,
            thumbnails: &view.recent.thumbnails,
            palette: palette_for(view.theme),
        };
        let highlight = Highlight { hovered: view.pointer.hovered(), focused: view.focused };

        if let Ok(mut frame) = Frame::blank(size) {
            painter.paint(&mut frame, &pieces, &highlight);
            let _ = unsafe { BitBlt(dc, 0, 0, size.width, size.height, Some(frame.dc()), 0, 0, SRCCOPY) };
        }

        let _ = unsafe { EndPaint(window, &paint) };
    }

    fn fit(&self, window: HWND) {
        let scale = self.view.borrow().scale;
        let client = client_size(scale);
        let mut outer = RECT { left: 0, top: 0, right: client.width, bottom: client.height };
        let dpi = unsafe { GetDpiForWindow(window) };
        let _ = unsafe { AdjustWindowRectExForDpi(&mut outer, STYLE, false, WINDOW_EX_STYLE::default(), dpi) };
        let (width, height) = (outer.right - outer.left, outer.bottom - outer.top);
        let work = screen_areas::work_area_under_cursor().unwrap_or_default();
        let corner = Point {
            x: work.left + (work.width() - width) / 2,
            y: work.top + (work.height() - height) / 2,
        };
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(window, None, corner.x, corner.y, width, height, flags) };
        self.place_edit();
    }

    fn place_edit(&self) {
        let pieces = self.pieces();
        let view = self.view.borrow();
        let field = area_of(&pieces, Control::FileName);
        let font = self.kit.chrome_fonts.font(view.scale.px(EDIT_TEXT_SIZE));
        let line = self.kit.chrome_fonts.measure("Ag", view.scale.px(EDIT_TEXT_SIZE)).height;

        unsafe {
            SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            let _ = ShowWindow(self.edit, [SW_HIDE, SW_SHOW][usize::from(field.is_some())]);
        }

        let Some(field) = field else {
            return;
        };

        let inset = view.scale.px(EDIT_INSET);
        let top = field.top + (field.height() - line) / 2;
        let _ = unsafe { MoveWindow(self.edit, field.left + inset, top, field.width() - 2 * inset, line, true) };
        scroll_to_the_caret_from_the_start(self.edit);
    }

    fn invalidate(window: HWND) {
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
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

        if control_at(&self.pieces(), at) != Some(Control::JpegQuality) {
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
        Self::invalidate(window);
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
        let change = self.view.borrow_mut().pointer.left();
        self.follow_pointer(window, change);
    }

    fn follow_pointer(&self, window: HWND, change: PointerChange) {
        if change.asks_for_leave_notice && ask_for_leave_notice(window).is_err() {
            self.view.borrow_mut().pointer.missed_leave_notice();
        }

        if change.repaints {
            Self::invalidate(window);
        }
    }

    fn click(&self, window: HWND, at: Point) {
        self.stop_recording(window);
        let Some(control) = control_at(&self.pieces(), at) else {
            return;
        };

        self.activate(window, control);
    }

    fn key(&self, window: HWND, key: VIRTUAL_KEY) {
        match key {
            VK_ESCAPE => {
                let _ = unsafe { DestroyWindow(window) };
            }
            VK_TAB => self.move_focus(window, FOCUS_STEPS[usize::from(is_shift_held())]),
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
        let is_typing = unsafe { GetFocus() } == self.edit;
        let current = [self.view.borrow().focused, Some(Control::FileName)][usize::from(is_typing)];
        let Some(control) = next_focus(&order, current, step) else {
            return;
        };

        self.view.borrow_mut().focused = Some(control);
        let target = [window, self.edit][usize::from(control == Control::FileName)];
        let _ = unsafe { SetFocus(Some(target)) };
        Self::invalidate(window);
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
            Control::FileName => {
                let _ = unsafe { SetFocus(Some(self.edit)) };
            }
            Control::AddToken(token) => self.add_to_file_name(token),
            Control::ChangeHotkey(index) => self.start_recording(window, index),
            Control::Reset(field) => self.reset(control, || self.restore(window, field)),
            Control::ResetStartup => self.reset(control, || self.toggle_startup(window)),
            Control::ShowThisCopy => {
                let _ = explorer::select_in_folder(Path::new(&self.view.borrow().about.this_copy));
            }
            Control::UpdateOlderCopy => self.update_older_copy(window),
            Control::Capture(index) => self.preview_capture(window, index),
            Control::CaptureAction(index, CaptureAction::Copy) => self.copy_capture(index),
            Control::CaptureAction(index, CaptureAction::Reveal) => self.reveal_capture(index),
        }
    }

    fn recent_file(&self, index: usize) -> Option<PathBuf> {
        self.view.borrow().recent.files.get(index).cloned()
    }

    fn copy_capture(&self, index: usize) {
        let Some(file) = self.recent_file(index) else {
            return;
        };

        app_window::copy_again(self.app_window, &self.kit, &file);
    }

    fn preview_capture(&self, window: HWND, index: usize) {
        let (Some(file), Some(area)) = (self.recent_file(index), screen_areas::work_area_of(window)) else {
            return;
        };

        app_window::preview(self.app_window, &self.kit, &file, area);
    }

    fn reveal_capture(&self, index: usize) {
        let Some(file) = self.recent_file(index) else {
            return;
        };

        let _ = explorer::select_in_folder(&file);
    }

    fn shelf_for(&self, tab: Tab) -> RecentShelf {
        match tab {
            Tab::Recent => self.load_shelf(),
            _ => RecentShelf::default(),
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
        Self::invalidate(window);
    }

    fn load_shelf(&self) -> RecentShelf {
        let (texts, today) = (self.view.borrow().texts, now());
        let bounds = thumbnail_size(self.view.borrow().scale);
        let saved = self.kit.saved_captures();

        let label = |file: &PathBuf, found: &SavedCapture| RecentCapture {
            size: size_label(found.size),
            saved: moment_label(found.saved_at, today, texts),
            is_copy: self.kit.kept_copies.is_copy(file),
        };

        RecentShelf {
            captures: saved.iter().map(|(file, found)| label(file, found)).collect(),
            thumbnails: saved.iter().map(|(file, _)| saved_captures::thumbnail(file, bounds).ok()).collect(),
            files: saved.into_iter().map(|(file, _)| file).collect(),
        }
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

        Self::invalidate(window);
    }

    fn stop_recording(&self, window: HWND) {
        if self.view.borrow_mut().recording.stop() {
            self.recording_stopped(window);
        }
    }

    fn recording_stopped(&self, window: HWND) {
        self.resume_hotkeys();
        Self::invalidate(window);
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
        let (recent, about) = (self.shelf_for(tab), self.about_for(tab));
        self.view.borrow_mut().tab = tab;
        self.view.borrow_mut().recent = recent;
        self.view.borrow_mut().about = about;

        if unsafe { GetFocus() } == self.edit {
            let _ = unsafe { SetFocus(Some(window)) };
        }

        self.place_edit();
        Self::invalidate(window);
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
            Field::FileName => self.reset_file_name(),
            Field::KeepsCopies => self.toggle_keeping_copies(window),
            _ => self.change(window, |settings| *settings = settings.with_default(field)),
        }
    }

    fn reset_hotkey(&self, window: HWND, index: usize) {
        let from = self.view.borrow().settings.hotkeys[index];
        self.change_hotkey(window, HotkeyChange { index, from, to: DEFAULT_HOTKEYS[index] });
    }

    fn reset_file_name(&self) {
        let _ = unsafe { SetWindowTextW(self.edit, &HSTRING::from(DEFAULT_FILE_NAME)) };
        caret_to_the_end(self.edit);
    }

    fn add_to_file_name(&self, token: Token) {
        let text = HSTRING::from(token.text());

        unsafe {
            SendMessageW(self.edit, REPLACE_SELECTION, Some(WPARAM(1)), Some(LPARAM(text.as_ptr() as isize)));
            let _ = SetFocus(Some(self.edit));
        }
    }

    fn toggle_keeping_copies(&self, window: HWND) {
        self.change(window, |settings| settings.keeps_copies = !settings.keeps_copies);
        self.kit.kept_copies.tidy();
        let recent = self.load_shelf();
        self.view.borrow_mut().recent = recent;
    }

    fn change(&self, window: HWND, change: impl FnOnce(&mut Settings)) {
        let (saved, texts) = {
            let mut view = self.view.borrow_mut();
            change(&mut view.settings);
            view.texts = texts(view.settings.language);
            (self.kit.settings.save(&view.settings), view.texts)
        };

        self.retitle(window, texts);
        Self::invalidate(window);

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
        Self::invalidate(window);
    }

    fn pick_folder(&self, window: HWND) {
        let Some(folder) = folder_picker::pick_folder(window) else {
            return;
        };

        self.change(window, |settings| settings.folder = Some(folder));
    }

    fn file_name_changed(&self, window: HWND) {
        let length = unsafe { GetWindowTextLengthW(self.edit) } as usize;
        let mut text = vec![0u16; length + 1];
        let copied = unsafe { GetWindowTextW(self.edit, &mut text) } as usize;
        let typed = String::from_utf16_lossy(&text[..copied]);

        if typed == self.view.borrow().settings.file_name {
            return;
        }

        self.change(window, |settings| settings.file_name = typed);
    }

    fn color_field(&self, dc: HDC) -> LRESULT {
        let palette = palette_for(self.view.borrow().theme);

        unsafe {
            SetTextColor(dc, colorref(palette.text));
            SetBkColor(dc, colorref(palette.field));
            SetDCBrushColor(dc, colorref(palette.field));
            LRESULT(GetStockObject(DC_BRUSH).0 as isize)
        }
    }

    fn follow_theme(&self, window: HWND) {
        let theme = theme::system_theme();
        self.view.borrow_mut().theme = theme;
        paint_title_bar(window, theme);
        Self::invalidate(window);
        let _ = unsafe { InvalidateRect(Some(self.edit), None, true) };
    }

    fn rescale(&self, window: HWND, dpi: u32, lparam: LPARAM) {
        self.view.borrow_mut().scale = Scale::from_dpi(dpi as i32);
        let recent = self.shelf_for(self.view.borrow().tab);
        self.view.borrow_mut().recent = recent;
        let Some(suggested) = (unsafe { (lparam.0 as *const RECT).as_ref() }) else {
            return;
        };

        let (width, height) = (suggested.right - suggested.left, suggested.bottom - suggested.top);
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(window, None, suggested.left, suggested.top, width, height, flags) };
        self.place_edit();
        Self::invalidate(window);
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

fn is_shift_held() -> bool {
    unsafe { GetKeyState(VK_SHIFT.0.into()) < 0 }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PM_REMOVE, PeekMessageW, PostMessageW};

    use super::*;
    use crate::{
        application::{
            delivery::Destinations,
            ports::{
                AreaMemory, CaptureMemory, ChoiceMemory, DeliveryFailure, Destination, ElementFinder, FoundElement,
                Receipt, SettingsNotSaved, SettingsStore,
            },
        },
        domain::{
            geometry::{Point, Rect},
            image::Image,
            toolbar::LastChoices,
        },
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
    }

    struct Nowhere;

    impl Destination for Nowhere {
        fn deliver(&self, _image: &Image, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
            Err(DeliveryFailure::NotSaved)
        }
    }

    fn kit() -> CaptureKit {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        CaptureKit {
            settings: Rc::new(DefaultSettings),
            recent_areas: Rc::new(NoArea),
            recent_captures: Rc::new(NoArea),
            kept_copies: Rc::new(KeptCopies::new(Rc::new(NoArea), Rc::new(DefaultSettings))),
            last_choices: Rc::new(NoArea),
            elements: Rc::new(NoElements),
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
        let window = create_window(texts).unwrap();
        attach(window, HWND::default(), Rc::new(kit), texts).unwrap();
        let state = window_state::state_of::<SettingsWindow>(window).unwrap();
        state.choose_tab(window, Tab::Saving);
        let first_letter = unsafe { SendMessageW(state.edit, POSITION_OF_LETTER, Some(WPARAM(0)), None) };
        unsafe { DestroyWindow(window).unwrap() };

        assert!(point_from(LPARAM(first_letter.0)).x >= 0);
    }

    #[test]
    #[ignore]
    fn the_pointer_leaving_the_window_does_not_flood_its_messages() {
        register_class().unwrap();
        let kit = kit();
        let texts = kit.texts();
        let window = create_window(texts).unwrap();
        attach(window, HWND::default(), Rc::new(kit), texts).unwrap();
        dispatch_pending();

        unsafe { PostMessageW(Some(window), WM_MOUSEMOVE, WPARAM(0), LPARAM(0)).unwrap() };
        let dispatched = dispatch_pending();
        unsafe { DestroyWindow(window).unwrap() };

        assert!(dispatched < MESSAGE_LIMIT);
    }
}
