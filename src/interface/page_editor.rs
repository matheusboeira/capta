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
    domain::{
        geometry::Rect,
        image::Image,
        picture::{Drawings, Picture},
    },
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
            narrowest_title: bar.narrowest(),
        };

        editor_window::lead_the_other_windows(window);
        let own = PageEditor { kit: self.kit.for_a_new_window() };
        overlay::draw_in(window, kit, picture, own.editing(page, work, bar, pinned_over(place, &own.kit, look)));

        Ok(())
    }

    fn editing(&self, page: PageWindow, work: Rect, bar: WindowBar, pinning: Pinning) -> Editing {
        Editing {
            kit: Rc::clone(&self.kit),
            area: page.opened_in(work),
            bar,
            viewport: Viewport::of_a_page(page.picture, Rect::default(), page.scale),
            room: Box::new(page),
            drawings: Drawings::default(),
            is_saved: false,
            selecting: CaptureSession::draw_on_a_page,
            pinning,
        }
    }
}

impl Destination for PageEditor {
    fn deliver(&self, picture: &Picture, place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        self.open(&picture.image, place).map(|_| Receipt::Pinned).map_err(|_| DeliveryFailure::NotPinned)
    }
}

fn pinned_over(place: Rect, kit: &Rc<PinKit>, look: PinLook) -> Pinning {
    let kit = Rc::clone(kit);

    Box::new(move |window, picture, _viewport| {
        let pin = Pin::new(picture.original.size(), look, editor_window::scale_of(window), kit.fonts.clone());
        let pin = pin_window::over_place(pin.around(picture.paper()), place);
        let capture_kit = app_window::capture_kit(kit.app_window).filter(|_| !picture.is_saved.get());
        capture_kit.into_iter().for_each(|capture_kit| capture_kit.kept_copies.keep(&picture.picture()));
        pin_window::show_over(window, kit, pin, picture);
        pin_window::say_it_is_pinned(window);
    })
}
