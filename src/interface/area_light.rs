use std::{
    mem,
    time::{Duration, Instant},
};

use crate::{
    application::reading_shimmer::QuickShimmer,
    domain::geometry::{Point, Rect},
    infrastructure::{frame::Frame, theme::animations_are_on},
};

pub const FRAME_MS: u32 = 15;

pub struct AreaLight {
    area: Rect,
    started: Instant,
    is_out: bool,
    shimmer: QuickShimmer,
}

impl AreaLight {
    pub fn over(area: Rect) -> AreaLight {
        AreaLight {
            area,
            started: Instant::now(),
            is_out: false,
            shimmer: QuickShimmer { read_after: None, moves: animations_are_on() },
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn moves(&self) -> bool {
        self.shimmer.moves
    }

    pub fn is_out(&self) -> bool {
        self.is_out
    }

    pub fn end_with_this_sweep(&mut self) {
        self.shimmer.read_after = Some(self.elapsed());
    }

    pub fn go_out_unless_over(&mut self, area: Option<Rect>) -> Option<Rect> {
        (area != Some(self.area) && !mem::replace(&mut self.is_out, true)).then_some(self.area)
    }

    pub fn next_frame(&mut self) -> Option<Rect> {
        if self.is_out {
            return None;
        }

        self.is_out = self.shimmer.is_over(self.elapsed());

        (self.shimmer.moves || self.is_out).then_some(self.area)
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, on_window: impl Fn(Rect) -> Rect) {
        if self.is_out {
            return;
        }

        let on_window = on_window(self.area);

        if let Some(painted) = on_window.intersection(Rect::sized(origin, scene.size())) {
            scene.tone(painted, origin, self.shimmer.tone(self.elapsed(), on_window));
        }
    }
}
