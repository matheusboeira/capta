use std::time::Duration;

pub const VOICE_BARS: usize = 4;
pub const LOUDEST_STEP: u8 = 10;

const HISS_OF_A_MUTE_MICROPHONE: u16 = 4;
const MUTE_AFTER: Duration = Duration::from_secs(5);
const HEARD_EVERY: Duration = Duration::from_millis(100);
const SOFTEST_SHOWN: f32 = -45.0;
const LOUDEST_SHOWN: f32 = -12.0;
const DECIBELS: f32 = 20.0;
const FULL_SCALE: f32 = 32_768.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    pub steps: [u8; VOICE_BARS],
    pub is_mute: bool,
}

#[derive(Debug, Default)]
pub struct VoiceMeter {
    voice: Voice,
    last_sound: Duration,
    next: Duration,
}

impl VoiceMeter {
    pub fn voice(&self) -> Voice {
        self.voice
    }

    pub fn is_due(&self, at: Duration) -> bool {
        at >= self.next
    }

    pub fn hear(&mut self, loudest: u16, at: Duration) {
        if loudest > HISS_OF_A_MUTE_MICROPHONE {
            self.last_sound = at;
        }

        self.next = at + HEARD_EVERY;
        self.voice.is_mute = at.saturating_sub(self.last_sound) >= MUTE_AFTER;
        self.voice.steps.rotate_right(1);
        self.voice.steps[0] = step_of(loudest);
    }
}

pub fn loudest_in(samples: &[i16]) -> u16 {
    samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap_or_default()
}

fn step_of(loudest: u16) -> u8 {
    let decibels = DECIBELS * (f32::from(loudest) / FULL_SCALE).log10();
    let share = (decibels - SOFTEST_SHOWN) / (LOUDEST_SHOWN - SOFTEST_SHOWN);

    (share.clamp(0.0, 1.0) * f32::from(LOUDEST_STEP)).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const MUTE: u16 = 2;
    const QUIET_ROOM: u16 = 140;
    const TALKING: u16 = 6_000;

    fn heard(loudest: &[(u16, u64)]) -> VoiceMeter {
        let mut meter = VoiceMeter::default();
        loudest.iter().for_each(|(loudest, seconds)| meter.hear(*loudest, Duration::from_secs(*seconds)));

        meter
    }

    #[test]
    fn only_five_seconds_with_no_sound_at_all_are_a_mute_microphone() {
        assert!(!heard(&[(MUTE, 0), (MUTE, 4)]).voice().is_mute);
        assert!(heard(&[(MUTE, 0), (MUTE, 5)]).voice().is_mute);
        assert!(heard(&[(TALKING, 3), (0, 8)]).voice().is_mute);
        assert!(!heard(&[(MUTE, 0), (QUIET_ROOM, 4), (MUTE, 8)]).voice().is_mute);
    }

    #[test]
    fn a_sound_after_the_silence_ends_it_at_once() {
        assert!(!heard(&[(MUTE, 0), (MUTE, 9), (QUIET_ROOM, 10)]).voice().is_mute);
    }

    #[test]
    fn the_bars_follow_the_voice_one_after_the_other_and_lie_flat_in_a_quiet_room() {
        assert_eq!(heard(&[(0, 0), (MUTE, 1), (QUIET_ROOM, 2), (QUIET_ROOM, 3)]).voice().steps, [0; VOICE_BARS]);

        let [now, before, ..] = heard(&[(QUIET_ROOM, 0), (TALKING, 1), (u16::MAX, 2)]).voice().steps;

        assert_eq!((now, before), (LOUDEST_STEP, 9));
    }

    #[test]
    fn the_microphone_is_asked_ten_times_a_second() {
        let meter = heard(&[(TALKING, 1)]);

        assert!(!meter.is_due(Duration::from_millis(1_099)));
        assert!(meter.is_due(Duration::from_millis(1_100)));
    }

    #[test]
    fn the_loudest_sample_counts_whatever_its_side() {
        assert_eq!(loudest_in(&[3, -40, 12]), 40);
        assert_eq!(loudest_in(&[i16::MIN]), 32_768);
        assert_eq!(loudest_in(&[]), 0);
    }
}
