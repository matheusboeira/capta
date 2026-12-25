use windows::{
    Win32::Graphics::Gdi::{BitBlt, HDC, SRCCOPY},
    core::Result,
};

use crate::{
    application::viewport::{ACTUAL_SIZE, Viewport},
    domain::{
        backdrop::Scenery,
        geometry::{Point, Rect, Scale, Size},
    },
    infrastructure::{
        frame::Frame,
        resampling::{Zooming, resample},
    },
};

const SHORTEST_BAND: i32 = 64;
const BAND_PIXELS: i32 = 500_000;
const BLENDED_EDGE: i32 = 1;
const PICTURE_SHADOW: Shadow = Shadow { drop: 14, blur: 34, lip: 2, opacity: 0.34 };
const BLUR_TO_SPREAD: f32 = 0.5;
const PIXEL_MIDDLE: f32 = 0.5;
const HALF: f32 = 0.5;
const ERF_STEP: f32 = 0.327_591_1;
const ERF_TERMS: [f32; 5] = [0.254_829_6, -0.284_496_7, 1.421_413_7, -1.453_152, 1.061_405_4];

pub struct PictureScene<'a> {
    pub viewport: Viewport,
    pub desk: u32,
    pub scenery: Option<&'a Scenery>,
}

impl PictureScene<'_> {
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

        let Some(shown) = self.viewport.area_on_window(self.viewport.paper()).intersection(dirty) else {
            return Ok(scene);
        };

        let blended = self.blended_part(shown);

        for band in blended.into_iter().flat_map(|area| bands_of(area, self.viewport.area_on_picture(area))) {
            self.zoom_band(&mut scene, band, dirty.origin(), &part)?;
        }

        if let Some(scenery) = self.scenery {
            for band in shown.without(blended.as_slice()) {
                scene.repaint(band, dirty.origin(), |at, _| scenery.pixel(place_on_paper(self.viewport, at)));
            }
        }

        Ok(scene)
    }

    fn blended_part(&self, shown: Rect) -> Option<Rect> {
        let Some(scenery) = self.scenery.filter(|scenery| scenery.canvas() == self.viewport.paper()) else {
            return Some(shown);
        };

        self.viewport.area_on_window(scenery.around_the_cards()).inflated(BLENDED_EDGE).intersection(shown)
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
            scene.fill(band, dirty.origin(), self.desk);
            let picture = self.viewport.area_on_window(self.viewport.paper());
            cast_shadow(scene, (band, dirty.origin()), picture, (&PICTURE_SHADOW, self.viewport.scale()));
        }
    }
}

pub struct Shadow {
    pub drop: i32,
    pub blur: i32,
    pub lip: i32,
    pub opacity: f32,
}

pub fn cast_shadow(scene: &mut Frame, (band, origin): (Rect, Point), over: Rect, (shadow, scale): (&Shadow, Scale)) {
    let blurred = over.translated(Point { x: 0, y: scale.px(shadow.drop) });
    let lip = over.translated(Point { x: 0, y: scale.px(shadow.lip) });

    let Some(band) = band.intersection(blurred.inflated(scale.px(3 * shadow.blur / 2)).union(lip)) else {
        return;
    };

    let spread = scale.px(shadow.blur) as f32 * BLUR_TO_SPREAD;
    let across: Vec<f32> = (band.left..band.right).map(|x| coverage(x, blurred.left, blurred.right, spread)).collect();
    let down: Vec<f32> = (band.top..band.bottom).map(|y| coverage(y, blurred.top, blurred.bottom, spread)).collect();

    scene.darken(band, origin, |at| {
        let soft = shadow.opacity * across[(at.x - band.left) as usize] * down[(at.y - band.top) as usize];
        let hard = [0.0, shadow.opacity][usize::from(lip.contains(at) && !over.contains(at))];

        1.0 - (1.0 - soft) * (1.0 - hard)
    });
}

fn coverage(pixel: i32, start: i32, end: i32, spread: f32) -> f32 {
    let middle = pixel as f32 + PIXEL_MIDDLE;
    let below = |edge: i32| normal_below((middle - edge as f32) / spread);

    below(start) - below(end)
}

fn normal_below(deviations: f32) -> f32 {
    HALF * (1.0 + erf(deviations * std::f32::consts::FRAC_1_SQRT_2))
}

fn erf(x: f32) -> f32 {
    let step = 1.0 / (1.0 + ERF_STEP * x.abs());
    let series = ERF_TERMS.iter().rev().fold(0.0, |sum, term| (sum + term) * step);

    (1.0 - series * (-x * x).exp()).copysign(x)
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

fn place_on_paper(viewport: Viewport, on_window: Point) -> Point {
    let pixel = Rect::sized(on_window, Size { width: 1, height: 1 });
    let paper = viewport.paper();

    viewport.area_on_picture(pixel).intersection(paper).map_or(paper.origin(), Rect::center)
}

fn bands_of(area: Rect, on_picture: Rect) -> impl Iterator<Item = Rect> {
    let rows_on_picture = BAND_PIXELS / on_picture.width().max(1);
    let height = (rows_on_picture * area.height() / on_picture.height().max(1)).max(SHORTEST_BAND);

    (area.top..area.bottom).step_by(height as usize).map(move |top| Rect {
        top,
        bottom: (top + height).min(area.bottom),
        ..area
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{backdrop::Backdrop, geometry::Scale};

    const PICTURE: Size = Size { width: 400, height: 200 };
    const WHITE: u32 = 0xFFFF_FFFF;
    const DESK: u32 = 0xFF2B_2D31;

    #[test]
    fn the_error_function_is_odd_and_flat_far_from_zero() {
        assert!(erf(0.0).abs() < 1e-6);
        assert!((erf(0.5) - 0.520_5).abs() < 1e-3);
        assert!((erf(-0.5) + erf(0.5)).abs() < 1e-6);
        assert!((erf(4.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_blurred_edge_covers_half_of_the_pixel_on_it() {
        assert!((coverage(99, 0, 99, 17.0) - 0.5).abs() < 0.02);
        assert!(coverage(50, 0, 99, 2.0) > 0.99);
        assert!(coverage(200, 0, 99, 17.0) < 0.001);
    }

    #[test]
    fn what_goes_around_a_capture_shown_small_is_painted_at_the_size_it_is_shown() {
        let stage = Rect { left: 0, top: 0, right: 160, bottom: 120 };
        let capture = Rect::sized(Point::default(), PICTURE);
        let scenery = Scenery::new(Backdrop::default(), capture, &[capture]);
        let viewport = Viewport::of_a_page(PICTURE, stage, Scale::from_dpi(96)).around(scenery.canvas()).fitted();
        let scene = PictureScene { viewport, desk: DESK, scenery: Some(&scenery) };
        let on_window = viewport.area_on_window(capture);

        let composed = scene.compose(stage, |area| {
            assert!(viewport.area_on_window(area).without(&[on_window.inflated(2 * BLENDED_EDGE)]).is_empty());
            let mut part = Frame::blank(area.size())?;
            part.fill(area, area.origin(), WHITE);

            Ok(part)
        });

        let frame = composed.unwrap();
        let beside = Point { x: on_window.left - 4, y: on_window.center().y };

        assert!(viewport.zoom() < ACTUAL_SIZE);
        assert_eq!(frame.pixel(on_window.center()), Some(WHITE));
        assert_eq!(frame.pixel(beside), Some(scenery.pixel(place_on_paper(viewport, beside))));
    }

    #[test]
    fn a_background_around_a_part_of_the_picture_stays_inside_its_own_canvas() {
        let stage = Rect { left: 0, top: 0, right: 160, bottom: 120 };
        let chosen = Rect::sized(Point { x: 180, y: 80 }, Size { width: 40, height: 40 });
        let scenery = Scenery::new(Backdrop::default(), chosen, &[chosen]);
        let viewport = Viewport::of_a_page(PICTURE, stage, Scale::from_dpi(96)).fitted();
        let scene = PictureScene { viewport, desk: DESK, scenery: Some(&scenery) };
        let corner = viewport.area_on_window(viewport.paper()).origin().translated(Point { x: 1, y: 1 });

        let composed = scene.compose(stage, |area| {
            let mut part = Frame::blank(area.size())?;
            part.fill(area, area.origin(), DESK);

            Ok(part)
        });

        assert_eq!(composed.unwrap().pixel(corner), Some(DESK));
    }

    #[test]
    fn the_picture_casts_a_shadow_below_it_on_the_desk_and_nowhere_else() {
        let stage = Rect { left: 0, top: 0, right: 600, bottom: 400 };
        let viewport = Viewport::of_a_pin(PICTURE, stage, Scale::from_dpi(96)).framed_on(stage);
        let scene = PictureScene { viewport, desk: DESK, scenery: None };

        let composed = scene.compose(stage, |area| {
            let mut part = Frame::blank(area.size())?;
            part.fill(Rect::sized(Point::default(), area.size()), Point::default(), WHITE);

            Ok(part)
        });

        let frame = composed.unwrap();
        let picture = viewport.area_on_window(viewport.paper());
        let below = Point { x: picture.center().x, y: picture.bottom + 4 };

        assert_eq!(frame.pixel(picture.center()), Some(WHITE));
        assert!(frame.pixel(below).unwrap() & 0xFF < DESK & 0xFF);
        assert_eq!(frame.pixel(Point { x: 2, y: 2 }), Some(DESK));
    }
}
