use std::iter;

use super::geometry::Rect;

pub const KEPT_AREAS: usize = 10;

pub fn with_newest(areas: &[Rect], newest: Rect) -> Vec<Rect> {
    let older = areas.iter().copied().filter(|area| *area != newest);

    iter::once(newest).chain(older).take(KEPT_AREAS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32) -> Rect {
        Rect { left, top: 0, right: left + 10, bottom: 10 }
    }

    #[test]
    fn the_newest_area_comes_first_and_its_older_copy_leaves() {
        let areas = [area(1), area(2), area(3)];

        assert_eq!(with_newest(&areas, area(4)), [area(4), area(1), area(2), area(3)]);
        assert_eq!(with_newest(&areas, area(2)), [area(2), area(1), area(3)]);
    }

    #[test]
    fn only_the_ten_newest_areas_are_kept() {
        let areas: Vec<Rect> = (1..=KEPT_AREAS as i32).map(area).collect();
        let kept = with_newest(&areas, area(0));

        assert_eq!(kept.len(), KEPT_AREAS);
        assert_eq!(kept.first(), Some(&area(0)));
        assert_eq!(kept.last(), Some(&area(KEPT_AREAS as i32 - 1)));
    }
}
