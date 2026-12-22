use std::rc::Rc;

use super::{chrome_canvas::ChromeCanvas, frame::Frame};
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt},
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        picture::Picture,
    },
};

const MARGIN: i32 = 48;
const CORNER_RADIUS: f32 = 12.0;
const SHADOW_DROP: i32 = 8;
const SHADOW_INSIDE: f32 = 16.0;
const SHADOW_REACH: f32 = 28.0;
const SHADOW_DARKEST: f32 = 56.0;
const ALPHA_SHIFT: u32 = 24;

pub struct Framed {
    inner: Rc<dyn Destination>,
}

impl Framed {
    pub fn new(inner: Rc<dyn Destination>) -> Framed {
        Framed { inner }
    }
}

impl Destination for Framed {
    fn deliver(&self, picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let framed = framed(&picture.image).ok_or(DeliveryFailure::ClipboardBusy)?;

        self.inner.deliver(&picture.showing(framed), place)
    }

    fn asks_first(&self) -> bool {
        self.inner.asks_first()
    }
}

fn framed(image: &Image) -> Option<Image> {
    let size = Size {
        width: image.width + 2 * MARGIN,
        height: image.height + 2 * MARGIN,
    };
    let picture = Rect::sized(Point { x: MARGIN, y: MARGIN }, Size { width: image.width, height: image.height });
    let mut frame = Frame::blank(size).ok()?;
    let dropped = picture.translated(Point { x: 0, y: SHADOW_DROP });

    for (index, pixel) in frame.pixels_mut().iter_mut().enumerate() {
        let at = Point { x: index as i32 % size.width, y: index as i32 / size.width };
        *pixel = shadow_alpha(at, dropped) << ALPHA_SHIFT;
    }

    ChromeCanvas::new(&mut frame, Point::default()).picture(image, picture.origin(), CORNER_RADIUS);

    Some(Image {
        width: size.width,
        height: size.height,
        bgra_pixels: frame.pixels().to_vec(),
    })
}

fn shadow_alpha(at: Point, shape: Rect) -> u32 {
    let reach = (distance_outside(at, shape) + SHADOW_INSIDE) / (SHADOW_INSIDE + SHADOW_REACH);
    let faded = reach.clamp(0.0, 1.0);
    let eased = faded * faded * (3.0 - 2.0 * faded);

    (SHADOW_DARKEST * (1.0 - eased)).round() as u32
}

fn distance_outside(at: Point, shape: Rect) -> f32 {
    let half_width = shape.width() as f32 / 2.0 - CORNER_RADIUS;
    let half_height = shape.height() as f32 / 2.0 - CORNER_RADIUS;
    let across = (at.x as f32 + 0.5 - (shape.left + shape.right) as f32 / 2.0).abs() - half_width;
    let down = (at.y as f32 + 0.5 - (shape.top + shape.bottom) as f32 / 2.0).abs() - half_height;
    let beyond = across.max(0.0).hypot(down.max(0.0));

    beyond + across.max(down).min(0.0) - CORNER_RADIUS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(image: &Image, at: Point) -> u32 {
        image.bgra_pixels[(at.y * image.width + at.x) as usize] >> ALPHA_SHIFT
    }

    fn white(width: i32, height: i32) -> Image {
        Image {
            width,
            height,
            bgra_pixels: vec![0xFFFF_FFFF; (width * height) as usize],
        }
    }

    #[test]
    fn the_framed_picture_has_a_clear_margin_a_shadow_under_it_and_rounded_corners() {
        let framed = framed(&white(200, 100)).unwrap();
        let middle = Point { x: MARGIN + 100, y: MARGIN + 50 };
        let corner = Point { x: MARGIN, y: MARGIN };
        let under = Point { x: MARGIN + 100, y: MARGIN + 100 + SHADOW_DROP };

        assert_eq!((framed.width, framed.height), (200 + 2 * MARGIN, 100 + 2 * MARGIN));
        assert_eq!(alpha(&framed, Point { x: 0, y: 0 }), 0);
        assert_eq!(alpha(&framed, middle), 0xFF);
        assert!(alpha(&framed, corner) < 0xFF);
        assert!(alpha(&framed, under) > 0 && alpha(&framed, under) < 0xFF);
    }

    #[test]
    fn the_shadow_fades_out_smoothly_and_falls_more_below_than_beside_the_picture() {
        let picture = Rect::sized(Point { x: MARGIN, y: MARGIN }, Size { width: 200, height: 100 });
        let shape = picture.translated(Point { x: 0, y: SHADOW_DROP });
        let beside: Vec<u32> = (0..MARGIN).map(|x| shadow_alpha(Point { x, y: MARGIN + 50 }, shape)).collect();
        let below = shadow_alpha(Point { x: MARGIN + 100, y: MARGIN + 100 }, shape);
        let above = shadow_alpha(Point { x: MARGIN + 100, y: MARGIN - 1 }, shape);

        assert_eq!(beside[0], 0);
        assert!(beside.windows(2).all(|step| step[0] <= step[1] && step[1] - step[0] <= 2));
        assert!(below > beside[MARGIN as usize - 1]);
        assert!(beside[MARGIN as usize - 1] > above);
    }
}
