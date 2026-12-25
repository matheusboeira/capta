use std::{
    cell::RefCell,
    mem,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

use crate::{
    application::{
        ports::{DeliveryFailure, ReadText},
        reading_shimmer::QuickShimmer,
        text_card::Presence,
    },
    domain::geometry::{Point, Rect, Scale},
    infrastructure::{frame::Frame, text_reader::ReadingText, theme::animations_are_on},
};

pub const TEXT_TIMER: usize = 11;

const FRAME_MS: u32 = 15;
const SLOW_AFTER: Duration = Duration::from_millis(600);

pub enum News {
    Slow,
    Read(Result<ReadText, DeliveryFailure>),
}

struct Reading {
    area: Rect,
    coming: Option<ReadingText>,
    started: Instant,
    card_shown: Option<Instant>,
    is_slow: bool,
    is_swept: bool,
    shimmer: QuickShimmer,
}

#[derive(Default)]
pub struct AreaText(RefCell<Option<Reading>>);

impl AreaText {
    pub fn start(&self, window: HWND, coming: ReadingText, area: Rect) {
        self.0.replace(Some(Reading {
            area,
            coming: Some(coming),
            started: Instant::now(),
            card_shown: None,
            is_slow: false,
            is_swept: false,
            shimmer: QuickShimmer { read_after: None, moves: animations_are_on() },
        }));
        unsafe { SetTimer(Some(window), TEXT_TIMER, FRAME_MS, None) };
    }

    pub fn news(&self) -> Option<News> {
        self.0.borrow_mut().as_mut().and_then(Reading::news)
    }

    pub fn rest_when_still(&self, window: HWND) {
        if self.0.borrow().as_ref().is_none_or(Reading::is_still) {
            let _ = unsafe { KillTimer(Some(window), TEXT_TIMER) };
        }
    }

    pub fn take(&self) -> Option<ReadingText> {
        self.0.take()?.coming
    }

    pub fn leave_all_but(&self, area: Option<Rect>) -> Option<Rect> {
        let mut reading = self.0.borrow_mut();
        let left = reading.as_mut().filter(|reading| area != Some(reading.area))?;

        (!mem::replace(&mut left.is_swept, true)).then_some(left.area)
    }

    pub fn repainted_now(&self) -> Option<Rect> {
        self.0.borrow_mut().as_mut().filter(|reading| !reading.is_swept)?.next_frame()
    }

    pub fn presence(&self, scale: Scale) -> Presence {
        self.0.borrow().as_ref().map_or(Presence::WHOLE, |reading| reading.presence(scale))
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, on_window: impl Fn(Rect) -> Rect) {
        let reading = self.0.borrow();

        let Some(reading) = reading.as_ref().filter(|reading| !reading.is_swept) else {
            return;
        };

        let on_window = on_window(reading.area);

        if let Some(painted) = on_window.intersection(Rect::sized(origin, scene.size())) {
            scene.tone(painted, origin, reading.shimmer.tone(reading.started.elapsed(), on_window));
        }
    }
}

impl Reading {
    fn news(&mut self) -> Option<News> {
        let elapsed = self.started.elapsed();

        if let Some(read) = self.coming.as_ref()?.read() {
            self.coming = None;
            self.shimmer.read_after = Some(elapsed);
            self.card_shown = Some(Instant::now());
            return Some(News::Read(read));
        }

        if self.is_slow || elapsed < SLOW_AFTER {
            return None;
        }

        self.is_slow = true;
        self.card_shown = Some(Instant::now());

        Some(News::Slow)
    }

    fn next_frame(&mut self) -> Option<Rect> {
        self.is_swept = self.shimmer.is_over(self.started.elapsed());

        (self.shimmer.moves || self.is_swept).then_some(self.area)
    }

    fn presence(&self, scale: Scale) -> Presence {
        let shown = self.card_shown.filter(|_| self.shimmer.moves);

        shown.map_or(Presence::WHOLE, |shown| Presence::after(shown.elapsed(), scale))
    }

    fn is_still(&self) -> bool {
        let is_whole = self.card_shown.is_none_or(|shown| Presence::is_whole_after(shown.elapsed()));

        self.coming.is_none() && self.is_swept && is_whole
    }
}
