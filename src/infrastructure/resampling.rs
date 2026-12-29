use std::ops::Range;

use super::frame::{Frame, each_band};
use crate::domain::{
    geometry::{Point, Rect, Size},
    image::Image,
};

const WHOLE: i32 = 1000;
const ALL_SHARES: u32 = (WHOLE * WHOLE) as u32;
const OPAQUE: u32 = 0xFF00_0000;

type Light = [u32; 4];

#[derive(Clone, Copy)]
pub struct Zooming {
    pub zoom: i32,
    pub corner: Point,
    pub from: Point,
    pub to: Rect,
    pub origin: Point,
}

struct Picture<'a> {
    pixels: &'a [u32],
    size: Size,
}

struct Blend {
    first: usize,
    last: usize,
    edges: [u32; 2],
    zoom: u32,
}

pub fn zoom_between(whole: Size, shown: Size) -> i32 {
    (shown.width * WHOLE / whole.width.max(1)).max(1)
}

pub fn fitted(image: &Image, size: Size) -> Image {
    let whole = Size { width: image.width, height: image.height };
    let to = Rect::sized(Point::default(), size);
    let mut bgra_pixels = vec![OPAQUE; to.pixel_count() as usize];
    let effort = bgra_pixels.len().max(image.bgra_pixels.len());

    let zooming = Zooming {
        zoom: zoom_between(whole, size),
        corner: Point::default(),
        from: Point::default(),
        to,
        origin: Point::default(),
    };

    let paint = painting(Picture { pixels: &image.bgra_pixels, size: whole }, zooming, size.width as usize);
    each_band(&mut bgra_pixels, size.width as usize, effort, paint);

    Image { width: size.width, height: size.height, bgra_pixels }
}

pub fn resample(scene: &mut Frame, part: &Frame, zooming: Zooming) {
    let Zooming { to, origin, .. } = zooming;

    if to.is_empty() {
        return;
    }

    let read_or_written = to.pixel_count().max(part.bounds().pixel_count()) as usize;
    let paint = painting(Picture { pixels: part.pixels(), size: part.size() }, zooming, scene.size().width as usize);
    scene.each_piece(to.top - origin.y..to.bottom - origin.y, read_or_written, paint);
}

fn painting(part: Picture<'_>, zooming: Zooming, width: usize) -> impl Fn(i32, &mut [u32]) + Sync {
    let Zooming { zoom, corner, from, to, origin } = zooming;
    let Picture { pixels: source, size } = part;
    let columns = (to.left - corner.x)..(to.right - corner.x);
    let columns: Vec<Blend> = columns.map(|column| Blend::of(column, zoom, from.x..from.x + size.width)).collect();
    let across = (to.left - origin.x) as usize..(to.right - origin.x) as usize;

    move |top, piece| {
        let mut line = vec![Light::default(); size.width as usize];

        for (row, pixels) in (origin.y - corner.y + top..).zip(piece.chunks_mut(width)) {
            Blend::of(row, zoom, from.y..from.y + size.height).gather(source, &mut line);

            for (pixel, column) in pixels[across.clone()].iter_mut().zip(&columns) {
                *pixel = column.average(&line);
            }
        }
    }
}

impl Blend {
    fn of(target: i32, zoom: i32, sources: Range<i32>) -> Blend {
        let (start, end) = (target * WHOLE, (target + 1) * WHOLE);
        let [first, last] = [start, end - 1].map(|at| at.div_euclid(zoom).clamp(sources.start, sources.end - 1));
        let edges = [[(first + 1) * zoom - start, end - last * zoom], [WHOLE, 0]][usize::from(first == last)];

        Blend {
            first: (first - sources.start) as usize,
            last: (last - sources.start) as usize,
            edges: edges.map(|share| share as u32),
            zoom: zoom as u32,
        }
    }

    fn gather(&self, pixels: &[u32], line: &mut [Light]) {
        let width = line.len();
        let row = |index: usize| &pixels[index * width..][..width];
        let [near, far] = self.edges;

        for ((light, first), last) in line.iter_mut().zip(row(self.first)).zip(row(self.last)) {
            *light = more(more(Light::default(), levels(*first), near), levels(*last), far);
        }

        for index in self.first + 1..self.last {
            line.iter_mut().zip(row(index)).for_each(|(light, pixel)| *light = more(*light, levels(*pixel), self.zoom));
        }
    }

    fn average(&self, line: &[Light]) -> u32 {
        let [near, far] = self.edges;
        let edges = more(more([ALL_SHARES / 2; 4], line[self.first], near), line[self.last], far);
        let inside = line.get(self.first + 1..self.last).unwrap_or_default();
        let total = inside.iter().fold(edges, |total, light| more(total, *light, self.zoom));

        u32::from_le_bytes(total.map(|sum| (sum / ALL_SHARES) as u8)) | OPAQUE
    }
}

fn levels(pixel: u32) -> Light {
    pixel.to_le_bytes().map(u32::from)
}

fn more(total: Light, light: Light, share: u32) -> Light {
    std::array::from_fn(|channel| total[channel] + light[channel] * share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::frame::tests::frame_of;

    const SIDE: i32 = 60;
    const CHANNEL: u32 = 0xFF;
    const CHANNEL_SHIFTS: [u32; 3] = [16, 8, 0];

    fn noise() -> Frame {
        let pixels: Vec<u32> =
            (0..(SIDE * SIDE) as u32).map(|at| OPAQUE | at.wrapping_mul(2_654_435_761) >> 8).collect();

        frame_of(SIDE, &pixels)
    }

    fn zoomed(zoom: i32, pieces: &[Rect]) -> Vec<u32> {
        let side = SIDE * zoom / WHOLE;
        let mut scene = Frame::blank(Size { width: side, height: side }).unwrap();

        for to in pieces {
            let zooming = Zooming {
                zoom,
                corner: Point::default(),
                from: Point::default(),
                to: *to,
                origin: Point::default(),
            };
            resample(&mut scene, &noise(), zooming);
        }

        scene.pixels().to_vec()
    }

    #[test]
    fn half_the_size_is_the_rounded_average_of_each_four_pixels() {
        let (source, side) = (noise(), SIDE as usize);
        let half = zoomed(500, &[Rect { left: 0, top: 0, right: SIDE / 2, bottom: SIDE / 2 }]);

        for (index, pixel) in half.into_iter().enumerate() {
            let start = index / (side / 2) * 2 * side + index % (side / 2) * 2;
            let four = [start, start + 1, start + side, start + side + 1].map(|at| source.pixels()[at]);
            let sum = |shift: u32| four.iter().map(|one| one >> shift & CHANNEL).sum::<u32>();
            let expected = CHANNEL_SHIFTS.map(|shift| ((sum(shift) + 2) / 4) << shift);

            assert_eq!(pixel, OPAQUE | expected[0] | expected[1] | expected[2]);
        }
    }

    #[test]
    fn a_picture_fitted_away_from_the_window_is_the_one_the_window_would_paint() {
        for side in [17, 30, 59, 60, 144] {
            let area = Rect::sized(Point::default(), Size { width: side, height: side });
            let mut scene = Frame::blank(area.size()).unwrap();
            let zooming = Zooming {
                zoom: zoom_between(noise().size(), area.size()),
                corner: Point::default(),
                from: Point::default(),
                to: area,
                origin: Point::default(),
            };
            resample(&mut scene, &noise(), zooming);

            assert!(fitted(&noise().image(), area.size()).bgra_pixels == scene.pixels(), "{side}");
        }

        assert!(fitted(&noise().image(), Size::default()).bgra_pixels.is_empty());
    }

    #[test]
    fn actual_size_and_whole_zooms_repeat_each_pixel() {
        let whole = |side| [Rect { left: 0, top: 0, right: side, bottom: side }];
        let twice = zoomed(2000, &whole(2 * SIDE));
        let source = noise();

        assert_eq!(zoomed(1000, &whole(SIDE)), source.pixels());
        assert_eq!(twice[0..4], [source.pixels()[0], source.pixels()[0], source.pixels()[1], source.pixels()[1]]);
    }

    #[test]
    fn half_the_size_averages_each_block_of_four_pixels() {
        let blocks = frame_of(2, &[0xFF00_0000, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFF00_0000]);
        let mut scene = Frame::blank(Size { width: 1, height: 1 }).unwrap();

        let zooming = Zooming {
            zoom: 500,
            corner: Point::default(),
            from: Point::default(),
            to: scene.bounds(),
            origin: Point::default(),
        };
        resample(&mut scene, &blocks, zooming);

        assert_eq!(scene.pixels(), [0xFF80_8080]);
    }

    #[test]
    fn a_picture_zoomed_piece_by_piece_has_no_seams() {
        for zoom in [330, 670, 1500] {
            let side = SIDE * zoom / WHOLE;
            let whole = Rect { left: 0, top: 0, right: side, bottom: side };
            let middle = side / 2 - 3;
            let pieces = whole.around_hole(Rect { left: middle, top: middle, right: side - 2, bottom: side - 5 });
            let hole = Rect { left: middle, top: middle, right: side - 2, bottom: side - 5 };

            assert_eq!(zoomed(zoom, &[whole]), zoomed(zoom, &[pieces, vec![hole]].concat()), "{zoom}");
        }
    }
}
