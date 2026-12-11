use super::frame::Frame;
use crate::{
    application::ports::AreaCamera,
    domain::{geometry::Rect, image::Image},
};

pub struct ScreenCamera;

impl AreaCamera for ScreenCamera {
    fn shoot(&self, area: Rect) -> Option<Image> {
        Frame::capture_area(area).ok().map(|frame| frame.image())
    }
}
