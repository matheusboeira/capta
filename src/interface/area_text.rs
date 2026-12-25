use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

use super::area_light::{AreaLight, FRAME_MS};
use crate::{
    application::{
        ports::{DeliveryFailure, ReadText},
        text_card::Presence,
    },
    domain::geometry::{Point, Rect, Scale},
    infrastructure::{frame::Frame, text_reader::ReadingText},
};

pub const TEXT_TIMER: usize = 11;

const SLOW_AFTER: Duration = Duration::from_millis(600);

pub enum News {
    Slow,
    Read(Result<ReadText, DeliveryFailure>),
}

struct Reading {
    coming: Option<ReadingText>,
    card_shown: Option<Instant>,
    is_slow: bool,
    light: AreaLight,
}

#[derive(Default)]
pub struct AreaText(RefCell<Option<Reading>>);

impl AreaText {
    pub fn start(&self, window: HWND, coming: ReadingText, area: Rect) {
        self.0.replace(Some(Reading {
            coming: Some(coming),
            card_shown: None,
            is_slow: false,
            light: AreaLight::over(area),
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
        self.0.borrow_mut().as_mut()?.light.go_out_unless_over(area)
    }

    pub fn repainted_now(&self) -> Option<Rect> {
        self.0.borrow_mut().as_mut()?.light.next_frame()
    }

    pub fn presence(&self, scale: Scale) -> Presence {
        self.0.borrow().as_ref().map_or(Presence::WHOLE, |reading| reading.presence(scale))
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, on_window: impl Fn(Rect) -> Rect) {
        if let Some(reading) = self.0.borrow().as_ref() {
            reading.light.paint(scene, origin, on_window);
        }
    }
}

impl Reading {
    fn news(&mut self) -> Option<News> {
        if let Some(read) = self.coming.as_ref()?.read() {
            self.coming = None;
            self.light.end_with_this_sweep();
            self.card_shown = Some(Instant::now());
            return Some(News::Read(read));
        }

        if self.is_slow || self.light.elapsed() < SLOW_AFTER {
            return None;
        }

        self.is_slow = true;
        self.card_shown = Some(Instant::now());

        Some(News::Slow)
    }

    fn presence(&self, scale: Scale) -> Presence {
        let shown = self.card_shown.filter(|_| self.light.moves());

        shown.map_or(Presence::WHOLE, |shown| Presence::after(shown.elapsed(), scale))
    }

    fn is_still(&self) -> bool {
        let is_whole = self.card_shown.is_none_or(|shown| Presence::is_whole_after(shown.elapsed()));

        self.coming.is_none() && self.light.is_out() && is_whole
    }
}
