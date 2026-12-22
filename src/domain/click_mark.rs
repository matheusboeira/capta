use std::time::Duration;

use super::geometry::Point;

const FADE: Duration = Duration::from_millis(300);
const LONGEST_GAP: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, Default)]
pub struct MouseButtons {
    pub are_down: bool,
    pub were_pressed: bool,
}

#[derive(Debug, Default)]
pub struct ClickMark {
    looked_at: Option<Duration>,
    held: Option<(Point, Duration)>,
}

impl ClickMark {
    pub fn follow(&mut self, buttons: MouseButtons, pointer: Point, now: Duration) -> Option<(Point, f32)> {
        let last_look = self.looked_at.replace(now);
        let is_watching = last_look.is_some_and(|looked_at| now.saturating_sub(looked_at) <= LONGEST_GAP);

        if buttons.are_down || (buttons.were_pressed && is_watching) {
            self.held = Some((pointer, now));
        }

        let (at, held_at) = self.held?;
        let strength = 1.0 - now.saturating_sub(held_at).div_duration_f32(FADE);

        (strength > 0.0).then_some((at, strength))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Point = Point { x: 10, y: 20 };
    const THERE: Point = Point { x: 90, y: 20 };
    const RELEASED: MouseButtons = MouseButtons { are_down: false, were_pressed: false };
    const HELD: MouseButtons = MouseButtons { are_down: true, were_pressed: false };
    const TAPPED: MouseButtons = MouseButtons { are_down: false, were_pressed: true };

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_held_button_is_marked_where_the_pointer_goes_and_fades_where_it_was_let_go() {
        let mut mark = ClickMark::default();

        assert_eq!(mark.follow(RELEASED, HERE, ms(0)), None);
        assert_eq!(mark.follow(HELD, HERE, ms(33)), Some((HERE, 1.0)));
        assert_eq!(mark.follow(HELD, THERE, ms(66)), Some((THERE, 1.0)));

        let (at, strength) = mark.follow(RELEASED, HERE, ms(216)).unwrap();
        assert_eq!(at, THERE);
        assert!((strength - 0.5).abs() < 0.01, "{strength}");
        assert_eq!(mark.follow(RELEASED, HERE, ms(366)), None);
    }

    #[test]
    fn a_tap_between_two_frames_is_marked_too() {
        let mut mark = ClickMark::default();
        mark.follow(RELEASED, HERE, ms(0));

        assert_eq!(mark.follow(TAPPED, HERE, ms(33)), Some((HERE, 1.0)));
    }

    #[test]
    fn a_tap_from_before_the_recording_or_during_a_pause_is_not_marked() {
        let mut mark = ClickMark::default();

        assert_eq!(mark.follow(TAPPED, HERE, ms(0)), None);
        assert_eq!(mark.follow(TAPPED, HERE, ms(5_000)), None);
    }
}
