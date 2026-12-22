use windows::core::Result;

use crate::{
    domain::{
        geometry::{Point, Rect, Size},
        shapes::{Shape, unlit},
    },
    infrastructure::{
        fonts::Fonts,
        frame::{Frame, dim},
        renderer::FrameCanvas,
    },
};

pub type Drawn<'a> = &'a (dyn Shape + 'static);

pub struct Sheet<'a> {
    pub picture: &'a Frame,
    pub paper_color: u32,
}

impl Sheet<'_> {
    pub fn lay(&self, frame: &mut Frame, origin: Point, area: Rect, shade: impl Fn(u32) -> u32) {
        let nothing = Rect::sized(area.origin(), Size::default());
        let picture = area.intersection(self.picture.bounds()).unwrap_or(nothing);

        for band in area.around_hole(picture) {
            frame.fill(band, origin, shade(self.paper_color));
        }

        frame.copy_area(self.picture, picture, origin, shade);
    }

    pub fn draw<'s>(
        &self,
        (frame, origin): (&mut Frame, Point),
        area: Rect,
        shapes: impl Iterator<Item = Drawn<'s>>,
        fonts: &Fonts,
    ) {
        let mut canvas = FrameCanvas::new(frame, origin, self.picture, fonts);

        for shape in shapes.filter(|shape| shape.bounds().intersection(area).is_some()) {
            shape.draw(&mut canvas);
        }
    }

    pub fn flattened(&self, area: Rect, shapes: &[Drawn<'_>], fonts: &Fonts) -> Result<Frame> {
        let mut whole = Frame::blank(area.size())?;
        self.lay(&mut whole, area.origin(), area, std::convert::identity);

        for band in unlit(area, shapes.iter().copied()) {
            self.lay(&mut whole, area.origin(), band, dim);
        }

        self.draw((&mut whole, area.origin()), area, shapes.iter().copied(), fonts);

        Ok(whole)
    }
}
