use super::geometry::Size;

const MOST_GLIMPSES: i64 = 320;
const ROOM: i64 = 64_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlimpsePlan {
    pub count: i64,
    pub shrinks_by: usize,
}

impl GlimpsePlan {
    pub fn of(video: Size, pictures: i64) -> GlimpsePlan {
        let count = pictures.clamp(1, MOST_GLIMPSES);
        let smallest = video.width.max(1);
        let fits = |shrinks_by: &i32| count * bytes_of(video, *shrinks_by) <= ROOM;
        let shrinks_by = (1..smallest).find(fits).unwrap_or(smallest);

        GlimpsePlan { count, shrinks_by: shrinks_by as usize }
    }

    pub fn place(&self, index: i64, length: i64) -> i64 {
        length * index / self.count
    }
}

fn bytes_of(video: Size, shrinks_by: i32) -> i64 {
    let pixels = i64::from(video.width / shrinks_by + 1) * i64::from(video.height / shrinks_by);

    pixels * 3 / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Size = Size { width: 1920, height: 1080 };

    #[test]
    fn a_short_video_keeps_every_picture_and_a_long_one_a_few_hundred() {
        assert_eq!(GlimpsePlan::of(FULL_HD, 90).count, 90);
        assert_eq!(GlimpsePlan::of(FULL_HD, 600).count, 320);
        assert_eq!(GlimpsePlan::of(FULL_HD, 0).count, 1);
    }

    #[test]
    fn the_pictures_shrink_until_all_of_them_fit_in_the_room() {
        let shrinks_by = |width, height| GlimpsePlan::of(Size { width, height }, 100_000).shrinks_by;

        assert_eq!([shrinks_by(1920, 1080), shrinks_by(3840, 2160), shrinks_by(400, 300)], [4, 8, 1]);
        assert!(GlimpsePlan::of(FULL_HD, 30).shrinks_by < 4);
    }

    #[test]
    fn the_glimpses_are_spread_evenly_from_the_start() {
        let plan = GlimpsePlan::of(FULL_HD, 1_000);

        assert_eq!([0, 1, 160, 319].map(|index| plan.place(index, 32_000)), [0, 100, 16_000, 31_900]);
    }
}
