use windows::core::Result;

use crate::{
    domain::{
        backdrop::Scenery,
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
    pub scenery: Option<Scenery>,
}

impl Sheet<'_> {
    pub fn lay(&self, frame: &mut Frame, origin: Point, area: Rect, shade: impl Fn(u32) -> u32 + Sync) {
        let nothing = Rect::sized(area.origin(), Size::default());
        let picture = area.intersection(self.picture.bounds()).unwrap_or(nothing);

        for band in area.around_hole(picture).into_iter().flat_map(|band| self.paper_in(band)) {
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
        let shapes: Vec<Drawn<'s>> = shapes.collect();
        let hiding: Vec<Drawn<'s>> = shapes.iter().copied().filter(|shape| shape.hides()).collect();
        let mut canvas = FrameCanvas::new(frame, origin, self.picture, fonts).hiding(&hiding);

        for shape in shapes.iter().filter(|shape| shape.bounds().intersection(area).is_some()) {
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
        self.dress((&mut whole, area.origin()), area, shapes, fonts)?;

        Ok(whole)
    }

    fn paper_in(&self, area: Rect) -> Vec<Rect> {
        self.scenery.as_ref().map_or_else(|| vec![area], |scenery| scenery.on_the_cards(area))
    }

    pub fn plain_scenery(&self, shapes: &[Drawn<'_>]) -> Option<&Scenery> {
        let scenery = self.scenery.as_ref()?;
        let cards = [scenery.around_the_cards()];
        let mut colored = shapes.iter().filter(|shape| shape.color().is_some());

        colored.all(|shape| shape.bounds().without(&cards).is_empty()).then_some(scenery)
    }

    pub fn dress(
        &self,
        (frame, origin): (&mut Frame, Point),
        area: Rect,
        shapes: &[Drawn<'_>],
        fonts: &Fonts,
    ) -> Result<()> {
        let Some(scenery) = &self.scenery else {
            return Ok(());
        };

        for band in scenery.beside_the_cards(area) {
            if !shapes.iter().any(|shape| shape.color().is_some() && shape.bounds().intersection(band).is_some()) {
                frame.repaint(band, origin, |at, _| scenery.pixel(at));
                continue;
            }

            let behind = self.behind_the_cards(scenery, band, shapes, fonts)?;
            frame.paste(band, origin, behind.pixels());
        }

        for corner in scenery.round_corners(area) {
            let behind = self.behind_the_cards(scenery, corner, shapes, fonts)?;
            let hidden = behind.pixels();
            let index = |at: Point| ((at.y - corner.top) * corner.width() + at.x - corner.left) as usize;
            frame.repaint(corner, origin, |at, pixel| scenery.laid_over(at, hidden[index(at)], pixel));
        }

        Ok(())
    }

    fn behind_the_cards(&self, scenery: &Scenery, band: Rect, shapes: &[Drawn<'_>], fonts: &Fonts) -> Result<Frame> {
        let mut behind = Frame::blank(band.size())?;
        behind.repaint(band, band.origin(), |at, _| scenery.pixel(at));
        let painted = shapes.iter().copied().filter(|shape| shape.color().is_some());
        self.draw((&mut behind, band.origin()), band, painted, fonts);

        Ok(behind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            backdrop::{Backdrop, Kind},
            shapes::{Extras, Ink, PALETTE, Stroke},
        },
        infrastructure::{fonts::TEXT_FACE, frame::tests::frame_of},
    };

    const CARD: Rect = Rect { left: 0, top: 0, right: 300, bottom: 200 };
    const PICTURE: u32 = 0xFF20_3040;

    fn dressed(shapes: &[Box<dyn Shape>]) -> (Frame, Scenery) {
        let backdrop = Backdrop {
            kind: Kind::Plain,
            shadow: 0,
            corner: 20,
            ..Backdrop::default()
        }
        .with_swatch(3);
        let picture = frame_of(CARD.width(), &[PICTURE; 300 * 200]);
        let sheet = Sheet {
            picture: &picture,
            paper_color: 0,
            scenery: Some(Scenery::new(backdrop, CARD, &[CARD])),
        };
        let drawn: Vec<Drawn> = shapes.iter().map(Box::as_ref).collect();
        let canvas = backdrop.canvas(CARD);
        let frame = sheet.flattened(canvas, &drawn, &Fonts::new(TEXT_FACE).unwrap()).unwrap();

        (frame, Scenery::new(backdrop, CARD, &[CARD]))
    }

    fn pixel_of((frame, scenery): &(Frame, Scenery), x: i32, y: i32) -> u32 {
        frame.pixel(Point { x, y }.translated(scenery.canvas().origin().opposite())).unwrap()
    }

    fn drawn(stroke: Stroke, from: Point, to: Point) -> Box<dyn Shape> {
        let mut shape = stroke.start(from, Ink { color: PALETTE[0], width: 6, opacity: 255 });
        shape.extend(to);

        shape.with_extras(Extras::NONE).unwrap_or(shape)
    }

    #[test]
    fn the_card_keeps_its_pixels_and_shows_the_background_beside_it_and_through_its_corners() {
        let picture = dressed(&[]);
        let white = 0xFFFF_FFFF;

        assert_eq!([(150, 100), (0, 100), (299, 199 - 30)].map(|(x, y)| pixel_of(&picture, x, y)), [PICTURE; 3]);
        assert_eq!([(-1, 100), (300, 100), (0, 0), (299, 199)].map(|(x, y)| pixel_of(&picture, x, y)), [white; 4]);
    }

    fn brightness_in_the_glass(shapes: Vec<Box<dyn Shape>>) -> std::ops::RangeInclusive<u32> {
        let striped: Vec<u32> =
            (0..300 * 200).map(|at| if at % 300 % 2 == 0 { 0xFF00_0000 } else { 0xFFFF_FFFF }).collect();
        let picture = frame_of(CARD.width(), &striped);
        let sheet = Sheet { picture: &picture, paper_color: 0, scenery: None };
        let drawn: Vec<Drawn> = shapes.iter().map(Box::as_ref).collect();
        let frame = sheet.flattened(CARD, &drawn, &Fonts::new(TEXT_FACE).unwrap()).unwrap();
        let lens = drawn.iter().find(|shape| shape.detail().is_some()).unwrap();
        let ends = lens.ends().unwrap();
        let inside = Rect::spanning(ends[4], ends[6]).deflated(10);
        let rows = inside.top..inside.bottom;
        let seen: Vec<u32> = rows
            .flat_map(|y| (inside.left..inside.right).map(move |x| Point { x, y }))
            .map(|at| frame.pixel(at).unwrap() & 0xFF)
            .collect();

        *seen.iter().min().unwrap()..=*seen.iter().max().unwrap()
    }

    #[test]
    fn what_is_pixelated_or_blurred_stays_hidden_inside_a_lens_drawn_before_or_after_it() {
        let lens = || drawn(Stroke::Magnifier, Point { x: 40, y: 80 }, Point { x: 80, y: 100 });
        let grays = 64..=192;
        let open = brightness_in_the_glass(vec![lens()]);

        assert!(open.start() < &16 && open.end() > &239, "{open:?}");

        for stroke in [Stroke::Pixelate, Stroke::Blur] {
            let hiding = || drawn(stroke, Point { x: 30, y: 70 }, Point { x: 90, y: 110 });

            for shapes in [vec![lens(), hiding()], vec![hiding(), lens()]] {
                let seen = brightness_in_the_glass(shapes);

                assert!(grays.contains(seen.start()) && grays.contains(seen.end()), "{stroke:?} {seen:?}");
            }
        }
    }

    #[test]
    fn a_line_crosses_the_edge_of_the_card_whole_and_a_mosaic_stops_at_it() {
        let line = drawn(Stroke::Line, Point { x: -10, y: 100 }, Point { x: 60, y: 100 });
        let mosaic = drawn(Stroke::Pixelate, Point { x: -10, y: 60 }, Point { x: 60, y: 140 });
        let picture = dressed(&[mosaic, line]);
        let red = PALETTE[0].number() | 0xFF00_0000;

        assert_eq!([(-5, 100), (-1, 100), (0, 100), (30, 100)].map(|(x, y)| pixel_of(&picture, x, y)), [red; 4]);
        assert_eq!(pixel_of(&picture, -5, 80), 0xFFFF_FFFF);
    }
}
