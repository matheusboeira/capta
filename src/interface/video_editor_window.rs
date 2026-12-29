use std::{
    cell::{Cell, RefCell},
    path::Path,
    rc::Rc,
    sync::Arc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, UpdateWindow},
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus},
            WindowsAndMessaging::{
                HTCAPTION, KillTimer, MSG, PostMessageW, SHOW_WINDOW_CMD, SIZE_MINIMIZED, SW_MAXIMIZE, SW_MINIMIZE,
                SW_RESTORE, SetTimer, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CHAR,
                WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_ENDSESSION, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT,
                WM_QUERYENDSESSION, WM_SETCURSOR, WM_SIZE, WM_SYSKEYDOWN, WM_TIMER,
            },
        },
    },
    core::{Error, Result},
};

use super::{
    chrome_painter::ChromePainter,
    editor_window,
    messages::{
        WM_MOUSELEAVE, ask_for_leave_notice, client_origin, cursor_position, held_modifiers, is_held_down,
        is_modifier_key, key_from, low_word, point_from, show_cursor, wheel_delta, whole_notches,
    },
    overlay::{TIP_DELAY_MS, TIP_TIMER},
    picture_scene::show,
    text_field::{self, FOCUS_LOST, TEXT_CHANGED, TextField},
    video_painter::{PanelMarks, Reel, VideoPainter, colors_for},
    video_preview::VideoPreview,
    window_state::{self, Message},
};
use crate::{
    application::{
        caption::WindowState,
        ports::{ChoiceMemory, EditMemory, FilmFacts, FilmNews, Recollection, SettingsStore, VideoStudio},
        video_editor::{EditorFonts, Footage, Outcome, Purpose, Reaction, VideoEditor},
        video_layout::{first_window, smallest_window},
        video_transport::inside_the_field,
    },
    domain::{
        geometry::{Point, Rect},
        image::Image,
        input::Key,
        shapes::Color,
        texts::texts,
    },
    infrastructure::{
        clipboard, explorer,
        fonts::Fonts,
        frame::Frame,
        gdi::{from_win_rect, win_rect},
        process::release_free_heap_memory,
        screen_areas::work_area_around,
        theme::system_theme,
        window_frame::wait_for_the_next_frame,
    },
};

const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));
const FILM_HAS_NEWS: u32 = WM_APP + 3;
const JOB_TIMER: usize = 2;
const JOB_MS: u32 = 33;
const NOTICE_TIMER: usize = 3;
const NOTICE_MS: u32 = 8_000;
const LONGEST_TEXT: usize = 200;
const OUTLINE_REACH: i32 = 6;

pub struct VideoKit {
    pub settings: Rc<dyn SettingsStore>,
    pub studio: Rc<dyn VideoStudio>,
    pub edits: Rc<dyn EditMemory>,
    pub choices: Rc<dyn ChoiceMemory>,
    pub plain: Rc<Fonts>,
    pub strong: Rc<Fonts>,
    pub drawn: Rc<Fonts>,
}

struct EditingWindow {
    kit: Rc<VideoKit>,
    editor: RefCell<VideoEditor>,
    painter: VideoPainter,
    field: TextField,
    preview: RefCell<Option<VideoPreview>>,
    outline: Cell<Option<Rect>>,
    own_color: Cell<Color>,
    pictures: RefCell<Vec<Option<Image>>>,
    strip: RefCell<Image>,
    loudness: RefCell<Vec<f32>>,
    marks: RefCell<PanelMarks>,
    wheel_rest: Cell<i32>,
}

pub fn open(kit: &Rc<VideoKit>, video: &Path, facts: FilmFacts, near: Rect) -> Result<()> {
    show_editing(kit, Footage { path: video.to_path_buf(), facts }, Recollection::Nothing, near)
}

pub fn open_file(kit: &Rc<VideoKit>, file: &Path, near: Rect) -> Result<()> {
    let (footage, recollection) = recalled(kit, file).ok_or_else(Error::empty)?;

    show_editing(kit, footage, recollection, near)
}

fn recalled(kit: &VideoKit, file: &Path) -> Option<(Footage, Recollection)> {
    let recollection = kit.edits.recall(file);
    let path = match &recollection {
        Recollection::Edit { order, .. } => order.video.clone(),
        Recollection::Nothing | Recollection::OriginalGone => file.to_path_buf(),
    };
    let facts = kit.studio.facts_of(&path)?;

    Some((Footage { path, facts }, recollection))
}

fn show_editing(kit: &Rc<VideoKit>, footage: Footage, recollection: Recollection, near: Rect) -> Result<()> {
    let work = work_area_around(near).unwrap_or(near);
    let (window, area) = create(kit, footage, recollection, work)?;
    editor_window::lead_the_other_windows(window);
    editor_window::show_at(window, area);

    Ok(())
}

fn create(kit: &Rc<VideoKit>, footage: Footage, recollection: Recollection, work: Rect) -> Result<(HWND, Rect)> {
    let texts = texts(kit.settings.load().language);
    let window = editor_window::create(work, texts.video_editor.edit)?;
    let scale = editor_window::scale_of(window);
    let area = first_window(work, scale);
    let film = kit.studio.open(&footage.path, wake_of(window));
    let is_original_gone = matches!(recollection, Recollection::OriginalGone);
    let fonts = EditorFonts {
        plain: kit.plain.clone(),
        strong: kit.strong.clone(),
        drawn: kit.drawn.clone(),
    };
    let own_color = kit.choices.recall_choices().own_color();
    let editor = VideoEditor::new(Rc::clone(&kit.studio), film, footage, (area.size(), scale), (fonts, texts))
        .with_own_color(own_color)
        .recalling(recollection);
    let theme = system_theme();
    let painter = VideoPainter {
        plain: kit.plain.clone(),
        strong: kit.strong.clone(),
        scale,
        colors: colors_for(theme),
        chrome: ChromePainter::new(kit.plain.clone(), scale, theme),
    };

    let state = EditingWindow {
        kit: Rc::clone(kit),
        editor: RefCell::new(editor),
        painter,
        field: TextField::create(window, LONGEST_TEXT)?,
        preview: RefCell::default(),
        outline: Cell::default(),
        own_color: Cell::new(own_color),
        pictures: RefCell::default(),
        strip: RefCell::new(Image { width: 0, height: 0, bgra_pixels: Vec::new() }),
        loudness: RefCell::default(),
        marks: RefCell::default(),
        wheel_rest: Cell::new(0),
    };

    state.compose_strip();
    editor_window::cut_out_the_children(window);
    window_state::become_window_of(window, state, editing_proc);

    if is_original_gone {
        unsafe { SetTimer(Some(window), NOTICE_TIMER, NOTICE_MS, None) };
    }

    Ok((window, area))
}

fn wake_of(window: HWND) -> Arc<dyn Fn() + Send + Sync> {
    let window = window.0 as isize;

    Arc::new(move || {
        let _ = unsafe { PostMessageW(Some(HWND(window as _)), FILM_HAS_NEWS, WPARAM(0), LPARAM(0)) };
    })
}

pub fn forward_key(message: &MSG) -> bool {
    text_field::forward_key(message, editor_window::CLASS)
}

unsafe extern "system" fn editing_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    let answer = editor_window::handle_frame(message)
        .unwrap_or_else(|| window_state::dispatch::<EditingWindow>(message, |editing| editing.handle(message)));

    if id == WM_NCDESTROY {
        release_free_heap_memory();
    }

    answer
}

impl EditingWindow {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let Message { window, id, wparam, lparam } = message;

        match id {
            WM_PAINT => self.paint(window),
            FILM_HAS_NEWS => self.hear_the_film(window),
            WM_LBUTTONDBLCLK if self.editor.borrow().takes_one_press_at(point_from(lparam)) => HANDLED,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.press(window, point_from(lparam)),
            WM_MOUSEMOVE => self.move_pointer(window, point_from(lparam)),
            WM_LBUTTONUP => self.release(window),
            WM_CAPTURECHANGED => self.let_go(window),
            WM_MOUSELEAVE => self.hover(window, None),
            WM_MOUSEWHEEL => self.turn_wheel(window, wheel_delta(wparam)),
            WM_SETCURSOR => self.set_cursor(window),
            WM_KEYDOWN if is_modifier_key(wparam) => None,
            WM_KEYDOWN | WM_SYSKEYDOWN if self.is_a_key_held_over_the_warning(lparam) => HANDLED,
            WM_KEYDOWN if self.pastes_a_color(wparam) => self.paste_a_color(window),
            WM_KEYDOWN => self.key(window, wparam),
            WM_CHAR => self.type_a_color(window, wparam.0 as u16),
            WM_COMMAND => self.hear_the_field(window, wparam.0 >> 16),
            WM_CTLCOLOREDIT => Some(self.color_the_field(wparam)),
            WM_ACTIVATE => self.light(window, low_word(wparam.0) != WA_INACTIVE),
            WM_SIZE => self.resize(window, wparam),
            WM_NCHITTEST => self.hit_test(window, lparam),
            WM_GETMINMAXINFO => Some(editor_window::limit_size(lparam, smallest_window(self.painter.scale))),
            WM_CLOSE => self.warn_before_closing(window),
            editor_window::WARN_BEFORE_QUITTING => self.warn_before_quitting(window),
            WM_QUERYENDSESSION => self.hold_ending(window),
            WM_ENDSESSION => Some(editor_window::ending_settled(window, wparam)),
            WM_TIMER => self.take_time(window, wparam.0),
            _ => None,
        }
    }

    fn is_a_key_held_over_the_warning(&self, lparam: LPARAM) -> bool {
        is_held_down(lparam) && self.editor.borrow().is_warning()
    }

    fn take_time(&self, window: HWND, timer: usize) -> Option<LRESULT> {
        match timer {
            TIP_TIMER => self.show_tip(window),
            JOB_TIMER => self.follow_the_job(window),
            NOTICE_TIMER => self.end_notice(window),
            _ => None,
        }
    }

    fn hear_the_film(&self, window: HWND) -> Option<LRESULT> {
        let news = self.editor.borrow().film().news();
        news.into_iter().for_each(|news| self.take(window, news));

        HANDLED
    }

    fn take(&self, window: HWND, news: FilmNews) {
        self.editor.borrow_mut().hear(&news);

        match news {
            FilmNews::Shown { picture, .. } => {
                let size = self.editor.borrow().layout().picture().size();
                self.preview.replace(VideoPreview::of(&picture, size));
                self.follow_the_playing(window);
            }
            FilmNews::StripPicture { index, picture } => self.keep_in_the_strip(window, index, picture),
            FilmNews::Loudness(loudness) => {
                self.loudness.replace(loudness);
                repaint(window);
            }
            FilmNews::Opened(_) | FilmNews::Ended | FilmNews::Failed => {
                self.refresh(window);
            }
        }
    }

    fn follow_the_playing(&self, window: HWND) {
        let drawn = self.draw_on_the_picture();
        let picture = self.editor.borrow().layout().picture();
        repaint_now(window, drawn.map_or(picture, |area| area.union(picture)));
        self.areas_changed_on_the_panel().into_iter().for_each(|area| repaint_now(window, area));
    }

    fn areas_changed_on_the_panel(&self) -> Vec<Rect> {
        let marks = self.painter.marks_on_the_panel(&self.editor.borrow());
        let changed = marks.changed_since(&self.marks.borrow());
        self.marks.replace(marks);

        Rect::joined_when_compact(&changed)
    }

    fn draw_on_the_picture(&self) -> Option<Rect> {
        let editor = self.editor.borrow();
        let picture = editor.layout().picture();
        let mut preview = self.preview.take()?.resized(picture.size())?;
        let changed = preview.draw(editor.shown(), &self.kit.drawn);
        self.preview.replace(Some(preview));
        let outline = editor.picked_outline().map(|outline| outline.inflated(self.painter.scale.px(OUTLINE_REACH)));
        let before = self.outline.replace(outline);
        let is_another = changed.is_some() || before != outline;
        let outlines = [before, outline].into_iter().flatten().filter(|_| is_another);

        changed.map(|area| area.translated(picture.origin())).into_iter().chain(outlines).reduce(Rect::union)
    }

    fn follow_the_drag(&self, window: HWND) {
        self.follow_the_field();
        self.areas_dragged_over().into_iter().for_each(|area| repaint_now(window, area));
        wait_for_the_next_frame();
    }

    fn areas_dragged_over(&self) -> Vec<Rect> {
        let on_the_picture = self.draw_on_the_picture();
        let on_the_panel = self.areas_changed_on_the_panel();
        let editor = self.editor.borrow();
        let of_the_color = editor.is_pulling_a_color().then(|| editor.areas_of_the_color());

        on_the_picture.into_iter().chain(on_the_panel).chain(of_the_color.into_iter().flatten()).collect()
    }

    fn keep_in_the_strip(&self, window: HWND, index: usize, picture: Image) {
        let slots = self.editor.borrow().layout().strip_slots().len();
        let mut pictures = self.pictures.borrow_mut();
        pictures.resize_with(slots, || None);

        if let Some(kept) = pictures.get_mut(index) {
            *kept = Some(picture);
        }

        drop(pictures);
        self.compose_strip();
        repaint_area(window, self.editor.borrow().layout().strip());
    }

    fn compose_strip(&self) {
        let layout = *self.editor.borrow().layout();
        let strip = layout.strip();

        let Ok(mut whole) = Frame::blank(strip.size()) else {
            return;
        };

        whole.fill(whole.bounds(), Point::default(), self.painter.colors.empty_strip);

        for (slot, picture) in layout.strip_slots().into_iter().zip(self.pictures.borrow().iter()) {
            let frame = picture.as_ref().and_then(|picture| Frame::from_image(picture).ok());
            let place = slot.translated(strip.origin().opposite());
            frame.iter().for_each(|frame| whole.stretch(frame, frame.bounds(), place));
        }

        self.strip.replace(whole.image());
    }

    fn refresh(&self, window: HWND) -> Option<LRESULT> {
        self.draw_on_the_picture();
        self.follow_the_field();
        self.areas_changed_on_the_panel();
        self.remember_the_color();
        repaint(window);

        HANDLED
    }

    fn remember_the_color(&self) {
        let color = self.editor.borrow().own_color();

        if self.own_color.replace(color) != color {
            self.kit.choices.remember_choices(self.kit.choices.recall_choices().with_own_color(color));
        }
    }

    fn take_a_color(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let color = self.preview.borrow().as_ref().and_then(|preview| preview.color_at(at));
        color.into_iter().for_each(|color| self.editor.borrow_mut().take_color(color));

        self.refresh(window)
    }

    fn type_a_color(&self, window: HWND, unit: u16) -> Option<LRESULT> {
        let is_typed = self.editor.borrow_mut().type_unit(unit);

        if is_typed { self.refresh(window) } else { None }
    }

    fn pastes_a_color(&self, key: WPARAM) -> bool {
        key_from(key) == Key::V && held_modifiers().is_control && self.editor.borrow().is_writing_a_color()
    }

    fn paste_a_color(&self, window: HWND) -> Option<LRESULT> {
        let text = clipboard::pasted_text(window).unwrap_or_default();
        self.editor.borrow_mut().paste(&text);

        self.refresh(window)
    }

    fn follow_the_field(&self) {
        let (slot, words, scale) = {
            let editor = self.editor.borrow();
            let field = editor.transport().picked.and_then(|picked| picked.field);

            (field.map(|field| inside_the_field(editor.layout(), field)), editor.written_words(), editor.layout().scale)
        };

        let Some((slot, words)) = slot.zip(words) else {
            self.field.show(false);
            return;
        };

        if !self.field.has_focus() && self.field.text() != words {
            self.field.write(&words);
        }

        self.field.place(slot, &self.kit.plain, scale);
        self.field.show(true);
    }

    fn hear_the_field(&self, window: HWND, code: usize) -> Option<LRESULT> {
        let typed = self.field.text();
        let is_new = self.editor.borrow().written_words().is_some_and(|words| words != typed);

        match code {
            TEXT_CHANGED if is_new && self.field.has_focus() => {
                self.editor.borrow_mut().retype(&typed);
                self.refresh(window)
            }
            FOCUS_LOST => {
                self.follow_the_field();
                HANDLED
            }
            _ => None,
        }
    }

    fn color_the_field(&self, wparam: WPARAM) -> LRESULT {
        text_field::paint_over(HDC(wparam.0 as _), self.painter.colors.text, self.painter.colors.well)
    }

    fn press(&self, window: HWND, at: Point) -> Option<LRESULT> {
        self.take_the_keys_back(window);
        unsafe { SetCapture(window) };
        let was_picked = self.editor.borrow().picked();
        let reaction = self.editor.borrow_mut().press(at, held_modifiers());
        let is_another = self.editor.borrow().picked() != was_picked;

        if is_another {
            self.field.write(&self.editor.borrow().written_words().unwrap_or_default());
        }

        self.react(window, reaction)
    }

    fn take_the_keys_back(&self, window: HWND) {
        if self.field.has_focus() {
            let _ = unsafe { SetFocus(Some(window)) };
        }
    }

    fn react(&self, window: HWND, reaction: Reaction) -> Option<LRESULT> {
        match reaction {
            Reaction::Nothing => HANDLED,
            Reaction::Minimize => show_as(window, SW_MINIMIZE),
            Reaction::Maximize => self.switch_size(window),
            Reaction::Close => {
                window_state::close(window);
                HANDLED
            }
            Reaction::Repaint => {
                self.follow_the_rendering(window);
                self.refresh(window)
            }
            Reaction::ShowInFolder => {
                if let Some(file) = self.editor.borrow().told_file() {
                    explorer::select_in_folder(file);
                }

                HANDLED
            }
            Reaction::TakeColor(at) => self.take_a_color(window, at),
            Reaction::Write => {
                self.refresh(window);
                self.field.take_focus();
                self.field.choose_everything();
                HANDLED
            }
        }
    }

    fn switch_size(&self, window: HWND) -> Option<LRESULT> {
        match editor_window::state_of(window) {
            WindowState::Maximized => show_as(window, SW_RESTORE),
            WindowState::Restored => show_as(window, SW_MAXIMIZE),
        }
    }

    fn follow_the_rendering(&self, window: HWND) {
        match self.editor.borrow().is_rendering() {
            true => _ = unsafe { SetTimer(Some(window), JOB_TIMER, JOB_MS, None) },
            false => _ = unsafe { KillTimer(Some(window), JOB_TIMER) },
        }
    }

    fn follow_the_job(&self, window: HWND) -> Option<LRESULT> {
        let outcome = self.editor.borrow_mut().check_the_rendering();

        if let Outcome::Finished { file, purpose } = &outcome {
            if purpose.keeps_the_edit() {
                self.remember_the_edit(file);
            }

            self.deliver(window, file, *purpose);
        }

        if outcome == Outcome::Pending {
            let row = self.editor.borrow().transport();
            repaint_area(window, row.copy.1.union(row.save));
            return HANDLED;
        }

        let _ = unsafe { KillTimer(Some(window), JOB_TIMER) };
        self.end_notice_later(window);

        if self.editor.borrow_mut().closes_now() {
            window_state::close(window);
            return HANDLED;
        }

        self.refresh(window)
    }

    fn remember_the_edit(&self, file: &Path) {
        if let Some(order) = self.editor.borrow().rendered_edit() {
            self.kit.edits.remember(file, &order);
        }
    }

    fn deliver(&self, window: HWND, file: &Path, purpose: Purpose) {
        let is_delivered = purpose == Purpose::Save || clipboard::copy_file(window, file).is_ok();
        let mut editor = self.editor.borrow_mut();

        match is_delivered {
            true => editor.tell_finished(file, purpose),
            false => editor.tell_not_copied(purpose),
        }
    }

    fn end_notice_later(&self, window: HWND) {
        unsafe { SetTimer(Some(window), NOTICE_TIMER, NOTICE_MS, None) };
    }

    fn end_notice(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { KillTimer(Some(window), NOTICE_TIMER) };
        self.editor.borrow_mut().end_notice();

        repaint(window)
    }

    fn move_pointer(&self, window: HWND, at: Point) -> Option<LRESULT> {
        if !self.editor.borrow().is_dragging() {
            return self.hover(window, Some(at));
        }

        let had_recorded = self.editor.borrow().has_recorded();

        if !self.editor.borrow_mut().move_to(at, held_modifiers()) {
            return HANDLED;
        }

        if self.editor.borrow().has_recorded() != had_recorded {
            return self.refresh(window);
        }

        self.follow_the_drag(window);

        HANDLED
    }

    fn hover(&self, window: HWND, at: Option<Point>) -> Option<LRESULT> {
        if at.is_some() {
            let _ = ask_for_leave_notice(window);
        }

        if self.editor.borrow_mut().hover(at) {
            unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };
            repaint(window);
        }

        HANDLED
    }

    fn show_tip(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };

        if self.editor.borrow_mut().show_tip() {
            repaint(window);
        }

        HANDLED
    }

    fn release(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { ReleaseCapture() };

        self.let_go(window)
    }

    fn let_go(&self, window: HWND) -> Option<LRESULT> {
        let has_let_go = self.editor.try_borrow_mut().is_ok_and(|mut editor| editor.release());

        if has_let_go {
            self.refresh(window);
        }

        HANDLED
    }

    fn turn_wheel(&self, window: HWND, delta: i32) -> Option<LRESULT> {
        let (notches, rest) = whole_notches(self.wheel_rest.get() + delta);
        self.wheel_rest.set(rest);

        if self.editor.borrow_mut().turn_wheel(cursor_position(window), notches) {
            self.refresh(window);
        }

        HANDLED
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        if self.is_over_the_field(cursor_position(window)) {
            return None;
        }

        show_cursor(self.editor.borrow().cursor_at(cursor_position(window)));

        CURSOR_WAS_SET
    }

    fn is_over_the_field(&self, at: Point) -> bool {
        let field = self.editor.borrow().transport().picked.and_then(|picked| picked.field);

        field.is_some_and(|field| field.contains(at))
    }

    fn key(&self, window: HWND, wparam: WPARAM) -> Option<LRESULT> {
        if self.field.has_focus() {
            self.take_the_keys_back(window);
            return self.refresh(window);
        }

        let reaction = self.editor.borrow_mut().key(key_from(wparam), held_modifiers());

        self.react(window, reaction)
    }

    fn light(&self, window: HWND, is_active: bool) -> Option<LRESULT> {
        self.editor.borrow_mut().light(is_active);
        repaint(window);

        None
    }

    fn resize(&self, window: HWND, wparam: WPARAM) -> Option<LRESULT> {
        if wparam.0 as u32 == SIZE_MINIMIZED {
            return self.hover(window, None);
        }

        self.editor.borrow_mut().resize(editor_window::size_of_client(window));
        self.compose_strip();

        self.refresh(window)
    }

    fn hit_test(&self, window: HWND, lparam: LPARAM) -> Option<LRESULT> {
        let at = point_from(lparam).translated(client_origin(window).opposite());

        self.editor.borrow().moves_the_window_at(at).then_some(LRESULT(HTCAPTION as isize))
    }

    fn warn_before_closing(&self, window: HWND) -> Option<LRESULT> {
        if !self.editor.borrow_mut().warn_of_unsaved_changes() {
            return None;
        }

        let _ = unsafe { KillTimer(Some(window), NOTICE_TIMER) };
        editor_window::bring_forward(window);

        repaint(window)
    }

    fn warn_before_quitting(&self, window: HWND) -> Option<LRESULT> {
        if !self.editor.borrow().has_unsaved_changes() {
            return Some(editor_window::HAS_NOTHING_TO_LOSE);
        }

        self.warn_before_closing(window);
        editor_window::bring_forward(window);

        Some(editor_window::HAS_UNSAVED_DRAWINGS)
    }

    fn hold_ending(&self, window: HWND) -> Option<LRESULT> {
        let warned = self.warn_before_quitting(window)?;
        let reason = self.editor.borrow().texts().video_editor.unsaved;

        Some(editor_window::hold_ending_for(window, warned, reason))
    }

    fn paint(&self, window: HWND) -> Option<LRESULT> {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let dirty = from_win_rect(paint.rcPaint);

        if let Ok(mut scene) = Frame::blank(dirty.size()) {
            self.compose(&mut scene, dirty.origin());
            show(dc, &scene, dirty);
        }

        let _ = unsafe { EndPaint(window, &paint) };

        HANDLED
    }

    fn compose(&self, scene: &mut Frame, origin: Point) {
        let (preview, strip, loudness) = (self.preview.borrow(), self.strip.borrow(), self.loudness.borrow());
        let reel = Reel {
            picture: preview.as_ref().map(VideoPreview::picture),
            strip: &strip,
            loudness: &loudness,
        };
        self.painter.paint(scene, origin, &self.editor.borrow(), reel);
    }
}

fn show_as(window: HWND, command: SHOW_WINDOW_CMD) -> Option<LRESULT> {
    let _ = unsafe { ShowWindow(window, command) };

    HANDLED
}

fn repaint(window: HWND) -> Option<LRESULT> {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };

    HANDLED
}

fn repaint_area(window: HWND, area: Rect) {
    let _ = unsafe { InvalidateRect(Some(window), Some(&win_rect(area)), false) };
}

fn repaint_now(window: HWND, area: Rect) {
    repaint_area(window, area);
    let _ = unsafe { UpdateWindow(window) };
}

#[cfg(test)]
pub mod tests {
    use std::{
        path::PathBuf,
        time::{Duration, Instant},
    };

    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyWindow, DispatchMessageW, IsWindow, PM_REMOVE, PeekMessageW, SendMessageW,
    };

    use super::*;
    use crate::{
        application::{
            ports::SettingsNotSaved,
            video_editor::{Control, TOOLS},
        },
        domain::{
            geometry::Size,
            input::Modifiers,
            settings::Settings,
            shapes::{Stroke, Tool},
            toolbar::LastChoices,
        },
        infrastructure::{
            fonts::{CHROME_FACE, TEXT_FACE},
            kept_edits::KeptEdits,
            video_file::{
                VideoFiles,
                tests::{record_a_white_screen_with_a_tone_after_the_cue, with_media_foundation},
            },
        },
    };

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };
    const ROUNDING_OF_AN_EDGE: i32 = 64;
    const LONGEST_WAIT: Duration = Duration::from_secs(20);

    struct Defaults;

    impl SettingsStore for Defaults {
        fn load(&self) -> Settings {
            Settings::default()
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct LastColor(Cell<LastChoices>);

    impl ChoiceMemory for LastColor {
        fn recall_choices(&self) -> LastChoices {
            self.0.get()
        }

        fn remember_choices(&self, choices: LastChoices) {
            self.0.set(choices);
        }
    }

    pub fn kit_keeping_edits_in(folder: PathBuf) -> Rc<VideoKit> {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());

        Rc::new(VideoKit {
            settings: Rc::new(Defaults),
            studio: Rc::new(VideoFiles::new(Rc::new(Defaults))),
            edits: Rc::new(KeptEdits::in_folder(folder, Rc::new(Defaults))),
            choices: Rc::new(LastColor::default()),
            plain: fonts.clone(),
            strong: fonts,
            drawn: Rc::new(Fonts::new(TEXT_FACE).unwrap()),
        })
    }

    fn pump_until(is_enough: impl Fn() -> bool) {
        let began = Instant::now();

        while !is_enough() {
            assert!(began.elapsed() < LONGEST_WAIT, "it took too long");
            dispatch_what_waits();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn dispatch_what_waits() {
        let mut message = MSG::default();

        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
    }

    fn tell(window: HWND, id: u32, at: Point) {
        let place = LPARAM(((at.y << 16) | at.x) as isize);
        unsafe { SendMessageW(window, id, Some(WPARAM(0)), Some(place)) };
    }

    fn click(window: HWND, at: Point) {
        tell(window, WM_LBUTTONDOWN, at);
        tell(window, WM_LBUTTONUP, at);
    }

    fn opened_on(video: &Path) -> HWND {
        let kit = kit_keeping_edits_in(video.with_file_name("edits"));
        let facts = FilmFacts {
            size: Size { width: 320, height: 240 },
            length: 3_000,
            has_sound: true,
        };

        created(&kit, Footage { path: video.to_path_buf(), facts }, Recollection::Nothing)
    }

    fn opened_again(file: &Path) -> HWND {
        let kit = kit_keeping_edits_in(file.with_file_name("edits"));
        let (footage, recollection) = recalled(&kit, file).unwrap();

        created(&kit, footage, recollection)
    }

    fn created(kit: &Rc<VideoKit>, footage: Footage, recollection: Recollection) -> HWND {
        let _ = editor_window::register_class();
        let (window, area) = create(kit, footage, recollection, WORK).unwrap();
        editor_window::place(window, area);
        assert_eq!(editor_window::size_of_client(window), area.size());
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        pump_until(|| editing.preview.borrow().is_some() && !editing.loudness.borrow().is_empty());

        window
    }

    #[test]
    #[ignore]
    fn a_drawing_made_in_a_hidden_window_is_saved_beside_the_recording() {
        let folder = std::env::temp_dir().join("capta-video-editor-window");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let video = folder.join("take.mp4");
        assert!(with_media_foundation(|_| record_a_white_screen_with_a_tone_after_the_cue(&video)));
        let window = opened_on(&video);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        let place = |control: Control| place_of(editing, control);
        let text = TOOLS.iter().position(|family| family.contains(&Tool::Text)).unwrap();
        let middle = editing.editor.borrow().layout().picture().center();
        click(window, place(Control::Tool(text)));
        click(window, middle);
        editing.field.write("Clique aqui");
        editing.editor.borrow_mut().retype(&editing.field.text());
        assert_eq!(editing.editor.borrow().written_words().as_deref(), Some("Clique aqui"));

        let arrow = TOOLS.iter().position(|family| family.contains(&Tool::Stroke(Stroke::Arrow))).unwrap();
        click(window, place(Control::Tool(arrow)));
        tell(window, WM_LBUTTONDOWN, middle);
        tell(window, WM_MOUSEMOVE, Point { x: middle.x - 90, y: middle.y - 60 });
        tell(window, WM_LBUTTONUP, middle);
        assert_eq!(editing.editor.borrow().bars().len(), 2);
        assert!(editing.editor.borrow().has_unsaved_changes());

        let halfway = editing.editor.borrow().layout().ruler().center();
        click(window, halfway);
        editing.editor.borrow_mut().key(Key::K, Modifiers::default());
        let gaps = editing.editor.borrow().montage().gaps.clone();
        assert_eq!(gaps.len(), 1);

        click(window, place(Control::Save));
        pump_until(|| editing.editor.borrow().told_file().is_some());
        let edited = folder.join("take (editado).mp4");
        assert!(edited.exists());
        assert!(!editing.editor.borrow().has_unsaved_changes());
        let saved = described(editing);
        unsafe { DestroyWindow(window) }.unwrap();
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());

        let window = opened_again(&edited);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        assert_eq!(described(editing), saved);
        assert_eq!(editing.editor.borrow().montage().gaps, gaps);
        assert_eq!(editing.editor.borrow().name(), "take.mp4");
        assert!(!editing.editor.borrow().has_unsaved_changes());
        unsafe { DestroyWindow(window) }.unwrap();

        std::fs::remove_file(&video).unwrap();
        let window = opened_again(&edited);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        assert!(editing.editor.borrow().notice_look().is_some() && described(editing).is_empty());
        assert_eq!(editing.editor.borrow().name(), "take (editado).mp4");
        unsafe { DestroyWindow(window) }.unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    #[ignore]
    fn a_double_click_a_held_esc_and_a_failed_save_keep_the_edit_and_a_cancelled_one_leaves_no_file() {
        let folder = std::env::temp_dir().join("capta-video-editor-closing");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let video = folder.join("take.mp4");
        assert!(with_media_foundation(|_| record_a_white_screen_with_a_tone_after_the_cue(&video)));
        let window = opened_on(&video);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        let is_open = || unsafe { IsWindow(Some(window)) }.as_bool();
        let layout = *editing.editor.borrow().layout();
        let [close, ..] = editing.editor.borrow().window_buttons().map(|(_, area)| area.center());
        click(window, layout.sound_button().center());

        let save = place_of(editing, Control::Save);
        click(window, save);
        assert!(editing.editor.borrow().is_rendering());
        tell(window, WM_LBUTTONDBLCLK, save);
        assert!(editing.editor.borrow().is_rendering());
        click(window, save);
        assert!(!editing.editor.borrow().is_rendering());
        assert_eq!(files_named(&folder, "take"), ["take.mp4"]);

        click(window, close);
        dispatch_what_waits();
        tell(window, WM_LBUTTONDBLCLK, close);
        dispatch_what_waits();
        assert!(is_open() && editing.editor.borrow().is_warning());

        click(window, layout.picture().center());
        assert!(!editing.editor.borrow().is_warning());

        for held in [0, 1 << 30, 1 << 30] {
            unsafe { SendMessageW(window, WM_KEYDOWN, Some(WPARAM(0x1B)), Some(LPARAM(held))) };
            dispatch_what_waits();
        }

        assert!(is_open() && editing.editor.borrow().is_warning());

        std::fs::remove_file(&video).unwrap();
        let save_and_close = editing.editor.borrow().notice_look().unwrap().button.unwrap().area.center();
        click(window, save_and_close);
        pump_until(|| !editing.editor.borrow().is_rendering());
        dispatch_what_waits();
        assert!(is_open() && editing.editor.borrow().has_unsaved_changes());

        unsafe { DestroyWindow(window) }.unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn files_named(folder: &Path, start: &str) -> Vec<String> {
        let names = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap());

        names.filter(|name| name.starts_with(start)).collect()
    }

    fn described(editing: &EditingWindow) -> Vec<(String, Rect, Option<String>)> {
        let editor = editing.editor.borrow();
        let bars = editor.bars().into_iter().zip(&editor.montage().clips);

        bars.map(|(bar, clip)| (bar.name, bar.area, clip.shape.noted())).collect()
    }

    fn place_of(editing: &EditingWindow, control: Control) -> Point {
        let editor = editing.editor.borrow();
        let (bars, transport) = (editor.bars(), editor.transport());
        let ends = bars.iter().map(|bar| (Control::BarEnd(bar.index), editor.layout().bar_ends(bar.area)[1]));
        let mut places = editor.column().into_iter().chain([(Control::Save, transport.save)]).chain(ends);

        places.find(|(place, _)| *place == control).unwrap().1.center()
    }

    fn left_behind(one: &Frame, other: &Frame) -> Option<Rect> {
        let channels = |pixel: u32| [16, 8, 0].map(|shift| (pixel >> shift & 0xFF) as i32);

        let is_far = |(one, other): (&u32, &u32)| {
            let mut pairs = channels(*one).into_iter().zip(channels(*other));

            pairs.any(|(one, other)| (one - other).abs() > ROUNDING_OF_AN_EDGE)
        };

        let far = (0..).zip(one.pixels().iter().zip(other.pixels())).filter(|(_, pair)| is_far(*pair));
        let width = one.size().width;
        let places = far.map(|(index, _)| Point { x: index % width, y: index / width });

        places.map(|at| Rect::sized(at, Size { width: 1, height: 1 })).reduce(Rect::union)
    }

    #[test]
    #[ignore]
    fn a_color_is_typed_and_taken_from_the_picture_and_the_last_one_is_remembered() {
        let video = std::env::temp_dir().join("capta-colored.mp4");
        assert!(with_media_foundation(|_| record_a_white_screen_with_a_tone_after_the_cue(&video)));
        let window = opened_on(&video);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        let remembered = || editing.kit.choices.recall_choices().own_color();
        let arrow = TOOLS.iter().position(|family| family.contains(&Tool::Stroke(Stroke::Arrow))).unwrap();
        click(window, place_of(editing, Control::Tool(arrow)));
        click(window, place_of(editing, Control::AnyColor));
        let colors = editing.editor.borrow().color_chrome().unwrap();
        click(window, colors.code.area.center());

        for unit in "1a73e8".encode_utf16() {
            unsafe { SendMessageW(window, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(0))) };
        }

        assert_eq!(remembered(), Color::from_bgra(0x1A_73E8));

        let layout = *editing.editor.borrow().layout();
        let near_the_end = Point { x: layout.x_of(2_500), y: layout.ruler().center().y };
        let is_white = |color: Color| [color.red, color.green, color.blue].iter().all(|channel| *channel > 0xF0);
        let shown = || editing.preview.borrow().as_ref().and_then(|preview| preview.color_at(Point { x: 160, y: 120 }));
        click(window, near_the_end);
        pump_until(|| shown().is_some_and(is_white));
        click(window, place_of(editing, Control::AnyColor));
        click(window, colors.pick.area.center());
        click(window, layout.picture().center());
        assert!(is_white(remembered()));
        assert!(editing.editor.borrow().color_chrome().is_some() && editing.editor.borrow().bars().is_empty());

        unsafe { DestroyWindow(window) }.unwrap();
        std::fs::remove_file(&video).unwrap();
    }

    fn most_repainted_in_a_drag(editing: &EditingWindow, window: HWND, (from, by): (Point, Point)) -> i64 {
        let mut most = 0;
        let whole = Rect::sized(Point::default(), editing.editor.borrow().layout().window);
        let mut kept = Frame::blank(whole.size()).unwrap();
        tell(window, WM_LBUTTONDOWN, from);
        tell(window, WM_MOUSEMOVE, from.translated(by));
        editing.compose(&mut kept, Point::default());

        for step in 2..6 {
            let at = Point { x: from.x + by.x * step, y: from.y + by.y * step };
            assert!(editing.editor.borrow_mut().move_to(at, Modifiers::default()));

            let areas = editing.areas_dragged_over();
            most = most.max(areas.iter().map(|area| area.pixel_count()).sum());

            for area in areas.into_iter().filter_map(|area| area.intersection(whole)) {
                let mut piece = Frame::blank(area.size()).unwrap();
                editing.compose(&mut piece, area.origin());
                kept.copy_area(&piece, piece.bounds(), area.origin().opposite(), std::convert::identity);
            }

            let mut fresh = Frame::blank(whole.size()).unwrap();
            editing.compose(&mut fresh, Point::default());
            assert_eq!(left_behind(&kept, &fresh), None, "from {from:?} step {step}");
        }

        tell(window, WM_LBUTTONUP, from);

        most
    }

    #[test]
    #[ignore]
    fn pulling_the_ends_and_the_bars_repaints_only_what_changed() {
        let video = std::env::temp_dir().join("capta-pulled.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let window = opened_on(&video);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        let layout = *editing.editor.borrow().layout();
        let (middle, right, left) = (layout.picture().center(), Point { x: 23, y: 0 }, Point { x: -23, y: 0 });
        let arrow = TOOLS.iter().position(|family| family.contains(&Tool::Stroke(Stroke::Arrow))).unwrap();
        let bar = || editing.editor.borrow().bars().pop().unwrap().area;
        let ends = || {
            let kept = editing.editor.borrow().montage().kept_from(0);

            kept.into_iter().flat_map(|piece| layout.cut_handles(piece)).map(|end| end.center()).collect::<Vec<Point>>()
        };

        let assert_pulled = |from: Point, by: Point| {
            let most = most_repainted_in_a_drag(editing, window, (from, by));

            assert!(most < layout.panel().pixel_count() / 3, "{from:?} {most}");
        };

        click(window, Point { x: layout.x_of(1_500), y: layout.ruler().center().y });
        assert_pulled(ends()[0], right);
        assert_pulled(ends()[1], left);
        click(window, Point { x: layout.x_of(1_500), y: layout.ruler().center().y });
        editing.editor.borrow_mut().key(Key::K, Modifiers::default());
        assert_eq!(ends().len(), 4);
        assert_pulled(ends()[1], left);
        assert_pulled(ends()[2], right);
        click(window, layout.sound_button().center());

        for _ in 0..5 {
            click(window, place_of(editing, Control::Tool(arrow)));
            tell(window, WM_LBUTTONDOWN, middle);
            tell(window, WM_MOUSEMOVE, middle.translated(Point { x: 90, y: 60 }));
            tell(window, WM_LBUTTONUP, middle);
        }

        let [start, end] = layout.bar_ends(bar()).map(|end| end.center());
        assert_pulled(start, right);
        assert_pulled(end, left);
        assert_pulled(bar().center(), right);
        assert_pulled(ends()[0], right);
        let thumb = editing.editor.borrow().lanes_thumb().unwrap().center();
        assert_pulled(thumb, Point { x: 0, y: -3 });

        unsafe { DestroyWindow(window) }.unwrap();
        std::fs::remove_file(&video).unwrap();
    }

    #[test]
    #[ignore]
    fn repainting_what_a_drag_touches_leaves_the_window_as_a_whole_repaint_would() {
        let video = std::env::temp_dir().join("capta-dragged.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let window = opened_on(&video);
        let editing = window_state::state_of::<EditingWindow>(window).unwrap();
        let layout = *editing.editor.borrow().layout();
        let (middle, along, aslant) = (layout.picture().center(), Point { x: -9, y: 0 }, Point { x: 11, y: 7 });
        let arrow = TOOLS.iter().position(|family| family.contains(&Tool::Stroke(Stroke::Arrow))).unwrap();

        click(window, place_of(editing, Control::Tool(arrow)));
        most_repainted_in_a_drag(editing, window, (middle, aslant));
        click(window, place_of(editing, Control::Tool(0)));
        let drawn = editing.editor.borrow().shown().next().unwrap().shape.bounds();
        let drawn = layout.on_the_window(drawn).center();
        click(window, drawn);
        most_repainted_in_a_drag(editing, window, (drawn, aslant));
        let end = editing.editor.borrow().picked_grips()[1].center();
        most_repainted_in_a_drag(editing, window, (end, aslant));
        most_repainted_in_a_drag(editing, window, (place_of(editing, Control::BarEnd(0)), along));
        most_repainted_in_a_drag(editing, window, (layout.ruler().center(), along));
        editing.editor.borrow_mut().key(Key::K, Modifiers::default());
        assert!(editing.editor.borrow().is_on_a_gap());
        most_repainted_in_a_drag(editing, window, (layout.ruler().center(), along));
        editing.editor.borrow_mut().key(Key::V, Modifiers::default());
        click(window, drawn);
        click(window, place_of(editing, Control::AnyColor));
        let square = editing.editor.borrow().color_chrome().unwrap().shades.square.center();
        most_repainted_in_a_drag(editing, window, (square, aslant));

        unsafe { DestroyWindow(window) }.unwrap();
        std::fs::remove_file(&video).unwrap();
    }
}
