use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::SystemInformation::GetTickCount64,
        UI::{
            Input::KeyboardAndMouse::DragDetect,
            WindowsAndMessaging::{
                FindWindowW, KillTimer, SW_SHOWNOACTIVATE, SetTimer, ShowWindow, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MOUSEMOVE, WM_SETCURSOR, WM_TIMER, WNDCLASS_STYLES,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};

use super::{
    chrome_painter::ChromePainter,
    copied_card,
    dialog::{scale_of, vanish},
    floating_window::{Surface, create_layered_window, present, register, shadow_room},
    messages::{WM_MOUSELEAVE, ask_for_leave_notice, client_origin, cursor_position, point_from, show_cursor},
    record_window::RecordKit,
    video_editor_window,
    window_state::{self, Message},
};
use crate::{
    application::{
        ports::{EditOrder, FilmFacts, ShrinkJob, Shrinking, TextMeasure},
        press::Press,
        recording::clock,
        video_card::{BADGE_TEXT, RecordedVideo, Standing, VideoAction, VideoCard, VideoCopy},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        montage::Montage,
        settings::smaller_bytes,
        texts::{Texts, texts},
    },
    infrastructure::{
        clipboard, explorer, file_drag,
        frame::shrunk,
        recorder::{self, EDITOR_NOT_OPENED},
        saved_captures,
        screen_areas::{self, work_area_around},
        screenshots, theme, video_file,
    },
};

const CARD_CLASS: PCWSTR = w!("capta.video");
const COUNT_TIMER: usize = 1;
const COUNT_MS: u32 = 33;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));
const NO_CLASS_STYLE: WNDCLASS_STYLES = WNDCLASS_STYLES(0);

pub struct Recorded {
    pub path: PathBuf,
    pub area: Rect,
    pub size: Size,
    pub length: Duration,
    pub first_frame: Option<Image>,
    pub standing: Standing,
}

struct VideoWindow {
    kit: Rc<RecordKit>,
    area: Rect,
    scale: Scale,
    preview: Image,
    painter: ChromePainter,
    card: RefCell<VideoCard>,
    press: Press<VideoAction>,
    counted_at: Cell<u64>,
    job: RefCell<Option<Box<dyn ShrinkJob>>>,
}

pub fn register_class() -> Result<()> {
    register(CARD_CLASS, Some(card_proc), NO_CLASS_STYLE)
}

pub fn recover(kit: &Rc<RecordKit>) -> Result<()> {
    let settings = kit.settings.load();
    let folder = video_file::folder_of_recordings(&settings).ok_or_else(Error::empty)?;
    let mut newest = None;

    for path in video_file::recover_recordings(&folder) {
        newest = recorded_in(kit, path, Standing::Recovered).or(newest);
        newest.iter().for_each(|video| kit.recent.remember(&video.path, video.first_frame.as_ref()));
    }

    let recorded = newest.ok_or_else(Error::empty)?;
    let path = recorded.path.clone();

    if !show(kit, recorded, texts(settings.language)) {
        recorder::tell_of_the_recovered_video(kit.app_window, &path);
    }

    Ok(())
}

pub fn bring_back(kit: &Rc<RecordKit>, path: PathBuf) {
    let recorded = saved_captures::written_at(&path)
        .and_then(|saved_at| recorded_in(kit, path, Standing::Earlier { saved_at, today: screenshots::now() }));

    if !recorded.is_some_and(|recorded| bring_up(kit, recorded, texts(kit.settings.load().language))) {
        recorder::tell(kit.app_window, EDITOR_NOT_OPENED);
    }
}

fn recorded_in(kit: &RecordKit, path: PathBuf, standing: Standing) -> Option<Recorded> {
    let (facts, first_frame) = kit.video.studio.cover_of(&path)?;

    Some(Recorded {
        path,
        area: screen_areas::work_area_under_cursor().unwrap_or_default(),
        size: facts.size,
        length: Duration::from_millis(facts.length as u64),
        first_frame: Some(first_frame),
        standing,
    })
}

pub fn show(kit: &Rc<RecordKit>, recorded: Recorded, texts: &'static Texts) -> bool {
    kit.settings.load().shows_copy && bring_up(kit, recorded, texts)
}

fn bring_up(kit: &Rc<RecordKit>, recorded: Recorded, texts: &'static Texts) -> bool {
    leave();
    copied_card::leave();

    open(Rc::clone(kit), recorded, texts).is_ok()
}

pub fn leave() {
    if let Ok(card) = unsafe { FindWindowW(CARD_CLASS, PCWSTR::null()) } {
        vanish(card);
    }
}

fn open(kit: Rc<RecordKit>, recorded: Recorded, texts: &'static Texts) -> Result<()> {
    let work = work_area_around(recorded.area).unwrap_or(recorded.area);
    let window = create_layered_window(CARD_CLASS, Rect::sized(work.center(), Size::default()))?;
    let scale = scale_of(window);
    let first_frame = recorded.first_frame.unwrap_or_else(|| blank(recorded.area.size()));
    let picture = Size { width: first_frame.width, height: first_frame.height };
    let share = kit.settings.load().smaller_share;
    let bytes = std::fs::metadata(&recorded.path).map_or(0, |file| file.len());

    let video = RecordedVideo {
        bytes,
        smaller_bytes: smaller_bytes(bytes, share),
        smaller_share: share,
        path: recorded.path,
        size: recorded.size,
        length: recorded.length,
        standing: recorded.standing,
    };

    let clock_width = kit.fonts.measure(&clock(recorded.length), scale.px(BADGE_TEXT)).width;
    let card = VideoCard::new(video, picture, scale, texts, clock_width);
    let area = card.place_in(work);
    let painter = ChromePainter::new(Rc::clone(&kit.fonts), scale, theme::system_theme());

    let state = VideoWindow {
        preview: shrunk(&first_frame, card.picture().size())?,
        kit,
        area,
        scale,
        painter,
        card: RefCell::new(card),
        press: Press::default(),
        counted_at: Cell::new(unsafe { GetTickCount64() }),
        job: RefCell::new(None),
    };

    state.show(window);
    window_state::attach(window, state);
    let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
    unsafe { SetTimer(Some(window), COUNT_TIMER, COUNT_MS, None) };

    Ok(())
}

fn blank(size: Size) -> Image {
    Image {
        width: size.width.max(1),
        height: size.height.max(1),
        bgra_pixels: vec![0; (size.width.max(1) * size.height.max(1)) as usize],
    }
}

unsafe extern "system" fn card_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    if id == WM_LBUTTONDOWN {
        hold(window, point_from(lparam));
        drag_out(window, point_from(lparam));
        return LRESULT(0);
    }

    window_state::dispatch::<VideoWindow>(message, |card| card.handle(message))
}

fn hold(window: HWND, at: Point) {
    if let Some(card) = window_state::state_of::<VideoWindow>(window) {
        card.press.start(card.card.borrow().action_at(card.on_card(at)));
    }
}

fn drag_out(window: HWND, at: Point) {
    let state = window_state::state_of::<VideoWindow>(window);
    let is_dragged = |card: &&VideoWindow| {
        let shown = card.card.borrow();
        !shown.is_making() && shown.is_dragged_from(card.on_card(at))
    };

    let Some(card) = state.filter(is_dragged) else {
        return;
    };

    let file = card.card.borrow().file_in_hand().to_path_buf();
    let grabbed = at.translated(client_origin(window));

    if !unsafe { DragDetect(window, POINT { x: grabbed.x, y: grabbed.y }) }.as_bool() {
        return;
    }

    if file_drag::drag_file(&file) {
        window_state::close(window);
    }
}

impl VideoWindow {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let window = message.window;

        match message.id {
            WM_TIMER => self.tick(window),
            WM_MOUSEMOVE => self.point_at(window, Some(self.on_card(point_from(message.lparam)))),
            WM_MOUSELEAVE => self.leave(window),
            WM_LBUTTONUP => self.click(window, self.on_card(point_from(message.lparam))),
            WM_SETCURSOR => self.set_cursor(window),
            _ => None,
        }
    }

    fn tick(&self, window: HWND) -> Option<LRESULT> {
        let now = unsafe { GetTickCount64() };
        let elapsed = now.saturating_sub(self.counted_at.replace(now));
        self.follow_the_job(window);

        if self.card.borrow_mut().pass(elapsed as u32) {
            let _ = unsafe { KillTimer(Some(window), COUNT_TIMER) };
            window_state::close(window);
            return HANDLED;
        }

        self.show(window);

        HANDLED
    }

    fn follow_the_job(&self, window: HWND) {
        let state = self.job.borrow_mut().as_mut().map(|job| job.state());
        let mut card = self.card.borrow_mut();

        match state {
            None => {}
            Some(Shrinking::Working(done)) => card.advance(done),
            Some(Shrinking::Done(file)) => {
                self.job.replace(None);
                let bytes = std::fs::metadata(&file).map_or(0, |file| file.len());
                let is_copied = clipboard::copy_file(window, &file).is_ok();
                card.made(file, bytes, is_copied);
            }
            Some(Shrinking::Failed) => {
                self.job.replace(None);
                card.failed();
            }
        }
    }

    fn point_at(&self, window: HWND, at: Option<Point>) -> Option<LRESULT> {
        if at.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        if self.card.borrow_mut().point_at(at) {
            self.show(window);
        }

        HANDLED
    }

    fn leave(&self, window: HWND) -> Option<LRESULT> {
        self.press.cancel();

        self.point_at(window, None)
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        let cursor = self.card.borrow().cursor_at(self.on_card(cursor_position(window)));
        show_cursor(cursor);

        CURSOR_WAS_SET
    }

    fn click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let action = self.press.finish(self.card.borrow().action_at(at))?;

        match action {
            VideoAction::Shrink | VideoAction::MakeGif | VideoAction::Retry => self.start_making(action),
            VideoAction::Cancel => self.cancel(),
            VideoAction::CopyOriginal => self.copy_the_original(window),
            VideoAction::Folder => explorer::select_in_folder(self.card.borrow().file_in_hand()),
            VideoAction::Edit => {
                self.open_the_editor(window);
                return HANDLED;
            }
            VideoAction::Close => {
                let _ = unsafe { KillTimer(Some(window), COUNT_TIMER) };
                window_state::close(window);
                return HANDLED;
            }
        }

        self.show(window);

        HANDLED
    }

    fn open_the_editor(&self, window: HWND) {
        let facts = self.facts();
        let video = self.card.borrow().original().to_path_buf();

        match video_editor_window::open(&self.kit.video, &video, facts, self.area) {
            Ok(()) => window_state::close(window),
            Err(_) => recorder::tell(self.kit.app_window, EDITOR_NOT_OPENED),
        }
    }

    fn facts(&self) -> FilmFacts {
        let card = self.card.borrow();

        FilmFacts {
            size: card.video_size(),
            length: card.length().as_millis() as i64,
            has_sound: true,
        }
    }

    fn start_making(&self, action: VideoAction) {
        let mut card = self.card.borrow_mut();

        let Some(copy) = card.copy_asked_by(action) else {
            return;
        };

        let job = match copy {
            VideoCopy::Smaller => self.kit.recorder.shrink(card.original(), card.video_size(), card.length()),
            VideoCopy::Gif => self.kit.video.studio.render_gif(EditOrder {
                video: card.original().to_path_buf(),
                montage: Montage::whole(card.length().as_millis() as i64),
                is_silent: true,
            }),
        };

        self.job.replace(Some(job));
        card.start_making(copy);
    }

    fn cancel(&self) {
        self.job.replace(None);
        self.card.borrow_mut().cancel();
    }

    fn copy_the_original(&self, window: HWND) {
        let mut card = self.card.borrow_mut();
        let is_copied = clipboard::copy_file(window, card.original()).is_ok();
        card.copied_the_original(is_copied);
    }

    fn on_card(&self, at: Point) -> Point {
        at.translated(shadow_room(self.scale).opposite())
    }

    fn show(&self, window: HWND) {
        let card = self.card.borrow();

        let surface = Surface {
            area: self.area,
            radius: self.painter.card_radius(),
            shadow: self.painter.floating_shadow(),
            scale: self.scale,
        };

        let _ = present(window, surface, |scene| self.painter.paint_video_card(scene, &card, &self.preview));
    }
}
