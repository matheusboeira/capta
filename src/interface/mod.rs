pub mod app_window;
mod chrome_painter;
mod messages;
pub mod overlay;

use std::rc::Rc;

use crate::{application::delivery::Destinations, infrastructure::fonts::Fonts};

pub struct CaptureKit {
    pub destinations: Destinations,
    pub text_fonts: Rc<Fonts>,
    pub chrome_fonts: Rc<Fonts>,
}
