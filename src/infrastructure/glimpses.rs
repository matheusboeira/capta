use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{nv12::bgra_from, nv12_sizes::enlarged, video_reel::Reel};
use crate::domain::{geometry::Size, glimpses::GlimpsePlan, image::Image};

#[derive(Clone, Default)]
pub struct Album {
    kept: Arc<Mutex<Kept>>,
}

#[derive(Default)]
struct Kept {
    glimpses: Vec<Glimpse>,
    until: i64,
}

#[derive(Clone)]
struct Glimpse {
    at: i64,
    small: Arc<Vec<u8>>,
    size: Size,
    shrinks_by: usize,
}

pub struct Gathering {
    album: Album,
    plan: GlimpsePlan,
    next: i64,
}

impl Album {
    fn held(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn near(&self, at: i64) -> Option<Image> {
        self.nearest(at).map(|glimpse| glimpse.image())
    }

    fn nearest(&self, at: i64) -> Option<Glimpse> {
        let kept = self.held();
        let after = kept.glimpses.partition_point(|glimpse| glimpse.at <= at);

        kept.glimpses.get(after.saturating_sub(1)).filter(|_| at < kept.until).cloned()
    }

    fn add(&self, glimpse: Option<Glimpse>, until: i64) {
        let mut kept = self.held();
        let last = kept.glimpses.last().map(|last| last.at);
        kept.glimpses.extend(glimpse.filter(|glimpse| last.is_none_or(|last| last < glimpse.at)));
        kept.until = until;
    }
}

impl Glimpse {
    fn image(&self) -> Image {
        let Size { width, height } = self.size;
        let packed = enlarged(&self.small, self.size, self.shrinks_by);

        Image {
            width,
            height,
            bgra_pixels: bgra_from(&packed, width as usize, self.size),
        }
    }
}

impl Gathering {
    pub fn of(reel: &Reel, album: Album) -> Gathering {
        let plan = GlimpsePlan::of(reel.picture().size, reel.count());

        Gathering { album, plan, next: 0 }
    }

    pub fn takes_another(&mut self, reel: &mut Reel) -> bool {
        if self.next == self.plan.count {
            return false;
        }

        reel.go_near(self.plan.place(self.next, reel.length()));
        let shrinks_by = self.plan.shrinks_by;

        let glimpse = reel.shrunk(shrinks_by).map(|(small, at)| Glimpse {
            at,
            small: Arc::new(small),
            size: reel.picture().size,
            shrinks_by,
        });

        self.next += 1;
        self.album.add(glimpse, self.plan.place(self.next, reel.length()));

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { width: 4, height: 4 };

    fn glimpse(at: i64) -> Option<Glimpse> {
        Some(Glimpse { at, small: Arc::new(vec![128; 6]), size: SIZE, shrinks_by: 2 })
    }

    fn found(album: &Album, at: i64) -> Option<i64> {
        album.nearest(at).map(|glimpse| glimpse.at)
    }

    #[test]
    fn the_glimpse_shown_is_the_last_one_before_the_moment_asked() {
        let album = Album::default();
        [(5, 100), (100, 200), (200, 300)].into_iter().for_each(|(at, until)| album.add(glimpse(at), until));

        assert_eq!([0, 5, 99, 100, 299].map(|at| found(&album, at)), [5, 5, 5, 100, 200].map(Some));
        assert_eq!(album.near(150).unwrap().bgra_pixels.len(), 16);
    }

    #[test]
    fn a_part_of_the_video_not_seen_yet_has_no_glimpse() {
        let album = Album::default();
        assert_eq!(found(&album, 0), None);
        album.add(glimpse(0), 100);

        assert_eq!([99, 100].map(|at| found(&album, at)), [Some(0), None]);
    }

    #[test]
    fn the_same_whole_picture_found_twice_is_kept_once_and_a_missing_one_is_skipped() {
        let album = Album::default();
        [glimpse(0), glimpse(0), None, glimpse(30)].into_iter().zip(1..).for_each(|(one, until)| {
            album.add(one, until * 10);
        });

        assert_eq!(album.held().glimpses.len(), 2);
        assert_eq!([25, 35].map(|at| found(&album, at)), [Some(0), Some(30)]);
    }
}
