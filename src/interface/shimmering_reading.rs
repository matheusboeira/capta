use std::{cell::RefCell, time::Instant};

use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

use crate::{
    application::{
        ports::{DeliveryFailure, ReadText, Receipt},
        reading_shimmer::{Beat, ReadingShimmer},
        viewport::Viewport,
    },
    domain::{
        geometry::{Point, Rect},
        image::Image,
    },
    infrastructure::{
        frame::Frame,
        text_reader::{ReadingText, TextCopy},
        theme::animations_are_on,
    },
};

pub const SHIMMER_TIMER: usize = 7;

const FRAME_MS: u32 = 33;

pub enum Step {
    Wait,
    Paint,
    Done(Result<Receipt, DeliveryFailure>),
}

struct Reading {
    text: ReadingText,
    started: Instant,
    shimmer: ReadingShimmer,
    read: Option<Result<ReadText, DeliveryFailure>>,
    moves: bool,
}

#[derive(Default)]
pub struct ShimmeringReading(RefCell<Option<Reading>>);

impl ShimmeringReading {
    pub fn start(&self, window: HWND, copy: &TextCopy, image: Image) {
        if self.0.borrow().is_some() {
            return;
        }

        self.0.replace(Some(Reading {
            text: copy.start_reading(image),
            started: Instant::now(),
            shimmer: ReadingShimmer::default(),
            read: None,
            moves: animations_are_on(),
        }));
        unsafe { SetTimer(Some(window), SHIMMER_TIMER, FRAME_MS, None) };
    }

    pub fn step(&self, window: HWND, copy: &TextCopy) -> Step {
        let beat = self.0.borrow_mut().as_mut().map(Reading::beat);

        if beat == Some(Beat::Paint) {
            return Step::Paint;
        }

        if beat != Some(Beat::Settle) {
            return Step::Wait;
        }

        let _ = unsafe { KillTimer(Some(window), SHIMMER_TIMER) };
        let read = self.0.take().and_then(|reading| reading.read).unwrap_or(Err(DeliveryFailure::NotRead));

        Step::Done(copy.copy(read))
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, viewport: Viewport) {
        let reading = self.0.borrow();

        let Some(reading) = reading.as_ref().filter(|reading| reading.shimmer.is_shown()) else {
            return;
        };

        let Some(picture) = shown_picture(viewport) else {
            return;
        };

        let tone = reading.shimmer.tone(reading.started.elapsed(), picture, reading.moves);

        if let Some(painted) = picture.intersection(Rect::sized(origin, scene.size())) {
            scene.tone(painted, origin, tone);
        }
    }
}

pub fn shown_picture(viewport: Viewport) -> Option<Rect> {
    viewport.area_on_window(viewport.paper()).intersection(viewport.stage())
}

impl Reading {
    fn beat(&mut self) -> Beat {
        if self.read.is_none() {
            self.read = self.text.read();
        }

        self.shimmer.beat(self.started.elapsed(), self.read.is_some(), self.moves)
    }
}
