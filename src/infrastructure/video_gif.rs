use std::{fs::File, io::BufWriter, path::Path};

use super::{
    fonts::{Fonts, TEXT_FACE},
    frame::Frame,
    gif::GifWriter,
    nv12,
    resampling::{Zooming, resample},
    video_export::{area_drawn, drawn_over},
    video_file::{MediaFoundation, Progress},
    video_reel::{Reel, UNITS_PER_MILLISECOND},
};
use crate::{
    application::ports::EditOrder,
    domain::{
        geometry::{Point, Rect, Size},
        gif::{GIF_FRAMES_PER_SECOND, gif_zoom},
        montage::{Clip, Millis},
    },
};

const WHOLE: i32 = 1_000;
const MILLISECONDS_PER_SECOND: Millis = 1_000;
const MILLISECONDS_PER_HUNDREDTH: Millis = 10;

struct GifExport<'a> {
    order: &'a EditOrder,
    fonts: Fonts,
    reel: Reel,
    zoom: i32,
}

pub fn export_gif(foundation: &MediaFoundation, order: &EditOrder, target: &Path, progress: &Progress) -> bool {
    GifExport::begin(foundation, order).and_then(|export| export.write(target, progress)).is_some()
}

impl GifExport<'_> {
    fn begin<'a>(foundation: &MediaFoundation, order: &'a EditOrder) -> Option<GifExport<'a>> {
        let mut reel = Reel::open(foundation, &order.video).ok()?;
        reel.go_to(order.montage.moment_after(0) * UNITS_PER_MILLISECOND);
        let size = reel.picture().size;
        let is_doubled = nv12::is_doubled(&reel.packed()?, size);

        Some(GifExport {
            order,
            fonts: Fonts::new(TEXT_FACE).ok()?,
            reel,
            zoom: gif_zoom(size.width, is_doubled),
        })
    }

    fn write(mut self, target: &Path, progress: &Progress) -> Option<()> {
        let montage = self.order.montage.fitted(self.reel.length() / UNITS_PER_MILLISECOND);
        let length = montage.kept_length();
        let pictures = (length * GIF_FRAMES_PER_SECOND + MILLISECONDS_PER_SECOND - 1) / MILLISECONDS_PER_SECOND;
        let mut gif = GifWriter::new(BufWriter::new(File::create(target).ok()?), self.size()).ok()?;

        for picture in 0..pictures {
            if progress.is_stopped() {
                return None;
            }

            let at = picture * MILLISECONDS_PER_SECOND / GIF_FRAMES_PER_SECOND;
            gif.add(self.picture_at(montage.moment_after(at))?.pixels(), hundredths(at)).ok()?;
            progress.reach(at, length);
        }

        gif.finish(hundredths(length)).ok()
    }

    fn size(&self) -> Size {
        let Size { width, height } = self.reel.picture().size;
        let zoomed = |side: i32| (side * self.zoom / WHOLE).max(1);

        Size { width: zoomed(width), height: zoomed(height) }
    }

    fn picture_at(&mut self, at: Millis) -> Option<Frame> {
        self.reel.go_to(at * UNITS_PER_MILLISECOND);
        let whole = self.with_the_drawings(at)?;
        let size = self.size();
        let mut picture = Frame::blank(size).ok()?;
        let start = Point::default();

        let zooming = Zooming {
            zoom: self.zoom,
            corner: start,
            from: start,
            to: Rect::sized(start, size),
            origin: start,
        };

        resample(&mut picture, &whole, zooming);

        Some(picture)
    }

    fn with_the_drawings(&self, at: Millis) -> Option<Frame> {
        let (image, _) = self.reel.image()?;
        let mut picture = Frame::from_image(&image).ok()?;
        let clips: Vec<&Clip> = self.order.montage.shown_at(at).map(|(_, clip)| clip).collect();

        if let Some(area) = area_drawn(&clips, picture.bounds()) {
            picture.paste(area, Point::default(), drawn_over(&image, area, &clips, &self.fonts)?.pixels());
        }

        Some(picture)
    }
}

fn hundredths(at: Millis) -> u32 {
    (at / MILLISECONDS_PER_HUNDREDTH) as u32
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use super::*;
    use crate::{
        domain::{
            montage::{Montage, Stay},
            settings::Settings,
            shapes::{Badge, PALETTE},
        },
        infrastructure::{
            gif::tests::played,
            video_file::{Shot, tests::with_media_foundation},
        },
    };

    const SIZE: Size = Size { width: 1_280, height: 720 };
    const GRAY: u32 = 0xFF80_8080;

    fn record_a_gray_screen(foundation: &MediaFoundation, video: &Path) {
        let tape = foundation.start_recording_tape(Settings::default().video_plan(SIZE, 30), video, None).unwrap();

        for frame in 0..90 {
            let shot = Shot {
                pixels: vec![GRAY; (SIZE.width * SIZE.height) as usize],
                at: Duration::from_millis(frame * 1_000 / 30),
            };
            foundation.write_frame(&tape, &shot, 333_333).unwrap();
        }

        assert!(foundation.finish(&tape));
    }

    #[test]
    #[ignore]
    fn a_gif_jumps_over_the_pieces_taken_out() {
        let video = std::env::temp_dir().join("capta-gif-gap-test.mp4");
        let target = video.with_extension("gif");
        let badge = Arc::new(Badge::new(Point { x: 400, y: 300 }, 1, PALETTE[0], 200));
        let montage = Montage {
            cut: Stay { from: 500, to: 2_500 },
            gaps: vec![Stay { from: 1_200, to: 1_800 }],
            clips: vec![Clip { shape: badge, size: 1, stay: Stay { from: 1_000, to: 2_000 } }],
        };
        let order = EditOrder { video: video.clone(), montage, is_silent: true };

        with_media_foundation(|foundation| {
            record_a_gray_screen(foundation, &video);
            assert!(export_gif(foundation, &order, &target, &Progress::default()));
        });

        let gif = std::fs::read(&target).unwrap();
        let _ = [&video, &target].map(std::fs::remove_file);
        let delays: Vec<u32> = played(&gif).1.iter().map(|picture| picture.delay).collect();

        assert_eq!((delays.len(), delays.iter().sum::<u32>()), (3, 140));
        assert!((50..=54).contains(&delays[0]) && (38..=42).contains(&delays[1]), "{delays:?}");
    }

    #[test]
    #[ignore]
    fn a_gif_has_the_cut_and_the_drawings_of_the_edit_and_is_960_pixels_wide() {
        let video = std::env::temp_dir().join("capta-gif-test.mp4");
        let target = video.with_extension("gif");
        let badge = Arc::new(Badge::new(Point { x: 400, y: 300 }, 1, PALETTE[0], 200));
        let montage = Montage { cut: Stay { from: 500, to: 2_500 }, ..Montage::default() };
        let montage = montage.adding(Clip { shape: badge, size: 1, stay: Stay { from: 1_000, to: 2_000 } });
        let order = EditOrder { video: video.clone(), montage, is_silent: true };

        with_media_foundation(|foundation| {
            record_a_gray_screen(foundation, &video);
            assert!(export_gif(foundation, &order, &target, &Progress::default()));
        });

        let gif = std::fs::read(&target).unwrap();
        let _ = [&video, &target].map(std::fs::remove_file);
        let (size, shown) = played(&gif);
        let on_the_badge = 225 * size.width as usize + 300 - 50;

        assert_eq!((size, shown.len()), (Size { width: 960, height: 540 }, 3));
        assert_eq!(shown.iter().map(|picture| picture.delay).sum::<u32>(), 200);
        assert!((50..=54).contains(&shown[0].delay) && (98..=102).contains(&shown[1].delay));
        assert_eq!(shown[1].pixels[on_the_badge], 0xFFE5_3935);
        assert_eq!(shown[2].pixels[on_the_badge], shown[0].pixels[on_the_badge]);
    }

    #[test]
    #[ignore]
    fn times_the_gif_of_a_video() {
        let video = std::path::PathBuf::from(std::env::var("VIDEO").unwrap());
        let target = video.with_extension("gif");
        let order = EditOrder { video, montage: Montage::whole(60_000), is_silent: true };
        let begin = std::time::Instant::now();

        with_media_foundation(|foundation| {
            assert!(export_gif(foundation, &order, &target, &Progress::default()));
        });

        println!("{} KB in {} ms", std::fs::metadata(&target).unwrap().len() / 1_000, begin.elapsed().as_millis());
    }
}
