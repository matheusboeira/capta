use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey},
            WindowsAndMessaging::{
                ASFW_ANY, AllowSetForegroundWindow, CreateWindowExW, DestroyWindow, DispatchMessageW, FindWindowW,
                GetMessageW, HICON, HMENU, IsWindowVisible, KillTimer, MB_ICONERROR, MSG, MessageBoxW, PostMessageW,
                PostQuitMessage, RegisterWindowMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetTimer,
                TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_COPYDATA, WM_DESTROY,
                WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DRAWITEM, WM_ENTERIDLE, WM_HOTKEY, WM_INITMENUPOPUP, WM_LBUTTONUP,
                WM_MEASUREITEM, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

use super::{
    CaptureKit, PAUSE_HOTKEY, captures_window, copied_card, editor_window,
    messages::is_theme_change,
    overlay,
    recent_menu::RecentMenu,
    record_window, scroll_window, settings_window, video_editor_window, welcome_window,
    window_state::{self, Message},
};
use crate::{
    application::{
        delivery::is_announced,
        hotkey_recording::taken_warning,
        page::Tab,
        ports::{DeliveryFailure, Receipt},
        reader_page,
        update::{Installation, Lookup, UpdateFailure, Updates},
    },
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        picture::Picture,
        release::{Arrival, Release, UpdateStatus, Version},
        settings::{Hotkey, Hotkeys, Moment, NO_HOTKEY},
        texts::Texts,
    },
    infrastructure::{
        app_icon::AppIcon,
        clipboard, explorer, folder_picker, keys,
        popup_menu::{self, Menu},
        recorder::{
            self, EDITOR_NOT_OPENED, MICROPHONE_MISSING, RECORDING_ENDED, RECORDING_FAILED, RECORDING_STARTED,
            video_told_in,
        },
        screen_areas, screenshots,
        text_reader::ReadingText,
        theme,
        tray::{self, Recent},
        video_file,
    },
};

pub const PAUSE_HOTKEYS: u32 = WM_APP + 2;
pub const RESUME_HOTKEYS: u32 = WM_APP + 3;

const CAPTURE_REQUEST: u32 = WM_APP + 4;
const UPDATE_EVENT: u32 = WM_APP + 5;
const VERSION_QUERY: u32 = WM_APP + 20;
const MAKE_WAY: u32 = WM_APP + 21;
const MADE_WAY: LRESULT = LRESULT(1);
const KEEPS_ITS_PLACE: LRESULT = LRESULT(0);
const ANSWER_WAIT_MS: u32 = 5_000;
const CAPTURE_CLASSES: [PCWSTR; 3] = [overlay::CLASS_NAME, scroll_window::PANEL_CLASS, record_window::PANEL_CLASS];

pub enum MakingWay {
    Left,
    Stayed,
    NotAsked,
}

pub const GOES_ONLINE_BY_ITSELF: bool = !cfg!(debug_assertions);

const CLASS_NAME: PCWSTR = w!("capta.app");
const TITLE: PCWSTR = w!("capta");
const AREA_HOTKEY_ID: i32 = 1;
const SCREEN_HOTKEY_ID: i32 = 2;
const WINDOW_HOTKEY_ID: i32 = 3;
const RECORD_HOTKEY_ID: i32 = 4;
const PAUSE_PROBE_ID: i32 = 5;
const HOTKEY_IDS: [i32; 4] = [AREA_HOTKEY_ID, SCREEN_HOTKEY_ID, WINDOW_HOTKEY_ID, RECORD_HOTKEY_ID];
const TRAY_RETRY_TIMER: usize = 1;
const TRAY_RETRY_MS: u32 = 2000;
const COUNTDOWN_TIMER: usize = 2;
const COUNTDOWN_STEP_MS: u32 = 1000;
const UPDATE_TIMER: usize = 3;
const FIRST_UPDATE_CHECK_MS: u32 = 60 * 1000;
const UPDATE_CHECK_INTERVAL_MS: u32 = 24 * 60 * 60 * 1000;
const INSTALL_RETRY_TIMER: usize = 4;
const INSTALL_RETRY_MS: u32 = 5 * 60 * 1000;
const READING_TIMER: usize = 5;
const READING_STEP_MS: u32 = 15;
const READER_TIMER: usize = 6;
const FIRST_READER_TRY_MS: u32 = 3 * 1000;
const PICTURES_TIMER: usize = 7;
const PICTURES_STEP_MS: u32 = 15;
const RESTART_TIMER: usize = 8;
const RESTART_RETRY_MS: u32 = 30 * 1000;
const READER_RETRIES_MS: [u32; 3] = [5 * 60 * 1000, 60 * 60 * 1000, 24 * 60 * 60 * 1000];

type Delivery = std::result::Result<Receipt, DeliveryFailure>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Asker {
    Schedule,
    Tray,
    Settings,
}

#[derive(Clone)]
enum Announced {
    File(PathBuf),
    TakenHotkeys,
}

enum UpdateEvent {
    Found(Lookup, Asker),
    Installed(std::result::Result<(), UpdateFailure>, Asker),
}

struct App {
    taskbar_created: u32,
    kit: Rc<CaptureKit>,
    tray_icon: RefCell<Option<AppIcon>>,
    countdown: Cell<usize>,
    count_icon: RefCell<Option<AppIcon>>,
    recording_icon: RefCell<Option<AppIcon>>,
    announced: RefCell<Option<Announced>>,
    taken_hotkeys: RefCell<Option<String>>,
    updates: Arc<Updates>,
    update_events: Sender<UpdateEvent>,
    update_inbox: Receiver<UpdateEvent>,
    available: RefCell<Option<Release>>,
    update_status: Cell<UpdateStatus>,
    last_check: Cell<Option<Moment>>,
    installation: Cell<Installation>,
    reading: RefCell<Option<ReadingText>>,
    reader_tries: Cell<usize>,
    open_menu: RefCell<Weak<Menu>>,
    recent_menu: RefCell<RecentMenu>,
}

pub fn register_class() -> Result<()> {
    window_state::register_class(WNDCLASSEXW {
        lpfnWndProc: Some(app_proc),
        lpszClassName: CLASS_NAME,
        ..Default::default()
    })
}

pub fn create() -> Result<HWND> {
    let instance = unsafe { GetModuleHandleW(None)?.into() };

    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            TITLE,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

pub fn start(window: HWND, kit: CaptureKit, updates: Updates, is_just_updated: bool) {
    let settings = kit.settings.load();
    let texts = kit.texts();
    let failures = register_hotkeys(window, &settings.hotkeys);
    let app = App::new(kit, updates);
    app.tray_icon.replace(AppIcon::at(screen_areas::scale_of_the_tray()).ok());
    app.taken_hotkeys.replace(taken_warning(failures, &settings.hotkeys, keys::compact_label, texts));

    if app.show_tray_icon(window).is_err() {
        unsafe { SetTimer(Some(window), TRAY_RETRY_TIMER, TRAY_RETRY_MS, None) };
    }

    if is_just_updated {
        tray::announce_updated(window, texts);
    }

    if GOES_ONLINE_BY_ITSELF {
        unsafe { SetTimer(Some(window), UPDATE_TIMER, FIRST_UPDATE_CHECK_MS, None) };
        unsafe { SetTimer(Some(window), READER_TIMER, FIRST_READER_TRY_MS, None) };
    }

    app.warn_of_taken_hotkeys(window);
    window_state::attach(window, app);
    recorder::recover_what_was_left(window, video_file::folder_of_recordings(&settings));
}

pub fn welcome(window: HWND) {
    let Some(kit) = capture_kit(window) else {
        return;
    };

    if let Err(error) = welcome_window::open(window, kit) {
        show_error(&error);
    }
}

pub fn ask_running_to_make_way() -> MakingWay {
    let Ok(running) = (unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) }) else {
        return MakingWay::NotAsked;
    };

    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };

    let Some(version) = answer_of(running, VERSION_QUERY).and_then(|packed| Version::from_packed(packed as u64)) else {
        return close_when_idle(running);
    };

    if version >= Version::of_this_build() {
        return MakingWay::NotAsked;
    }

    if is_capturing() || answer_of(running, MAKE_WAY) != Some(MADE_WAY.0 as usize) {
        return MakingWay::Stayed;
    }

    MakingWay::Left
}

fn close_when_idle(running: HWND) -> MakingWay {
    let is_busy = has_window_of(editor_window::CLASS_NAME) || is_capturing();

    if is_busy || unsafe { PostMessageW(Some(running), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_err() {
        return MakingWay::NotAsked;
    }

    MakingWay::Left
}

fn answer_of(window: HWND, message: u32) -> Option<usize> {
    let mut answer = 0;
    let sent = unsafe {
        SendMessageTimeoutW(window, message, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ANSWER_WAIT_MS, Some(&mut answer))
    };

    (sent.0 != 0).then_some(answer)
}

fn is_capturing() -> bool {
    CAPTURE_CLASSES.iter().any(|class| has_window_of(*class))
}

fn has_window_of(class: PCWSTR) -> bool {
    unsafe { FindWindowW(class, PCWSTR::null()) }.is_ok()
}

pub fn ask_running_to_capture() {
    let Ok(running) = (unsafe { FindWindowW(CLASS_NAME, PCWSTR::null()) }) else {
        return;
    };

    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = PostMessageW(Some(running), CAPTURE_REQUEST, WPARAM(0), LPARAM(0));
    }
}

pub fn announce(window: HWND, delivery: &std::result::Result<Receipt, DeliveryFailure>, texts: &'static Texts) {
    let Some(app) = window_state::state_of::<App>(window) else {
        return;
    };

    let receipt = delivery.as_ref().ok();
    receipt.and_then(Receipt::file).inspect(|saved| app.kit.recent_captures.remember_capture(saved));

    if !is_announced(delivery, app.kit.settings.load().notifies) || !tray::announce(window, delivery, texts) {
        return;
    }

    app.announced.replace(receipt.and_then(Receipt::shown_file).map(|file| Announced::File(file.to_path_buf())));
}

pub fn read_text(window: HWND, picture: Result<Picture>) {
    let Some(app) = window_state::state_of::<App>(window) else {
        return;
    };

    let Ok(Picture { image, .. }) = picture else {
        announce_failure(window, app.kit.texts().capture_failed, app.kit.texts());
        return;
    };

    copy_when_read(window, app.kit.text.start_reading(image));
}

pub fn copy_when_read(window: HWND, reading: ReadingText) {
    let Some(app) = window_state::state_of::<App>(window) else {
        return;
    };

    app.reading.replace(Some(reading));
    unsafe { SetTimer(Some(window), READING_TIMER, READING_STEP_MS, None) };
}

pub fn remember(window: HWND, receipt: &Receipt) {
    let app = window_state::state_of::<App>(window);
    let file = receipt.file();

    if let (Some(app), Some(file)) = (app, file) {
        app.kit.recent_captures.remember_capture(file);
    }
}

pub fn announce_failure(window: HWND, title: &'static str, texts: &'static Texts) {
    tray::announce_failure(window, title, texts);

    if let Some(app) = window_state::state_of::<App>(window) {
        app.announced.replace(None);
    }
}

pub fn installation(window: HWND) -> Installation {
    window_state::state_of::<App>(window).map(|app| app.installation.get()).unwrap_or_default()
}

pub fn update_status(window: HWND) -> UpdateStatus {
    window_state::state_of::<App>(window).map(|app| app.update_status.get()).unwrap_or_default()
}

pub fn last_check(window: HWND) -> Option<Moment> {
    window_state::state_of::<App>(window).and_then(|app| app.last_check.get())
}

pub fn open_captures(window: HWND) {
    if let Some(app) = window_state::state_of::<App>(window) {
        app.open_captures(window);
    }
}

pub fn check_updates_now(window: HWND) {
    if let Some(app) = window_state::state_of::<App>(window) {
        app.ask_for_update(window, Asker::Settings);
    }
}

pub fn install_available_update(window: HWND) {
    if let Some(app) = window_state::state_of::<App>(window) {
        app.install_update(window, Asker::Settings);
    }
}

pub fn copy_again(window: HWND, kit: &CaptureKit, file: &Path) -> Option<Picture> {
    let texts = kit.texts();

    let Ok(picture) = kit.capture_in(file) else {
        announce_failure(window, texts.reopen_failed, texts);
        return None;
    };

    let Image { width, height, .. } = picture.image;
    let delivery = kit.clipboard_as_is.deliver(&picture, Rect::sized(Point::default(), Size { width, height }));
    announce(window, &delivery, texts);

    delivery.is_ok().then_some(picture)
}

pub fn pin_pasted_image(window: HWND) {
    if let Some(app) = window_state::state_of::<App>(window) {
        app.pin_pasted_image(window);
    }
}

pub fn capture_kit(window: HWND) -> Option<Rc<CaptureKit>> {
    window_state::state_of::<App>(window).map(|app| Rc::clone(&app.kit))
}

pub fn preview(window: HWND, kit: &CaptureKit, file: &Path, area: Rect) {
    reopen(window, kit, kit.capture_in(file), |picture| kit.previews.deliver(picture, area));
}

pub fn draw_on(window: HWND, kit: &CaptureKit, file: &Path, area: Rect) {
    reopen(window, kit, kit.capture_in(file), |picture| kit.previews_to_draw.deliver(picture, area));
}

fn reopen(window: HWND, kit: &CaptureKit, capture: Result<Picture>, deliver: impl FnOnce(&Picture) -> Delivery) {
    let texts = kit.texts();

    let Ok(picture) = capture else {
        announce_failure(window, texts.reopen_failed, texts);
        return;
    };

    announce(window, &deliver(&picture), texts);
}

pub fn shows_a_window() -> bool {
    screen_areas::thread_windows().iter().any(|window| unsafe { IsWindowVisible(*window) }.as_bool())
}

pub fn pump_messages() {
    pump_messages_while(|| true);
}

pub fn pump_messages_while(goes_on: impl Fn() -> bool) {
    let mut message = MSG::default();

    while goes_on() && unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        let leaves_a_field =
            [settings_window::forward_key, captures_window::forward_key, video_editor_window::forward_key]
                .iter()
                .any(|forward| forward(&message));

        if leaves_a_field {
            continue;
        }

        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub fn show_error(error: &Error) {
    unsafe { MessageBoxW(None, &HSTRING::from(error.message()), TITLE, MB_ICONERROR) };
}

unsafe extern "system" fn app_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    window_state::dispatch(message, |app: &App| app.handle(window, id, wparam, lparam))
}

impl App {
    fn new(kit: CaptureKit, updates: Updates) -> App {
        let (update_events, update_inbox) = mpsc::channel();

        App {
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            kit: Rc::new(kit),
            tray_icon: RefCell::default(),
            countdown: Cell::new(0),
            count_icon: RefCell::default(),
            recording_icon: RefCell::default(),
            announced: RefCell::default(),
            taken_hotkeys: RefCell::default(),
            updates: Arc::new(updates),
            update_events,
            update_inbox,
            available: RefCell::default(),
            update_status: Cell::new(UpdateStatus::Unknown),
            last_check: Cell::new(None),
            installation: Cell::default(),
            reading: RefCell::default(),
            reader_tries: Cell::new(0),
            open_menu: RefCell::default(),
            recent_menu: RefCell::default(),
        }
    }

    fn handle(&self, window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_HOTKEY if wparam.0 as i32 == RECORD_HOTKEY_ID => self.record(window),
            WM_HOTKEY => self.capture(window, preset_for(wparam.0 as i32)),
            tray::TRAY_MESSAGE => self.on_tray(window, lparam.0 as u32),
            WM_SETTINGCHANGE if is_theme_change(lparam) => theme::use_for_menus(theme::system_theme()),
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => self.fit_tray_icon(window),
            CAPTURE_REQUEST => self.capture(window, None),
            PAUSE_HOTKEYS => unregister_hotkeys(window),
            RESUME_HOTKEYS => return Some(LRESULT(self.resume_hotkeys(window) as isize)),
            VERSION_QUERY => return Some(LRESULT(Version::of_this_build().packed() as isize)),
            MAKE_WAY => return Some(make_way(window)),
            WM_MEASUREITEM => return popup_menu::measure(lparam),
            WM_DRAWITEM => return popup_menu::draw(lparam),
            WM_ENTERIDLE => return popup_menu::frame_open_menus(),
            WM_INITMENUPOPUP => self.read_recent_pictures(window, HMENU(wparam.0 as _)),
            WM_TIMER if wparam.0 == PICTURES_TIMER => self.show_recent_pictures(window),
            WM_COMMAND if wparam.0 as i32 == tray::UPDATE_COMMAND => self.update(window),
            WM_TIMER if wparam.0 == TRAY_RETRY_TIMER => self.retry_tray_icon(window),
            WM_TIMER if wparam.0 == COUNTDOWN_TIMER => self.count_down(window),
            WM_TIMER if wparam.0 == UPDATE_TIMER => self.check_for_update(window),
            WM_TIMER if wparam.0 == INSTALL_RETRY_TIMER => self.install_by_itself(window),
            WM_TIMER if wparam.0 == RESTART_TIMER => self.restart_when_idle(window),
            WM_TIMER if wparam.0 == READING_TIMER => self.copy_what_was_read(window),
            WM_TIMER if wparam.0 == READER_TIMER => self.bring_the_reader(window),
            UPDATE_EVENT => self.receive_update_events(window),
            RECORDING_STARTED => self.show_recording(window),
            RECORDING_ENDED => self.stop_showing_recording(window),
            RECORDING_FAILED => self.report_a_failed_recording(window),
            MICROPHONE_MISSING => self.report(window, &Err(DeliveryFailure::NoMicrophone)),
            EDITOR_NOT_OPENED => announce_failure(window, self.kit.texts().video_editor.not_opened, self.kit.texts()),
            WM_COPYDATA => self.report_the_video(window, video_told_in(lparam)),
            WM_DESTROY => quit(window),
            _ if message == self.taskbar_created => self.retry_tray_icon(window),
            _ => return None,
        }

        Some(LRESULT(0))
    }

    fn show_tray_icon(&self, window: HWND) -> Result<()> {
        tray::add(window, self.resting_icon(), &self.resting_tooltip())
    }

    fn is_recording(&self) -> bool {
        self.recording_icon.borrow().is_some()
    }

    fn resting_icon(&self) -> Option<HICON> {
        let recording = self.recording_icon.borrow().as_ref().map(AppIcon::handle);

        recording.or_else(|| self.tray_icon.borrow().as_ref().map(AppIcon::handle))
    }

    fn resting_tooltip(&self) -> String {
        match self.is_recording() {
            true => self.kit.texts().recording_tooltip.into(),
            false => self.kit.tray_tooltip(),
        }
    }

    fn rest_the_tray(&self, window: HWND) {
        self.resting_icon().into_iter().for_each(|icon| tray::change_icon(window, icon));
        tray::retitle(window, &self.resting_tooltip());
    }

    fn retry_tray_icon(&self, window: HWND) {
        if self.show_tray_icon(window).is_ok() {
            let _ = unsafe { KillTimer(Some(window), TRAY_RETRY_TIMER) };
            self.warn_of_taken_hotkeys(window);
        }
    }

    fn warn_of_taken_hotkeys(&self, window: HWND) {
        let Some(warning) = self.taken_hotkeys.take() else {
            return;
        };

        if tray::announce_taken_hotkeys(window, &warning, self.kit.texts()) {
            self.announced.replace(Some(Announced::TakenHotkeys));
            return;
        }

        self.taken_hotkeys.replace(Some(warning));
    }

    fn resume_hotkeys(&self, window: HWND) -> usize {
        unregister_hotkeys(window);
        let hotkeys = self.kit.settings.load().hotkeys;
        let failures = register_hotkeys(window, &hotkeys);
        let is_pause_taken = is_pause_taken(window, hotkeys[PAUSE_HOTKEY]);
        tray::retitle(window, &self.resting_tooltip());

        failures | usize::from(is_pause_taken) << PAUSE_HOTKEY
    }

    fn capture(&self, window: HWND, preset: Option<Rect>) {
        self.stop_countdown(window);
        copied_card::leave();

        if overlay::open(window, Rc::clone(&self.kit), preset).is_err() {
            let texts = self.kit.texts();
            announce_failure(window, texts.capture_failed, texts);
        }
    }

    fn record(&self, window: HWND) {
        if record_window::start_or_stop() || overlay::record_now_or_when_picked() {
            return;
        }

        self.capture(window, None);
        overlay::record_when_picked();
    }

    fn on_tray(&self, window: HWND, event: u32) {
        match event {
            WM_LBUTTONUP => self.click_tray(window),
            WM_RBUTTONUP => self.show_menu(window),
            tray::BALLOON_CLICK => self.follow_announcement(window),
            _ => {}
        }
    }

    fn follow_announcement(&self, window: HWND) {
        let announced = self.announced.borrow().clone();

        match announced {
            Some(Announced::File(file)) => explorer::select_in_folder(&file),
            Some(Announced::TakenHotkeys) => self.open_settings(window, Tab::Hotkeys),
            None => {}
        }
    }

    fn show_menu(&self, window: HWND) {
        self.recent_menu.replace(RecentMenu::of(&self.kit, screenshots::now()));

        let menu = tray::menu_for(
            window,
            screen_areas::scale_under_cursor(),
            self.kit.texts(),
            &tray::TrayMenu {
                shortcuts: &self.kit.compact_shortcuts(),
                recent: self.recent_menu.borrow().captures(),
                recordings: self.recent_menu.borrow().recordings(),
                update: self.update_status.get(),
                has_image_to_paste: clipboard::has_image(),
                is_recording: self.is_recording(),
            },
        );

        let picked = self.pick_from_menu(menu);
        let _ = unsafe { KillTimer(Some(window), PICTURES_TIMER) };
        let recent = self.recent_menu.take();

        match picked {
            Ok(tray::CAPTURE_COMMAND) => self.capture(window, None),
            Ok(tray::SCREEN_COMMAND) => self.capture(window, screen_areas::monitor_under_cursor()),
            Ok(tray::WINDOW_COMMAND) => self.capture(window, screen_areas::last_active_window()),
            Ok(tray::SETTINGS_COMMAND) => self.open_settings(window, Tab::General),
            Ok(tray::CAPTURES_COMMAND) => self.open_captures(window),
            Ok(tray::PASTE_COMMAND) => self.pin_pasted_image(window),
            Ok(tray::OPEN_COMMAND) => self.pin_opened_image(window),
            Ok(tray::RECORD_COMMAND) => self.record(window),
            Ok(tray::EDIT_VIDEO_COMMAND) => self.edit_a_video(window),
            Ok(tray::VIDEOS_COMMAND) => self.open_the_videos(window),
            Ok(tray::UPDATE_COMMAND) => self.update(window),
            Ok(tray::EXIT_COMMAND) => quit_unless_drawings_would_be_lost(window),
            Ok(command) => {
                self.start_countdown(window, tray::delay_of(command));
                self.open_recent(
                    window,
                    tray::recent_of(command).and_then(|picked| Some((picked, recent.file(picked)?))),
                );
            }
            Err(_) => {}
        }
    }

    fn read_recent_pictures(&self, window: HWND, menu: HMENU) {
        let open = self.open_menu.borrow().upgrade();

        if let Some(open) = open.filter(|open| open.has_submenu(menu)) {
            self.recent_menu.borrow().read_pictures(open.thumbnail_size());
            unsafe { SetTimer(Some(window), PICTURES_TIMER, PICTURES_STEP_MS, None) };
        }
    }

    fn show_recent_pictures(&self, window: HWND) {
        let menu = self.open_menu.borrow().upgrade();

        if menu.is_none_or(|menu| self.recent_menu.borrow().show_what_arrived(&menu)) {
            let _ = unsafe { KillTimer(Some(window), PICTURES_TIMER) };
        }
    }

    fn open_the_videos(&self, window: HWND) {
        let texts = self.kit.texts();
        let folder = video_file::folder_of_recordings(&self.kit.settings.load());

        if !folder.is_some_and(|folder| explorer::open_folder(&folder)) {
            announce_failure(window, texts.videos_not_opened, texts);
        }
    }

    fn pin_pasted_image(&self, window: HWND) {
        let texts = self.kit.texts();

        let Some(image) = clipboard::pasted_image(window) else {
            announce_failure(window, texts.nothing_to_paste, texts);
            return;
        };

        self.pin_in_the_middle(window, &Picture::from(image));
    }

    fn pin_opened_image(&self, window: HWND) {
        let texts = self.kit.texts();

        let Some(file) = folder_picker::pick_image_to_open(window) else {
            return;
        };

        let Ok(picture) = self.kit.capture_in(&file) else {
            announce_failure(window, texts.open_failed, texts);
            return;
        };

        self.pin_in_the_middle(window, &picture);
    }

    fn edit_a_video(&self, window: HWND) {
        let texts = self.kit.texts();
        let work_area = screen_areas::work_area_under_cursor().unwrap_or_default();
        let folder = video_file::folder_of_recordings(&self.kit.settings.load());

        let Some(file) = folder_picker::pick_video_to_open(window, folder.as_deref()) else {
            return;
        };

        if video_editor_window::open_file(&self.kit.video, &file, work_area).is_err() {
            announce_failure(window, texts.video_editor.not_opened, texts);
        }
    }

    fn pin_in_the_middle(&self, window: HWND, picture: &Picture) {
        let texts = self.kit.texts();

        let Some(work_area) = screen_areas::work_area_under_cursor() else {
            announce_failure(window, texts.pin_failed, texts);
            return;
        };

        announce(window, &self.kit.previews.deliver(picture, work_area), texts);
    }

    fn pick_from_menu(&self, menu: Result<Menu>) -> Result<i32> {
        let menu = Rc::new(menu?);
        self.open_menu.replace(Rc::downgrade(&menu));

        Ok(menu.pick())
    }

    fn update(&self, window: HWND) {
        match self.update_status.get() {
            UpdateStatus::Available(_) => self.install_update(window, Asker::Tray),
            _ => self.ask_for_update(window, Asker::Tray),
        }
    }

    fn open_recent(&self, window: HWND, picked: Option<(Recent, &Path)>) {
        match picked {
            Some((Recent::Capture(_), file)) => self.copy_recent(window, file),
            Some((Recent::Recording(_), file)) => recorder::show_card_of(window, file),
            None => {}
        }
    }

    fn copy_recent(&self, window: HWND, file: &Path) {
        let place = screen_areas::work_area_under_cursor().unwrap_or_default();

        if let Some(picture) = copy_again(window, &self.kit, file) {
            copied_card::show(window, picture, place);
        }
    }

    fn click_tray(&self, window: HWND) {
        if self.countdown.get() > 0 {
            self.stop_countdown(window);
            return;
        }

        if self.is_recording() && record_window::start_or_stop() {
            return;
        }

        self.capture(window, None);
    }

    fn start_countdown(&self, window: HWND, seconds: Option<usize>) {
        let Some(seconds) = seconds else {
            return;
        };

        self.countdown.set(seconds);
        self.show_count(window);
        tray::retitle(window, self.kit.texts().cancel_countdown_tip);
        unsafe { SetTimer(Some(window), COUNTDOWN_TIMER, COUNTDOWN_STEP_MS, None) };
    }

    fn count_down(&self, window: HWND) {
        let left = self.countdown.get().saturating_sub(1);

        if left == 0 {
            self.capture(window, None);
            return;
        }

        self.countdown.set(left);
        self.show_count(window);
    }

    fn show_count(&self, window: HWND) {
        let Ok(icon) = AppIcon::counting(screen_areas::scale_of_the_tray(), self.countdown.get()) else {
            return;
        };

        tray::change_icon(window, icon.handle());
        self.count_icon.replace(Some(icon));
    }

    fn copy_what_was_read(&self, window: HWND) {
        let Some(read) = self.reading.borrow().as_ref().and_then(ReadingText::read) else {
            return;
        };

        let _ = unsafe { KillTimer(Some(window), READING_TIMER) };
        self.reading.replace(None);
        announce(window, &self.kit.text.copy(read), self.kit.texts());
    }

    fn stop_countdown(&self, window: HWND) {
        if self.countdown.replace(0) == 0 {
            return;
        }

        let _ = unsafe { KillTimer(Some(window), COUNTDOWN_TIMER) };
        self.rest_the_tray(window);
        self.count_icon.replace(None);
    }

    fn open_settings(&self, window: HWND, tab: Tab) {
        if let Err(error) = settings_window::open(window, Rc::clone(&self.kit), tab) {
            show_error(&error);
        }
    }

    fn open_captures(&self, window: HWND) {
        if let Err(error) = captures_window::open(window, Rc::clone(&self.kit)) {
            show_error(&error);
        }
    }

    fn check_for_update(&self, window: HWND) {
        unsafe { SetTimer(Some(window), UPDATE_TIMER, UPDATE_CHECK_INTERVAL_MS, None) };

        if !self.kit.settings.load().checks_updates {
            return;
        }

        self.in_background(window, |updates| UpdateEvent::Found(updates.check(), Asker::Schedule));
    }

    fn bring_the_reader(&self, window: HWND) {
        if !reader_page::bring_the_reader(self.kit.reader.as_ref()) {
            let _ = unsafe { KillTimer(Some(window), READER_TIMER) };
            return;
        }

        let tries = self.reader_tries.get();
        let wait = READER_RETRIES_MS[tries.min(READER_RETRIES_MS.len() - 1)];
        self.reader_tries.set(tries + 1);
        unsafe { SetTimer(Some(window), READER_TIMER, wait, None) };
        settings_window::refresh();
    }

    fn ask_for_update(&self, window: HWND, asker: Asker) {
        if self.update_status.get() == UpdateStatus::Checking {
            return;
        }

        self.show_update_status(UpdateStatus::Checking);
        self.in_background(window, move |updates| UpdateEvent::Found(updates.check(), asker));
    }

    fn show_update_status(&self, status: UpdateStatus) -> bool {
        self.update_status.set(status);

        if let Installation::Failed(_) = self.installation.get() {
            self.installation.set(Installation::Idle);
        }

        settings_window::refresh();
        let open_menu = self.open_menu.borrow().upgrade();

        open_menu.is_some_and(|menu| tray::show_in_the_menu(&menu, self.kit.texts(), status))
    }

    fn install_update(&self, window: HWND, asker: Asker) {
        match self.installation.get() {
            Installation::Downloading(_) => {}
            Installation::Waiting(_) => self.move_to_the_new_version(window, asker),
            Installation::Idle | Installation::Failed(_) => self.download_update(window, asker),
        }
    }

    fn download_update(&self, window: HWND, asker: Asker) {
        let Some(release) = self.available.borrow().clone() else {
            return;
        };

        if editor_window::warn_before_quitting() {
            return;
        }

        self.show_installation(Installation::Downloading(release.version));
        self.in_background(window, move |updates| UpdateEvent::Installed(updates.install(&release), asker));
    }

    fn move_to_the_new_version(&self, window: HWND, asker: Asker) {
        match asker {
            Asker::Schedule => self.restart_when_idle(window),
            Asker::Tray | Asker::Settings => self.restart_unless_drawings_would_be_lost(window),
        }
    }

    fn restart_unless_drawings_would_be_lost(&self, window: HWND) {
        let is_busy = self.countdown.get() != 0 || is_capturing() || editor_window::warn_before_quitting();

        match is_busy {
            true => self.wait_to_restart(window),
            false => self.restart(window),
        }
    }

    fn restart_when_idle(&self, window: HWND) {
        match self.is_idle() {
            true => self.restart(window),
            false => self.wait_to_restart(window),
        }
    }

    fn wait_to_restart(&self, window: HWND) {
        if let Installation::Downloading(version) = self.installation.get() {
            self.show_installation(Installation::Waiting(version));
        }

        unsafe { SetTimer(Some(window), RESTART_TIMER, RESTART_RETRY_MS, None) };
    }

    fn restart(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), RESTART_TIMER) };

        if !self.updates.restart() {
            self.fail_update(window, UpdateFailure::Replacement);
            return;
        }

        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    fn show_installation(&self, installation: Installation) {
        self.installation.set(installation);
        settings_window::refresh();
    }

    fn in_background(&self, window: HWND, work: impl FnOnce(&Updates) -> UpdateEvent + Send + 'static) {
        let (updates, events) = (Arc::clone(&self.updates), self.update_events.clone());
        let target = window.0 as isize;

        thread::spawn(move || {
            let _ = events.send(work(&updates));
            let _ = unsafe { PostMessageW(Some(HWND(target as _)), UPDATE_EVENT, WPARAM(0), LPARAM(0)) };
        });
    }

    fn receive_update_events(&self, window: HWND) {
        for event in self.update_inbox.try_iter() {
            match event {
                UpdateEvent::Found(Lookup::Newer(release), asker) => self.offer(window, release, asker),
                UpdateEvent::Found(Lookup::Current, asker) => {
                    self.settle(window, asker, UpdateStatus::Current, tray::announce_up_to_date)
                }
                UpdateEvent::Found(Lookup::Unreachable, asker) => {
                    let status = UpdateStatus::after_a_failed_check(self.available.borrow().as_ref());
                    self.settle(window, asker, status, tray::announce_check_failure)
                }
                UpdateEvent::Installed(Ok(()), asker) => self.move_to_the_new_version(window, asker),
                UpdateEvent::Installed(Err(failure), _) => self.fail_update(window, failure),
            }
        }
    }

    fn settle(&self, window: HWND, asker: Asker, status: UpdateStatus, announce: fn(HWND, &'static Texts)) {
        self.last_check.set(Some(screenshots::now()));
        let is_in_the_menu = self.show_update_status(status);

        if asker == Asker::Tray && !is_in_the_menu {
            announce(window, self.kit.texts());
            self.announced.replace(None);
        }
    }

    fn offer(&self, window: HWND, release: Release, asker: Asker) {
        self.show_update_status(UpdateStatus::Available(release.version));
        self.available.replace(Some(release));

        if asker == Asker::Schedule {
            self.install_by_itself(window);
        }
    }

    fn install_by_itself(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), INSTALL_RETRY_TIMER) };
        let settings = self.kit.settings.load();

        match Arrival::of(settings.checks_updates && settings.installs_updates, self.is_idle()) {
            Arrival::Offer => {}
            Arrival::Wait => _ = unsafe { SetTimer(Some(window), INSTALL_RETRY_TIMER, INSTALL_RETRY_MS, None) },
            Arrival::Install => self.install_update(window, Asker::Schedule),
        }
    }

    fn is_idle(&self) -> bool {
        self.countdown.get() == 0 && !shows_a_window() && !is_capturing()
    }

    fn fail_update(&self, window: HWND, failure: UpdateFailure) {
        self.show_installation(Installation::Failed(failure));
        tray::announce_update_failure(window, failure, self.kit.texts());
        self.announced.replace(None);
    }

    fn show_recording(&self, window: HWND) {
        let Ok(icon) = AppIcon::recording(screen_areas::scale_of_the_tray()) else {
            return;
        };

        let earlier = self.recording_icon.replace(Some(icon));
        self.rest_the_tray(window);
        drop(earlier);
    }

    fn report(&self, window: HWND, delivery: &Delivery) {
        announce(window, delivery, self.kit.texts());
    }

    fn report_a_failed_recording(&self, window: HWND) {
        self.stop_showing_recording(window);
        self.report(window, &Err(DeliveryFailure::NotRecorded));
    }

    fn report_the_video(&self, window: HWND, video: Option<Receipt>) {
        video.into_iter().for_each(|video| self.report(window, &Ok(video)));
    }

    fn stop_showing_recording(&self, window: HWND) {
        let Some(icon) = self.recording_icon.take() else {
            return;
        };

        self.rest_the_tray(window);
        drop(icon);
    }

    fn fit_tray_icon(&self, window: HWND) {
        let scale = screen_areas::scale_of_the_tray();

        if self.tray_icon.borrow().as_ref().is_some_and(|icon| icon.fits(scale)) {
            return;
        }

        let Ok(icon) = AppIcon::at(scale) else {
            return;
        };

        let earlier = self.tray_icon.replace(Some(icon));
        self.rest_the_tray(window);
        drop(earlier);
    }
}

fn preset_for(hotkey: i32) -> Option<Rect> {
    match hotkey {
        SCREEN_HOTKEY_ID => screen_areas::monitor_under_cursor(),
        WINDOW_HOTKEY_ID => screen_areas::active_window(),
        _ => None,
    }
}

fn register_hotkeys(window: HWND, hotkeys: &Hotkeys) -> usize {
    let pairs = HOTKEY_IDS.into_iter().zip(hotkeys).enumerate();
    let failed = pairs.filter(|(_, (id, hotkey))| **hotkey != NO_HOTKEY && register(window, *id, **hotkey).is_err());

    failed.fold(0, |failures, (index, _)| failures | 1 << index)
}

fn is_pause_taken(window: HWND, hotkey: Hotkey) -> bool {
    if hotkey == NO_HOTKEY || record_window::is_open() {
        return false;
    }

    let is_taken = register(window, PAUSE_PROBE_ID, hotkey).is_err();
    let _ = unsafe { UnregisterHotKey(Some(window), PAUSE_PROBE_ID) };

    is_taken
}

fn register(window: HWND, id: i32, hotkey: Hotkey) -> Result<()> {
    unsafe { RegisterHotKey(Some(window), id, keys::modifiers_of(hotkey), hotkey.key.into()) }
}

fn unregister_hotkeys(window: HWND) {
    for id in HOTKEY_IDS {
        let _ = unsafe { UnregisterHotKey(Some(window), id) };
    }
}

fn make_way(window: HWND) -> LRESULT {
    if is_capturing() || editor_window::warn_before_quitting() {
        return KEEPS_ITS_PLACE;
    }

    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };

    MADE_WAY
}

fn quit_unless_drawings_would_be_lost(window: HWND) {
    if !editor_window::warn_before_quitting() {
        let _ = unsafe { DestroyWindow(window) };
    }
}

fn quit(window: HWND) {
    record_window::save_before_quitting();
    tray::remove(window);
    unsafe { PostQuitMessage(0) };
}

#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

    use super::*;
    use crate::{
        application::ports::ExecutableSwap,
        domain::{geometry::Rect, reader_parts::PartStatus},
        infrastructure::{
            executable_swap::RunningExecutable, last_update::LastUpdate, signature::PublishedKey,
            text_reader::tests::keep_the_windows_reader_loaded,
        },
        interface::{
            editor_window::tests::unsaved_editor,
            floating_window::create_layered_window,
            settings_window::tests::{OnePart, kit},
        },
    };

    struct CountedRestarts(Arc<AtomicUsize>);

    impl ExecutableSwap for CountedRestarts {
        fn replace(&self, _executable: &[u8]) -> bool {
            true
        }

        fn restart(&self) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed);

            true
        }
    }

    fn hidden_app(kit: CaptureKit) -> HWND {
        hidden_app_with(kit, RunningExecutable)
    }

    fn hidden_app_with(kit: CaptureKit, swap: impl ExecutableSwap + 'static) -> HWND {
        let version = Version::of_this_build();
        let updates =
            Updates::new(Box::new(LastUpdate), Box::new(PublishedKey), Box::new(swap), Box::new(LastUpdate), version);
        let _ = register_class();
        let window = create().unwrap();
        window_state::attach(window, App::new(kit, updates));

        window
    }

    #[test]
    fn a_missing_reader_is_tried_again_until_it_is_there() {
        let reader = Rc::new(OnePart::default());
        let window = hidden_app(CaptureKit { reader: reader.clone(), ..kit() });

        let after_a_try = |status: Option<PartStatus>| {
            reader.status.set(status);
            unsafe { SendMessageW(window, WM_TIMER, Some(WPARAM(READER_TIMER)), None) };
            let will_try_again = unsafe { KillTimer(Some(window), READER_TIMER) }.is_ok();

            (reader.status.get(), will_try_again)
        };

        let coming = Some(PartStatus::Downloading(43));
        let tries = [None, Some(PartStatus::NotDownloaded), coming, Some(PartStatus::NotDownloaded), None];
        let tried = tries.map(after_a_try);
        let there = after_a_try(Some(PartStatus::Installed));
        unsafe { DestroyWindow(window) }.unwrap();

        assert_eq!(tried, [(coming, true); 5]);
        assert_eq!(there, (Some(PartStatus::Installed), false));
    }

    #[test]
    fn the_text_of_an_area_is_read_behind_and_told_when_it_is_ready() {
        keep_the_windows_reader_loaded();
        let window = hidden_app(kit());
        let app = window_state::state_of::<App>(window).unwrap();
        let is_reading = || app.reading.borrow().is_some();
        let too_wide = Image { width: 100_000, height: 1, bgra_pixels: vec![0; 100_000] };
        read_text(window, Ok(Picture::from(too_wide)));
        let was_reading = is_reading();
        pump_messages_while(is_reading);
        let is_still_asking = unsafe { KillTimer(Some(window), READING_TIMER) }.is_ok();
        unsafe { DestroyWindow(window) }.unwrap();

        assert_eq!((was_reading, is_still_asking), (true, false));
    }

    #[test]
    fn the_installer_asks_capta_to_leave_the_way_a_newer_copy_does() {
        let installer = include_str!("../../installer/capta.iss");
        let class = unsafe { CLASS_NAME.to_string() }.unwrap();

        assert!(installer.contains(&format!("#define AppWindow \"{class}\"")));
        assert!(installer.contains(&format!("#define MakeWay {MAKE_WAY}")));
        assert!(installer.contains(&format!("#define MadeWay {}", MADE_WAY.0)));
    }

    fn hidden_panel() -> HWND {
        let _ = record_window::register_classes();
        let place = Rect { left: 0, top: 0, right: 10, bottom: 10 };

        create_layered_window(record_window::PANEL_CLASS, place).unwrap()
    }

    fn assert_the_update_waits_for(in_the_way: HWND, asker: Asker) {
        let restarts = Arc::new(AtomicUsize::new(0));
        let window = hidden_app_with(kit(), CountedRestarts(restarts.clone()));
        let app = window_state::state_of::<App>(window).unwrap();
        let version = Version::of_this_build();
        app.installation.set(Installation::Downloading(version));
        app.update_events.send(UpdateEvent::Installed(Ok(()), asker)).unwrap();
        unsafe { SendMessageW(window, UPDATE_EVENT, None, None) };
        let while_it_is_open = (restarts.load(Ordering::Relaxed), app.installation.get());
        unsafe { DestroyWindow(in_the_way) }.unwrap();

        for _ in 0..500 {
            if restarts.load(Ordering::Relaxed) > 0 {
                break;
            }

            unsafe { SendMessageW(window, WM_TIMER, Some(WPARAM(RESTART_TIMER)), None) };
            thread::sleep(Duration::from_millis(10));
        }

        let is_still_waiting = unsafe { KillTimer(Some(window), RESTART_TIMER) }.is_ok();
        unsafe { DestroyWindow(window) }.unwrap();

        assert_eq!(while_it_is_open, (0, Installation::Waiting(version)));
        assert_eq!((restarts.load(Ordering::Relaxed), is_still_waiting), (1, false));
    }

    #[test]
    fn an_update_downloaded_during_a_capture_waits_for_its_end() {
        assert_the_update_waits_for(hidden_panel(), Asker::Schedule);
        assert_the_update_waits_for(hidden_panel(), Asker::Settings);
    }

    #[test]
    fn an_update_asked_by_hand_waits_for_the_drawings_started_while_it_came() {
        assert_the_update_waits_for(unsaved_editor(), Asker::Tray);
    }

    #[test]
    fn a_recording_panel_keeps_a_newer_capta_from_taking_over() {
        let panel = hidden_panel();
        let is_kept = is_capturing();
        unsafe { DestroyWindow(panel) }.unwrap();

        assert!(is_kept);
    }
}
