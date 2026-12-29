use std::{
    cell::{Cell, OnceCell, RefCell},
    path::PathBuf,
    rc::Rc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::HDC,
        UI::{
            Input::KeyboardAndMouse::{
                ReleaseCapture, SetCapture, SetFocus, VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_NEXT,
                VK_PRIOR, VK_UP,
            },
            WindowsAndMessaging::{
                KillTimer, MINMAXINFO, MSG, SendMessageW, SetTimer, WA_INACTIVE, WINDOW_STYLE, WM_ACTIVATE,
                WM_CAPTURECHANGED, WM_COMMAND, WM_CTLCOLOREDIT, WM_DPICHANGED, WM_GETMINMAXINFO, WM_KEYDOWN,
                WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_SETTINGCHANGE, WM_SIZE,
                WM_TIMER, WS_MAXIMIZEBOX, WS_THICKFRAME,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{
    AREA_HOTKEY, CaptureKit, app_window,
    dialog::{self, Content, DIALOG_STYLE, Thumbnails},
    editor_window::size_of_client,
    messages::{cursor_position, is_theme_change, low_word, point_from, wheel_delta},
    overlay::REPORT_SHOWN_MS,
    text_field::{self, FOCUS_LOST, TEXT_CHANGED, TextField},
    window_state::Message,
};
use crate::{
    application::{
        captures_page::{Capture, Shelf, client_size, smallest_client, text_field, thumbnail_size},
        page::{CaptureAction, Control, Filter, Piece, area_of},
        ports::TextMeasure,
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        recent::{day_label, size_label, time_label},
        settings::Settings,
    },
    infrastructure::{
        captures_reader::{Arriving, read_texts, read_thumbnails, received},
        explorer,
        kept_drawings::{Fingerprint, fingerprint},
        keys,
        process::release_free_heap_memory,
        screen_areas,
        screenshots::now,
        theme,
    },
};

const CLASS: &str = "capta.captures";
const CLASS_NAME: PCWSTR = w!("capta.captures");
const RESIZABLE: WINDOW_STYLE = WINDOW_STYLE(DIALOG_STYLE.0 | WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0);
const SEARCH_LIMIT: usize = 120;
const ARRIVAL_TIMER: usize = 1;
const ARRIVAL_MS: u32 = 30;
const LEAVING_TIMER: usize = 2;
const LEAVING_MS: u32 = 6_000;
const COPIED_TIMER: usize = 3;
const NOTCH: i32 = 120;
const BAR_REACH: i32 = 4;
const NOTCH_STEP: i32 = 96;
const LINE_STEP: i32 = 48;
const HANDLED: Option<LRESULT> = Some(LRESULT(0));

struct Captures {
    app_window: HWND,
    kit: Rc<CaptureKit>,
    settings: Settings,
    keycaps: Vec<String>,
    field: OnceCell<TextField>,
    shelf: RefCell<Kept>,
    leaving: RefCell<Vec<PathBuf>>,
    thumbnails: Thumbnails,
    arriving: RefCell<Arrivals>,
    view: RefCell<View>,
    grabbed_at: Cell<Option<i32>>,
}

#[derive(Default)]
struct Kept {
    files: Vec<PathBuf>,
    captures: Vec<Capture>,
}

#[derive(Default)]
struct Arrivals {
    thumbnails: Option<Arriving<Option<Image>>>,
    texts: Option<Arriving<String>>,
}

struct View {
    filter: Filter,
    query: String,
    client: Size,
    scroll: i32,
    scale: Scale,
    is_confirming: bool,
    copied: Option<usize>,
}

pub fn register_class() -> Result<()> {
    dialog::register_class::<Captures>(CLASS_NAME)
}

pub fn open(app_window: HWND, kit: Rc<CaptureKit>) -> Result<()> {
    if dialog::bring_forward(CLASS_NAME) {
        return Ok(());
    }

    let (title, fonts) = (kit.texts().captures_title, Rc::clone(&kit.chrome_fonts));

    dialog::open(CLASS_NAME, title, Captures::new(app_window, kit), fonts)
}

pub fn forward_key(message: &MSG) -> bool {
    text_field::forward_key(message, CLASS)
}

impl Drop for Captures {
    fn drop(&mut self) {
        self.finish_deleting();
        self.thumbnails.take();
        release_free_heap_memory();
    }
}

impl Content for Captures {
    const STYLE: WINDOW_STYLE = RESIZABLE;

    fn size(&self, scale: Scale) -> Size {
        let client = self.view.borrow().client;

        [client, client_size(scale)][usize::from(client == Size::default())]
    }

    fn opened(&self, window: HWND) {
        if let Ok(field) = TextField::create(window, SEARCH_LIMIT) {
            field.hint(self.kit.texts().search_text);
            let _ = self.field.set(field);
        }

        self.view.borrow_mut().scale = dialog::scale_of(window);
        self.resize(window);
        self.load(window);
    }

    fn pieces(&self, _scale: Scale, measure: &dyn TextMeasure) -> Vec<Piece> {
        self.with_shelf(|shelf| shelf.pieces(self.kit.texts(), measure))
    }

    fn thumbnails(&self) -> Thumbnails {
        Rc::clone(&self.thumbnails)
    }

    fn typing(&self) -> Option<Control> {
        self.is_typing().then_some(Control::Search)
    }

    fn focused(&self, window: HWND, control: Control) {
        match control {
            Control::Search => self.start_typing(window),
            _ => self.leave_the_field(window),
        }

        if let Some(index) = control.capture() {
            self.scroll_to(window, self.with_shelf(|shelf| shelf.scroll_showing(index)));
        }
    }

    fn activate(&self, window: HWND, control: Control) {
        let was_confirming = std::mem::take(&mut self.view.borrow_mut().is_confirming);

        match control {
            Control::Search => self.start_typing(window),
            Control::ClearSearch => {
                self.clear_the_search(window);
                self.start_typing(window);
            }
            Control::ShowAllAgain => {
                self.clear_the_search(window);
                self.leave_the_field(window);
            }
            Control::UndoDelete => self.bring_back(window),
            Control::CaptureNow => {
                dialog::vanish(window);
                app_window::ask_running_to_capture();

                return;
            }
            Control::Filter(filter) => self.choose(window, filter),
            Control::DeleteAll if was_confirming => self.delete(window, &self.with_shelf(|shelf| shelf.shown())),
            Control::DeleteAll => self.view.borrow_mut().is_confirming = true,
            Control::Capture(index) => self.act(window, index, CaptureAction::Pin),
            Control::CaptureAction(index, action) => self.act(window, index, action),
            _ => {}
        }

        dialog::invalidate(window);
    }

    fn handle(&self, message: Message) -> Option<LRESULT> {
        let Message { window, id, wparam, lparam } = message;

        match id {
            WM_SIZE => self.resize(window),
            WM_GETMINMAXINFO => return self.limit_size(window, lparam),
            WM_DPICHANGED => self.rescale(window, low_word(wparam.0)),
            WM_ACTIVATE if low_word(wparam.0) != WA_INACTIVE => self.load_if_changed(window),
            WM_MOUSEWHEEL => {
                self.scroll_by(window, -wheel_delta(wparam) * NOTCH_STEP / NOTCH);
                return HANDLED;
            }
            WM_KEYDOWN => return self.key(window, VIRTUAL_KEY(wparam.0 as u16)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => return self.grab(window, point_from(lparam)),
            WM_MOUSEMOVE => return self.drag(window, point_from(lparam)),
            WM_LBUTTONUP => return self.let_go(),
            WM_CAPTURECHANGED => self.grabbed_at.set(None),
            WM_TIMER => self.ring(window, wparam.0),
            WM_COMMAND if wparam.0 >> 16 == TEXT_CHANGED => self.search(window),
            WM_COMMAND if wparam.0 >> 16 == FOCUS_LOST => self.show_the_field(),
            WM_CTLCOLOREDIT => return Some(text_field::color_for(HDC(wparam.0 as _), theme::system_theme())),
            WM_SETTINGCHANGE if is_theme_change(lparam) => self.repaint_the_field(),
            _ => {}
        }

        None
    }
}

impl Captures {
    fn new(app_window: HWND, kit: Rc<CaptureKit>) -> Captures {
        let view = View {
            filter: Filter::All,
            query: String::new(),
            client: Size::default(),
            scroll: 0,
            scale: dialog::scale_of(app_window),
            is_confirming: false,
            copied: None,
        };
        let settings = kit.settings.load();

        Captures {
            app_window,
            keycaps: keys::keycaps(settings.hotkeys[AREA_HOTKEY]),
            settings,
            kit,
            field: OnceCell::new(),
            shelf: RefCell::default(),
            leaving: RefCell::default(),
            thumbnails: Rc::default(),
            arriving: RefCell::default(),
            view: RefCell::new(view),
            grabbed_at: Cell::new(None),
        }
    }

    fn with_shelf<T>(&self, look: impl FnOnce(&Shelf) -> T) -> T {
        let (kept, view) = (self.shelf.borrow(), self.view.borrow());

        look(&Shelf {
            captures: &kept.captures,
            copied: view.copied,
            keycaps: &self.keycaps,
            settings: &self.settings,
            filter: view.filter,
            query: &view.query,
            client: view.client,
            scroll: view.scroll,
            is_confirming: view.is_confirming,
            scale: view.scale,
        })
    }

    fn is_typing(&self) -> bool {
        self.field.get().is_some_and(|field| field.has_focus())
    }

    fn start_typing(&self, window: HWND) {
        let Some(field) = self.field.get() else {
            return;
        };

        field.show(true);
        field.take_focus();
        self.start_reading(window);
        dialog::invalidate(window);
    }

    fn leave_the_field(&self, window: HWND) {
        let _ = unsafe { SetFocus(Some(window)) };
        self.show_the_field();
    }

    fn show_the_field(&self) {
        if let Some(field) = self.field.get() {
            field.show(self.is_typing() || !self.view.borrow().query.is_empty());
        }
    }

    fn place_the_field(&self) {
        let fonts = self.kit.chrome_fonts.as_ref();
        let search = area_of(&self.pieces(self.view.borrow().scale, fonts), Control::Search);

        if let (Some(field), Some(search)) = (self.field.get(), search) {
            let scale = self.view.borrow().scale;
            field.place(text_field(search, scale), fonts, scale);
        }
    }

    fn repaint_the_field(&self) {
        if let Some(field) = self.field.get() {
            field.repaint();
        }
    }

    fn resize(&self, window: HWND) {
        let client = size_of_client(window);

        if client.width == 0 || client.height == 0 {
            return;
        }

        self.view.borrow_mut().client = client;
        self.scroll_by(window, 0);
        self.place_the_field();
    }

    fn rescale(&self, window: HWND, dpi: u32) {
        self.view.borrow_mut().scale = Scale::from_dpi(dpi as i32);
        self.read_thumbnails(window);
    }

    fn limit_size(&self, window: HWND, lparam: LPARAM) -> Option<LRESULT> {
        let limits = unsafe { (lparam.0 as *mut MINMAXINFO).as_mut() }?;
        let outer = dialog::outer_size(window, smallest_client(dialog::scale_of(window)));
        limits.ptMinTrackSize = POINT { x: outer.width, y: outer.height };

        HANDLED
    }

    fn load_if_changed(&self, window: HWND) {
        let listed: Vec<PathBuf> = self.kit.saved_captures().map(|(file, _)| file).collect();

        if self.field.get().is_some() && listed != self.shelf.borrow().files {
            self.load(window);
            self.scroll_by(window, 0);
        }
    }

    fn load(&self, window: HWND) {
        self.forget_what_was_asked();
        let (texts, today) = (self.kit.texts(), now());
        let before = self.shelf.take();

        let text_of = |file: &PathBuf| {
            let known = before.files.iter().position(|known| known == file);

            known.and_then(|index| before.captures[index].text.clone())
        };

        let (files, captures) = self
            .kit
            .saved_captures()
            .map(|(file, found)| {
                let is_copy = self.kit.kept_copies.is_copy(&file);
                let name = file.file_stem().map(|stem| stem.to_string_lossy().into_owned());

                let capture = Capture {
                    name: name.filter(|_| !is_copy),
                    size: size_label(found.size),
                    day: day_label(found.saved_at, today, texts),
                    time: time_label(found.saved_at),
                    is_copy,
                    text: text_of(&file),
                    is_leaving: self.leaving.borrow().contains(&file),
                };

                (file, capture)
            })
            .unzip();

        self.shelf.replace(Kept { files, captures });
        self.read_thumbnails(window);

        if self.arriving.borrow().texts.is_some() || !self.view.borrow().query.is_empty() {
            self.read_texts(window);
        }
    }

    fn forget_what_was_asked(&self) {
        let mut view = self.view.borrow_mut();
        view.is_confirming = false;
        view.copied = None;
    }

    fn read_thumbnails(&self, window: HWND) {
        let files = self.shelf.borrow().files.clone();
        let blank = files.iter().map(|_| None).collect();
        self.thumbnails.replace(blank);
        let frame = thumbnail_size(self.view.borrow().scale);
        self.arriving.borrow_mut().thumbnails = Some(read_thumbnails(files, frame));
        unsafe { SetTimer(Some(window), ARRIVAL_TIMER, ARRIVAL_MS, None) };
    }

    fn start_reading(&self, window: HWND) {
        if self.arriving.borrow().texts.is_none() {
            self.read_texts(window);
        }
    }

    fn read_texts(&self, window: HWND) {
        let unread = {
            let kept = self.shelf.borrow();
            let pairs = kept.files.iter().zip(&kept.captures);

            pairs.filter(|(_, capture)| capture.text.is_none()).map(|(file, _)| file.clone()).collect()
        };

        self.arriving.borrow_mut().texts = Some(read_texts(unread, self.settings.language));
        unsafe { SetTimer(Some(window), ARRIVAL_TIMER, ARRIVAL_MS, None) };
    }

    fn ring(&self, window: HWND, timer: usize) {
        match timer {
            ARRIVAL_TIMER => self.receive(window),
            LEAVING_TIMER => {
                self.finish_deleting();
                self.load(window);
                self.scroll_by(window, 0);
            }
            COPIED_TIMER => {
                self.view.borrow_mut().copied = None;
                dialog::invalidate(window);
            }
            _ => {}
        }

        if timer != ARRIVAL_TIMER {
            let _ = unsafe { KillTimer(Some(window), timer) };
        }
    }

    fn receive(&self, window: HWND) {
        let arriving = self.arriving.borrow();
        let (thumbnails, has_all_thumbnails) = received(arriving.thumbnails.as_ref());
        let (texts, has_all_texts) = received(arriving.texts.as_ref());
        let has_news = !thumbnails.is_empty() || !texts.is_empty();

        for (file, thumbnail) in thumbnails {
            if let Some(index) = self.index_of(&file) {
                self.thumbnails.borrow_mut()[index] = thumbnail;
            }
        }

        self.take_texts(texts);

        if has_all_thumbnails && has_all_texts {
            let _ = unsafe { KillTimer(Some(window), ARRIVAL_TIMER) };
        }

        if has_news {
            dialog::invalidate(window);
        }
    }

    fn take_texts(&self, texts: Vec<(PathBuf, String)>) {
        let shown = || self.with_shelf(|shelf| shelf.shown());
        let before = shown();

        for (file, text) in texts {
            if let Some(index) = self.index_of(&file) {
                self.shelf.borrow_mut().captures[index].text = Some(text);
            }
        }

        if shown() != before {
            self.view.borrow_mut().is_confirming = false;
        }
    }

    fn index_of(&self, file: &PathBuf) -> Option<usize> {
        self.shelf.borrow().files.iter().position(|kept| kept == file)
    }

    fn search(&self, window: HWND) {
        let Some(typed) = self.field.get().map(|field| field.text()) else {
            return;
        };

        if typed.is_empty() != self.view.borrow().query.is_empty() {
            self.repaint_the_field();
        }

        {
            let mut view = self.view.borrow_mut();
            view.query = typed;
            view.scroll = 0;
            view.is_confirming = false;
        }

        dialog::invalidate(window);
    }

    fn clear_the_search(&self, window: HWND) {
        if let Some(field) = self.field.get() {
            field.write("");
        }

        self.search(window);
    }

    fn choose(&self, window: HWND, filter: Filter) {
        {
            let mut view = self.view.borrow_mut();
            view.filter = filter;
            view.scroll = 0;
        }

        self.leave_the_field(window);
    }

    fn act(&self, window: HWND, index: usize, action: CaptureAction) {
        let (Some(file), Some(area)) =
            (self.shelf.borrow().files.get(index).cloned(), screen_areas::work_area_of(window))
        else {
            return;
        };

        match action {
            CaptureAction::Copy => {
                let copied = app_window::copy_again(self.app_window, &self.kit, &file);
                self.view.borrow_mut().copied = copied.map(|_| index);
                unsafe { SetTimer(Some(window), COPIED_TIMER, REPORT_SHOWN_MS, None) };
            }
            CaptureAction::Draw => app_window::draw_on(self.app_window, &self.kit, &file, area),
            CaptureAction::Pin => app_window::preview(self.app_window, &self.kit, &file, area),
            CaptureAction::Reveal => explorer::select_in_folder(&file),
            CaptureAction::Delete => self.delete(window, &[index]),
        }
    }

    fn delete(&self, window: HWND, indexes: &[usize]) {
        self.finish_deleting();

        {
            let mut kept = self.shelf.borrow_mut();
            let going = indexes.iter().filter_map(|index| kept.files.get(*index).cloned()).collect();
            self.leaving.replace(going);
            indexes.iter().for_each(|index| kept.captures[*index].is_leaving = true);
        }

        unsafe { SetTimer(Some(window), LEAVING_TIMER, LEAVING_MS, None) };
        self.scroll_by(window, 0);
        follow_the_pointer(window);
    }

    fn bring_back(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), LEAVING_TIMER) };
        self.leaving.take();
        self.shelf.borrow_mut().captures.iter_mut().for_each(|capture| capture.is_leaving = false);
        self.scroll_by(window, 0);
        follow_the_pointer(window);
    }

    fn finish_deleting(&self) {
        let files = self.leaving.take();

        if files.is_empty() {
            return;
        }

        let gone: Vec<Fingerprint> = files.iter().filter_map(|file| fingerprint(file)).collect();

        if !explorer::recycle(&files) {
            let texts = self.kit.texts();
            app_window::announce_failure(self.app_window, texts.delete_failed, texts);
        }

        gone.into_iter().for_each(|capture| self.kit.kept_drawings.forget(capture));
    }

    fn scroll_by(&self, window: HWND, step: i32) {
        let to = {
            let view = self.view.borrow();

            view.scroll + view.scale.px(step)
        };

        self.scroll_to(window, to);
    }

    fn scroll_to(&self, window: HWND, to: i32) {
        let to = to.clamp(0, self.with_shelf(|shelf| shelf.farthest()));
        let has_moved = std::mem::replace(&mut self.view.borrow_mut().scroll, to) != to;
        dialog::invalidate(window);

        if has_moved && self.grabbed_at.get().is_none() {
            follow_the_pointer(window);
        }
    }

    fn key(&self, window: HWND, key: VIRTUAL_KEY) -> Option<LRESULT> {
        if key != VK_ESCAPE || self.view.borrow().query.is_empty() {
            return self.scroll_with(window, key);
        }

        self.clear_the_search(window);

        HANDLED
    }

    fn scroll_with(&self, window: HWND, key: VIRTUAL_KEY) -> Option<LRESULT> {
        let (page, farthest) = self.with_shelf(|shelf| (shelf.page(), shelf.farthest()));
        let scroll = self.view.borrow().scroll;

        let to = match key {
            VK_NEXT => scroll + page,
            VK_PRIOR => scroll - page,
            VK_HOME => 0,
            VK_END => farthest,
            VK_DOWN => scroll + self.view.borrow().scale.px(LINE_STEP),
            VK_UP => scroll - self.view.borrow().scale.px(LINE_STEP),
            _ => return None,
        };

        self.scroll_to(window, to);

        HANDLED
    }

    fn grab(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let bar = self.with_shelf(|shelf| shelf.scroll_bar())?;
        let reach = bar.track.inflated(self.view.borrow().scale.px(BAR_REACH));

        if !reach.contains(at) {
            return None;
        }

        let is_on_the_thumb = (bar.thumb.top..bar.thumb.bottom).contains(&at.y);
        let grabbed = [bar.thumb.height() / 2, at.y - bar.thumb.top][usize::from(is_on_the_thumb)];
        self.grabbed_at.set(Some(grabbed));
        unsafe { SetCapture(window) };

        self.drag(window, at)
    }

    fn drag(&self, window: HWND, at: Point) -> Option<LRESULT> {
        let grabbed = self.grabbed_at.get()?;
        self.scroll_to(window, self.with_shelf(|shelf| shelf.scroll_with_thumb_at(at.y - grabbed)));

        HANDLED
    }

    fn let_go(&self) -> Option<LRESULT> {
        self.grabbed_at.take()?;
        let _ = unsafe { ReleaseCapture() };

        HANDLED
    }
}

fn follow_the_pointer(window: HWND) {
    let at = cursor_position(window);

    if Rect::sized(Point::default(), size_of_client(window)).contains(at) {
        let packed = LPARAM(((at.y as isize) << 16) | (at.x as isize & 0xFFFF));
        unsafe { SendMessageW(window, WM_MOUSEMOVE, Some(WPARAM(0)), Some(packed)) };
    }
}

#[cfg(test)]
mod tests {
    use std::{
        env::temp_dir,
        path::Path,
        thread::sleep,
        time::{Duration, Instant},
    };

    use windows::Win32::{
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
        UI::WindowsAndMessaging::{DestroyWindow, IsWindow},
    };

    use super::*;
    use crate::{
        application::ports::CaptureMemory,
        infrastructure::screenshots::{SCREENSHOT, tests::write_png},
        interface::settings_window::tests::kit,
    };

    const PATIENCE: Duration = Duration::from_secs(5);
    const SHORT_WAIT: Duration = Duration::from_millis(10);

    struct Listed(Vec<PathBuf>);

    impl CaptureMemory for Listed {
        fn recall_captures(&self) -> Vec<PathBuf> {
            self.0.clone()
        }

        fn remember_capture(&self, _file: &Path) {}
    }

    fn delete_once_read(file: &Path) {
        let asked_at = Instant::now();

        while std::fs::remove_file(file).is_err() {
            assert!(asked_at.elapsed() < PATIENCE);
            sleep(SHORT_WAIT);
        }
    }

    #[test]
    fn the_window_lists_the_captures_fills_their_pictures_and_narrows_them() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = register_class();
        let file = temp_dir().join(format!("capta-test-captures-{}.png", std::process::id()));
        let picture = Image {
            width: 300,
            height: 200,
            bgra_pixels: vec![0x0033_6699; 60_000],
        };
        write_png(&picture, &file, SCREENSHOT).unwrap();
        let memory = Listed(vec![file.clone(), temp_dir().join("capta-test-gone.png")]);
        let kit = Rc::new(CaptureKit { recent_captures: Rc::new(memory), ..kit() });
        let fonts = Rc::clone(&kit.chrome_fonts);
        let captures = Captures::new(HWND::default(), kit);
        let window = dialog::create(CLASS_NAME, "capta", captures, fonts).unwrap();
        let content = dialog::content_of::<Captures>(window).unwrap();
        let shown = || content.with_shelf(|shelf| shelf.shown());
        let listed = shown();
        let started = Instant::now();

        while content.thumbnails.borrow().iter().any(Option::is_none) && started.elapsed() < PATIENCE {
            sleep(Duration::from_millis(5));
            content.receive(window);
        }

        let pictures: Vec<Option<i32>> =
            content.thumbnails.borrow().iter().map(|picture| picture.as_ref().map(|picture| picture.width)).collect();
        content.activate(window, Control::Filter(Filter::Copied));
        let copied = shown();
        content.activate(window, Control::Filter(Filter::All));
        content.field.get().unwrap().write("nada");
        content.search(window);
        let found = shown();
        let width = thumbnail_size(content.view.borrow().scale).width;
        unsafe { DestroyWindow(window).unwrap() };
        delete_once_read(&file);

        assert_eq!((listed, copied, found), (vec![0], vec![], vec![]));
        assert_eq!(pictures, [Some(width)]);
    }

    #[test]
    fn a_deleted_capture_stays_on_disk_until_the_time_to_undo_is_over() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = register_class();
        let file = temp_dir().join(format!("capta-test-leaving-{}.png", std::process::id()));
        let picture = Image { width: 1, height: 1, bgra_pixels: vec![0x0033_6699] };
        write_png(&picture, &file, SCREENSHOT).unwrap();
        let kit = Rc::new(CaptureKit {
            recent_captures: Rc::new(Listed(vec![file.clone()])),
            ..kit()
        });
        let fonts = Rc::clone(&kit.chrome_fonts);
        let window = dialog::create(CLASS_NAME, "capta", Captures::new(HWND::default(), kit), fonts).unwrap();
        let content = dialog::content_of::<Captures>(window).unwrap();
        let shown = || content.with_shelf(|shelf| shelf.shown().len());
        let delete = Control::CaptureAction(0, CaptureAction::Delete);

        content.activate(window, delete);
        let after_deleting = (shown(), file.exists(), content.leaving.borrow().len());
        content.load(window);
        let after_loading = shown();
        content.activate(window, Control::UndoDelete);
        let after_undoing = (shown(), file.exists(), content.leaving.borrow().len());
        content.activate(window, delete);
        delete_once_read(&file);
        content.ring(window, LEAVING_TIMER);
        let after_the_time = content.leaving.borrow().len();
        unsafe { DestroyWindow(window).unwrap() };

        assert_eq!(after_deleting, (0, true, 1));
        assert_eq!(after_loading, 0);
        assert_eq!(after_undoing, (1, true, 0));
        assert_eq!(after_the_time, 0);
    }

    #[test]
    fn escape_clears_the_search_before_it_closes_the_window() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = register_class();
        let kit = Rc::new(CaptureKit { recent_captures: Rc::new(Listed(Vec::new())), ..kit() });
        let fonts = Rc::clone(&kit.chrome_fonts);
        let window = dialog::create(CLASS_NAME, "capta", Captures::new(HWND::default(), kit), fonts).unwrap();
        let content = dialog::content_of::<Captures>(window).unwrap();
        let escape = || unsafe { SendMessageW(window, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0.into())), None) };
        content.field.get().unwrap().write("nota");
        content.search(window);

        escape();
        let after_one = (unsafe { IsWindow(Some(window)) }.as_bool(), content.view.borrow().query.clone());
        escape();
        let after_two = unsafe { IsWindow(Some(window)) }.as_bool();

        assert_eq!(after_one, (true, String::new()));
        assert!(!after_two);
    }

    #[test]
    fn deleting_all_is_asked_again_when_the_captures_shown_change() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = register_class();
        let file = temp_dir().join(format!("capta-test-confirming-{}.png", std::process::id()));
        let picture = Image { width: 1, height: 1, bgra_pixels: vec![0x0033_6699] };
        write_png(&picture, &file, SCREENSHOT).unwrap();
        let kit = Rc::new(CaptureKit {
            recent_captures: Rc::new(Listed(vec![file.clone()])),
            ..kit()
        });
        let fonts = Rc::clone(&kit.chrome_fonts);
        let window = dialog::create(CLASS_NAME, "capta", Captures::new(HWND::default(), kit), fonts).unwrap();
        let content = dialog::content_of::<Captures>(window).unwrap();
        let is_confirming = || content.view.borrow().is_confirming;

        content.activate(window, Control::DeleteAll);
        content.take_texts(vec![(file.clone(), "nota".into())]);
        let after_a_text_out_of_the_search = is_confirming();
        content.load(window);
        let after_loading = is_confirming();
        content.view.borrow_mut().query = "fiscal".into();
        content.activate(window, Control::DeleteAll);
        content.take_texts(vec![(file.clone(), "nota fiscal".into())]);
        let after_a_text_found = is_confirming();
        unsafe { DestroyWindow(window).unwrap() };
        delete_once_read(&file);

        assert_eq!([after_a_text_out_of_the_search, after_loading, after_a_text_found], [true, false, false]);
    }
}
