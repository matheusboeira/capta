use std::{path::Path, time::Duration};

use super::{
    fonts::{Fonts, TEXT_FACE},
    frame::Frame,
    nv12,
    renderer::FrameCanvas,
    video_file::{MediaFoundation, Progress, Shot, SoundPiece, Tape},
    video_reel::{Reel, SoundReel, UNITS_PER_MILLISECOND},
};
use crate::{
    application::ports::EditOrder,
    domain::{
        geometry::{Point, Rect},
        image::Image,
        montage::{Clip, INK_REACH, Millis},
        settings::Settings,
        sound::{SOUND_BITRATE, SOUND_CHANNELS, part_between, units_in},
    },
};

const NANOSECONDS_PER_UNIT: u64 = 100;

pub fn area_drawn(clips: &[&Clip], bounds: Rect) -> Option<Rect> {
    let drawn = clips.iter().map(|clip| clip.shape.bounds()).reduce(Rect::union)?;

    nv12::even(drawn.inflated(INK_REACH)).intersection(bounds)
}

pub fn drawn_over(picture: &Image, area: Rect, clips: &[&Clip], fonts: &Fonts) -> Option<Frame> {
    let clean = Frame::from_image(picture).ok()?;
    let mut drawn = clean.region(area).ok()?;

    {
        let mut canvas = FrameCanvas::new(&mut drawn, area.origin(), &clean, fonts);
        clips.iter().for_each(|clip| clip.shape.draw(&mut canvas));
    }

    Some(drawn)
}

struct Export<'a> {
    foundation: &'a MediaFoundation,
    order: &'a EditOrder,
    fonts: Fonts,
    reel: Reel,
    sound: Option<SoundReel>,
    tape: Tape,
}

pub fn export(
    foundation: &MediaFoundation,
    (order, settings): (&EditOrder, &Settings),
    target: &Path,
    progress: &Progress,
) -> bool {
    Export::begin(foundation, (order, settings), target).is_some_and(|mut export| export.write(progress))
}

impl Export<'_> {
    fn begin<'a>(
        foundation: &'a MediaFoundation,
        (order, settings): (&'a EditOrder, &Settings),
        target: &Path,
    ) -> Option<Export<'a>> {
        let mut reel = Reel::open(foundation, &order.video).ok()?;
        reel.go_to(order.montage.cut.from * UNITS_PER_MILLISECOND);
        let sound = SoundReel::open(foundation, &order.video, SOUND_BITRATE).ok().filter(|_| !order.is_silent);
        let picture = reel.picture();
        let is_doubled = reel.packed().is_some_and(|packed| nv12::is_doubled(&packed, picture.size));

        let plan = match is_doubled {
            true => settings.doubled_video_plan(picture.size, picture.frames_per_second),
            false => settings.video_plan(picture.size, picture.frames_per_second),
        };

        let tape = foundation.start_quick_tape(plan, target, sound.as_ref().map(|sound| &sound.types))?;

        Some(Export {
            foundation,
            order,
            fonts: Fonts::new(TEXT_FACE).ok()?,
            reel,
            sound,
            tape,
        })
    }

    fn write(&mut self, progress: &Progress) -> bool {
        let cut = self.order.montage.cut;
        let (from, until) = (cut.from * UNITS_PER_MILLISECOND, cut.to * UNITS_PER_MILLISECOND);
        self.sound.iter().for_each(|sound| _ = sound.go_to(from));
        let mut sounded = from;

        while let Some((at, ends)) = self.reel.span().filter(|(at, _)| *at < until && !progress.is_stopped()) {
            let (starts, ends) = (at.max(from), ends.min(until));

            if self.write_picture(starts - from, ends - starts, at / UNITS_PER_MILLISECOND).is_none() {
                return false;
            }

            sounded = self.write_sound_until(sounded, ends, (from, until));
            progress.reach(ends - from, until - from);

            if !self.reel.step() {
                break;
            }
        }

        self.write_sound_until(sounded, until, (from, until));

        !progress.is_stopped() && self.foundation.finish(&self.tape)
    }

    fn write_picture(&self, at: i64, duration: i64, shown_at: Millis) -> Option<()> {
        let shot = Shot {
            pixels: self.picture_at(shown_at)?,
            at: Duration::from_nanos(at as u64 * NANOSECONDS_PER_UNIT),
        };

        self.foundation.write_frame(&self.tape, &shot, duration).ok()
    }

    fn picture_at(&self, at: Millis) -> Option<Vec<u8>> {
        let size = self.reel.picture().size;
        let clips: Vec<&Clip> = self.order.montage.shown_at(at).map(|(_, clip)| clip).collect();
        let mut packed = self.reel.packed()?;

        let Some(area) = area_drawn(&clips, Rect::sized(Point::default(), size)) else {
            return Some(packed);
        };

        let (picture, _) = self.reel.image()?;
        let drawn = drawn_over(&picture, area, &clips, &self.fonts)?;
        nv12::write_over(&mut packed, size, area, drawn.pixels());

        Some(packed)
    }

    fn write_sound_until(&self, sounded: i64, ends: i64, (from, until): (i64, i64)) -> i64 {
        let Some(sound) = &self.sound else {
            return ends;
        };

        let mut reached = sounded;

        while reached < ends {
            let Some((samples, at)) = sound.step() else {
                return i64::MAX;
            };

            let part = part_between(&samples, at, from, until);
            let piece = SoundPiece {
                samples: part.to_vec(),
                at: at.max(from) - from,
                duration: units_in((part.len() / SOUND_CHANNELS) as u64) as i64,
            };
            reached = at + units_in((samples.len() / SOUND_CHANNELS) as u64) as i64;
            let _ = self.foundation.write_sound(&self.tape, Some(piece));
        }

        reached
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, sync::Arc};

    use super::*;
    use crate::{
        domain::{
            geometry::Size,
            montage::{Montage, Stay},
            shapes::{Badge, Ink, PALETTE, Stroke},
        },
        infrastructure::video_file::{
            FIRST_VIDEO_STREAM, next_sample, pixels_of,
            tests::{cues_of, record_a_white_screen_with_a_tone_after_the_cue, with_media_foundation},
        },
    };

    const ODD: Size = Size { width: 650, height: 398 };
    const SPLIT: usize = 325;

    fn split_screen() -> Vec<u32> {
        let row = (0..ODD.width as usize).map(|x| [0xFF00_0000, 0xFFFF_FFFF][usize::from(x >= SPLIT)]);

        row.cycle().take((ODD.width * ODD.height) as usize).collect()
    }

    fn record_a_split_screen(foundation: &MediaFoundation, path: &Path) {
        let plan = Settings::default().video_plan(ODD, 30);
        let tape = foundation.start_tape(plan, path, None).unwrap();

        for frame in 0..90 {
            let shot = Shot {
                pixels: split_screen(),
                at: Duration::from_millis(frame * 1_000 / 30),
            };
            foundation.write_frame(&tape, &shot, 333_333).unwrap();
        }

        assert!(foundation.finish(&tape));
    }

    fn cut_out(foundation: &MediaFoundation, video: &Path, montage: Montage) -> PathBuf {
        let order = EditOrder { video: video.to_path_buf(), montage, is_silent: false };
        let target = video.with_extension("edited.mp4");
        assert!(export(foundation, (&order, &Settings::default()), &target, &Progress::default()));

        target
    }

    #[test]
    fn a_drawing_lands_on_the_picture_and_leaves_the_rest_as_it_was() {
        let picture = Image {
            width: 300,
            height: 200,
            bgra_pixels: vec![0xFF18_1818; 60_000],
        };
        let shape = Arc::new(Badge::new(Point { x: 150, y: 100 }, 1, PALETTE[0], 100));
        let clip = Clip { shape, size: 1, stay: Stay { from: 0, to: 1_000 } };
        let area = area_drawn(&[&clip], Rect { left: 0, top: 0, right: 300, bottom: 200 }).unwrap();
        let drawn = drawn_over(&picture, area, &[&clip], &Fonts::new(TEXT_FACE).unwrap()).unwrap();
        let at = |x: i32, y: i32| drawn.pixel(Point { x: x - area.left, y: y - area.top }).unwrap();

        assert!(area.width() < 150 && area.height() < 150);
        assert_eq!([at(150 + 35, 100), at(area.left, area.top)], [0xFFE5_3935, 0xFF18_1818]);
    }

    #[test]
    #[ignore]
    fn a_cut_video_keeps_its_picture_straight_and_the_drawing_in_its_time() {
        let video = std::env::temp_dir().join("capta-split-test.mp4");
        let shape = Arc::new(Badge::new(Point { x: 100, y: 200 }, 1, PALETTE[0], 100));
        let montage = Montage { cut: Stay { from: 500, to: 2_500 }, clips: Vec::new() };
        let montage = montage.adding(Clip { shape, size: 1, stay: Stay { from: 1_000, to: 2_000 } });

        with_media_foundation(|foundation| {
            record_a_split_screen(foundation, &video);
            let edited = cut_out(foundation, &video, montage);
            let mut reel = Reel::open(foundation, &edited).unwrap();
            assert!((1_950..=2_050).contains(&(reel.length() / UNITS_PER_MILLISECOND)));

            for (at, has_drawing) in [(250, false), (1_000, true), (1_750, false)] {
                reel.go_to(at * UNITS_PER_MILLISECOND);
                let (picture, _) = reel.image().unwrap();
                let seen = |x: usize, y: usize| picture.bgra_pixels[y * picture.width as usize + x] & 0xFF_FFFF;
                let is_split_at = |y: usize| seen(SPLIT - 6, y) & 0xFF < 0x20 && seen(SPLIT + 6, y) & 0xFF > 0xE0;

                assert_eq!((picture.width, picture.height), (ODD.width, ODD.height));
                assert!(is_split_at(2) && is_split_at(395), "slanted at {at}");
                assert_eq!(seen(135, 200) >> 16 > 0xC0, has_drawing, "{at}");
            }

            let _ = std::fs::remove_file(&edited);
        });

        let _ = std::fs::remove_file(&video);
    }

    #[test]
    #[ignore]
    fn the_sound_of_a_cut_video_stays_with_its_picture() {
        let video = std::env::temp_dir().join("capta-cut-sound-test.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let montage = Montage { cut: Stay { from: 400, to: 2_600 }, clips: Vec::new() };

        with_media_foundation(|foundation| {
            let edited = cut_out(foundation, &video, montage);
            let (white, loud, end) = cues_of(foundation, &edited);
            println!("white {white}, loud {loud}, end of the sound {end}");
            let _ = std::fs::remove_file(&edited);

            assert!((5_600_000..=6_400_000).contains(&white) && (white - loud).abs() < 400_000);
            assert!((end - 22_000_000).abs() < 500_000);
        });

        let _ = std::fs::remove_file(&video);
    }

    fn record(foundation: &MediaFoundation, size: Size, pixel: u32, starts: &[u64]) -> PathBuf {
        let name = format!("capta-export-test-{}x{}-{}.mp4", size.width, size.height, starts.len());
        let video = std::env::temp_dir().join(name);
        let tape = foundation.start_quick_tape(Settings::default().video_plan(size, 30), &video, None).unwrap();
        let whole = Rect::sized(Point::default(), size);
        let mut picture = vec![0; (size.width * size.height * 3 / 2) as usize];
        nv12::write_over(&mut picture, size, whole, &vec![pixel; (size.width * size.height) as usize]);

        for spell in starts.windows(2) {
            let shot = Shot { pixels: picture.clone(), at: Duration::from_millis(spell[0]) };
            let duration = (spell[1] - spell[0]) as i64 * UNITS_PER_MILLISECOND;
            foundation.write_frame(&tape, &shot, duration).unwrap();
        }

        assert!(foundation.finish(&tape));

        video
    }

    fn is_close(one: u32, other: u32) -> bool {
        one.to_le_bytes().into_iter().zip(other.to_le_bytes()).take(3).all(|(one, other)| one.abs_diff(other) <= 6)
    }

    #[test]
    #[ignore]
    fn an_edited_video_of_any_size_has_the_colors_of_its_recording_and_of_its_drawings() {
        const RED: u32 = 0xFFE5_3935;
        const GREEN: u32 = 0xFF43_A047;

        with_media_foundation(|foundation| {
            for size in [ODD, Size { width: 1_280, height: 720 }] {
                let video = record(foundation, size, RED, &[0, 500, 1_000, 1_500]);
                let mut line =
                    Stroke::Pen.start(Point { x: 101, y: 151 }, Ink { color: PALETTE[2], width: 40, opacity: 255 });
                line.extend(Point { x: 301, y: 151 });
                let clip = Clip {
                    shape: Arc::from(line),
                    size: 1,
                    stay: Stay { from: 0, to: 1_500 },
                };
                let edited = cut_out(foundation, &video, Montage::whole(1_500).adding(clip));
                let (reader, _) = foundation.open_reader(&edited).unwrap();
                let sample = next_sample(&reader, FIRST_VIDEO_STREAM).unwrap().unwrap().sample;
                let pixels = pixels_of(&reader, &sample, size).unwrap();
                let seen = |x: i32, y: i32| pixels[(y * size.width + x) as usize];
                let _ = [&video, &edited].map(std::fs::remove_file);

                assert!(is_close(seen(200, 300), RED), "{size:?} {:08X}", seen(200, 300));
                assert!(is_close(seen(200, 151), GREEN), "{size:?} {:08X}", seen(200, 151));
            }
        });
    }

    #[test]
    #[ignore]
    fn pictures_that_come_at_uneven_times_keep_them_in_the_edited_video() {
        let starts = [0, 16, 66, 186, 219, 619, 640, 710, 743, 1_743, 1_759, 1_775, 1_820, 2_000];

        with_media_foundation(|foundation| {
            let video = record(foundation, ODD, 0xFF80_8080, &starts);
            let edited = cut_out(foundation, &video, Montage::whole(2_000));
            let mut reel = Reel::open(foundation, &edited).unwrap();
            reel.go_to(0);
            let mut seen = vec![0];

            while reel.step() {
                seen.push((reel.span().unwrap().0 / UNITS_PER_MILLISECOND) as u64);
            }

            let _ = [&video, &edited].map(std::fs::remove_file);

            assert_eq!(seen.len(), starts.len() - 1);
            assert!(seen.iter().zip(&starts).all(|(seen, start)| seen.abs_diff(*start) <= 1), "{seen:?}");
        });
    }
}
