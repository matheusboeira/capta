use std::{path::Path, time::Duration};

use super::{
    film,
    fonts::{Fonts, TEXT_FACE},
    frame::Frame,
    nv12,
    renderer::FrameCanvas,
    video_file::{MediaFoundation, Progress, Shot, SoundPiece, Tape, write_within},
    video_reel::{Reel, SoundReel, UNITS_PER_MILLISECOND, first_millisecond_of},
};
use crate::{
    application::ports::EditOrder,
    domain::{
        geometry::{Point, Rect},
        image::Image,
        montage::{Clip, INK_REACH, Millis},
        settings::{Original, Settings, VideoPlan, smaller_bytes},
        smaller_copy::SmallerCopy,
        sound::{SMALLER_SOUND_BITRATE, SOUND_BITRATE, SOUND_CHANNELS, part_between, units_in},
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

#[derive(Clone, Copy)]
enum Weight {
    Recording,
    Smaller { quality: u32 },
}

impl Weight {
    fn sound_bitrate(self) -> u32 {
        match self {
            Weight::Recording => SOUND_BITRATE,
            Weight::Smaller { .. } => SMALLER_SOUND_BITRATE,
        }
    }

    fn plan(self, settings: &Settings, reel: &Reel, original: Original) -> VideoPlan {
        let picture = reel.picture();
        let is_doubled = || reel.packed().is_some_and(|packed| nv12::is_doubled(&packed, picture.size));

        match self {
            Weight::Smaller { quality } => {
                settings.smaller_video_plan(picture.size, picture.frames_per_second, (original, quality))
            }
            Weight::Recording if is_doubled() => settings.doubled_video_plan(picture.size, picture.frames_per_second),
            Weight::Recording => settings.video_plan(picture.size, picture.frames_per_second),
        }
    }
}

#[derive(Clone, Copy)]
struct Span {
    from: i64,
    until: i64,
    origin: i64,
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
    Export::begin(foundation, (order, settings), target, Weight::Recording)
        .is_some_and(|mut export| export.write(progress))
}

pub fn export_smaller(
    foundation: &MediaFoundation,
    (order, settings): (&EditOrder, &Settings),
    target: &Path,
    progress: &Progress,
) -> bool {
    let share = settings.smaller_share;
    let limit = smaller_bytes(bytes_of_the_part_kept(order), share);

    write_within(SmallerCopy::within(limit, share), target, progress, |quality, progress| {
        Export::begin(foundation, (order, settings), target, Weight::Smaller { quality })
            .is_some_and(|mut export| export.write(progress))
    })
}

fn bytes_of_the_part_kept(order: &EditOrder) -> u64 {
    let bytes = std::fs::metadata(&order.video).map_or(0, |file| file.len());
    let whole = film::facts_of(&order.video).map_or(1, |facts| facts.length.max(1));

    (bytes as f64 * order.montage.kept_length() as f64 / whole as f64) as u64
}

impl Export<'_> {
    fn begin<'a>(
        foundation: &'a MediaFoundation,
        (order, settings): (&'a EditOrder, &Settings),
        target: &Path,
        weight: Weight,
    ) -> Option<Export<'a>> {
        let mut reel = Reel::open(foundation, &order.video).ok()?;
        reel.go_to(order.montage.moment_after(0) * UNITS_PER_MILLISECOND);
        let sound = SoundReel::open(foundation, &order.video, weight.sound_bitrate()).ok();
        let sound = sound.filter(|_| !order.is_silent);

        let original = Original {
            bytes: std::fs::metadata(&order.video).map_or(0, |file| file.len()),
            length: Duration::from_nanos(reel.length() as u64 * NANOSECONDS_PER_UNIT),
            has_sound: sound.is_some(),
        };

        let plan = weight.plan(settings, &reel, original);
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
        let mut written = 0;

        for piece in self.order.montage.kept_from(0) {
            let span = Span {
                from: piece.from * UNITS_PER_MILLISECOND,
                until: piece.to * UNITS_PER_MILLISECOND,
                origin: (piece.from - written) * UNITS_PER_MILLISECOND,
            };

            if self.write_piece(span, progress).is_none() || progress.is_stopped() {
                return false;
            }

            written += piece.length();
        }

        self.foundation.finish(&self.tape)
    }

    fn write_piece(&mut self, span: Span, progress: &Progress) -> Option<()> {
        let Span { from, until, origin } = span;
        let length = self.order.montage.kept_length() * UNITS_PER_MILLISECOND;
        self.reel.go_to(from);
        self.sound.iter().for_each(|sound| _ = sound.go_to(from));
        let mut sounded = from;

        while let Some((at, ends)) = self.reel.span().filter(|(at, _)| *at < until && !progress.is_stopped()) {
            let (starts, ends) = (at.max(from), ends.min(until));

            self.write_picture(starts - origin, ends - starts, first_millisecond_of(at))?;
            sounded = self.write_sound_until(sounded, ends, span);
            progress.reach(ends - origin, length);

            if !self.reel.step() {
                break;
            }
        }

        self.write_sound_until(sounded, until, span);

        Some(())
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

    fn write_sound_until(&self, sounded: i64, ends: i64, span: Span) -> i64 {
        let Some(sound) = &self.sound else {
            return ends;
        };

        let mut reached = sounded;

        while reached < ends {
            let Some((samples, at)) = sound.step() else {
                return i64::MAX;
            };

            let part = part_between(&samples, at, span.from, span.until);
            let piece = SoundPiece {
                samples: part.to_vec(),
                at: at.max(span.from) - span.origin,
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
            FIRST_VIDEO_STREAM, next_sample,
            tests::{cues_of, pixels_of, record_a_white_screen_with_a_tone_after_the_cue, with_media_foundation},
        },
    };

    const ODD: Size = Size { width: 650, height: 398 };
    const SPLIT: usize = 325;
    const BAND_HEIGHT: i32 = 8;

    fn split_screen() -> Vec<u32> {
        let row = (0..ODD.width as usize).map(|x| [0xFF00_0000, 0xFFFF_FFFF][usize::from(x >= SPLIT)]);

        row.cycle().take((ODD.width * ODD.height) as usize).collect()
    }

    fn record_a_split_screen(foundation: &MediaFoundation, path: &Path) {
        let plan = Settings::default().video_plan(ODD, 30);
        let tape = foundation.start_recording_tape(plan, path, None).unwrap();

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
        let montage = Montage { cut: Stay { from: 500, to: 2_500 }, ..Montage::default() };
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
        let montage = Montage { cut: Stay { from: 400, to: 2_600 }, ..Montage::default() };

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

    #[test]
    #[ignore]
    fn pieces_taken_out_of_the_middle_leave_no_hole_and_the_sound_stays_with_the_picture() {
        let video = std::env::temp_dir().join("capta-gaps-test.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let gaps = [(200, 400), (700, 1_300), (2_000, 2_500)].map(|(from, to)| Stay { from, to });
        let montage = Montage { gaps: gaps.to_vec(), ..Montage::whole(3_000) };

        with_media_foundation(|foundation| {
            let edited = cut_out(foundation, &video, montage);
            let (white, loud, end) = cues_of(foundation, &edited);
            let mut reel = Reel::open(foundation, &edited).unwrap();
            let spans: Vec<(i64, i64)> = std::iter::from_fn(|| reel.step().then(|| reel.span().unwrap())).collect();
            println!("white {white}, loud {loud}, end of the sound {end}, {} pictures", spans.len());
            let _ = std::fs::remove_file(&edited);

            assert!((4_600_000..=5_400_000).contains(&white) && (white - loud).abs() < 400_000);
            assert!((end - 17_000_000).abs() < 500_000 && (spans[spans.len() - 1].1 - 17_000_000).abs() < 500_000);
            assert!(spans.windows(2).all(|pair| (1..=400_000).contains(&(pair[1].0 - pair[0].0))), "{spans:?}");
        });

        let _ = std::fs::remove_file(&video);
    }

    fn noise(seed: u32, length: usize) -> Vec<u8> {
        let next = |last: &u32| Some(last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));

        std::iter::successors(Some(seed), next).map(|number| (number >> 24) as u8).take(length).collect()
    }

    fn gray_with_a_moving_band(frame: u32) -> Vec<u8> {
        let mut picture = vec![0x80; (ODD.width * ODD.height * 3 / 2) as usize];
        let band = noise(frame, (ODD.width * BAND_HEIGHT) as usize);
        let top = (ODD.width * (frame as i32 * 2 + 20)) as usize;
        picture[top..top + band.len()].copy_from_slice(&band);

        picture
    }

    fn record_a_moving_band(foundation: &MediaFoundation, video: &Path) {
        let plan = Settings::default().video_plan(ODD, 30);
        let tape = foundation.start_quick_tape(plan, video, None).unwrap();

        for frame in 0..90 {
            let shot = Shot {
                pixels: gray_with_a_moving_band(frame),
                at: Duration::from_millis(u64::from(frame) * 1_000 / 30),
            };
            foundation.write_frame(&tape, &shot, 333_333).unwrap();
        }

        assert!(foundation.finish(&tape));
    }

    #[test]
    #[ignore]
    fn a_smaller_copy_takes_its_share_of_the_part_kept_and_has_the_drawings() {
        let video = std::env::temp_dir().join("capta-smaller-test.mp4");
        let target = video.with_extension("smaller.mp4");
        let bytes = |file: &Path| std::fs::metadata(file).unwrap().len();
        let share_of_the_recording = |kept: Stay| {
            let shape = Arc::new(Badge::new(Point { x: 100, y: 200 }, 1, PALETTE[0], 100));
            let clip = Clip { shape, size: 1, stay: Stay { from: 0, to: 3_000 } };
            let montage = Montage { cut: kept, ..Montage::default() }.adding(clip);
            let order = EditOrder { video: video.clone(), montage, is_silent: false };

            assert!(with_media_foundation(|foundation| {
                export_smaller(foundation, (&order, &Settings::default()), &target, &Progress::default())
            }));

            bytes(&target) * 100 / bytes(&video)
        };

        with_media_foundation(|foundation| record_a_moving_band(foundation, &video));
        let shares = [Stay { from: 0, to: 3_000 }, Stay { from: 1_000, to: 2_000 }].map(share_of_the_recording);
        println!("share of the whole {}%, of a third of it {}%", shares[0], shares[1]);

        with_media_foundation(|foundation| {
            let mut reel = Reel::open(foundation, &target).unwrap();
            reel.go_to(500 * UNITS_PER_MILLISECOND);
            let (picture, _) = reel.image().unwrap();
            let badge = picture.bgra_pixels[(200 * ODD.width + 135) as usize];

            assert!((950..=1_050).contains(&(reel.length() / UNITS_PER_MILLISECOND)));
            assert!(badge >> 16 & 0xFF > 0xB0 && badge >> 8 & 0xFF < 0x70, "{badge:08X}");
        });

        let _ = [&video, &target].map(std::fs::remove_file);

        assert!((35..=65).contains(&shares[0]) && (10..=25).contains(&shares[1]), "{shares:?}");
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
