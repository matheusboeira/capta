use windows::{
    Win32::Graphics::Gdi::{BitBlt, HDC, SRCCOPY},
    core::Result,
};

use crate::{
    application::viewport::{ACTUAL_SIZE, Viewport},
    domain::geometry::{Point, Rect, Size},
    infrastructure::{
        frame::Frame,
        resampling::{Zooming, resample},
    },
};

pub const WINDOW_BACKDROP: u32 = 0xFF18_1818;
const ZOOMED_BAND: i32 = 64;

pub struct PictureScene {
    pub viewport: Viewport,
    pub backdrop: u32,
}

impl PictureScene {
    pub fn compose(&self, dirty: Rect, part: impl Fn(Rect) -> Result<Frame>) -> Result<Frame> {
        let mut scene = self.picture_under(dirty, part)?;
        self.frame_the_picture(&mut scene, dirty);

        Ok(scene)
    }

    fn picture_under(&self, dirty: Rect, part: impl Fn(Rect) -> Result<Frame>) -> Result<Frame> {
        if self.viewport.zoom() == ACTUAL_SIZE {
            return part(self.viewport.area_on_picture(dirty));
        }

        let mut scene = Frame::blank(dirty.size())?;
        let shown = self.viewport.area_on_window(self.viewport.paper()).intersection(dirty);

        for band in shown.into_iter().flat_map(bands_of) {
            self.zoom_band(&mut scene, band, dirty.origin(), &part)?;
        }

        Ok(scene)
    }

    fn zoom_band(
        &self,
        scene: &mut Frame,
        band: Rect,
        origin: Point,
        part: impl Fn(Rect) -> Result<Frame>,
    ) -> Result<()> {
        let Some(from) = self.viewport.area_on_picture(band).intersection(self.viewport.paper()) else {
            return Ok(());
        };

        let zooming = Zooming {
            zoom: self.viewport.zoom(),
            corner: self.viewport.point_on_window(Point::default()),
            from: from.origin(),
            to: band,
            origin,
        };

        resample(scene, &part(from)?, zooming);

        Ok(())
    }

    fn frame_the_picture(&self, scene: &mut Frame, dirty: Rect) {
        let shown = self.viewport.area_on_window(self.viewport.paper()).intersection(self.viewport.stage());
        let nothing = Rect::sized(dirty.origin(), Size::default());
        let hole = shown.and_then(|shown| shown.intersection(dirty)).unwrap_or(nothing);

        for band in dirty.around_hole(hole) {
            scene.fill(band, dirty.origin(), self.backdrop);
        }
    }
}

pub fn part_of(picture: &Frame, area: Rect) -> Result<Frame> {
    let mut part = Frame::blank(area.size())?;

    if let Some(inside) = area.intersection(picture.bounds()) {
        part.copy_area(picture, inside, area.origin(), std::convert::identity);
    }

    Ok(part)
}

pub fn show(dc: HDC, scene: &Frame, area: Rect) {
    let _ = unsafe { BitBlt(dc, area.left, area.top, area.width(), area.height(), Some(scene.dc()), 0, 0, SRCCOPY) };
}

fn bands_of(area: Rect) -> impl Iterator<Item = Rect> {
    (area.top..area.bottom).step_by(ZOOMED_BAND as usize).map(move |top| Rect {
        top,
        bottom: (top + ZOOMED_BAND).min(area.bottom),
        ..area
    })
}
