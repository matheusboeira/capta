pub const TRIES: usize = 3;

const LOWEST_QUALITY: u32 = 35;
const QUALITY_BEFORE_THE_SHARE: u32 = 45;
const SHARE_IN_A_STEP: u32 = 10;
const POINTS_FOR_A_STEP_OF_THE_SHARE: u32 = 3;
const POINTS_IN_A_STEP: f64 = 10.0;
const BYTES_KEPT_BY_A_STEP: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmallerCopy {
    pub quality: u32,
    limit: u64,
}

impl SmallerCopy {
    pub fn within(limit: u64, share: u8) -> SmallerCopy {
        let points = u32::from(share) * POINTS_FOR_A_STEP_OF_THE_SHARE / SHARE_IN_A_STEP;

        SmallerCopy { quality: QUALITY_BEFORE_THE_SHARE + points, limit }
    }

    pub fn smaller_than(self, written: u64) -> Option<SmallerCopy> {
        if written <= self.limit || self.quality == LOWEST_QUALITY {
            return None;
        }

        let steps = (self.limit.max(1) as f64 / written as f64).ln() / BYTES_KEPT_BY_A_STEP.ln();
        let points = (steps * POINTS_IN_A_STEP).ceil() as u32;

        Some(SmallerCopy {
            quality: self.quality.saturating_sub(points).max(LOWEST_QUALITY),
            ..self
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_share_starts_from_a_better_picture() {
        let quality = |share| SmallerCopy::within(1_000, share).quality;

        assert_eq!([10, 50, 90].map(quality), [48, 60, 72]);
    }

    #[test]
    fn a_copy_that_passes_its_share_is_tried_again_smaller_and_one_that_fits_is_not() {
        let copy = SmallerCopy::within(1_000, 50);
        let after = |written| copy.smaller_than(written).map(|copy| copy.quality);

        assert_eq!([after(700), after(1_000)], [None, None]);
        assert_eq!([after(1_010), after(1_334), after(2_000)], [Some(59), Some(49), Some(35)]);
    }

    #[test]
    fn the_picture_never_gets_worse_than_the_lowest_quality() {
        let lowest = SmallerCopy::within(1_000, 50).smaller_than(1_000_000).unwrap();

        assert_eq!((lowest.quality, lowest.smaller_than(1_000_000)), (LOWEST_QUALITY, None));
        assert_eq!(SmallerCopy::within(0, 50).smaller_than(10).unwrap().quality, LOWEST_QUALITY);
    }
}
