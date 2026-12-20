use std::cell::RefCell;

use super::{cursor, frame::Frame};
use crate::{
    application::ports::AreaCamera,
    domain::{geometry::Rect, image::Image},
};

#[derive(Default)]
pub struct ScreenCamera {
    frame: RefCell<Option<Frame>>,
    shows_the_pointer: bool,
}

impl ScreenCamera {
    pub fn with_the_pointer() -> ScreenCamera {
        ScreenCamera { shows_the_pointer: true, ..ScreenCamera::default() }
    }
}

impl AreaCamera for ScreenCamera {
    fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image> {
        let kept = self.frame.take().filter(|frame| frame.size() == area.size());
        let mut frame = kept.map_or_else(|| Frame::blank(area.size()), Ok).ok()?;
        frame.recapture(area).ok()?;

        if self.shows_the_pointer {
            cursor::draw_pointer(&mut frame, area.origin());
        }

        let image = frame.image_on(film);
        self.frame.replace(Some(frame));

        Some(image)
    }

    fn rest(&self) {
        self.frame.take();
    }
}
