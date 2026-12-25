use super::ports::Lines;
use crate::domain::{
    geometry::{Point, Rect},
    layers::Layer,
    private_data::private_data,
    shapes::{Stroke, Tool},
    toolbar::Button,
};

pub const HIDING: Tool = Tool::Stroke(Stroke::Pixelate);
pub const LARGEST_READ: i64 = 16_000_000;

const MARGIN: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSearch {
    Ready,
    Reading,
    Found(usize),
}

#[derive(Default)]
enum Step {
    #[default]
    Unasked,
    Asked(Rect),
    Reading(Rect),
    Read(Rect, Vec<Rect>),
}

#[derive(Default)]
pub struct PrivateSpots(Step);

impl DataSearch {
    pub fn button(self) -> Button {
        match self {
            DataSearch::Ready | DataSearch::Reading => Button::FindData,
            DataSearch::Found(_) => Button::HideData,
        }
    }
}

impl Step {
    fn area(&self) -> Option<Rect> {
        match self {
            Step::Unasked => None,
            Step::Asked(area) | Step::Reading(area) | Step::Read(area, _) => Some(*area),
        }
    }
}

impl PrivateSpots {
    pub fn ask_about(&mut self, area: Rect) {
        self.0 = Step::Asked(area);
    }

    pub fn area_to_read(&mut self) -> Option<Rect> {
        let Step::Asked(area) = self.0 else {
            return None;
        };

        self.0 = Step::Reading(area);

        Some(area)
    }

    pub fn receive(&mut self, readings: &[Lines]) {
        let Step::Reading(area) = self.0 else {
            return;
        };

        let found = private_data(readings).into_iter().map(|spot| spot.inflated(MARGIN).translated(area.origin()));
        let spots = found.filter_map(|spot| spot.intersection(area)).collect();
        self.0 = if readings.is_empty() { Step::Unasked } else { Step::Read(area, spots) };
    }

    pub fn is_about(&self, area: Rect) -> bool {
        self.0.area() == Some(area)
    }

    pub fn found_in(&self, area: Rect) -> Option<usize> {
        match &self.0 {
            Step::Read(read, spots) if *read == area => Some(spots.len()),
            _ => None,
        }
    }

    pub fn search_in(&self, area: Rect, drawings: &[Layer]) -> DataSearch {
        if matches!(self.0, Step::Asked(_) | Step::Reading(_)) && self.is_about(area) {
            return DataSearch::Reading;
        }

        match self.still_shown(area, drawings).len() {
            0 => DataSearch::Ready,
            data => DataSearch::Found(data),
        }
    }

    fn inside(&self, area: Rect) -> impl Iterator<Item = Rect> {
        let spots = match &self.0 {
            Step::Read(read, spots) if read.union(area) == *read => &spots[..],
            _ => &[],
        };

        spots.iter().copied().filter(move |spot| spot.union(area) == area)
    }

    pub fn still_shown(&self, area: Rect, drawings: &[Layer]) -> Vec<Rect> {
        let is_hidden = |spot: Rect| {
            let words = spot.deflated(MARGIN);
            let covers =
                |drawing: &Layer| drawing.tool() == HIDING && drawing.bounds().union(words) == drawing.bounds();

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
    use crate::domain::{
        private_data::Word,
        shapes::{FULL_OPACITY, Ink, PALETTE},
    };

    const AREA: Rect = Rect { left: 100, top: 200, right: 700, bottom: 500 };
    const ADDRESS: Rect = Rect { left: 10, top: 20, right: 110, bottom: 36 };
    const SPOT: Rect = Rect { left: 108, top: 218, right: 212, bottom: 238 };

    fn read() -> PrivateSpots {
        let mut spots = PrivateSpots::default();
        spots.ask_about(AREA);
        spots.area_to_read();
        spots.receive(&[vec![vec![Word { text: "ana@exemplo.com".into(), area: ADDRESS }]]]);

        spots
    }

    fn pixelated(area: Rect) -> Layer {
        let ink = Ink { color: PALETTE[0], width: 4, opacity: FULL_OPACITY };
        let mut shape = Stroke::Pixelate.start(area.origin(), ink);
        shape.extend(area.corners()[2]);

        Rc::from(shape)
    }

    #[test]
    fn an_area_is_read_once_and_only_after_it_was_asked_about() {
        let mut spots = PrivateSpots::default();
        let unasked = (spots.area_to_read(), spots.search_in(AREA, &[]));
        spots.ask_about(AREA);
        let asked = spots.search_in(AREA, &[]);
        let to_read = [spots.area_to_read(), spots.area_to_read()];

        assert_eq!(unasked, (None, DataSearch::Ready));
        assert_eq!((asked, to_read), (DataSearch::Reading, [Some(AREA), None]));
        assert_eq!(spots.search_in(AREA, &[]), DataSearch::Reading);

        spots.receive(&[Vec::new()]);

        assert_eq!((spots.found_in(AREA), spots.search_in(AREA, &[])), (Some(0), DataSearch::Ready));
    }

    #[test]
    fn an_area_no_reader_could_read_is_not_taken_for_one_with_nothing_in_it() {
        let mut spots = PrivateSpots::default();
        spots.ask_about(AREA);
        spots.area_to_read();
        spots.receive(&[]);

        assert_eq!((spots.found_in(AREA), spots.is_about(AREA)), (None, false));
    }

    #[test]
    fn what_was_found_says_nothing_about_an_area_that_was_not_all_read() {
        let spots = read();
        let wider = Rect { right: 900, ..AREA };
        let narrower = Rect { right: 600, ..AREA };

        assert_eq!(spots.search_in(AREA, &[]), DataSearch::Found(1));
        assert_eq!(spots.search_in(wider, &[]), DataSearch::Ready);
        assert_eq!((spots.search_in(narrower, &[]), spots.found_in(narrower)), (DataSearch::Found(1), None));
    }

    #[test]
    fn data_hidden_before_stays_hidden_when_a_new_reading_places_it_a_little_off() {
        let hidden = SPOT.translated(Point { x: 1, y: -1 });

        assert_eq!(read().search_in(AREA, &[pixelated(hidden)]), DataSearch::Ready);
    }

    #[test]
    fn the_data_found_is_placed_on_the_picture_with_a_little_room_around() {
        let spots = read();

        assert_eq!(spots.still_shown(AREA, &[]), [SPOT]);
        assert_eq!(spots.still_shown(Rect { left: 150, ..AREA }, &[]), []);
    }

    #[test]
    fn data_under_a_pixelated_area_is_no_longer_shown() {
        let spots = read();

        assert_eq!(spots.still_shown(AREA, &[pixelated(SPOT)]), []);
        assert_eq!(spots.still_shown(AREA, &[pixelated(Rect { right: 150, ..SPOT })]), [SPOT]);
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
