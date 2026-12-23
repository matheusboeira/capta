use super::frame::Frame;
use crate::domain::{geometry::Point, shapes::Color};

const FULL: u32 = 255;
const EDGE: f32 = 1.0;
const RING: f32 = 2.0;
const HALF: f32 = 0.5;

pub fn rim_of(mut letters: Frame, reach: i32, color: Color) -> Frame {
    let width = letters.size().width as usize;
    let covered: Vec<u8> = letters.pixels().iter().map(|pixel| coverage(*pixel)).collect();
    let mut spread = covered.clone();

    for (by, weight) in steps_around(reach) {
        lay_shifted(&mut spread, &covered, width, (by, weight));
    }

    for (pixel, coverage) in letters.pixels_mut().iter_mut().zip(spread) {
        *pixel = tinted(color, coverage.into());
    }

    letters
}

fn coverage(pixel: u32) -> u8 {
    pixel.to_le_bytes().into_iter().max().unwrap_or_default()
}

fn steps_around(reach: i32) -> Vec<(Point, u16)> {
    let places = (-reach..=reach).flat_map(|y| (-reach..=reach).map(move |x| Point { x, y }));
    let distance = |place: Point| ((place.x * place.x + place.y * place.y) as f32).sqrt();
    let reach = reach as f32;
    let is_on_a_ring = move |far: f32| far > reach - RING || (far - reach * HALF).abs() < HALF;

    places
        .map(|place| (place, distance(place)))
        .filter(|(_, far)| *far < reach + EDGE && is_on_a_ring(*far))
        .map(|(place, far)| (place, ((reach + EDGE - far).min(1.0) * FULL as f32) as u16))
        .collect()
}

fn lay_shifted(spread: &mut [u8], covered: &[u8], width: usize, (by, weight): (Point, u16)) {
    let shift = by.y as isize * width as isize + by.x as isize;
    let from = shift.max(0) as usize;
    let to = (spread.len() as isize + shift.min(0)).max(from as isize) as usize;
    let source = &covered[(from as isize - shift) as usize..];

    for (kept, coming) in spread[from..to].iter_mut().zip(source) {
        *kept = (*kept).max((u16::from(*coming) * weight / FULL as u16) as u8);
    }
}

fn tinted(color: Color, coverage: u32) -> u32 {
    let part = |channel: u8| u32::from(channel) * coverage / FULL;

    coverage << 24 | part(color.red) << 16 | part(color.green) << 8 | part(color.blue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Size;

    const WHITE: Color = Color { red: 255, green: 255, blue: 255 };

    #[test]
    fn a_dot_becomes_a_round_spot_of_its_reach() {
        let mut dot = Frame::blank(Size { width: 21, height: 21 }).unwrap();
        dot.pixels_mut()[10 * 21 + 10] = 0x00FF_FFFF;
        let rim = rim_of(dot, 6, WHITE);
        let alpha = |x: i32, y: i32| rim.pixel(Point { x, y }).unwrap() >> 24;

        assert_eq!([alpha(16, 10), alpha(4, 10), alpha(10, 4), alpha(10, 16)], [255; 4]);
        assert_eq!([alpha(17, 10), alpha(10, 3), alpha(16, 16)], [0; 3]);
        assert!(alpha(14, 14) == 255 && (1..255).contains(&alpha(16, 12)));
    }
}
