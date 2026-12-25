use std::path::{Path, PathBuf};

use super::*;
use crate::{
    application::{carrying::JoinedChrome, join_panel::JoinChrome, session::WantedCapture},
    domain::joint::Piece,
    infrastructure::saved_captures,
};

const SHELF_POLL_MS: u32 = 30;

pub struct ShownPanel {
    pub chrome: JoinChrome,
    pub thumbnails: Vec<Rc<Image>>,
}

pub struct ShownPieces {
    pub chrome: JoinedChrome,
    pub carried: Option<Rc<Image>>,
}

impl Overlay {
    pub fn tend_the_shelf(&self, window: HWND) {
        let is_joining = self.session.borrow().is_joining();

        if !self.was_joining.replace(is_joining) && is_joining {
            self.fill_the_shelf(window);
        }

        if !is_joining {
            return;
        }

        self.hand_over_a_flat_picture();
        self.offer_the_clipboard(window);
        let wanted = self.session.borrow_mut().take_wanted_capture();

        if let Some(wanted) = wanted {
            self.bring(window, wanted);
        }
    }

    fn fill_the_shelf(&self, window: HWND) {
        let frame = self.session.borrow().thumbnail_of_a_capture();
        let files = self.kit.saved_captures().map(|(file, _)| file).take(TILE_COUNT).collect();
        self.shelf.fill(self.composition.borrow().source(0), files, frame);
        unsafe { SetTimer(Some(window), SHELF_TIMER, SHELF_POLL_MS, None) };
        self.offer_the_shelf(window);
    }

    pub fn receive_thumbnails(&self, window: HWND) -> Outcome {
        self.shelf.take_what_arrived();

        if !self.shelf.is_filling() {
            let _ = unsafe { KillTimer(Some(window), SHELF_TIMER) };
        }

        self.offer_the_shelf(window);

        Outcome::Handled
    }

    fn offer_the_shelf(&self, window: HWND) {
        self.change(window, |session| session.offer_captures(self.shelf.sources()));
    }

    fn hand_over_a_flat_picture(&self) {
        if !self.session.borrow().wants_a_flat_picture() {
            return;
        }

        if let Ok(source) = self.composition.borrow_mut().keep_as_shown() {
            self.session.borrow_mut().receive_flat_picture(source);
        }
    }

    fn offer_the_clipboard(&self, window: HWND) {
        let has_image = clipboard::has_image();

        if self.session.borrow().can_paste() != has_image {
            self.change(window, |session| session.allow_pasting(has_image));
        }
    }

    pub fn pastes_a_capture(&self, key: WPARAM) -> bool {
        let is_free = self.room.is_some() && !self.session.borrow().takes_a_paste();

        is_free && key_from(key) == Key::V && held_modifiers().is_control && clipboard::has_image()
    }

    fn bring(&self, window: HWND, wanted: WantedCapture) {
        let file = match wanted {
            WantedCapture::Tile(tile) => self.shelf.file_at(tile),
            WantedCapture::Copied => None,
        };

        let image = match &file {
            Some(file) => saved_captures::read(file).ok(),
            None => clipboard::pasted_image(window),
        };

        match image.and_then(|image| Frame::from_image(&image).ok()) {
            Some(picture) => self.join(window, picture, file.as_deref()),
            None => self.announce_a_failure(self.kit.texts().join.not_read),
        }
    }

    fn join(&self, window: HWND, picture: Frame, file: Option<&Path>) {
        let from = picture.bounds();
        let source = self.composition.borrow_mut().add(picture);
        let mut is_joined = false;
        self.change(window, |session| is_joined = session.join(Piece { source, tile: source, from }));

        if !is_joined {
            self.composition.borrow_mut().drop_the_newest();
            self.announce_a_failure(self.kit.texts().join.too_large);
            return;
        }

        if let Some(file) = file {
            self.shelf.note_source(&PathBuf::from(file), source);
            self.offer_the_shelf(window);
        }
    }

    fn announce_a_failure(&self, what: &'static str) {
        app_window::announce_failure(self.app_window, what, self.kit.texts());
    }

    pub fn show_what_was_joined(&self, window: HWND) {
        if self.session.borrow().is_pulling_the_gap() {
            self.look_through(window, self.viewport.get().showing_the_paper());
            return;
        }

        if self.session.borrow().is_joining() {
            self.side_panel.show_the_paper(window, self.viewport.get());
            self.settle(window);
            self.scroll_to(window, self.viewport.get().showing_the_paper());
        }
    }

    pub fn shown_panel(&self, session: &CaptureSession) -> Option<ShownPanel> {
        session.join_chrome().map(|chrome| ShownPanel { chrome, thumbnails: self.shelf.thumbnails() })
    }

    pub fn shown_pieces(&self, session: &CaptureSession, composition: &Composition) -> Option<ShownPieces> {
        let chrome = session.joined_chrome()?;

        Some(ShownPieces {
            carried: chrome.carried.and_then(|area| self.carried_picture(area.size(), session, composition)),
            chrome,
        })
    }

    fn carried_picture(&self, size: Size, session: &CaptureSession, composition: &Composition) -> Option<Rc<Image>> {
        let carry = session.carried()?;
        let shapes: Vec<Drawn<'_>> = carry.shapes.iter().map(|layer| layer.as_ref()).collect();
        let sheet = Sheet { scenery: None, ..sheet_of(composition, session) };

        self.shelf.carried((carry.spot, size), || sheet.flattened(carry.spot, &shapes, &self.text_fonts.0))
    }

    pub fn leave_a_hole(&self, (part, area): (&mut Frame, Rect), shown: &Shown) {
        let spot = shown.session.carried().and_then(|carry| carry.spot.intersection(area));

        if let Some(spot) = spot.filter(|_| shown.sheet.scenery.is_none()) {
            part.fill(spot, area.origin(), shown.sheet.paper_color);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use windows::Win32::{
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
        UI::{
            Input::KeyboardAndMouse::VK_RETURN,
            WindowsAndMessaging::{DispatchMessageW, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, SendMessageW},
        },
    };

    use super::{super::tests::drawn_on, *};
    use crate::{
        application::{
            join_panel::JoinPart,
            page_window::PageWindow,
            panel_parts::DialChrome,
            pin::{PinKind, PinLook},
            ports::CaptureMemory,
        },
        domain::{joint::Arrangement, joint::GAPS, texts::PORTUGUESE},
        infrastructure::{
            fonts::CHROME_FACE,
            frame::tests::frame_of,
            screenshots::{SCREENSHOT, tests::write_png},
        },
        interface::{chrome_painter::tests::update_region, settings_window::tests::kit},
    };

    const NO_MODIFIERS: Modifiers = Modifiers { is_control: false, is_shift: false };
    const PAPER: u32 = 0xFFFF_FFFF;
    const STAGE: Rect = Rect { left: 267, top: 0, right: 1167, bottom: 700 };
    const FULL_HD: Size = Size { width: 1920, height: 1080 };
    const FOUR_K: Size = Size { width: 3840, height: 2160 };
    const LARGE_WINDOW: Rect = Rect { left: 0, top: 0, right: 1800, bottom: 1000 };
    const PULLS: i32 = 40;

    struct Bench {
        overlay: Overlay,
        window: Rect,
    }

    impl Bench {
        fn new() -> Bench {
            let picture = noise(Size { width: 300, height: 240 }, 1);
            let overlay = drawn_on(picture, [Point { x: 60, y: 60 }, Point { x: 240, y: 180 }]);
            let bench = Bench { overlay, window: Rect { left: 0, ..STAGE } };
            bench.change(|session| session.look_through(session.viewport().framed_on(STAGE)));

            bench
        }

        fn change(&self, change: impl FnOnce(&mut CaptureSession)) -> Vec<Rect> {
            let mut session = self.overlay.session.borrow_mut();
            change(&mut session);
            let dirty = session.take_dirty();
            let is_rearranged = self.overlay.composition.borrow_mut().follow(session.assembly()).unwrap();
            drop(session);
            let whole = is_rearranged.then_some(self.window);

            dirty.into_iter().chain(self.overlay.follow_the_paper()).chain(whole).collect()
        }

        fn shown(&self) -> Frame {
            let (session, composition) = (self.overlay.session.borrow(), self.overlay.composition.borrow());
            let shown = self.overlay.shown(&session, &composition);

            self.overlay.compose(self.window, &shown).unwrap()
        }

        fn repaints_all_that_changes(&self, what: &str, change: impl FnOnce(&mut CaptureSession)) {
            let before = self.shown();
            let dirty = self.change(change);
            let after = self.shown();
            let width = self.window.width();
            let changed = before.pixels().iter().zip(after.pixels()).zip(0..).filter(|((old, new), _)| old != new);
            let places: Vec<Point> = changed.map(|(_, index)| Point { x: index % width, y: index / width }).collect();
            let missed = places.iter().find(|at| !dirty.iter().any(|area| area.contains(**at)));

            assert!(!places.is_empty(), "{what} changes nothing");
            assert_eq!(missed, None, "{what}");
        }

        fn join(&self, size: Size, seed: u32) {
            let picture = noise(size, seed);
            let from = picture.bounds();
            let source = self.overlay.composition.borrow_mut().add(picture);
            self.change(|session| assert!(session.join(Piece { source, tile: source, from })));
        }

        fn middle_of(&self, piece: usize) -> Point {
            let session = self.overlay.session.borrow();
            let spot = session.assembly().joint().laid().spots[piece].1;

            session.viewport().area_on_window(spot).center()
        }
    }

    fn noise(size: Size, seed: u32) -> Frame {
        let shade = |index: u32| 0xFF00_0000 | (index + seed).wrapping_mul(2_654_435_761) >> 8;

        frame_of(size.width, &(0..(size.width * size.height) as u32).map(shade).collect::<Vec<_>>())
    }

    #[test]
    fn carrying_a_capture_repaints_all_that_changed_with_and_without_a_background() {
        for keys in [&[Key::J][..], &[Key::D, Key::J][..]] {
            let bench = Bench::new();

            for key in keys {
                bench.change(|session| assert_eq!(session.key(*key, NO_MODIFIERS), Reaction::Continue));
            }

            bench.join(Size { width: 200, height: 240 }, 7);
            let (from, to) = (bench.middle_of(0), bench.middle_of(1));
            bench.repaints_all_that_changes("pointing", |session| session.move_to(from, NO_MODIFIERS));
            bench.change(|session| assert_eq!(session.press(from, NO_MODIFIERS), Reaction::Continue));

            for (step, x) in [from.x + 30, from.x + 60, to.x + 20, to.x + 30].into_iter().enumerate() {
                let at = Point { x, y: from.y + 20 };
                bench.repaints_all_that_changes(&format!("step {step}"), |session| session.move_to(at, NO_MODIFIERS));
            }

            bench.repaints_all_that_changes("dropping", |session| assert_eq!(session.release(), Reaction::Continue));
            assert_eq!(bench.overlay.session.borrow().assembly().joint().pieces()[0].source, 1);
        }
    }

    #[test]
    fn marking_a_strip_repaints_all_that_changed() {
        let bench = Bench::new();
        bench.change(|session| assert_eq!(session.key(Key::K, NO_MODIFIERS), Reaction::Continue));
        let middle = bench.middle_of(0);
        let below = |by: i32| Point { y: middle.y + by, ..middle };
        bench.change(|session| assert_eq!(session.press(middle, NO_MODIFIERS), Reaction::Continue));

        for by in [30, 70, 20, -40] {
            bench.repaints_all_that_changes(&by.to_string(), |session| session.move_to(below(by), NO_MODIFIERS));
        }

        bench.change(|session| assert_eq!(session.release(), Reaction::Continue));
        let inside = |by: i32| Point { x: middle.x - 120, y: middle.y + by };
        bench.change(|session| assert_eq!(session.press(inside(-20), NO_MODIFIERS), Reaction::Continue));

        for by in [10, 60, -50] {
            bench.repaints_all_that_changes(&format!("moving by {by}"), |session| {
                session.move_to(inside(by), NO_MODIFIERS);
            });
        }

        bench.change(|session| assert_eq!(session.release(), Reaction::Continue));

        bench.repaints_all_that_changes("taking it out", |session| {
            assert_eq!(session.key(Key::Enter, NO_MODIFIERS), Reaction::Continue);
        });
    }

    #[test]
    fn the_space_and_the_ways_of_the_panel_change_the_picture_and_the_copy_shows_every_capture() {
        let bench = Bench::new();
        bench.change(|session| assert_eq!(session.key(Key::J, NO_MODIFIERS), Reaction::Continue));
        bench.join(Size { width: 200, height: 240 }, 7);
        let way = JoinPart::Way(Arrangement::Column);
        let below = bench.overlay.session.borrow().join_chrome().unwrap().ways.items[1].area.center();

        bench.repaints_all_that_changes(&format!("{way:?}"), |session| {
            assert_eq!(session.press(below, NO_MODIFIERS), Reaction::Continue);
        });

        bench.change(|session| assert_eq!(session.release(), Reaction::Continue));
        let reset = bench.overlay.session.borrow().join_chrome().unwrap().reset.unwrap().word.area.center();

        bench.repaints_all_that_changes("the reset", |session| {
            assert_eq!(session.press(reset, NO_MODIFIERS), Reaction::Continue);
        });

        bench.change(|session| assert_eq!(session.release(), Reaction::Continue));
        bench.change(|session| assert_eq!(session.press(below, NO_MODIFIERS), Reaction::Continue));
        bench.change(|session| assert_eq!(session.release(), Reaction::Continue));
        let copied = bench.overlay.picture(Ending::Copy).unwrap();
        let editable = copied.editable.unwrap();

        assert_eq!((copied.image.width, copied.image.height), (300, 240 + 16 + 240));
        assert_eq!(editable.drawings.cards_of(Rect::default()).len(), 2);
        assert_eq!((editable.original.width, editable.original.height), (300, 496));
    }

    struct Files(Vec<PathBuf>);

    impl CaptureMemory for Files {
        fn recall_captures(&self) -> Vec<PathBuf> {
            self.0.clone()
        }

        fn remember_capture(&self, _file: &Path) {}
    }

    struct HiddenEditor {
        window: HWND,
        overlay: &'static Overlay,
    }

    impl HiddenEditor {
        fn new(picture: Frame, files: Vec<PathBuf>) -> HiddenEditor {
            HiddenEditor::in_a_window(Rect { left: 100, top: 40, right: 1300, bottom: 840 }, picture, files)
        }

        fn in_a_window(area: Rect, picture: Frame, files: Vec<PathBuf>) -> HiddenEditor {
            let _ = editor_window::register_class();
            let window = editor_window::create(area, "hidden").unwrap();
            let kit = CaptureKit { recent_captures: Rc::new(Files(files)), ..kit() };
            let stage = stage_of(window, &picture);
            let overlay = Overlay::new(HWND::default(), Rc::new(kit), picture, stage);
            overlay.start_on_picture(Drawings::default(), CaptureSession::draw_on_a_page);
            take_over(window, overlay, editor_proc);

            HiddenEditor {
                window,
                overlay: window_state::state_of::<Overlay>(window).unwrap(),
            }
        }

        fn press_key(&self, key: u8) {
            unsafe { SendMessageW(self.window, WM_KEYDOWN, Some(WPARAM(usize::from(key))), Some(LPARAM(1))) };
        }

        fn point(&self, message: u32, at: Point) {
            let place = LPARAM((at.y << 16 | at.x) as isize);
            unsafe { SendMessageW(self.window, message, Some(WPARAM(1)), Some(place)) };
        }

        fn drag(&self, from: Point, to: Point) {
            self.point(WM_LBUTTONDOWN, from);
            self.point(WM_MOUSEMOVE, Point { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 });
            self.point(WM_MOUSEMOVE, to);
            self.point(WM_LBUTTONUP, to);
        }

        fn wait_for_the_thumbnails(&self) {
            while self.overlay.shelf.is_filling() {
                let mut message = MSG::default();
                std::thread::sleep(Duration::from_millis(5));

                while unsafe { PeekMessageW(&mut message, Some(self.window), 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&message) };
                }
            }
        }

        fn time_a_pull(&self, name: &str, track: Rect) {
            let client = Rect::sized(Point::default(), editor_window::size_of_client(self.window));
            let screen = Frame::blank(client.size()).unwrap();
            self.point(WM_LBUTTONDOWN, track.center());

            let mut times: Vec<[Duration; 2]> = (0..PULLS)
                .map(|step| {
                    let x = track.left + (track.width() - 1) * (step * 7 % PULLS) / PULLS;
                    let started = Instant::now();
                    self.point(WM_MOUSEMOVE, Point { x, ..track.center() });
                    let moved = started.elapsed();
                    self.overlay.paint_areas(screen.dc(), &[client]);

                    [moved, started.elapsed() - moved]
                })
                .collect();

            self.point(WM_LBUTTONUP, track.center());
            times.sort_by_key(|[moved, painted]| *moved + *painted);
            println!("{name}: moved and painted in {:?}, worst {:?}", times[times.len() / 2], times[times.len() - 1]);
        }

        fn sources(&self) -> Vec<usize> {
            let session = self.overlay.session.borrow();

            session.assembly().joint().laid().spots.iter().map(|(piece, _)| piece.source).collect()
        }

        fn middle_of(&self, piece: usize) -> Point {
            let session = self.overlay.session.borrow();
            let spot = session.assembly().joint().laid().spots[piece].1;

            session.viewport().area_on_window(spot).center()
        }

        fn shows_the_picture_on_the_map(&self) -> bool {
            let size = self.overlay.composition.borrow().picture().size();
            let room = self.overlay.room.as_ref().unwrap();
            let map = room.map(size, editor_window::size_of_client(self.window)).unwrap();

            self.overlay.on_map(|rail| Some(rail.thumbnail_size())) == Some(map.thumbnail().size())
        }
    }

    fn stage_of(window: HWND, picture: &Frame) -> Stage {
        let (size, scale) = (editor_window::size_of_client(window), editor_window::scale_of(window));
        let look = PinLook { kind: PinKind::Scrolling, words: &PORTUGUESE };
        let mut bar = WindowBar::of_a_page(picture.size(), look, scale, Rc::new(Fonts::new(CHROME_FACE).unwrap()));

        let page = PageWindow {
            picture: picture.size(),
            scale,
            title_bar: bar.area().height(),
            narrowest_title: bar.narrowest(),
        };

        let viewport = Viewport::of_a_page(picture.size(), Rect::default(), scale);
        bar.stretch(size.width, WindowState::Restored);

        Stage {
            viewport: page.settled(viewport, size, WindowState::Restored),
            started_as: WindowState::Restored,
            exit: Box::new(ScreenExit),
            header: Box::new(TitledHeader { bar: RefCell::new(bar) }),
            rail: page.map(picture.size(), size).and_then(|map| MapRail::new(map, picture).ok()),
            room: Some(Box::new(page)),
            pinning: None,
            desk: 0,
            paper_color: PAPER,
        }
    }

    #[test]
    #[ignore]
    fn large_effects_keep_up_with_the_pointer() {
        for (size, key) in
            [FULL_HD, FOUR_K].into_iter().flat_map(|size| [Key::Z, Key::B, Key::X].map(|key| (size, key)))
        {
            let overlay = drawn_on(noise(size, 1), [Point::default(); 2]);
            let window = Rect::sized(Point { x: STAGE.left, y: 0 }, size).inflated(100);
            let bench = Bench { overlay, window };
            bench.change(|session| session.look_through(session.viewport().framed_on(window)));
            let on_window = |x: i32, y: i32| {
                let at = Point { x: size.width * x / 100, y: size.height * y / 100 };

                bench.overlay.session.borrow().viewport().point_on_window(at)
            };
            let (from, to) = (on_window(10, 10), on_window(65, 65));
            bench.change(|session| assert_eq!(session.key(key, NO_MODIFIERS), Reaction::Continue));
            bench.change(|session| assert_eq!(session.press(from, NO_MODIFIERS), Reaction::Continue));
            bench.change(|session| session.move_to(to, NO_MODIFIERS));
            bench.change(|session| assert_eq!(session.release(), Reaction::Continue));
            let held = on_window(50, 50);
            bench.change(|session| assert_eq!(session.press(held, NO_MODIFIERS), Reaction::Continue));
            let screen = Frame::blank(Size { width: window.right, height: window.bottom }).unwrap();

            let mut times: Vec<Duration> = (0..PULLS)
                .map(|step| {
                    let by = [step % 9, 9 - step % 9][(step / 9 % 2) as usize];
                    let started = Instant::now();
                    let to = Point { x: held.x + 7 * by, y: held.y + 5 * by };
                    let dirty = bench.change(|session| session.move_to(to, NO_MODIFIERS));
                    bench.overlay.paint_areas(screen.dc(), &Rect::joined_when_compact(&update_region(&dirty)));

                    started.elapsed()
                })
                .collect();

            times.sort();
            println!("{key:?} on {}x{}: {:?}, worst {:?}", size.width, size.height, times[20], times[39]);
        }
    }

    #[test]
    #[ignore]
    fn the_sliders_of_an_editor_keep_up_with_the_pointer() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let folder = std::env::temp_dir().join("capta-sliders-of-an-editor");
        std::fs::create_dir_all(&folder).unwrap();

        let files = [1, 2, 3, 4].map(|seed| {
            let file = folder.join(format!("{seed}.png"));
            write_png(&noise(FULL_HD, seed).image(), &file, SCREENSHOT).unwrap();

            file
        });

        let editor = HiddenEditor::in_a_window(LARGE_WINDOW, noise(FULL_HD, 1), files.to_vec());
        editor.press_key(b'J');
        editor.wait_for_the_thumbnails();
        let chrome = || editor.overlay.session.borrow().join_chrome().unwrap();

        for tile in [1, 2, 3] {
            let at = chrome().tiles[tile].area.center();
            editor.drag(at, at);
        }

        assert_eq!(editor.sources().len(), 4);
        editor.time_a_pull("the space of four captures", chrome().gap.track);
        unsafe { DestroyWindow(editor.window) }.unwrap();

        let editor = HiddenEditor::in_a_window(LARGE_WINDOW, noise(FULL_HD, 1), Vec::new());
        editor.press_key(b'D');
        let chrome = || editor.overlay.session.borrow().backdrop_chrome().unwrap();
        let tile = chrome().tiles[1].area.center();
        editor.drag(tile, tile);

        for dial in 0..chrome().dials.len() {
            let DialChrome { name, track, .. } = chrome().dials[dial].clone();
            editor.time_a_pull(&name.text, track);
        }

        unsafe { DestroyWindow(editor.window) }.unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    #[ignore]
    fn captures_are_joined_moved_spaced_and_cut_in_a_hidden_window() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let folder = std::env::temp_dir().join("capta-join-in-a-window");
        std::fs::create_dir_all(&folder).unwrap();

        let file_of = |seed: u32| {
            let file = folder.join(format!("{seed}.png"));
            let picture = noise(Size { width: 300, height: 400 }, seed);
            write_png(&picture.image(), &file, SCREENSHOT).unwrap();

            file
        };

        let files = [1, 2, 3].map(file_of).to_vec();
        let editor = HiddenEditor::new(noise(Size { width: 300, height: 400 }, 1), files);
        editor.press_key(b'J');
        editor.wait_for_the_thumbnails();
        let chrome = || editor.overlay.session.borrow().join_chrome().unwrap();
        assert_eq!(chrome().tiles.len(), 3);

        for tile in [1, 2] {
            let at = chrome().tiles[tile].area.center();
            editor.drag(at, at);
        }

        assert_eq!(editor.sources(), [0, 1, 2]);
        editor.drag(editor.middle_of(0), editor.middle_of(2));
        assert_eq!(editor.sources()[2], 0);

        let track = chrome().gap.track;
        editor.point(WM_LBUTTONDOWN, track.center());

        for (x, gap) in [(track.left, *GAPS.start()), (track.right, *GAPS.end())] {
            editor.point(WM_MOUSEMOVE, Point { x, ..track.center() });
            assert_eq!(editor.overlay.session.borrow().assembly().joint().gap(), gap);
        }

        assert!(!editor.shows_the_picture_on_the_map());
        editor.point(WM_LBUTTONUP, Point { x: track.right, ..track.center() });
        assert!(editor.shows_the_picture_on_the_map());

        let before = editor.overlay.composition.borrow().picture().size();
        editor.press_key(b'K');
        let middle = editor.middle_of(1);
        editor.drag(Point { y: middle.y - 50, ..middle }, Point { y: middle.y + 50, ..middle });
        editor.press_key(VK_RETURN.0 as u8);
        let after = editor.overlay.composition.borrow().picture().size();
        assert_eq!((after.width, before.height - after.height > 50), (before.width, true));
        assert!(!unsafe { IsWindowVisible(editor.window) }.as_bool());

        unsafe { DestroyWindow(editor.window) }.unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
