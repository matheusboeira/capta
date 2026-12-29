use std::{cell::OnceCell, ops::Range, sync::Arc};

use crate::{
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        montage::{Clip, Drawing, INK_REACH},
        shapes::Color,
    },
    infrastructure::{
        fonts::Fonts,
        frame::Frame,
        renderer::FrameCanvas,
        resampling::{Zooming, fitted, resample, zoom_between},
    },
};

const WHOLE: i32 = 1_000;

pub struct VideoPreview {
    video: Image,
    clean: OnceCell<Option<Frame>>,
    picture: Frame,
    drawn: Vec<Drawing>,
}

impl VideoPreview {
    pub fn of(video: Image, fitted: &Image) -> Option<VideoPreview> {
        let picture = Frame::from_image(fitted).ok()?;

        Some(VideoPreview { video, clean: OnceCell::new(), picture, drawn: Vec::new() })
    }

    pub fn resized(self, size: Size) -> Option<VideoPreview> {
        if self.picture.size() == size {
            return Some(self);
        }

        let fitted = fitted(&self.video, size);

        VideoPreview::of(self.video, &fitted)
    }

    fn size(&self) -> Size {
        Size { width: self.video.width, height: self.video.height }
    }

    fn clean(&self) -> Option<&Frame> {
        self.clean.get_or_init(|| Frame::from_image(&self.video).ok()).as_ref()
    }

    pub fn picture(&self) -> &Frame {
        &self.picture
    }

    pub fn color_at(&self, at: Point) -> Option<Color> {
        let Size { width, height } = self.size();
        let inside = Point { x: at.x.min(width - 1), y: at.y.min(height - 1) };

        self.video.bgra_pixels.get((inside.y * width + inside.x) as usize).copied().map(Color::from_bgra)
    }

    pub fn draw<'a>(&mut self, clips: impl Iterator<Item = &'a Clip>, fonts: &Fonts) -> Option<Rect> {
        let next: Vec<Drawing> = clips.map(|clip| Arc::clone(&clip.shape)).collect();
        let changed = self.changed_by(&next);
        self.drawn = next;
        let area = self.on_the_preview(changed?.inflated(INK_REACH))?;
        self.redraw(area, fonts);

        Some(area)
    }

    fn changed_by(&self, next: &[Drawing]) -> Option<Rect> {
        let is_missing = |shape: &Drawing, others: &[Drawing]| !others.iter().any(|other| Arc::ptr_eq(shape, other));
        let gone = self.drawn.iter().filter(|shape| is_missing(shape, next));
        let new = next.iter().filter(|shape| is_missing(shape, &self.drawn));

        gone.chain(new).map(|shape| shape.bounds()).reduce(Rect::union)
    }

    fn redraw(&mut self, area: Rect, fonts: &Fonts) {
        let source = self.on_the_video(area);

        let Some((clean, mut part)) = self.clean().and_then(|clean| Some((clean, clean.region(source).ok()?))) else {
            return;
        };

        let mut canvas = FrameCanvas::new(&mut part, source.origin(), clean, fonts);
        self.drawn.iter().for_each(|shape| shape.draw(&mut canvas));
        let zooming = self.zooming(source.origin(), area);
        resample(&mut self.picture, &part, zooming);
    }

    fn zooming(&self, from: Point, to: Rect) -> Zooming {
        Zooming {
            zoom: self.zoom(),
            corner: Point::default(),
            from,
            to,
            origin: Point::default(),
        }
    }

    fn zoom(&self) -> i32 {
        zoom_between(self.size(), self.picture.size())
    }

    fn on_the_preview(&self, area: Rect) -> Option<Rect> {
        let (video, room) = (self.size(), self.picture.size());
        let area = area.intersection(Rect::sized(Point::default(), video))?;
        let across = self.shown(area.left..area.right, video.width, room.width);
        let down = self.shown(area.top..area.bottom, video.height, room.height);
        let shown = Rect {
            left: across.start,
            top: down.start,
            right: across.end,
            bottom: down.end,
        };

        shown.intersection(self.picture.bounds())
    }

    fn shown(&self, pixels: Range<i32>, count: i32, room: i32) -> Range<i32> {
        let end = (pixels.end * self.zoom() + WHOLE - 1) / WHOLE;

        pixels.start * self.zoom() / WHOLE..[end, room][usize::from(pixels.end >= count)]
    }

    fn on_the_video(&self, area: Rect) -> Rect {
        let video = self.size();
        let across = self.behind(area.left..area.right, video.width);
        let down = self.behind(area.top..area.bottom, video.height);

        Rect {
            left: across.start,
            top: down.start,
            right: across.end,
            bottom: down.end,
        }
    }

    fn behind(&self, pixels: Range<i32>, count: i32) -> Range<i32> {
        let start = (pixels.start * WHOLE / self.zoom()).min(count - 1);

        start..((pixels.end * WHOLE + self.zoom() - 1) / self.zoom()).clamp(start + 1, count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            montage::Stay,
            shapes::{FULL_OPACITY, Ink, PALETTE, Stroke},
        },
        infrastructure::fonts::TEXT_FACE,
    };

    const VIDEO: Size = Size { width: 640, height: 362 };
    const OPAQUE: u32 = 0xFF00_0000;

    fn noise() -> Image {
        let pixels = (0..(VIDEO.width * VIDEO.height) as u32).map(|at| at.wrapping_mul(2_654_435_761) >> 8 | OPAQUE);

        Image {
            width: VIDEO.width,
            height: VIDEO.height,
            bgra_pixels: pixels.collect(),
        }
    }

    fn preview_of(video: Image, size: Size) -> VideoPreview {
        let fitted = fitted(&video, size);

        VideoPreview::of(video, &fitted).unwrap()
    }

    fn drawn(stroke: Stroke, from: Point, to: Point) -> Clip {
        let mut shape = stroke.start(from, Ink { color: PALETTE[0], width: 6, opacity: FULL_OPACITY });
        shape.extend(to);

        Clip {
            shape: Arc::from(shape),
            size: 1,
            stay: Stay { from: 0, to: 1 },
        }
    }

    #[test]
    fn a_color_comes_from_the_video_without_its_drawings_and_the_far_edge_is_the_last_pixel() {
        let (video, fonts) = (noise(), Fonts::new(TEXT_FACE).unwrap());
        let mut preview = preview_of(noise(), Size { width: 283, height: 160 });
        let covering = drawn(Stroke::Rectangle, Point { x: 40, y: 20 }, Point { x: 400, y: 200 });
        preview.draw([covering].iter(), &fonts);
        let pixel = |x: i32, y: i32| Some(Color::from_bgra(video.bgra_pixels[(y * VIDEO.width + x) as usize]));

        assert_eq!(preview.color_at(Point { x: 40, y: 90 }), pixel(40, 90));
        assert_eq!(preview.color_at(Point { x: VIDEO.width, y: VIDEO.height }), pixel(639, 361));
    }

    #[test]
    fn redrawing_only_what_changed_gives_the_same_picture_as_drawing_all_of_it() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let strokes = [
            Stroke::Pen,
            Stroke::Arrow,
            Stroke::Rectangle,
            Stroke::Ellipse,
            Stroke::Marker,
            Stroke::Pixelate,
            Stroke::Blur,
        ];

        for size in [Size { width: 283, height: 160 }, VIDEO, Size { width: 1_000, height: 565 }] {
            let mut kept = preview_of(noise(), size);
            let still = drawn(Stroke::Rectangle, Point { x: 200, y: 100 }, Point { x: 420, y: 300 });

            for (step, stroke) in (0..).zip(strokes) {
                let to = Point { x: 639 - step * 60, y: 361 - step * 30 };
                let clips = [still.clone(), drawn(stroke, Point { x: 300 - step * 70, y: 150 }, to)];
                kept.draw(clips.iter(), &fonts);
                let mut fresh = preview_of(noise(), size);
                fresh.drawn = clips.iter().map(|clip| Arc::clone(&clip.shape)).collect();
                fresh.redraw(fresh.picture.bounds(), &fonts);

                assert!(kept.picture.pixels() == fresh.picture.pixels(), "{size:?} {step}");
            }

            kept.draw([].iter(), &fonts);
            assert!(kept.picture.pixels() == preview_of(noise(), size).picture.pixels());
        }
    }

    #[test]
    fn a_drawing_that_did_not_change_is_not_drawn_again() {
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let mut preview = preview_of(noise(), Size { width: 320, height: 181 });
        let clips = [drawn(Stroke::Rectangle, Point { x: 100, y: 100 }, Point { x: 200, y: 160 })];

        let changed = preview.draw(clips.iter(), &fonts).unwrap();
        assert!(changed.pixel_count() < 4_000);
        assert_eq!(preview.draw(clips.iter(), &fonts), None);
    }
}
