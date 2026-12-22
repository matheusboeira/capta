use std::rc::Rc;

use windows::Win32::{
    Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromRect},
    UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
};

use super::{frame::Frame, gdi::win_rect};
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{
        geometry::{Rect, Scale},
        image::Image,
        picture::Picture,
    },
};

const UNZOOMED_DPI: i32 = 96;

pub struct LogicalSize {
    inner: Rc<dyn Destination>,
    settings: Rc<dyn SettingsStore>,
}

impl LogicalSize {
    pub fn new(inner: Rc<dyn Destination>, settings: Rc<dyn SettingsStore>) -> LogicalSize {
        LogicalSize { inner, settings }
    }
}

impl Destination for LogicalSize {
    fn deliver(&self, picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let shrinks = self.settings.load().shrinks_zoomed;
        let shrunk = shrinks.then(|| shrunk(&picture.image, scale_around(place))).flatten();
        let smaller = shrunk.map(|image| picture.showing(image));

        self.inner.deliver(smaller.as_ref().unwrap_or(picture), place)
    }

    fn asks_first(&self) -> bool {
        self.inner.asks_first()
    }
}

fn shrunk(image: &Image, scale: Scale) -> Option<Image> {
    if !scale.is_zoomed() {
        return None;
    }

    let source = Frame::from_image(image).ok()?;
    let mut target = Frame::blank(scale.logical_size(source.size())).ok()?;
    target.stretch(&source, source.bounds(), target.bounds());

    Some(target.image())
}

fn scale_around(area: Rect) -> Scale {
    let monitor = unsafe { MonitorFromRect(&win_rect(area), MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0, 0);
    let found = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };

    Scale::from_dpi(found.map_or(UNZOOMED_DPI, |_| dpi_x as i32))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::{
        application::ports::SettingsNotSaved,
        domain::{geometry::Size, settings::Settings},
    };

    const ORANGE: u32 = 0xFFF9_7316;

    struct Recording(RefCell<Vec<Size>>);

    impl Destination for Recording {
        fn deliver(&self, picture: &Picture, _place: Rect) -> Result<Receipt, DeliveryFailure> {
            self.0.borrow_mut().push(Size { width: picture.image.width, height: picture.image.height });

            Ok(Receipt::Copied)
        }

        fn asks_first(&self) -> bool {
            true
        }
    }

    struct Fixed(Settings);

    impl SettingsStore for Fixed {
        fn load(&self) -> Settings {
            self.0.clone()
        }

        fn save(&self, _settings: &Settings) -> Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    fn orange(width: i32, height: i32) -> Image {
        Image {
            width,
            height,
            bgra_pixels: vec![ORANGE; (width * height) as usize],
        }
    }

    #[test]
    fn a_zoomed_capture_shrinks_to_its_logical_size_and_keeps_its_colors() {
        let smaller = shrunk(&orange(30, 21), Scale::from_dpi(144)).unwrap();

        assert_eq!((smaller.width, smaller.height), (20, 14));
        assert!(smaller.bgra_pixels.iter().all(|pixel| *pixel == ORANGE));
        assert!(shrunk(&orange(30, 21), Scale::from_dpi(96)).is_none());
    }

    #[test]
    fn with_the_setting_off_the_image_goes_through_untouched_and_the_question_comes_from_inside() {
        let recording = Rc::new(Recording(RefCell::new(Vec::new())));
        let settings = Rc::new(Fixed(Settings { shrinks_zoomed: false, ..Settings::default() }));
        let destination = LogicalSize::new(recording.clone(), settings);
        let place = Rect::sized(Default::default(), Size { width: 30, height: 21 });

        assert!(destination.deliver(&Picture::from(orange(30, 21)), place).is_ok());
        assert!(destination.asks_first());
        assert_eq!(*recording.0.borrow(), [Size { width: 30, height: 21 }]);
    }
}
