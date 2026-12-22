use std::{path::Path, time::Duration};

use super::{
    fonts::{Fonts, TEXT_FACE},
    frame::Frame,
    renderer::FrameCanvas,
    video_file::{MediaFoundation, Progress, Shot, SoundPiece, Tape},
    video_reel::{Reel, SoundReel, UNITS_PER_MILLISECOND},
};
use crate::{
    application::ports::EditOrder,
    domain::{
        geometry::Point,
        image::Image,
        montage::{Clip, Millis},
        settings::{Settings, VideoPlan},
        sound::{SOUND_BITRATE, SOUND_CHANNELS, part_between, units_in},
    },
};

const OPAQUE: u32 = 0xFF00_0000;
const NANOSECONDS_PER_UNIT: u64 = 100;

pub fn drawn_over<'a>(picture: &Image, clips: impl Iterator<Item = &'a Clip>, fonts: &Fonts) -> Option<Frame> {
    let mut clean = Frame::from_image(picture).ok()?;
    clean.pixels_mut().iter_mut().for_each(|pixel| *pixel |= OPAQUE);
    let mut clips = clips.peekable();

    if clips.peek().is_none() {
        return Some(clean);
    }

    let mut drawn = Frame::blank(clean.bounds().size()).ok()?;
    drawn.pixels_mut().copy_from_slice(clean.pixels());

    {
        let mut canvas = FrameCanvas::new(&mut drawn, Point::default(), &clean, fonts);
        clips.for_each(|clip| clip.shape.draw(&mut canvas));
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
        let reel = Reel::open(foundation, &order.video).ok()?;
        let sound = SoundReel::open(foundation, &order.video, SOUND_BITRATE).ok().filter(|_| !order.is_silent);
        let plan = VideoPlan {
            frames_per_second: reel.picture().frames_per_second,
            ..settings.video_plan(reel.picture().size)
        };
        let tape = foundation.start_tape(plan, target, sound.as_ref().map(|sound| &sound.types))?;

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
        self.reel.go_to(from);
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
        let (picture, _) = self.reel.image()?;
        let shot = Shot {
            pixels: self.drawn(picture, shown_at)?,
            at: Duration::from_nanos(at as u64 * NANOSECONDS_PER_UNIT),
        };

        self.foundation.write_frame(&self.tape, shot, duration).ok()
    }

    fn drawn(&self, picture: Image, at: Millis) -> Option<Vec<u32>> {
        let montage = &self.order.montage;

        if montage.shown_at(at).next().is_none() {
            return Some(picture.bgra_pixels);
        }

        let clips = montage.shown_at(at).map(|(_, clip)| clip);

        drawn_over(&picture, clips, &self.fonts).map(|frame| frame.pixels().to_vec())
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
            shapes::{Badge, PALETTE},
        },
        infrastructure::video_file::tests::{
            cues_of, record_a_white_screen_with_a_tone_after_the_cue, with_media_foundation,
        },
    };

    const ODD: Size = Size { width: 650, height: 398 };
    const SPLIT: usize = 325;

    fn split_screen() -> Vec<u32> {
        let row = (0..ODD.width as usize).map(|x| [0xFF00_0000, 0xFFFF_FFFF][usize::from(x >= SPLIT)]);

        row.cycle().take((ODD.width * ODD.height) as usize).collect()
    }

    fn record_a_split_screen(foundation: &MediaFoundation, path: &Path) {
        let plan = Settings::default().video_plan(ODD);
        let tape = foundation.start_tape(plan, path, None).unwrap();

        for frame in 0..90 {
            let shot = Shot {
                pixels: split_screen(),
                at: Duration::from_millis(frame * 1_000 / 30),
            };
            foundation.write_frame(&tape, shot, 333_333).unwrap();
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
            bgra_pixels: vec![0x0018_1818; 60_000],
        };
        let shape = Arc::new(Badge::new(Point { x: 150, y: 100 }, 1, PALETTE[0], 100));
        let clip = Clip { shape, size: 1, stay: Stay { from: 0, to: 1_000 } };
        let drawn = drawn_over(&picture, [&clip].into_iter(), &Fonts::new(TEXT_FACE).unwrap()).unwrap();
        let at = |x: usize, y: usize| drawn.pixels()[y * 300 + x];

        assert_eq!([at(150 + 35, 100), at(5, 5)], [0xFFE5_3935, 0xFF18_1818]);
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
}
