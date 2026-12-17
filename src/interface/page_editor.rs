use std::rc::Rc;

use windows::core::{Error, Result};

use super::{
    app_window, editor_window,
    overlay::{self, Editing, Pinning},
    pin_window::{self, PinKit},
};
use crate::{
    application::{
        page_window::PageWindow,
        pin::{Pin, PinKind, PinLook},
        ports::{DeliveryFailure, Destination, Receipt},
        session::CaptureSession,
        viewport::Viewport,
        window_bar::WindowBar,
    },
    domain::{geometry::Rect, image::Image},
    infrastructure::{frame::Frame, screen_areas::work_area_under_cursor},
};

pub struct PageEditor {
    kit: Rc<PinKit>,
}

impl PageEditor {
    pub fn new(kit: Rc<PinKit>) -> PageEditor {
        PageEditor { kit }
    }

    fn open(&self, image: &Image, place: Rect) -> Result<()> {
        let kit = app_window::capture_kit(self.kit.app_window).ok_or_else(Error::empty)?;
        let work = work_area_under_cursor().ok_or_else(Error::empty)?;
        let picture = Frame::from_image(image)?;
        let look = self.kit.look_of(PinKind::Scrolling);
        let window = editor_window::create(work, look.title())?;
        let scale = editor_window::scale_of(window);
        let bar = WindowBar::of_a_page(picture.size(), look, scale, self.kit.fonts.clone());

        let page = PageWindow {
            picture: picture.size(),
            scale,
            title_bar: bar.area().height(),
            narrowest_toolbar: overlay::toolbar_width(&kit, scale),
        };

        editor_window::lead_the_other_windows(window);
        overlay::draw_in(window, kit, picture, self.editing(page, work, bar, pinned_over(place, &self.kit, look)));

        Ok(())
    }

    fn editing(&self, page: PageWindow, work: Rect, bar: WindowBar, pinning: Pinning) -> Editing {
        Editing {
            kit: Rc::clone(&self.kit),
            area: page.opened_in(work),
            bar,
            viewport: Viewport::of_a_page(page.picture, Rect::default(), page.scale),
            room: Box::new(page),
            layers: Vec::new(),
            selecting: CaptureSession::leave_the_whole_size_to_the_title,
            stays_open_after: |_| false,
            pinning,
        }
    }
}

impl Destination for PageEditor {
    fn deliver(&self, image: &Image, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        self.open(image, place).map(|_| Receipt::Pinned).map_err(|_| DeliveryFailure::NotPinned)
    }
}

fn pinned_over(place: Rect, kit: &Rc<PinKit>, look: PinLook) -> Pinning {
    let kit = Rc::clone(kit);

    Box::new(move |window, picture, _viewport| {
        let pin = Pin::new(picture.original.size(), look, editor_window::scale_of(window), kit.fonts.clone());
        let pin = pin_window::over_place(pin.around(picture.paper()), place);
        editor_window::restore_to(window, pin.window());
        pin_window::show_in(window, kit, pin, picture);
    })
}
