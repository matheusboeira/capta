use crate::{area::Area, ink::Ink, picture::Picture};

const LONGEST: f32 = 40.0;
const NARROWEST_SPACE: f32 = 0.18;
const EDGE: f32 = 0.25;

pub fn parts_of(picture: &Picture, line: Area) -> Vec<Area> {
    if is_short(line) { vec![line] } else { parted(&Ink::of(picture, line), line) }
}

fn is_short(line: Area) -> bool {
    line.width() <= LONGEST * line.height()
}

fn parted(ink: &Ink, line: Area) -> Vec<Area> {
    let edge = EDGE * line.width();
    let gap = ink.widest_gap(line.left + edge..line.right - edge);

    let Some(space) = gap.filter(|gap| !is_short(line) && gap.end - gap.start >= NARROWEST_SPACE * line.height())
    else {
        return vec![line];
    };

    let middle = (space.start + space.end) / 2.0;
    let halves = [Area { right: middle, ..line }, Area { left: middle, ..line }];

    halves.into_iter().flat_map(|half| parted(ink, half)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::tests::painted;

    const LETTER: usize = 6;

    fn written(width: usize, is_space: impl Fn(usize) -> bool) -> Picture {
        let is_ink =
            move |x: usize, y: usize| (3..8).contains(&y) && !x.is_multiple_of(LETTER) && !is_space(x / LETTER);

        painted(width, 10, move |x, y| u8::from(is_ink(x, y)) * 200)
    }

    fn whole(picture: &Picture) -> Area {
        Area {
            left: 0.0,
            top: 0.0,
            right: picture.width as f32,
            bottom: picture.height as f32,
        }
    }

    #[test]
    fn a_very_long_line_is_parted_at_its_spaces_and_nothing_is_lost() {
        let picture = written(1_200, |letter| letter % 7 == 6);
        let parts = parts_of(&picture, whole(&picture));
        let cuts: Vec<usize> = parts[1..].iter().map(|part| part.left as usize / LETTER % 7).collect();

        assert!(parts.len() >= 4 && parts.iter().all(|part| is_short(*part)));
        assert!(cuts.iter().all(|letter| *letter == 6), "{cuts:?}");
        assert!(parts.windows(2).all(|pair| pair[0].right == pair[1].left));
        assert_eq!((parts[0].left, parts[parts.len() - 1].right), (0.0, 1_200.0));
    }

    #[test]
    fn a_short_line_and_a_long_one_with_no_spaces_stay_whole() {
        let short = written(300, |letter| letter % 7 == 6);
        let unbroken = written(1_200, |_| false);

        assert_eq!(parts_of(&short, whole(&short)).len(), 1);
        assert_eq!(parts_of(&unbroken, whole(&unbroken)).len(), 1);
    }
}
