use std::{collections::VecDeque, path::Path};

use windows::{Win32::Media::MediaFoundation::IMFSourceReader, core::Result};

use super::{
    nv12::{bgra_from, packed},
    nv12_sizes::shrunk,
    video_file::{
        FIRST_SOUND_STREAM, FIRST_VIDEO_STREAM, MediaFoundation, Picture, SoundTypes, frame_duration, length_of,
        next_sample, seek, sound_in, stored_bytes, stored_width,
    },
};
use crate::domain::{image::Image, montage::Millis};

pub const UNITS_PER_MILLISECOND: i64 = 10_000;

const SHORTLY_AHEAD: i64 = 2_000 * UNITS_PER_MILLISECOND;
const PICTURES_READ_AT_ONCE: i64 = 8;

pub fn first_millisecond_of(at: i64) -> Millis {
    (at + UNITS_PER_MILLISECOND - 1) / UNITS_PER_MILLISECOND
}

struct FilmFrame {
    at: i64,
    ends: i64,
    bytes: Vec<u8>,
}

pub struct Reel {
    reader: IMFSourceReader,
    picture: Picture,
    length: i64,
    frames: VecDeque<FilmFrame>,
    current: usize,
    room: usize,
}

impl Reel {
    pub fn open(foundation: &MediaFoundation, video: &Path) -> Result<Reel> {
        let (reader, picture) = foundation.open_quick_reader(video)?;
        let length = length_of(&reader)?;

        Ok(Reel {
            reader,
            picture,
            length,
            frames: VecDeque::new(),
            current: 0,
            room: 0,
        })
    }

    pub fn remembering(self, room: usize) -> Reel {
        Reel { room, ..self }
    }

    pub fn picture(&self) -> Picture {
        self.picture
    }

    pub fn length(&self) -> i64 {
        self.length
    }

    pub fn count(&self) -> i64 {
        self.length / frame_duration(self.picture.frames_per_second)
    }

    pub fn span(&self) -> Option<(i64, i64)> {
        self.frames.get(self.current).map(|frame| (frame.at, frame.ends))
    }

    pub fn step(&mut self) -> bool {
        if self.current + 1 < self.frames.len() {
            self.current += 1;
            return true;
        }

        self.read_next().is_some()
    }

    pub fn step_back(&mut self) {
        let Some((starts, _)) = self.span() else {
            return;
        };

        if self.current == 0 {
            self.go_to((starts - 1).max(0));
        }

        if self.span().is_some_and(|(reached, _)| reached == starts) {
            self.current = self.current.saturating_sub(1);
        }
    }

    fn read_next(&mut self) -> Option<()> {
        let next = next_sample(&self.reader, FIRST_VIDEO_STREAM).ok()??;
        let usual = frame_duration(self.picture.frames_per_second);
        let duration = [next.duration, usual][usize::from(next.duration <= 0)];
        let mut bytes = self.bytes_to_write_over();
        stored_bytes(&next.sample, &mut bytes).ok()?;
        self.frames.push_back(FilmFrame { at: next.at, ends: next.at + duration, bytes });
        self.current = self.frames.len() - 1;

        Some(())
    }

    fn bytes_to_write_over(&mut self) -> Vec<u8> {
        let taken = self.frames.front().map_or(0, |frame| frame.bytes.len());
        let is_full = (self.frames.len() + 1) * taken > self.room;

        self.frames.pop_front_if(|_| is_full).map(|frame| frame.bytes).unwrap_or_default()
    }

    fn is_shortly_ahead(&self, at: i64) -> bool {
        self.frames.back().is_some_and(|newest| newest.at <= at && at - newest.at < SHORTLY_AHEAD)
    }

    fn has_reached(&self, at: i64) -> bool {
        self.span().is_some_and(|(_, ends)| ends > at)
    }

    fn kept(&self, at: i64) -> Option<usize> {
        self.frames.iter().position(|frame| frame.at <= at && at < frame.ends)
    }

    pub fn is_at_hand(&self, at: i64) -> bool {
        let reach = PICTURES_READ_AT_ONCE * frame_duration(self.picture.frames_per_second);
        let is_next = self.frames.back().is_some_and(|newest| (newest.at..newest.at + reach).contains(&at));

        is_next || self.kept(at).is_some()
    }

    pub fn go_to(&mut self, at: i64) {
        self.go_to_while(at, || true);
    }

    pub fn go_to_while(&mut self, at: i64, mut goes_on: impl FnMut() -> bool) -> bool {
        if let Some(kept) = self.kept(at) {
            self.current = kept;
            return true;
        }

        self.jump_unless_shortly_ahead(at);

        while !self.has_reached(at) && self.step() {
            if !goes_on() {
                return false;
            }
        }

        true
    }

    pub fn go_near(&mut self, at: i64) {
        match self.jump_unless_shortly_ahead(at) {
            true => _ = self.step(),
            false => self.go_to(at),
        }
    }

    fn jump_unless_shortly_ahead(&mut self, at: i64) -> bool {
        let has_jumped = !self.is_shortly_ahead(at) && seek(&self.reader, at).is_ok();

        if has_jumped {
            self.frames.clear();
            self.current = 0;
        }

        has_jumped
    }

    pub fn image(&self) -> Option<(Image, i64)> {
        let frame = self.frames.get(self.current)?;
        let size = self.picture.size;
        let bgra_pixels = bgra_from(&frame.bytes, stored_width(&self.reader).ok()?, size);

        Some((Image { width: size.width, height: size.height, bgra_pixels }, frame.at))
    }

    pub fn shrunk(&self, by: usize) -> Option<(Vec<u8>, i64)> {
        let frame = self.frames.get(self.current)?;
        let small = shrunk(&frame.bytes, stored_width(&self.reader).ok()?, self.picture.size, by)?;

        Some((small, frame.at))
    }

    pub fn packed(&self) -> Option<Vec<u8>> {
        let frame = self.frames.get(self.current)?;

        Some(packed(&frame.bytes, stored_width(&self.reader).ok()?, self.picture.size))
    }
}

pub struct SoundReel {
    reader: IMFSourceReader,
    pub types: SoundTypes,
}

impl SoundReel {
    pub fn open(foundation: &MediaFoundation, video: &Path, bitrate: u32) -> Result<SoundReel> {
        let (reader, types) = foundation.open_sound(video, bitrate)?;

        Ok(SoundReel { reader, types })
    }

    pub fn go_to(&self, at: i64) -> bool {
        seek(&self.reader, at).is_ok()
    }

    pub fn step(&self) -> Option<(Vec<i16>, i64)> {
        let heard = next_sample(&self.reader, FIRST_SOUND_STREAM).ok()??;

        Some((sound_in(&heard.sample).unwrap_or_default(), heard.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::video_file::tests::{
        pixels_of, record_a_white_screen_with_a_tone_after_the_cue, with_media_foundation,
    };

    const ROOM: usize = 64_000_000;
    const ROUNDING: i32 = 1;

    fn recorded(name: &str) -> std::path::PathBuf {
        let video = std::env::temp_dir().join(name);
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));

        std::env::var("VIDEO").map_or(video, Into::into)
    }

    fn farthest(one: &[u32], other: &[u32]) -> i32 {
        let channels = |pixel: u32| [16, 8, 0].map(|shift| (pixel >> shift & 0xFF) as i32);
        let distance = |(one, other): (&u32, &u32)| {
            let pairs = channels(*one).into_iter().zip(channels(*other));

            pairs.map(|(one, other)| (one - other).abs()).max().unwrap()
        };

        one.iter().zip(other).map(distance).max().unwrap()
    }

    #[test]
    #[ignore]
    fn the_quick_reader_gives_the_pictures_windows_gives() {
        let video = recorded("capta-quick-reader.mp4");

        with_media_foundation(|foundation| {
            let mut reel = Reel::open(foundation, &video).unwrap().remembering(ROOM);
            let (slow, picture) = foundation.open_reader(&video).unwrap();
            assert_eq!(picture, reel.picture());

            while let Some(sample) =
                next_sample(&slow, FIRST_VIDEO_STREAM).unwrap().filter(|sample| sample.at < 25_000_000)
            {
                let wanted = pixels_of(&slow, &sample.sample, picture.size).unwrap();
                reel.go_to(sample.at + 1);
                let (image, at) = reel.image().unwrap();

                assert_eq!(at, sample.at);
                assert!(farthest(&image.bgra_pixels, &wanted) <= ROUNDING, "{at}");
            }
        });
    }

    #[test]
    #[ignore]
    fn going_back_to_a_picture_just_read_gives_the_same_one_as_reading_it_again() {
        let video = recorded("capta-going-back.mp4");

        with_media_foundation(|foundation| {
            let mut reel = Reel::open(foundation, &video).unwrap().remembering(ROOM);
            reel.go_to(20_000_000);
            assert!(reel.frames.len() > 1);
            assert!(reel.frames.iter().map(|frame| frame.bytes.len()).sum::<usize>() <= ROOM);

            for tenth in (14..20).rev() {
                let mut fresh = Reel::open(foundation, &video).unwrap();
                reel.go_to(tenth * 1_000_000);
                fresh.go_to(tenth * 1_000_000);

                assert_eq!(reel.span(), fresh.span());
                assert!(reel.image().unwrap().0.bgra_pixels == fresh.image().unwrap().0.bgra_pixels);
                assert_eq!((reel.step(), reel.span()), (fresh.step(), fresh.span()));
            }
        });
    }
}
