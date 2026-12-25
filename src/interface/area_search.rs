use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, TryRecvError},
};

use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

use super::area_light::{AreaLight, FRAME_MS};
use crate::{
    application::ports::Lines,
    domain::geometry::{Point, Rect},
    infrastructure::frame::Frame,
};

pub const SEARCH_TIMER: usize = 4;

struct Search {
    coming: Option<Receiver<Vec<Lines>>>,
    light: AreaLight,
}

#[derive(Default)]
pub struct AreaSearch(RefCell<Option<Search>>);

impl AreaSearch {
    pub fn start(&self, window: HWND, coming: Receiver<Vec<Lines>>, area: Rect) {
        self.0.replace(Some(Search { coming: Some(coming), light: AreaLight::over(area) }));
        unsafe { SetTimer(Some(window), SEARCH_TIMER, FRAME_MS, None) };
    }

    pub fn answer(&self) -> Option<Vec<Lines>> {
        self.0.borrow_mut().as_mut().and_then(Search::answer)
    }

    pub fn rest_when_still(&self, window: HWND) {
        if self.0.borrow().as_ref().is_none_or(|search| search.coming.is_none() && search.light.is_out()) {
            let _ = unsafe { KillTimer(Some(window), SEARCH_TIMER) };
        }
    }

    pub fn leave_all_but(&self, area: Option<Rect>) -> Option<Rect> {
        self.0.borrow_mut().as_mut()?.light.go_out_unless_over(area)
    }

    pub fn repainted_now(&self) -> Option<Rect> {
        self.0.borrow_mut().as_mut()?.light.next_frame()
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, on_window: impl Fn(Rect) -> Rect) {
        if let Some(search) = self.0.borrow().as_ref() {
            search.light.paint(scene, origin, on_window);
        }
    }
}

impl Search {
    fn answer(&mut self) -> Option<Vec<Lines>> {
        let received = self.coming.as_ref()?.try_recv();

        if received == Err(TryRecvError::Empty) {
            return None;
        }

        self.coming = None;
        self.light.end_with_this_sweep();

        Some(received.unwrap_or_default())
    }
}
