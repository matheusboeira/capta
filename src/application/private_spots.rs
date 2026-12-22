use crate::domain::{
    geometry::{Point, Rect},
    layers::Layer,
    private_data::{Word, private_data},
    shapes::{Stroke, Tool},
};

pub const HIDING: Tool = Tool::Stroke(Stroke::Pixelate);
pub const LARGEST_READ: i64 = 16_000_000;

const MARGIN: i32 = 2;

#[derive(Default)]
pub struct PrivateSpots {
    asked: Option<Rect>,
    is_reading: bool,
    spots: Vec<Rect>,
}

impl PrivateSpots {
    pub fn ask_about(&mut self, area: Rect) -> Option<Rect> {
        if self.is_reading || self.asked == Some(area) || area.pixel_count() > LARGEST_READ {
            return None;
        }

        self.asked = Some(area);
        self.is_reading = true;
        self.spots.clear();

        Some(area)
    }

    pub fn receive(&mut self, lines: &[Vec<Word>]) {
        let Some(area) = self.asked.filter(|_| self.is_reading) else {
            return;
        };

        let found = private_data(lines).into_iter().map(|spot| spot.inflated(MARGIN).translated(area.origin()));
        self.spots = found.filter_map(|spot| spot.intersection(area)).collect();
        self.is_reading = false;
    }

    pub fn inside(&self, area: Rect) -> impl Iterator<Item = Rect> {
        self.spots.iter().copied().filter(move |spot| spot.union(area) == area)
    }

    pub fn still_shown(&self, area: Rect, drawings: &[Layer]) -> Vec<Rect> {
        let is_hidden = |spot: Rect| {
            let covers = |drawing: &Layer| drawing.tool() == HIDING && drawing.bounds().union(spot) == drawing.bounds();

            drawings.iter().any(covers)
        };

        self.inside(area).filter(|spot| !is_hidden(*spot)).collect()
    }
}

pub fn spot_clicked(spots: &[Rect], press: Rect, slop: i32) -> Option<Rect> {
    let is_a_click = press.width() <= slop && press.height() <= slop;
    let at: Point = press.center();

    spots.iter().copied().find(|spot| is_a_click && spot.inflated(slop).contains(at))
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::domain::shapes::{FULL_OPACITY, Ink, PALETTE};

    const AREA: Rect = Rect { left: 100, top: 200, right: 700, bottom: 500 };
    const ADDRESS: Rect = Rect { left: 10, top: 20, right: 110, bottom: 36 };
    const SPOT: Rect = Rect { left: 108, top: 218, right: 212, bottom: 238 };

    fn read() -> PrivateSpots {
        let mut spots = PrivateSpots::default();
        spots.ask_about(AREA);
        spots.receive(&[vec![Word { text: "ana@exemplo.com".into(), area: ADDRESS }]]);

        spots
    }

    fn pixelated(area: Rect) -> Layer {
        let ink = Ink { color: PALETTE[0], width: 4, opacity: FULL_OPACITY };
        let mut shape = Stroke::Pixelate.start(area.origin(), ink);
        shape.extend(area.corners()[2]);

        Rc::from(shape)
    }

    #[test]
    fn an_area_is_asked_about_once_and_again_only_when_it_changes() {
        let mut spots = PrivateSpots::default();
        let wider = Rect { right: 900, ..AREA };

        assert_eq!(spots.ask_about(AREA), Some(AREA));
        spots.receive(&[]);

        assert_eq!(spots.ask_about(AREA), None);
        assert_eq!(spots.ask_about(wider), Some(wider));
        assert!(spots.is_reading);
    }

    #[test]
    fn an_area_that_keeps_changing_waits_for_the_reading_under_way() {
        let moved = |by: i32| AREA.translated(Point { x: by, y: 0 });
        let mut spots = PrivateSpots::default();
        spots.ask_about(AREA);

        assert_eq!([1, 2, 3].map(|by| spots.ask_about(moved(by))), [None; 3]);

        spots.receive(&[]);

        assert_eq!(spots.ask_about(moved(3)), Some(moved(3)));
    }

    #[test]
    fn an_area_too_large_to_read_is_not_asked_about() {
        let page = Rect { left: 0, top: 0, right: 1920, bottom: 20_000 };
        let mut spots = PrivateSpots::default();

        assert_eq!(spots.ask_about(page), None);
        assert!(!spots.is_reading);
    }

    #[test]
    fn the_data_found_is_placed_on_the_picture_with_a_little_room_around() {
        let spots = read();

        assert_eq!(spots.still_shown(AREA, &[]), [SPOT]);
        assert_eq!(spots.still_shown(Rect { left: 150, ..AREA }, &[]), []);
        assert!(!spots.is_reading);
    }

    #[test]
    fn data_under_a_pixelated_area_is_no_longer_shown_but_keeps_its_place() {
        let spots = read();

        assert_eq!(spots.still_shown(AREA, &[pixelated(SPOT)]), []);
        assert_eq!(spots.still_shown(AREA, &[pixelated(Rect { right: 150, ..SPOT })]), [SPOT]);
        assert_eq!(spots.inside(AREA).collect::<Vec<_>>(), [SPOT]);
    }

    #[test]
    fn only_a_press_that_did_not_drag_is_a_click_on_a_spot() {
        let at = |point: Point| Rect::spanning(point, point);
        let dragged = Rect { left: 120, top: 220, right: 190, bottom: 235 };

        assert_eq!(spot_clicked(&[SPOT], at(SPOT.center()), 4), Some(SPOT));
        assert_eq!(spot_clicked(&[SPOT], dragged, 4), None);
        assert_eq!(spot_clicked(&[SPOT], at(AREA.center()), 4), None);
    }
}
