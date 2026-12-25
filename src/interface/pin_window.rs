use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::Arc,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT},
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                DestroyWindow, HTCAPTION, KillTimer, PostMessageW, SHOW_WINDOW_CMD, SIZE_MINIMIZED, SW_MAXIMIZE,
                SW_MINIMIZE, SW_RESTORE, SetTimer, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CAPTURECHANGED,
                WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_ENDSESSION, WM_ENTERIDLE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO,
                WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MEASUREITEM, WM_MOUSEHWHEEL,
                WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_PAINT,
                WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE, WM_SIZING, WM_TIMER, WindowFromPoint,
            },
        },
    },
    core::Result,
};

use super::{
    app_window,
    chrome_painter::{ChromePainter, desk},
    editor_window,
    flattening::Sheet,
    messages::{
        LastPress, WM_MOUSELEAVE, ask_for_leave_notice, ask_for_leave_notice_from_the_frame, client_origin,
        cursor_position, held_modifiers, is_held_down, is_modifier_key, key_from, low_word, point_from, show_cursor,
        wheel_delta, whole_notches,
    },
    overlay::{self, Editing},
    picture_scene::{PictureScene, part_of, show},
    pin_pill::{AWAY_TIMER, FADE_TIMER, PILL_HOVERED, PinPill, REVEAL_TIMER, Reach},
    shimmering_reading::{SHIMMER_TIMER, ShimmeringReading, Step},
    window_state::{self, Message},
};
use crate::{
    application::{
        caption::CaptionAction,
        chrome::Label,
        pin::{PIN_MENU, Pin, PinAction, PinKind, PinLook},
        ports::{DeliveryFailure, Destination, Receipt, SettingsStore, TextMeasure},
        session::CaptureSession,
    },
    domain::{
        assembly::Assembly,
        backdrop::Scenery,
        cut_away::CutAway,
        geometry::{Point, Rect, Scale},
        input::{Key, Modifiers},
        paper::{paper_around, paper_color},
        picture::{Drawings, Editable, Picture},
        selection::Handle,
        shapes::Measure,
        texts::{Texts, texts},
    },
    infrastructure::{
        fonts::Fonts,
        frame::Frame,
        gdi::from_win_rect,
        icons::{self, Icon},
        popup_menu::{self, CaptionPlace, Entry, Menu},
        screen_areas::work_area_around,
        text_reader::TextCopy,
        theme::system_theme,
    },
};

const HANDLED: Option<LRESULT> = Some(LRESULT(0));
const CURSOR_WAS_SET: Option<LRESULT> = Some(LRESULT(1));
const PENCIL_PRESSED: u32 = WM_APP + 2;
const WHOLE_WANTED: u32 = WM_APP + 3;
const PIN_MENU_ICONS: [Icon; PIN_MENU.len()] = [
    icons::PEN,
    icons::COPY,
    icons::SHADOWED,
    icons::COPY_TEXT,
    icons::SAVE,
    icons::RESTORE,
    icons::MAXIMIZE,
    icons::CLOSE,
];
const ZOOM_ACTIONS: [CaptionAction; 3] = [CaptionAction::ZoomOut, CaptionAction::ActualSize, CaptionAction::ZoomIn];
const ZOOM_STEPS: [usize; 3] = [0, 1, 2];
const FIRST_ACTION: usize = ZOOM_STEPS.len();
const MENU_GROUPS: usize = 4;
const DONE_SHOWN_MS: u32 = 2500;
const DRAG_REACH: i32 = 4;

#[derive(Clone)]
pub struct PinKit {
    pub app_window: HWND,
    pub settings: Rc<dyn SettingsStore>,
    pub clipboard: Rc<dyn Destination>,
    pub framed_clipboard: Rc<dyn Destination>,
    pub text: Rc<TextCopy>,
    pub file: Rc<dyn Destination>,
    pub new_file: Rc<dyn Fn() -> Rc<dyn Destination>>,
    pub fonts: Rc<Fonts>,
    pub text_fonts: Rc<Fonts>,
}

impl PinKit {
    pub fn for_a_new_window(&self) -> Rc<PinKit> {
        Rc::new(PinKit { file: (self.new_file)(), ..self.clone() })
    }

    pub fn look_of(&self, kind: PinKind) -> PinLook {
        PinLook { kind, words: self.words() }
    }

    fn words(&self) -> &'static Texts {
        texts(self.settings.load().language)
    }
}

pub struct DrawnPicture {
    pub frame: Frame,
    pub corner: Point,
}

impl DrawnPicture {
    pub fn area(&self) -> Rect {
        self.frame.bounds().translated(self.corner)
    }
}

pub struct PinnedPicture {
    pub original: Frame,
    pub drawings: Drawings,
    pub is_saved: Cell<bool>,
    pub is_rearranged: bool,
    pub drawn: Option<DrawnPicture>,
    pub corner: Point,
    pub whole: Option<WholeCapture>,
}

pub struct WholeCapture {
    pub picture: Frame,
    pub cuts: Vec<CutAway>,
}

impl WholeCapture {
    fn behind(self, newer: Option<WholeCapture>, is_the_same_size: bool) -> Option<WholeCapture> {
        match newer {
            Some(newer) if newer.cuts.iter().any(CutAway::joins_others) => Some(newer),
            Some(newer) => Some(WholeCapture {
                cuts: self.cuts.into_iter().chain(newer.cuts).collect(),
                ..self
            }),
            None => is_the_same_size.then_some(self),
        }
    }

    fn corner_on_the_pin(&self) -> Point {
        self.cuts.iter().fold(Point::default(), |corner, cut| corner.translated(cut.corner.opposite()))
    }

    fn drawings(&self, drawings: &Drawings, measure: Measure<'_>) -> Drawings {
        let joint = self.cuts.first().map(|cut| cut.assembly.joint().clone());

        Drawings {
            shapes: self.cuts.iter().rev().fold(drawings.shapes.clone(), |shapes, cut| cut.undone(&shapes, measure)),
            grows: true,
            joint: joint.and_then(|joint| Assembly::of(joint).settled()),
            ..drawings.clone()
        }
    }
}

impl PinnedPicture {
    pub fn without_drawings(original: Frame) -> PinnedPicture {
        PinnedPicture {
            original,
            drawings: Drawings::default(),
            is_saved: Cell::new(false),
            is_rearranged: false,
            drawn: None,
            corner: Point::default(),
            whole: None,
        }
    }

    pub fn cut(part: DrawnPicture) -> PinnedPicture {
        PinnedPicture {
            corner: part.corner,
            ..PinnedPicture::without_drawings(part.frame)
        }
    }

    fn of(picture: &Picture) -> Result<PinnedPicture> {
        let Some(editable) = &picture.editable else {
            return Frame::from_image(&picture.image).map(PinnedPicture::without_drawings);
        };

        Ok(PinnedPicture {
            drawings: editable.drawings.clone(),
            is_saved: Cell::new(true),
            ..PinnedPicture::without_drawings(Frame::from_image(&editable.original)?)
        })
    }

    fn drawn_with(self, fonts: &Fonts, scale: Scale) -> Result<PinnedPicture> {
        if self.drawings.is_empty() {
            return Ok(self);
        }

        let (picture, shapes) = (self.original.bounds(), self.drawings.drawn());
        let scenery =
            self.drawings.backdrop.map(|backdrop| Scenery::new(backdrop, picture, &self.drawings.cards_of(picture)));

        let area = match (&scenery, self.drawings.grows) {
            (Some(scenery), _) => scenery.canvas(),
            (None, true) => paper_around(picture, shapes.iter().copied(), scale),
            (None, false) => picture,
        };

        let paper_color = paper_color(self.original.pixels(), picture.size()).unwrap_or(desk(system_theme()));
        let frame = Sheet { picture: &self.original, paper_color, scenery }.flattened(area, &shapes, fonts)?;
        fonts.forget();

        Ok(PinnedPicture {
            drawn: Some(DrawnPicture { frame, corner: area.origin() }),
            ..self
        })
    }

    fn whole_again(&self, fonts: &Fonts, scale: Scale) -> Option<Result<PinnedPicture>> {
        let whole = self.whole.as_ref()?;
        let measure = |text: &str, height: i32| fonts.measure(text, height);

        let dressed = |original| PinnedPicture {
            drawings: whole.drawings(&self.drawings, &measure),
            is_rearranged: whole.cuts.iter().any(CutAway::joins_others),
            ..PinnedPicture::without_drawings(original)
        };

        let original = whole.picture.region(whole.picture.bounds());

        Some(original.and_then(|original| dressed(original).drawn_with(fonts, scale)))
    }

    pub fn picture(&self) -> Picture {
        let editable = (!self.drawings.is_empty()).then(|| Editable {
            original: Arc::new(self.original.image()),
            drawings: self.drawings.clone(),
        });

        Picture { image: self.shown().image(), editable: editable.map(Rc::new) }
    }

    pub fn paper(&self) -> Rect {
        self.drawn.as_ref().map_or(self.original.bounds(), DrawnPicture::area)
    }

    fn shown(&self) -> &Frame {
        self.drawn.as_ref().map_or(&self.original, |drawn| &drawn.frame)
    }
}

type Arrange = fn(Pin, Rect) -> Pin;

pub struct ScreenPins {
    kit: Rc<PinKit>,
    arrange: Arrange,
    once_open: fn(HWND),
}

impl ScreenPins {
    pub fn new(kit: Rc<PinKit>) -> ScreenPins {
        ScreenPins {
            kit,
            arrange: over_the_whole_place,
            once_open: say_it_is_pinned,
        }
    }

    pub fn previews(kit: Rc<PinKit>) -> ScreenPins {
        ScreenPins { arrange: Pin::previewed_in, ..ScreenPins::new(kit) }
    }

    pub fn with_the_pencil(self) -> ScreenPins {
        ScreenPins { once_open: press_the_pencil, ..self }
    }

    fn open(&self, picture: &Picture, place: Rect) -> Result<()> {
        let pinned = PinnedPicture::of(picture)?;
        let look = self.kit.look_of(PinKind::Capture);
        let window = editor_window::create(place, look.title())?;
        let scale = editor_window::scale_of(window);

        let pinned = pinned.drawn_with(&self.kit.text_fonts, scale).inspect_err(|_| {
            let _ = unsafe { DestroyWindow(window) };
        })?;

        let pin = Pin::new(pinned.original.size(), look, scale, self.kit.fonts.clone()).around(pinned.paper());
        show_in(window, self.kit.for_a_new_window(), (self.arrange)(pin, place), pinned);
        (self.once_open)(window);

        Ok(())
    }
}

impl Destination for ScreenPins {
    fn deliver(&self, picture: &Picture, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        self.open(picture, place).map(|_| Receipt::Pinned).map_err(|_| DeliveryFailure::NotPinned)
    }
}

fn over_the_whole_place(pin: Pin, place: Rect) -> Pin {
    pin.over_the_whole(place, work_area_around(place).unwrap_or(place))
}

pub fn over_place(pin: Pin, place: Rect) -> Pin {
    pin.over(place, work_area_around(place).unwrap_or(place))
}

pub fn show_over(window: HWND, kit: Rc<PinKit>, pin: Pin, picture: PinnedPicture) {
    editor_window::restore_to(window, pin.window());
    show_in(window, kit, pin, picture);
}

pub fn show_in(window: HWND, kit: Rc<PinKit>, mut pin: Pin, picture: PinnedPicture) {
    let area = pin.window();
    pin.settle(editor_window::size_when_placed(window, area), editor_window::state_of(window));
    pin.light(true);

    let pinned = PinnedCapture {
        painter: ChromePainter::new(Rc::clone(&kit.fonts), pin.scale(), system_theme()),
        pill: PinPill::of(window),
        kit,
        picture,
        pin: RefCell::new(pin),
        grab: Cell::new(None),
        wheel_rest: Cell::new(0),
        open_menu: RefCell::new(Weak::new()),
        reading: ShimmeringReading::default(),
        last_press: LastPress::default(),
    };

    window_state::become_window_of(window, pinned, pin_proc);
    editor_window::stay_on_top(window);
    editor_window::show_at(window, area);
}

#[derive(Clone, Copy)]
struct Grab {
    at: Point,
    is_moving: bool,
}

struct PinnedCapture {
    kit: Rc<PinKit>,
    picture: PinnedPicture,
    painter: ChromePainter,
    pin: RefCell<Pin>,
    pill: PinPill,
    grab: Cell<Option<Grab>>,
    wheel_rest: Cell<i32>,
    open_menu: RefCell<Weak<Menu>>,
    reading: ShimmeringReading,
    last_press: LastPress,
}

unsafe extern "system" fn pin_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = Message { window, id, wparam, lparam };

    if matches!(id, PENCIL_PRESSED | WHOLE_WANTED | WM_CLOSE) && waits_for_the_menu(message) {
        return LRESULT(0);
    }

    if id == PENCIL_PRESSED {
        start_drawing(window);
        return LRESULT(0);
    }

    if id == WHOLE_WANTED {
        bring_back_the_whole(window);
        return LRESULT(0);
    }

    editor_window::handle_frame(message)
        .unwrap_or_else(|| window_state::dispatch::<PinnedCapture>(message, |pinned| pinned.handle(message)))
}

fn waits_for_the_menu(message: Message) -> bool {
    let pinned = window_state::state_of::<PinnedCapture>(message.window);
    let has_a_menu = pinned.is_some_and(|pinned| pinned.open_menu.borrow().upgrade().is_some());

    if has_a_menu {
        popup_menu::dismiss();
        let _ = unsafe { PostMessageW(Some(message.window), message.id, message.wparam, message.lparam) };
    }

    has_a_menu
}

fn start_drawing(window: HWND) {
    let app_window = window_state::state_of::<PinnedCapture>(window).map(|pinned| pinned.kit.app_window);

    let Some(capture_kit) = app_window.and_then(app_window::capture_kit) else {
        return;
    };

    let Some(PinnedCapture { kit, picture, pin, .. }) = window_state::detach(window) else {
        return;
    };

    let mut pin = pin.into_inner();
    pin.confirm(None);
    pin.end_report();
    pin.window_for_drawing(editor_window::standing_of(window));
    let editing = Editing {
        is_saved: picture.is_saved.get(),
        ..drawing_on(pin, kit, (picture.drawings, picture.is_rearranged, picture.whole))
    };
    overlay::draw_in(window, capture_kit, picture.original, editing);
}

fn bring_back_the_whole(window: HWND) {
    let Some(pinned) = window_state::state_of::<PinnedCapture>(window) else {
        return;
    };

    let picture = match pinned.picture.whole_again(&pinned.kit.text_fonts, pinned.pin.borrow().scale()) {
        Some(Ok(picture)) => picture,
        Some(Err(_)) => {
            let words = pinned.kit.words();
            app_window::announce_failure(pinned.kit.app_window, words.capture_failed, words);
            return;
        }
        None => return,
    };

    let Some(PinnedCapture { kit, picture: cut, pin, .. }) = window_state::detach(window) else {
        return;
    };

    let pin = pin.into_inner();
    let corner = cut.whole.as_ref().map(WholeCapture::corner_on_the_pin).unwrap_or_default();
    let place = pin.place_of(picture.paper().translated(corner));
    let whole = pin.cut_to(picture.original.size()).around(picture.paper());
    show_over(window, kit, over_the_whole_place(whole, place), picture);
}

pub fn say_it_is_pinned(window: HWND) {
    if let Some(pinned) = window_state::state_of::<PinnedCapture>(window) {
        pinned.reveal_the_pill(window);
        pinned.say(window, pinned.kit.words().pinned_here);
        repaint(window);
    }
}

type Before = (Drawings, bool, Option<WholeCapture>);

fn drawing_on(mut pin: Pin, kit: Rc<PinKit>, (drawings, was_rearranged, whole): Before) -> Editing {
    Editing {
        kit: Rc::clone(&kit),
        area: pin.window(),
        bar: pin.bar_for_drawing(),
        room: Box::new(pin.room_for_drawing()),
        viewport: pin.viewport(),
        drawings,
        is_saved: false,
        selecting: CaptureSession::draw_on_a_pin,
        pinning: Box::new(move |window, mut picture, viewport| {
            let standing = editor_window::standing_of(window);
            picture.is_rearranged |= was_rearranged;
            let is_cut = picture.original.size() != pin.picture();

            picture.whole = match whole {
                Some(whole) => whole.behind(picture.whole, !is_cut),
                None => picture.whole,
            };

            if is_cut {
                let paper = picture.paper();
                let place = pin.place_of(paper.translated(picture.corner));
                let cut = pin.cut_to(picture.original.size()).around(paper);
                show_over(window, kit, over_the_whole_place(cut, place), picture);
                return;
            }

            let has_a_new_backdrop = picture.drawings.backdrop.is_some() && pin.viewport().paper() != viewport.paper();
            pin.go_back_to_its_place(viewport, standing.window);
            pin.come_back_from(viewport);

            if has_a_new_backdrop {
                pin = pin.within(standing.work.size());
            }

            pin.window_for_viewing(standing);
            show_over(window, kit, pin, picture);
        }),
    }
}

impl PinnedCapture {
    fn handle(&self, message: Message) -> Option<LRESULT> {
        let Message { window, id, wparam, lparam } = message;

        match id {
            WM_PAINT => self.paint(window),
            WM_LBUTTONDOWN => self.press(window, point_from(lparam)),
            WM_LBUTTONDBLCLK if self.is_warning() && self.last_press.is_close_behind() => HANDLED,
            WM_LBUTTONDBLCLK if self.is_warning() => self.press(window, point_from(lparam)),
            WM_LBUTTONDBLCLK => self.double_click(window, point_from(lparam)),
            WM_MOUSEMOVE => self.move_pointer(window, point_from(lparam)),
            WM_LBUTTONUP => self.release(window),
            WM_CAPTURECHANGED => self.let_go(window),
            PILL_HOVERED => self.hover_the_pill(window, point_from(lparam)),
            WM_NCMOUSEMOVE => self.hover_the_frame(window),
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => self.leave(window),
            WM_MOUSEWHEEL => self.turn_wheel(window, wheel_delta(wparam)),
            WM_MOUSEHWHEEL => self.tilt_wheel(window, wheel_delta(wparam)),
            WM_RBUTTONUP => self.show_menu(window),
            WM_COMMAND => self.step_the_zoom(window, wparam),
            WM_MEASUREITEM => popup_menu::measure(lparam),
            WM_DRAWITEM => popup_menu::draw(lparam),
            WM_ENTERIDLE => popup_menu::frame_open_menus(),
            WM_SETCURSOR => self.set_cursor(window),
            WM_KEYDOWN if is_modifier_key(wparam) => None,
            WM_KEYDOWN if self.is_warning() && is_held_down(lparam) => HANDLED,
            WM_KEYDOWN => self.key(window, key_from(wparam), held_modifiers()),
            WM_ACTIVATE => self.light(window, low_word(wparam.0) != WA_INACTIVE),
            WM_SIZE => self.resize(window, wparam),
            WM_NCHITTEST => self.hit_test(window, lparam),
            WM_GETMINMAXINFO => Some(editor_window::limit_size(lparam, self.pin.borrow().smallest_window())),
            WM_SIZING => {
                editor_window::follow_the_pull(wparam, lparam, |edge, proposed| self.pull(window, edge, proposed))
            }
            WM_EXITSIZEMOVE => self.let_go_of_the_edge(window),
            WM_CLOSE => self.warn_before_closing(window),
            editor_window::WARN_BEFORE_QUITTING => self.warn_before_quitting(window),
            WM_QUERYENDSESSION => self.hold_ending(window),
            WM_ENDSESSION => Some(editor_window::ending_settled(window, wparam)),
            WM_TIMER if wparam.0 == overlay::REPORT_TIMER => self.end_confirmation(window),
            WM_TIMER if wparam.0 == SHIMMER_TIMER => self.take_reading_step(window),
            WM_TIMER if wparam.0 == overlay::TIP_TIMER => self.show_tip(window),
            WM_TIMER if wparam.0 == REVEAL_TIMER => self.follow_the_pointer(window),
            WM_TIMER if wparam.0 == AWAY_TIMER => self.leave_when_away(window),
            WM_TIMER if wparam.0 == FADE_TIMER => self.fade_the_pill(),
            _ => None,
        }
    }

    fn is_warning(&self) -> bool {
        self.pin.borrow().is_warning()
    }

    fn has_unsaved_drawings(&self) -> bool {
        !self.picture.is_saved.get() && (self.picture.is_rearranged || !self.picture.drawings.is_empty())
    }

    fn warn_before_closing(&self, window: HWND) -> Option<LRESULT> {
        if !self.has_unsaved_drawings() || self.is_warning() {
            return None;
        }

        editor_window::bring_forward(window);
        let standing = editor_window::standing_of(window);
        self.pin.borrow_mut().warn_of(&self.picture.drawings, standing);
        self.show_the_words();

        repaint(window)
    }

    fn warn_before_quitting(&self, window: HWND) -> Option<LRESULT> {
        if !self.has_unsaved_drawings() {
            return Some(editor_window::HAS_NOTHING_TO_LOSE);
        }

        self.warn_before_closing(window);
        editor_window::bring_forward(window);

        Some(editor_window::HAS_UNSAVED_DRAWINGS)
    }

    fn hold_ending(&self, window: HWND) -> Option<LRESULT> {
        let warned = self.warn_before_quitting(window)?;

        Some(editor_window::hold_ending_for(window, warned, self.kit.words().unsaved_drawings))
    }

    fn withdraw_the_warning(&self, window: HWND) {
        if self.pin.borrow_mut().withdraw_the_warning() {
            self.show_the_words();
            repaint(window);
        }
    }

    fn light(&self, window: HWND, is_active: bool) -> Option<LRESULT> {
        self.pin.borrow_mut().light(is_active);
        repaint(window);

        None
    }

    fn resize(&self, window: HWND, wparam: WPARAM) -> Option<LRESULT> {
        if wparam.0 as u32 == SIZE_MINIMIZED {
            self.hide_the_pill();
            return self.hover(window, None);
        }

        let state = editor_window::state_of(window);

        if self.pin.borrow().starts_drawing_as(state) {
            ask_to_draw(window);
        }

        self.pin.borrow_mut().settle(editor_window::size_of_client(window), state);

        let has_the_pill = self.pin.borrow().has_the_pill();

        match has_the_pill {
            true => self.reveal_the_pill(window),
            false => self.hide_the_pill(),
        }

        repaint(window)
    }

    fn pull(&self, window: HWND, edge: Handle, proposed: Rect) -> Rect {
        let work = editor_window::standing_of(window).work;
        self.hide_the_pill();

        self.pin.borrow_mut().pull(edge, proposed, work)
    }

    fn let_go_of_the_edge(&self, window: HWND) -> Option<LRESULT> {
        self.pin.borrow_mut().let_go_of_the_edge();
        self.follow_the_pointer(window);

        None
    }

    fn hit_test(&self, window: HWND, lparam: LPARAM) -> Option<LRESULT> {
        let at = point_from(lparam).translated(client_origin(window).opposite());

        self.pin.borrow().moves_natively_at(at).then_some(LRESULT(HTCAPTION as isize))
    }

    fn set_cursor(&self, window: HWND) -> Option<LRESULT> {
        let cursor = self.pin.borrow().cursor_at(cursor_position(window));
        show_cursor(cursor);

        CURSOR_WAS_SET
    }

    fn press(&self, window: HWND, at: Point) -> Option<LRESULT> {
        self.last_press.note();
        self.hide_tip(window);

        if self.pin.borrow().is_on_the_warning(at) {
            return self.save_and_close(window);
        }

        let action = self.pin.borrow().action_at(at);

        if action != Some(CaptionAction::Close) {
            self.withdraw_the_warning(window);
        }

        if let Some(action) = action {
            return self.press_caption(window, action);
        }

        unsafe { SetCapture(window) };
        let is_on_a_bar = self.pin.borrow_mut().press_scroll_bar(at);
        let is_held = !is_on_a_bar && self.pin.borrow().is_held_by_the_picture_at(at);
        self.grab.set(is_held.then_some(Grab { at, is_moving: false }));

        repaint(window)
    }

    fn save_and_close(&self, window: HWND) -> Option<LRESULT> {
        self.act(window, PinAction::Save);

        match self.has_unsaved_drawings() {
            true => HANDLED,
            false => close(window),
        }
    }

    fn press_caption(&self, window: HWND, action: CaptionAction) -> Option<LRESULT> {
        match action {
            CaptionAction::ZoomOut => self.zoom(window, |pin| pin.zoom_by(-1)),
            CaptionAction::ActualSize => self.zoom(window, Pin::zoom_to_actual_size),
            CaptionAction::ZoomIn => self.zoom(window, |pin| pin.zoom_by(1)),
            CaptionAction::Draw => ask_to_draw(window),
            CaptionAction::CopyText => self.act(window, PinAction::CopyText),
            CaptionAction::Finish | CaptionAction::Pin => HANDLED,
            CaptionAction::Save => self.act(window, PinAction::Save),
            CaptionAction::Copy => self.act(window, PinAction::Copy),
            CaptionAction::More => self.show_more(window),
            CaptionAction::Minimize => {
                self.hide_the_pill();
                show_as(window, SW_MINIMIZE)
            }
            CaptionAction::Maximize => show_as(window, SW_MAXIMIZE),
            CaptionAction::Restore => show_as(window, SW_RESTORE),
            CaptionAction::Close => close(window),
        }
    }

    fn double_click(&self, window: HWND, at: Point) -> Option<LRESULT> {
        if self.pin.borrow().maximizes_on_double_click(at) {
            return self.press_caption(window, CaptionAction::Maximize);
        }

        self.press(window, at)
    }

    fn move_pointer(&self, window: HWND, at: Point) -> Option<LRESULT> {
        if self.pin.borrow_mut().drag_scroll_bar(at) {
            return repaint(window);
        }

        self.grab.get().map_or_else(|| self.hover(window, Some(at)), |grab| self.drag(window, at, grab))
    }

    fn drag(&self, window: HWND, at: Point, grab: Grab) -> Option<LRESULT> {
        let moved = at.translated(grab.at.opposite());
        let reach = self.pin.borrow().scale().px(DRAG_REACH);

        if !grab.is_moving && moved.x.abs().max(moved.y.abs()) < reach {
            return HANDLED;
        }

        if !grab.is_moving {
            self.grab.set(Some(Grab { is_moving: true, ..grab }));
            self.hide_the_pill();
        }

        editor_window::place(window, editor_window::area_of(window).translated(moved));

        HANDLED
    }

    fn release(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { ReleaseCapture() };

        self.let_go(window)
    }

    fn let_go(&self, window: HWND) -> Option<LRESULT> {
        let has_moved = self.grab.take().is_some_and(|grab| grab.is_moving);
        self.pin.borrow_mut().let_go_of_the_scroll_bar();

        if has_moved {
            self.follow_the_pointer(window);
        }

        HANDLED
    }

    fn hover(&self, window: HWND, pointer: Option<Point>) -> Option<LRESULT> {
        if pointer.is_some() {
            let _ = ask_for_leave_notice(window);
            self.come_near();
        }

        self.point_at_a_button(window, pointer);

        self.hover_the_picture(window, pointer)
    }

    fn hover_the_picture(&self, window: HWND, pointer: Option<Point>) -> Option<LRESULT> {
        if self.pin.borrow_mut().hover(pointer) {
            repaint(window);
        }

        HANDLED
    }

    fn hover_the_pill(&self, window: HWND, at: Point) -> Option<LRESULT> {
        self.pill.stay();

        if !self.pin.borrow().has_the_pill() {
            self.reveal_the_pill(window);
        }

        self.point_at_a_button(window, Some(at));

        HANDLED
    }

    fn point_at_a_button(&self, window: HWND, at: Option<Point>) {
        if self.pin.borrow_mut().hover_the_pill(at) {
            unsafe { SetTimer(Some(window), overlay::TIP_TIMER, overlay::TIP_DELAY_MS, None) };
            self.show_the_pill();
        }

        if self.pin.borrow_mut().hover_the_warning(at) {
            self.show_the_words();
            repaint(window);
        }
    }

    fn show_tip(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { KillTimer(Some(window), overlay::TIP_TIMER) };

        if self.pin.borrow_mut().show_tip() {
            self.show_the_words();
        }

        HANDLED
    }

    fn hide_tip(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), overlay::TIP_TIMER) };
        self.pin.borrow_mut().hide_tip();
        self.show_the_words();
    }

    fn hover_the_frame(&self, window: HWND) -> Option<LRESULT> {
        let _ = ask_for_leave_notice_from_the_frame(window);
        self.come_near();
        self.hover(window, None);

        None
    }

    fn come_near(&self) {
        self.pill.stay();

        if self.pin.borrow().may_have_the_pill() {
            self.pill.come_soon();
        }
    }

    fn leave(&self, window: HWND) -> Option<LRESULT> {
        self.pill.leave_soon();
        self.point_at_a_button(window, Some(cursor_position(window)));

        self.hover_the_picture(window, None)
    }

    fn leave_when_away(&self, window: HWND) -> Option<LRESULT> {
        let has_a_menu = self.open_menu.borrow().strong_count() > 0;
        let is_near = is_under_the_pointer(window) || self.pin.borrow().is_near_the_pill(cursor_position(window));

        if has_a_menu || is_near {
            return HANDLED;
        }

        self.pin.borrow_mut().tuck_away();
        self.pill.leave();
        self.show_the_words();

        HANDLED
    }

    fn reveal_the_pill(&self, window: HWND) {
        self.pin.borrow_mut().reveal(editor_window::standing_of(window));
        self.show_the_pill();
    }

    fn hide_the_pill(&self) {
        self.pin.borrow_mut().tuck_away();
        self.pill.vanish();
        self.show_the_words();
    }

    fn fade_the_pill(&self) -> Option<LRESULT> {
        self.pill.fade(&self.painter);

        HANDLED
    }

    fn show_the_pill(&self) {
        let look = self.pin.borrow().pill();
        look.into_iter().for_each(|look| self.pill.show(look, &self.painter));
        self.show_the_words();
    }

    fn show_the_words(&self) {
        let (notice, tip) = {
            let pin = self.pin.borrow();
            let is_outside = pin.notice_inside().is_none();

            (pin.notice().filter(|_| is_outside).cloned(), pin.tip())
        };

        match (notice, tip) {
            (Some(notice), _) => {
                let reach = [Reach::Through, Reach::Pressed][usize::from(notice.button.is_some())];

                self.pill.say((self.painter.notice_surface(notice.area), reach), |scene| {
                    self.painter.paint_notice(scene, notice.area.origin(), &notice);
                });
            }
            (None, Some(tip)) => self.pill.say((self.painter.tip_surface(tip.area), Reach::Through), |scene| {
                let alone = Rect::sized(Point::default(), tip.area.size());
                self.painter.paint_editor_tip(scene, &Label { area: alone, ..tip });
            }),
            (None, None) => self.pill.hush(),
        }
    }

    fn pick_from(&self, window: HWND, groups: &[Vec<Entry>], under: Option<Rect>) -> Option<usize> {
        let groups: Vec<&[Entry]> = groups.iter().map(Vec::as_slice).collect();
        let menu = Menu::with(window, editor_window::scale_of(window), &groups).ok().map(Rc::new);
        self.open_menu.replace(menu.as_ref().map_or_else(Weak::new, Rc::downgrade));
        let pick = |menu: Rc<Menu>| under.map_or_else(|| menu.pick(), |button| menu.pick_under(button));
        let picked = menu.and_then(|menu| popup_menu::index_of(pick(menu)));
        self.follow_the_pointer(window);

        picked
    }

    fn follow_the_pointer(&self, window: HWND) -> Option<LRESULT> {
        if !is_under_the_pointer(window) {
            return self.leave(window);
        }

        let _ = ask_for_leave_notice(window);
        self.reveal_the_pill(window);

        HANDLED
    }

    fn turn_wheel(&self, window: HWND, delta: i32) -> Option<LRESULT> {
        let (steps, rest) = whole_notches(self.wheel_rest.get() + delta);
        self.wheel_rest.set(rest);

        self.zoom(window, |pin| pin.turn_wheel(steps, held_modifiers()))
    }

    fn tilt_wheel(&self, window: HWND, delta: i32) -> Option<LRESULT> {
        let (steps, rest) = whole_notches(self.wheel_rest.get() - delta);
        self.wheel_rest.set(rest);
        self.pin.borrow_mut().tilt_wheel(steps);

        repaint(window)
    }

    fn zoom(&self, window: HWND, change: impl FnOnce(&mut Pin)) -> Option<LRESULT> {
        change(&mut self.pin.borrow_mut());
        let area = self.pin.borrow_mut().window_for_viewing(editor_window::standing_of(window));
        editor_window::place(window, area);

        repaint(window)
    }

    fn key(&self, window: HWND, key: Key, modifiers: Modifiers) -> Option<LRESULT> {
        if key == Key::Escape {
            return close(window);
        }

        self.withdraw_the_warning(window);

        match (key, modifiers.is_control, modifiers.is_shift) {
            (Key::C, true, false) => self.act(window, PinAction::Copy),
            (Key::C, true, true) => self.act(window, PinAction::CopyText),
            (Key::S, true, false) => self.act(window, PinAction::Save),
            (Key::V, true, false) => self.pin_pasted_image(),
            _ => None,
        }
    }

    fn pin_pasted_image(&self) -> Option<LRESULT> {
        app_window::pin_pasted_image(self.kit.app_window);

        HANDLED
    }

    fn show_menu(&self, window: HWND) -> Option<LRESULT> {
        self.withdraw_the_warning(window);
        let picked = self.pick_from(window, &self.menu_of(|_| true), None);

        self.act_on(window, picked)
    }

    fn show_more(&self, window: HWND) -> Option<LRESULT> {
        let button = self.pin.borrow().menu_anchor().map(|area| area.translated(client_origin(window)));
        let picked = self.pick_from(window, &self.menu_of(|action| !action.has_a_button()), button);
        let button_now = self.pin.borrow().menu_anchor();
        button_now.into_iter().for_each(|button| self.pill.forget_a_press_on(button));

        self.act_on(window, picked)
    }

    fn act_on(&self, window: HWND, picked: Option<usize>) -> Option<LRESULT> {
        let action = picked.and_then(|index| PIN_MENU.get(index.checked_sub(FIRST_ACTION)?).copied());

        action.and_then(|action| self.act(window, action)).or(HANDLED)
    }

    fn menu_of(&self, is_shown: impl Fn(PinAction) -> bool) -> Vec<Vec<Entry>> {
        let [size, _] = self.pin.borrow().size_and_zoom();
        let mut groups: [Vec<Entry>; MENU_GROUPS] = Default::default();
        groups[0].extend([Entry::Caption { label: size, place: CaptionPlace::InTheMiddle }, self.zoom_steps()]);
        let commands = PIN_MENU.into_iter().zip(self.kit.words().pin_menu).zip(PIN_MENU_ICONS).enumerate();

        for (index, ((action, label), icon)) in commands {
            if is_shown(action) && (action != PinAction::BringBackTheWhole || self.picture.whole.is_some()) {
                let id = popup_menu::command_at(FIRST_ACTION + index);
                groups[action.group() + 1].push(Entry::command(id, label, icon));
            }
        }

        groups.into_iter().filter(|group| !group.is_empty()).collect()
    }

    fn zoom_steps(&self) -> Entry {
        let [_, percent] = self.pin.borrow().size_and_zoom();

        Entry::Steps { ids: ZOOM_STEPS.map(popup_menu::command_at), label: percent }
    }

    fn step_the_zoom(&self, window: HWND, wparam: WPARAM) -> Option<LRESULT> {
        let step = popup_menu::index_of(low_word(wparam.0) as i32).and_then(|index| ZOOM_ACTIONS.get(index))?;
        self.press_caption(window, *step);
        let menu = self.open_menu.borrow().upgrade();
        menu.iter().for_each(|menu| _ = menu.change(&self.zoom_steps()));

        HANDLED
    }

    fn act(&self, window: HWND, action: PinAction) -> Option<LRESULT> {
        match action {
            PinAction::Draw => ask_to_draw(window),
            PinAction::Copy => self.deliver_to(window, self.kit.clipboard.as_ref(), CaptionAction::Copy),
            PinAction::CopyWithShadow => {
                self.deliver_to(window, self.kit.framed_clipboard.as_ref(), CaptionAction::Copy)
            }
            PinAction::CopyText => self.read_text(window),
            PinAction::Save => self.deliver_to(window, self.kit.file.as_ref(), CaptionAction::Save),
            PinAction::BringBackTheWhole => ask_for_the_whole(window),
            PinAction::DrawInFullScreen => show_as(window, SW_MAXIMIZE),
            PinAction::Close => close(window),
        }
    }

    fn deliver_to(&self, window: HWND, destination: &dyn Destination, action: CaptionAction) -> Option<LRESULT> {
        let delivery = destination.deliver(&self.picture.picture(), editor_window::area_of(window));

        self.report(window, delivery, action)
    }

    fn read_text(&self, window: HWND) -> Option<LRESULT> {
        self.reading.start(window, &self.kit.text, self.picture.shown().image());

        HANDLED
    }

    fn take_reading_step(&self, window: HWND) -> Option<LRESULT> {
        match self.reading.step(window, &self.kit.text) {
            Step::Wait => HANDLED,
            Step::Paint => repaint(window),
            Step::Done(delivery) => {
                repaint(window);
                self.report(window, delivery, CaptionAction::CopyText)
            }
        }
    }

    fn report(
        &self,
        window: HWND,
        delivery: std::result::Result<Receipt, DeliveryFailure>,
        action: CaptionAction,
    ) -> Option<LRESULT> {
        self.picture.is_saved.set(self.picture.is_saved.get() || matches!(delivery, Ok(Receipt::Saved(_))));
        app_window::announce(self.kit.app_window, &delivery, self.kit.words());

        if delivery.is_err() {
            return HANDLED;
        }

        self.pin.borrow_mut().confirm(Some(action));

        if action == CaptionAction::CopyText {
            self.say(window, self.kit.words().done_in_editor[1]);
        }

        unsafe { SetTimer(Some(window), overlay::REPORT_TIMER, DONE_SHOWN_MS, None) };
        self.show_the_pill();

        repaint(window)
    }

    fn say(&self, window: HWND, text: &str) {
        self.pin.borrow_mut().report(text.to_owned(), editor_window::standing_of(window));
        unsafe { SetTimer(Some(window), overlay::REPORT_TIMER, DONE_SHOWN_MS, None) };
        self.show_the_words();
    }

    fn end_confirmation(&self, window: HWND) -> Option<LRESULT> {
        let _ = unsafe { KillTimer(Some(window), overlay::REPORT_TIMER) };
        self.pin.borrow_mut().confirm(None);
        self.pin.borrow_mut().end_report();
        self.show_the_pill();
        self.leave_when_away(window);

        repaint(window)
    }

    fn paint(&self, window: HWND) -> Option<LRESULT> {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(window, &mut paint) };
        let dirty = from_win_rect(paint.rcPaint);

        if let Ok(scene) = self.compose(dirty) {
            show(dc, &scene, dirty);
        }

        let _ = unsafe { EndPaint(window, &paint) };

        HANDLED
    }

    fn compose(&self, dirty: Rect) -> Result<Frame> {
        let (pin, picture) = (self.pin.borrow(), self.picture.shown());
        let from_the_corner = self.picture.paper().origin().opposite();

        let under = PictureScene {
            viewport: pin.viewport(),
            desk: self.painter.desk(),
            scenery: None,
        };

        let mut scene = under.compose(dirty, |area| part_of(picture, area.translated(from_the_corner)))?;
        self.reading.paint(&mut scene, dirty.origin(), pin.viewport());

        for bar in pin.scroll_bars() {
            self.painter.paint_scroll_bar(&mut scene, dirty.origin(), bar);
        }

        if let Some(bar) = pin.title_bar() {
            self.painter.paint_window_bar(&mut scene, dirty.origin(), &bar);
        }

        if let Some(notice) = pin.notice_inside() {
            self.painter.paint_notice(&mut scene, dirty.origin(), notice);
        }

        Ok(scene)
    }
}

fn is_under_the_pointer(window: HWND) -> bool {
    let at = cursor_position(window).translated(client_origin(window));

    unsafe { WindowFromPoint(POINT { x: at.x, y: at.y }) == window }
}

fn ask_for_the_whole(window: HWND) -> Option<LRESULT> {
    let _ = unsafe { PostMessageW(Some(window), WHOLE_WANTED, WPARAM(0), LPARAM(0)) };

    HANDLED
}

fn ask_to_draw(window: HWND) -> Option<LRESULT> {
    press_the_pencil(window);

    HANDLED
}

fn press_the_pencil(window: HWND) {
    let _ = unsafe { PostMessageW(Some(window), PENCIL_PRESSED, WPARAM(0), LPARAM(0)) };
}

fn show_as(window: HWND, state: SHOW_WINDOW_CMD) -> Option<LRESULT> {
    let _ = unsafe { ShowWindow(window, state) };

    HANDLED
}

fn repaint(window: HWND) -> Option<LRESULT> {
    let _ = unsafe { InvalidateRect(Some(window), None, false) };

    HANDLED
}

fn close(window: HWND) -> Option<LRESULT> {
    window_state::close(window);

    HANDLED
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::{
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                DispatchMessageW, FindWindowExW, GW_OWNER, GWL_EXSTYLE, GetMessageW, GetWindow, GetWindowLongPtrW,
                IsWindow, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, SendMessageW, WM_MOUSEFIRST, WM_MOUSELAST,
                WS_EX_TRANSPARENT,
            },
        },
        core::{PCWSTR, w},
    };

    use super::*;
    use crate::{
        application::{chrome::ChromeText, ports::TextMeasure, session::Ending},
        domain::{
            backdrop::Backdrop,
            geometry::Size,
            image::Image,
            layers::Layer,
            shapes::{Badge, Extra, Extras, Font, Ink, PALETTE, Stage, Stroke, Text},
            texts::PORTUGUESE,
        },
        infrastructure::{
            fonts::{CHROME_FACE, TEXT_FACE},
            frame::tests::frame_of,
        },
        interface::{floating_window::shadow_room, messages::packed, pin_pill, settings_window},
    };

    const SCREEN: Size = Size { width: 640, height: 420 };
    const AREA: Rect = Rect { left: 100, top: 60, right: 560, bottom: 380 };
    const CURVE_ROUNDING: u8 = 10;
    const PIXELS_OFF: usize = 3;
    const STROKES: [Stroke; 10] = [
        Stroke::Spotlight,
        Stroke::Pen,
        Stroke::Line,
        Stroke::Arrow,
        Stroke::Rectangle,
        Stroke::Ellipse,
        Stroke::Marker,
        Stroke::Pixelate,
        Stroke::Blur,
        Stroke::Magnifier,
    ];

    fn screen() -> Frame {
        let pixel = |index: i32| 0xFF00_0000 | (index.wrapping_mul(7919) as u32 & 0x00FF_FFFF);
        let pixels: Vec<u32> = (0..SCREEN.width * SCREEN.height).map(|index| pixel(index / 5)).collect();

        frame_of(SCREEN.width, &pixels)
    }

    fn drawn(index: usize, stroke: Stroke) -> Layer {
        let color = PALETTE[index % PALETTE.len()];
        let at = Point {
            x: 120 + 140 * (index as i32 % 3),
            y: 80 + 90 * (index as i32 / 3),
        };
        let stage = Stage { room: AREA, scale: Scale::from_dpi(96), zoom: 300 };
        let started = stroke.start(at, Ink { color, width: 6, opacity: 255 });
        let mut shape = started.staged(stage).unwrap_or(started);
        shape.extend(at.translated(Point { x: 60, y: 20 }));
        shape.extend(at.translated(Point { x: 110, y: 60 }));
        let styled = shape.with_extras(Extras::NONE.toggled(Extra::Rounded));

        Layer::from(styled.unwrap_or(shape))
    }

    fn drawings(fonts: &Fonts) -> Vec<Layer> {
        let mut text = Text::new(Point { x: 200, y: 330 }, Font { color: PALETTE[1], height: 24 });
        text.write("Olá, mundo");
        text.lay_out(&|words, height| fonts.measure(words, height));
        let badge = Badge::new(Point { x: 500, y: 350 }, 1, PALETTE[0], 32);
        let strokes = STROKES.into_iter().enumerate().map(|(index, stroke)| drawn(index, stroke));

        strokes.chain([Rc::new(text) as Layer, Rc::new(badge)]).collect()
    }

    fn session_with(shapes: Vec<Layer>, fonts: &Rc<Fonts>) -> CaptureSession {
        let text = ChromeText {
            measure: Rc::new(Fonts::new(CHROME_FACE).unwrap()),
            texts: &PORTUGUESE,
        };
        let bounds = Rect::sized(Point::default(), SCREEN);
        let mut session = CaptureSession::new(bounds, Scale::from_dpi(96), fonts.clone(), text);
        session.draw_on_the_picture(Drawings { shapes, grows: false, ..Drawings::default() });
        session.preselect(AREA);

        session
    }

    fn saved(screen: &Frame, shapes: Vec<Layer>, fonts: &Rc<Fonts>) -> Picture {
        let session = session_with(shapes, fonts);
        let area = session.exported_area(Ending::Save).unwrap();
        let shown: Vec<_> = session.shapes().collect();
        let image =
            Sheet { picture: screen, paper_color: 0, scenery: None }.flattened(area, &shown, fonts).unwrap().image();

        let editable = Editable {
            original: Arc::new(screen.region(area).unwrap().image()),
            drawings: Drawings::from_notes(&session.drawings_over(area).notes().unwrap()).unwrap(),
        };

        Picture { image, editable: Some(Rc::new(editable)) }
    }

    fn look_alike(one: &Image, other: &Image) -> bool {
        let gap = |(one, other): (&u32, &u32)| {
            let channels = one.to_le_bytes().into_iter().zip(other.to_le_bytes());

            channels.map(|(one, other)| one.abs_diff(other)).max().unwrap_or_default()
        };

        let gaps: Vec<u8> = one.bgra_pixels.iter().zip(&other.bgra_pixels).map(gap).filter(|gap| *gap > 0).collect();

        gaps.len() <= PIXELS_OFF && gaps.iter().all(|gap| *gap <= CURVE_ROUNDING)
    }

    fn reopened(picture: &Picture, fonts: &Fonts) -> Image {
        let pinned = PinnedPicture::of(picture).unwrap().drawn_with(fonts, Scale::from_dpi(96)).unwrap();

        pinned.shown().image()
    }

    #[test]
    fn a_reopened_capture_brings_back_its_background_and_what_was_drawn_on_it() {
        let (screen, fonts) = (screen(), Rc::new(Fonts::new(TEXT_FACE).unwrap()));
        let backdrop = Backdrop { corner: 24, ..Backdrop::default() }.with_swatch(6);
        let mut session = session_with(drawings(&fonts), &fonts);
        let mut across = Stroke::Line.start(Point { x: 80, y: 70 }, Ink { color: PALETTE[3], width: 6, opacity: 255 });
        across.extend(Point { x: 200, y: 70 });
        let mut shapes = session.finished_drawings().shapes;
        shapes.push(Layer::from(across));
        session.draw_on_the_picture(Drawings {
            shapes,
            grows: false,
            backdrop: Some(backdrop),
            ..Drawings::default()
        });
        let shown: Vec<_> = session.shapes().collect();
        let sheet = Sheet {
            picture: &screen,
            paper_color: 0,
            scenery: Some(Scenery::new(backdrop, AREA, &[AREA])),
        };
        let saved = sheet.flattened(backdrop.canvas(AREA), &shown, &fonts).unwrap().image();

        let editable = Editable {
            original: Arc::new(screen.region(AREA).unwrap().image()),
            drawings: Drawings::from_notes(&session.drawings_over(AREA).notes().unwrap()).unwrap(),
        };

        let picture = Picture { image: saved, editable: Some(Rc::new(editable)) };
        let again = reopened(&picture, &fonts);

        assert_eq!((again.width, again.height), (picture.image.width, picture.image.height));
        assert!(look_alike(&again, &picture.image));
    }

    #[test]
    fn a_reopened_capture_looks_as_it_was_saved() {
        let (screen, fonts) = (screen(), Rc::new(Fonts::new(TEXT_FACE).unwrap()));

        for shape in drawings(&fonts) {
            let note = shape.noted().unwrap();
            let picture = saved(&screen, vec![shape], &fonts);
            let again = reopened(&picture, &fonts);

            assert_eq!((again.width, again.height), (AREA.width(), AREA.height()), "{note}");
            assert!(look_alike(&again, &picture.image), "{note}");
        }

        let picture = saved(&screen, drawings(&fonts), &fonts);

        assert!(look_alike(&reopened(&picture, &fonts), &picture.image));
    }

    #[test]
    fn a_pin_with_drawings_hands_over_what_it_shows_and_what_is_under_it() {
        let (screen, fonts) = (screen(), Rc::new(Fonts::new(TEXT_FACE).unwrap()));
        let picture = saved(&screen, drawings(&fonts), &fonts);
        let pinned = PinnedPicture::of(&picture).unwrap().drawn_with(&fonts, Scale::from_dpi(96)).unwrap();
        let handed = pinned.picture();
        let editable = handed.editable.unwrap();

        assert!(look_alike(&handed.image, &picture.image));
        assert!(editable.original.bgra_pixels == screen.region(AREA).unwrap().pixels());
        assert_eq!(editable.drawings.notes(), picture.editable.unwrap().drawings.notes());
        assert!(PinnedPicture::without_drawings(screen).picture().editable.is_none());
    }

    struct Accepting;

    impl Destination for Accepting {
        fn deliver(&self, _: &Picture, _: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
            Ok(Receipt::Saved("captura.png".into()))
        }
    }

    fn pin_on_the_screen(picture: PinnedPicture) -> HWND {
        pin_saving_to(settings_window::tests::kit().clipboard_as_is, picture)
    }

    fn pin_saving_to(file: Rc<dyn Destination>, picture: PinnedPicture) -> HWND {
        let _ = (editor_window::register_class(), pin_pill::register_class());
        let kit = settings_window::tests::kit();
        let settings = kit.settings;
        let nowhere = kit.clipboard_as_is;
        let new_file = nowhere.clone();
        let fonts = kit.chrome_fonts;
        let kit = Rc::new(PinKit {
            app_window: HWND::default(),
            settings: settings.clone(),
            clipboard: nowhere.clone(),
            framed_clipboard: nowhere.clone(),
            text: Rc::new(TextCopy::new(HWND::default(), settings)),
            file,
            new_file: Rc::new(move || new_file.clone()),
            fonts: fonts.clone(),
            text_fonts: fonts,
        });
        let window = editor_window::create(AREA, "pin").unwrap();
        let look = kit.look_of(PinKind::Capture);
        let pin = Pin::new(picture.original.size(), look, editor_window::scale_of(window), kit.fonts.clone());
        show_in(window, kit, pin, picture);

        window
    }

    fn dispatch_what_waits() {
        let mut message = MSG::default();

        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
    }

    fn is_open(window: HWND) -> bool {
        unsafe { IsWindow(Some(window)) }.as_bool()
    }

    fn buttons_of(pin: HWND) -> [HWND; 3] {
        let mut found = Vec::new();
        let mut after = None;

        while let Ok(window) = unsafe { FindWindowExW(None, after, w!("capta.pin.buttons"), PCWSTR::null()) } {
            after = Some(window);
            found.extend(unsafe { GetWindow(window, GW_OWNER) }.ok().filter(|owner| *owner == pin).map(|_| window));
        }

        found.try_into().unwrap()
    }

    fn visible_of(windows: &[HWND]) -> Vec<HWND> {
        windows.iter().copied().filter(|window| unsafe { IsWindowVisible(*window) }.as_bool()).collect()
    }

    fn point_at_the_buttons_of(pin: HWND) {
        unsafe { SendMessageW(pin, PILL_HOVERED, None, Some(packed(Point::default()))) };
    }

    fn press_the_button(pin: HWND, windows: &[HWND], action: CaptionAction) {
        let center = {
            let pinned = window_state::state_of::<PinnedCapture>(pin).unwrap();
            let buttons = pinned.pin.borrow().pill().unwrap().buttons;

            buttons.into_iter().find(|button| button.action == action).unwrap().area.center()
        };

        let (button, at) = reachable_at(pin, windows, center);
        unsafe { SendMessageW(button, WM_LBUTTONDOWN, None, Some(at)) };
    }

    fn reachable_at(pin: HWND, windows: &[HWND], on_the_pin: Point) -> (HWND, LPARAM) {
        let on_the_screen = on_the_pin.translated(client_origin(pin));
        let is_hit = |window: &&HWND| editor_window::area_of(**window).contains(on_the_screen);

        let is_reachable = |window: &&HWND| {
            let style = unsafe { GetWindowLongPtrW(**window, GWL_EXSTYLE) };

            style as u32 & WS_EX_TRANSPARENT.0 == 0
        };

        let button = *windows.iter().filter(is_hit).find(is_reachable).unwrap();

        (button, packed(on_the_screen.translated(client_origin(button).opposite())))
    }

    #[test]
    #[ignore]
    fn the_buttons_stand_outside_the_pin_and_go_with_it() {
        let pin = pin_on_the_screen(PinnedPicture::without_drawings(screen()));
        let windows = buttons_of(pin);
        let place = |area: Rect| editor_window::place(pin, area);
        let point_at_the_buttons = || point_at_the_buttons_of(pin);
        let gap_above = || {
            let pinned = window_state::state_of::<PinnedCapture>(pin).unwrap();
            let panel = pinned.pin.borrow().pill().unwrap().panel;

            -panel.bottom
        };

        assert!(visible_of(&windows).is_empty());

        place(AREA.translated(Point { x: 0, y: 200 }));
        point_at_the_buttons();
        assert_eq!(visible_of(&windows).len(), 2);
        assert!(gap_above() > 0);

        place(AREA.translated(Point { x: 20, y: 0 }));
        place(Rect { right: 500, bottom: 340, ..AREA });
        point_at_the_buttons();
        press_the_button(pin, &windows, CaptionAction::Copy);
        let _ = unsafe { EnableWindow(pin, false) };
        press_the_button(pin, &windows, CaptionAction::Minimize);
        assert_eq!(visible_of(&windows).len(), 2);

        let _ = unsafe { EnableWindow(pin, true) };
        press_the_button(pin, &windows, CaptionAction::Minimize);
        assert!(visible_of(&windows).is_empty());

        show_as(pin, SW_RESTORE);
        point_at_the_buttons();
        press_the_button(pin, &windows, CaptionAction::Close);
        dispatch_until(|| !is_open(pin));
        assert!(windows.into_iter().all(|window| !is_open(window)));
    }

    fn drawn_on() -> PinnedPicture {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let drawings = Drawings { shapes: vec![drawn(1, Stroke::Pen)], ..Drawings::default() };
        let picture = PinnedPicture { drawings, ..PinnedPicture::without_drawings(screen()) };

        picture.drawn_with(&fonts, Scale::from_dpi(96)).unwrap()
    }

    #[test]
    #[ignore]
    fn save_and_close_leaves_only_when_the_drawings_were_saved() {
        let refusing = settings_window::tests::kit().clipboard_as_is;

        let stays = |file: Rc<dyn Destination>| {
            let pin = pin_saving_to(file, drawn_on());
            window_state::state_of::<PinnedCapture>(pin).unwrap().save_and_close(pin);
            dispatch_what_waits();

            is_open(pin)
        };

        assert_eq!((stays(refusing), stays(Rc::new(Accepting))), (true, false));
    }

    #[test]
    #[ignore]
    fn the_three_dots_skip_what_has_a_button_and_only_a_cut_pin_offers_the_whole_back() {
        let whole = WholeCapture { picture: screen(), cuts: vec![CutAway::default()] };
        let cut = PinnedPicture {
            whole: Some(whole),
            ..PinnedPicture::without_drawings(screen())
        };

        let counts = |picture: PinnedPicture| {
            let pin = pin_on_the_screen(picture);
            let pinned = window_state::state_of::<PinnedCapture>(pin).unwrap();
            let count = |menu: Vec<Vec<Entry>>| menu.iter().flatten().count();

            (count(pinned.menu_of(|_| true)), count(pinned.menu_of(|action| !action.has_a_button())))
        };

        assert_eq!(counts(PinnedPicture::without_drawings(screen())), (9, 6));
        assert_eq!(counts(cut), (10, 7));
    }

    #[test]
    fn a_pin_cut_twice_keeps_the_first_whole_unless_captures_were_joined_since() {
        let whole = |left: i32| WholeCapture {
            picture: screen(),
            cuts: vec![CutAway { corner: Point { x: left, y: 0 }, ..CutAway::default() }],
        };
        let corners = |kept: Option<WholeCapture>| kept.map(|kept| kept.cuts.iter().map(|cut| cut.corner.x).collect());

        assert_eq!(corners(whole(10).behind(Some(whole(20)), false)), Some(vec![10, 20]));
        assert_eq!(corners(whole(10).behind(None, true)), Some(vec![10]));
        assert_eq!(corners(whole(10).behind(None, false)), None::<Vec<i32>>);
    }

    #[test]
    #[ignore]
    fn a_pin_minimized_by_windows_comes_back_without_its_buttons() {
        let pin = pin_on_the_screen(PinnedPicture::without_drawings(screen()));
        let windows = buttons_of(pin);
        point_at_the_buttons_of(pin);
        let before = visible_of(&windows).len();
        show_as(pin, SW_MINIMIZE);
        show_as(pin, SW_RESTORE);

        assert_eq!((before, visible_of(&windows).len()), (2, 0));
    }

    #[test]
    #[ignore]
    fn a_quick_second_press_on_the_three_dots_is_forgotten_as_a_slow_one_is() {
        let pin = pin_on_the_screen(PinnedPicture::without_drawings(screen()));
        point_at_the_buttons_of(pin);
        let pinned = window_state::state_of::<PinnedCapture>(pin).unwrap();
        let more = pinned.pin.borrow().menu_anchor().unwrap();

        let [_, buttons, _] = [WM_LBUTTONUP, WM_LBUTTONDOWN, WM_LBUTTONDBLCLK].map(|press| {
            let (button, at) = reachable_at(pin, &buttons_of(pin), more.center());
            unsafe { PostMessageW(Some(button), press, WPARAM(0), at) }.unwrap();
            pinned.pill.forget_a_press_on(more);

            button
        });

        let mut left = MSG::default();

        let is_next = |left: &mut MSG| {
            unsafe { PeekMessageW(left, Some(buttons), WM_MOUSEFIRST, WM_MOUSELAST, PM_REMOVE) }.as_bool()
        };

        assert!(is_next(&mut left) && left.message == WM_LBUTTONUP);
        assert!(!is_next(&mut left));
    }

    #[test]
    #[ignore]
    fn the_buttons_of_a_pin_leave_when_another_one_is_under_the_pointer() {
        let new_pin = || pin_on_the_screen(PinnedPicture::without_drawings(screen()));
        let below = new_pin();
        let pointer = cursor_position(below).translated(client_origin(below));
        let around = Rect::sized(pointer, Size { width: 1, height: 1 });

        let keeps_its_buttons = || {
            unsafe { SendMessageW(below, WM_TIMER, Some(WPARAM(AWAY_TIMER)), None) };
            window_state::state_of::<PinnedCapture>(below).unwrap().pin.borrow().has_the_pill()
        };

        editor_window::place(below, around.inflated(80));
        point_at_the_buttons_of(below);
        let alone = keeps_its_buttons();
        editor_window::place(new_pin(), around.inflated(40));

        assert_eq!((alone, keeps_its_buttons()), (true, false));
    }

    #[test]
    #[ignore]
    fn a_minimized_tiny_pin_comes_back_with_its_warning_in_sight() {
        let pin = pin_on_the_screen(PinnedPicture {
            is_rearranged: true,
            ..PinnedPicture::without_drawings(Frame::blank(Size { width: 80, height: 30 }).unwrap())
        });

        let windows = buttons_of(pin);
        show_as(pin, SW_MINIMIZE);
        unsafe { SendMessageW(pin, WM_CLOSE, None, None) };
        let work = editor_window::standing_of(pin).work;
        let [words] = visible_of(&windows).try_into().unwrap();
        let told = editor_window::area_of(words).deflated(shadow_room(editor_window::scale_of(pin)).x);

        assert!(is_open(pin));
        assert_eq!(told.intersection(work), Some(told));
    }

    fn dispatch_until(is_done: impl Fn() -> bool) {
        let mut message = MSG::default();

        while !is_done() && unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            unsafe { DispatchMessageW(&message) };
        }
    }

    #[test]
    #[ignore]
    fn a_pin_told_to_close_while_its_menu_is_open_closes_the_menu_first() {
        let window = pin_on_the_screen(PinnedPicture::without_drawings(screen()));
        close(window);
        unsafe { SendMessageW(window, WM_RBUTTONUP, None, None) };

        assert!(is_open(window));

        dispatch_until(|| !is_open(window));
    }
}
