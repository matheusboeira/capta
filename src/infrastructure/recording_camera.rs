use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use windows::core::Result;

use super::{cursor, frame::Frame, screen_duplication::ScreenDuplication};
use crate::{
    application::ports::{AreaCamera, FilmCamera, SettingsStore},
    domain::{click_mark::ClickMark, geometry::Rect, image::Image, settings::FrameRate},
};

const REOPEN_AFTER: Duration = Duration::from_secs(1);

pub struct RecordingCamera {
    settings: Rc<dyn SettingsStore>,
    frame: RefCell<Option<Frame>>,
    opening: Cell<Option<JoinHandle<Option<ScreenDuplication>>>>,
    card: RefCell<Option<ScreenDuplication>>,
    lost_at: Cell<Option<Instant>>,
    marks_clicks: Cell<bool>,
    click: RefCell<ClickMark>,
    since: Instant,
}

impl RecordingCamera {
    pub fn opening_the_card(settings: Rc<dyn SettingsStore>, area: Rect) -> RecordingCamera {
        RecordingCamera {
            settings,
            frame: RefCell::default(),
            opening: Cell::new(Some(thread::spawn(move || ScreenDuplication::of(area)))),
            card: RefCell::default(),
            lost_at: Cell::default(),
            marks_clicks: Cell::default(),
            click: RefCell::default(),
            since: Instant::now(),
        }
    }

    fn opened_card(&self) -> Option<ScreenDuplication> {
        self.opening.take()?.join().ok()?
    }

    fn copy_the_screen(&self, frame: &mut Frame, area: Rect) -> Result<()> {
        self.reopen_the_card_in_time(area);
        let copied = self.card.borrow_mut().as_mut().map(|card| card.copy(area, frame));

        if let Some(Ok(())) = copied {
            return Ok(());
        }

        if self.card.take().is_some() {
            self.lost_at.set(Some(Instant::now()));
        }

        frame.recapture(area)
    }

    fn reopen_the_card_in_time(&self, area: Rect) {
        if self.lost_at.get().is_none_or(|lost_at| lost_at.elapsed() < REOPEN_AFTER) {
            return;
        }

        let card = ScreenDuplication::of(area);
        self.lost_at.set(card.is_none().then(Instant::now));
        self.card.replace(card);
    }

    fn draw_the_pointer(&self, frame: &mut Frame, area: Rect) {
        if self.marks_clicks.get() {
            self.draw_click(frame, area);
        }

        cursor::draw_pointer(frame, area.origin());
    }

    fn draw_click(&self, frame: &mut Frame, area: Rect) {
        let (pointer, buttons) = cursor::pointer_and_buttons();
        let mark = self.click.borrow_mut().follow(buttons, pointer, self.since.elapsed());

        if let Some((at, strength)) = mark {
            cursor::draw_click(frame, area.origin(), at, strength);
        }
    }
}

impl Drop for RecordingCamera {
    fn drop(&mut self) {
        self.opened_card();
    }
}

impl AreaCamera for RecordingCamera {
    fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image> {
        let mut frame = Frame::kept_or_blank(self.frame.take(), area.size()).ok()?;
        self.copy_the_screen(&mut frame, area).ok()?;
        self.draw_the_pointer(&mut frame, area);
        let image = frame.image_on(film);
        self.frame.replace(Some(frame));

        Some(image)
    }

    fn rest(&self) {
        self.frame.take();
        self.card.take();
        self.lost_at.set(None);
    }
}

impl FilmCamera for RecordingCamera {
    fn get_ready(&self, area: Rect) -> FrameRate {
        self.marks_clicks.set(self.settings.load().marks_clicks);
        let opened = self.opened_card().and_then(|card| card.ready_for(area));
        let card = opened.or_else(|| ScreenDuplication::of(area));
        let fastest = [FrameRate::Thirty, FrameRate::Sixty][usize::from(card.is_some())];
        self.card.replace(card);

        fastest
    }
}
