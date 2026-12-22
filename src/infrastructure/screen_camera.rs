use std::cell::RefCell;

use super::frame::Frame;
use crate::{
    application::ports::AreaCamera,
    domain::{geometry::Rect, image::Image},
};

#[derive(Default)]
pub struct ScreenCamera {
    frame: RefCell<Option<Frame>>,
}

impl AreaCamera for ScreenCamera {
    fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image> {
        let frame = Frame::kept_or_blank(self.frame.take(), area.size()).ok()?;
        frame.recapture(area).ok()?;
        let image = frame.image_on(film);
        self.frame.replace(Some(frame));

        Some(image)
    }

    fn rest(&self) {
        self.frame.take();
    }
}
