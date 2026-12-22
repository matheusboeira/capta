use std::path::Path;

use windows::{Win32::Media::MediaFoundation::IMFSourceReader, core::Result};

use super::video_file::{
    FIRST_SOUND_STREAM, FIRST_VIDEO_STREAM, MediaFoundation, Picture, SoundTypes, TimedSample, frame_duration,
    length_of, next_sample, pixels_of, seek, sound_in,
};
use crate::domain::image::Image;

pub const UNITS_PER_MILLISECOND: i64 = 10_000;

const SHORTLY_AHEAD: i64 = 2_000 * UNITS_PER_MILLISECOND;

pub struct Reel {
    reader: IMFSourceReader,
    picture: Picture,
    length: i64,
    current: Option<TimedSample>,
}

impl Reel {
    pub fn open(foundation: &MediaFoundation, video: &Path) -> Result<Reel> {
        let (reader, picture) = foundation.open_reader(video)?;

        let length = length_of(&reader)?;

        Ok(Reel { reader, picture, length, current: None })
    }

    pub fn picture(&self) -> Picture {
        self.picture
    }

    pub fn length(&self) -> i64 {
        self.length
    }

    pub fn span(&self) -> Option<(i64, i64)> {
        self.current.as_ref().map(|current| (current.at, current.at + current.duration))
    }

    pub fn step(&mut self) -> bool {
        let Ok(Some(next)) = next_sample(&self.reader, FIRST_VIDEO_STREAM) else {
            return false;
        };

        let usual = frame_duration(self.picture.frames_per_second);
        let duration = [next.duration, usual][usize::from(next.duration <= 0)];
        self.current = Some(TimedSample { duration, ..next });

        true
    }

    fn is_ahead_of(&self, at: i64) -> bool {
        self.current.as_ref().is_some_and(|current| current.at <= at && at - current.at < SHORTLY_AHEAD)
    }

    fn has_reached(&self, at: i64) -> bool {
        self.current.as_ref().is_some_and(|current| current.at + current.duration > at)
    }

    pub fn go_to(&mut self, at: i64) {
        if !self.is_ahead_of(at) && seek(&self.reader, at).is_ok() {
            self.current = None;
        }

        while !self.has_reached(at) && self.step() {}
    }

    pub fn image(&self) -> Option<(Image, i64)> {
        let current = self.current.as_ref()?;
        let size = self.picture.size;
        let bgra_pixels = pixels_of(&self.reader, &current.sample, size).ok()?;

        Some((Image { width: size.width, height: size.height, bgra_pixels }, current.at))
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
