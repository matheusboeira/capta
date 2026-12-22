pub const SOUND_RATE: u32 = 48_000;
pub const SOUND_CHANNELS: usize = 2;
pub const SOUND_BITRATE: u32 = 128_000;
pub const SMALLER_SOUND_BITRATE: u32 = 96_000;
pub const UNITS_PER_SECOND: u64 = 10_000_000;
pub const SOUNDS: [Sound; 2] = [Sound::Computer, Sound::Microphone];

const PEAK: f32 = 32_768.0;
const LOOSE_FRAMES: u64 = SOUND_RATE as u64 * 30 / 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Computer,
    Microphone,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Heard {
    pub sound: Sound,
    pub at: u64,
    pub samples: Vec<i16>,
}

#[derive(Debug, Default)]
pub struct RollingClock {
    began: Option<u64>,
    pauses: Vec<Pause>,
}

#[derive(Clone, Copy, Debug)]
struct Pause {
    from: u64,
    until: u64,
}

impl RollingClock {
    pub fn begin(&mut self, now: u64) {
        self.began.get_or_insert(now);
    }

    pub fn pause(&mut self, now: u64) {
        self.pauses.push(Pause { from: now, until: u64::MAX });
    }

    pub fn resume(&mut self, now: u64) {
        self.pauses.last_mut().into_iter().for_each(|pause| pause.until = now);
    }

    pub fn frame_at(&self, heard_at: u64) -> Option<u64> {
        let since_the_start = heard_at.checked_sub(self.began?)?;
        let is_paused = self.pauses.iter().any(|pause| (pause.from..pause.until).contains(&heard_at));
        let ended = self.pauses.iter().filter(|pause| pause.until <= heard_at);
        let paused: u64 = ended.map(|pause| pause.until - pause.from).sum();

        (!is_paused).then(|| frames_in(since_the_start.saturating_sub(paused)))
    }
}

#[derive(Debug, Default)]
pub struct Mixer {
    mixed: Vec<i32>,
    taken: u64,
    ends: [u64; SOUNDS.len()],
}

impl Mixer {
    pub fn add(&mut self, heard: &Heard) {
        let end = self.ends[heard.sound as usize];
        let start = [heard.at, end][usize::from(heard.at.abs_diff(end) <= LOOSE_FRAMES)];
        let late = end.max(self.taken).saturating_sub(start);
        let kept = heard.samples.get(late as usize * SOUND_CHANNELS..).unwrap_or_default();

        if kept.is_empty() {
            return;
        }

        let first = (start + late - self.taken) as usize * SOUND_CHANNELS;
        self.mixed.resize(self.mixed.len().max(first + kept.len()), 0);
        self.mixed[first..].iter_mut().zip(kept).for_each(|(mixed, sample)| *mixed += i32::from(*sample));
        self.ends[heard.sound as usize] = start + late + (kept.len() / SOUND_CHANNELS) as u64;
    }

    pub fn taken(&self) -> u64 {
        self.taken
    }

    pub fn take_until(&mut self, end: u64) -> Vec<i16> {
        let frames = end.saturating_sub(self.taken);
        let length = frames as usize * SOUND_CHANNELS;
        self.mixed.resize(self.mixed.len().max(length), 0);
        self.taken += frames;

        self.mixed.drain(..length).map(|sample| sample.clamp(i16::MIN.into(), i16::MAX.into()) as i16).collect()
    }
}

pub fn frames_in(units: u64) -> u64 {
    units * u64::from(SOUND_RATE) / UNITS_PER_SECOND
}

pub fn units_in(frames: u64) -> u64 {
    frames * UNITS_PER_SECOND / u64::from(SOUND_RATE)
}

pub fn part_between(samples: &[i16], at: i64, from: i64, to: i64) -> &[i16] {
    let place = |units: i64| (frames_in((units - at).max(0) as u64) as usize * SOUND_CHANNELS).min(samples.len());
    let (start, end) = (place(from), place(to));

    &samples[start..end.max(start)]
}

pub fn peak_of(samples: &[i16]) -> f32 {
    samples.iter().map(|sample| sample.unsigned_abs()).max().map_or(0.0, |peak| f32::from(peak) / PEAK)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = UNITS_PER_SECOND;

    fn heard(sound: Sound, at: u64, samples: &[i16]) -> Heard {
        Heard { sound, at, samples: samples.to_vec() }
    }

    #[test]
    fn a_piece_of_sound_loses_what_is_outside_the_cut() {
        let second = SECOND as i64;
        let samples: Vec<i16> =
            (0..SOUND_RATE).map(|frame| (frame / 2) as i16).flat_map(|frame| [frame; SOUND_CHANNELS]).collect();
        let part = |from: i64, to: i64| part_between(&samples, second, from, to);

        assert_eq!(part(0, 9 * second).len(), samples.len());
        assert_eq!(part(second * 3 / 2, 9 * second)[0], 12_000);
        assert_eq!(part(0, second * 3 / 2).len(), samples.len() / 2);
        assert!(part(3 * second, 4 * second).is_empty() && part(0, second).is_empty());
        assert_eq!([peak_of(&[0, -32_768]), peak_of(&[])], [1.0, 0.0]);
    }

    #[test]
    fn the_clock_starts_with_the_first_frame_and_leaves_the_pauses_out() {
        let mut clock = RollingClock::default();
        assert_eq!(clock.frame_at(5 * SECOND), None);

        clock.begin(10 * SECOND);
        clock.begin(11 * SECOND);
        clock.pause(12 * SECOND);
        assert_eq!(
            [9, 10, 11, 12, 13].map(|at| clock.frame_at(at * SECOND)),
            [None, Some(0), Some(48_000), None, None]
        );

        clock.resume(15 * SECOND);
        clock.pause(17 * SECOND);
        clock.resume(18 * SECOND);
        assert_eq!(
            [11, 14, 15, 16, 17, 19].map(|at| clock.frame_at(at * SECOND)),
            [Some(48_000), None, Some(96_000), Some(144_000), None, Some(240_000)]
        );
    }

    #[test]
    fn the_two_sounds_add_up_and_never_wrap_around() {
        let mut mixer = Mixer::default();
        mixer.add(&heard(Sound::Computer, 0, &[100, -100, 30_000, -30_000]));
        mixer.add(&heard(Sound::Microphone, 0, &[1, 2, 30_000, -30_000]));

        assert_eq!(mixer.take_until(2), [101, -98, i16::MAX, i16::MIN]);
    }

    #[test]
    fn what_nobody_played_is_silence() {
        let far = LOOSE_FRAMES + 10;
        let mut mixer = Mixer::default();
        mixer.add(&heard(Sound::Computer, far, &[7, 8]));
        let track = mixer.take_until(far + 3);

        assert_eq!(track.len(), (far as usize + 3) * SOUND_CHANNELS);
        assert_eq!(track[far as usize * SOUND_CHANNELS..], [7, 8, 0, 0, 0, 0]);
        assert_eq!(track.iter().filter(|sample| **sample != 0).count(), 2);
    }

    #[test]
    fn a_small_step_in_the_times_leaves_no_gap_and_no_overlap() {
        let mut mixer = Mixer::default();
        mixer.add(&heard(Sound::Computer, 0, &[1, 1, 2, 2]));
        mixer.add(&heard(Sound::Computer, 5, &[3, 3]));
        mixer.add(&heard(Sound::Computer, 1, &[4, 4]));

        assert_eq!(mixer.take_until(4), [1, 1, 2, 2, 3, 3, 4, 4]);
    }

    #[test]
    fn a_sound_that_ran_ahead_or_came_too_late_loses_what_was_already_written() {
        let mut ahead = Mixer::default();
        let long = vec![1; (LOOSE_FRAMES as usize + 100) * SOUND_CHANNELS];
        ahead.add(&heard(Sound::Computer, 0, &long));
        ahead.add(&heard(Sound::Computer, 99, &[9; (LOOSE_FRAMES as usize + 2) * SOUND_CHANNELS]));
        let track = ahead.take_until(LOOSE_FRAMES + 101);

        assert_eq!(track.iter().filter(|sample| **sample == 9).count(), SOUND_CHANNELS);

        let mut late = Mixer::default();
        late.take_until(2 * LOOSE_FRAMES);
        late.add(&heard(Sound::Microphone, 0, &[5, 5]));

        assert_eq!(late.take_until(2 * LOOSE_FRAMES + 1), [0, 0]);
    }
}
