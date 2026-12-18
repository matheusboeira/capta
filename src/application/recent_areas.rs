use crate::domain::geometry::Rect;

pub type Recalled = (usize, Rect);

#[derive(Default)]
pub struct RecentAreas {
    areas: Vec<Rect>,
    recalled: Option<Recalled>,
}

impl RecentAreas {
    pub fn keep(&mut self, areas: Vec<Rect>) {
        self.areas = areas;
    }

    pub fn newest(&self, bounds: Rect) -> Option<Recalled> {
        self.first_on_screen(0..self.areas.len(), bounds)
    }

    pub fn older(&self, selection: Option<Rect>, bounds: Rect) -> Option<Recalled> {
        let start = self.position(selection).map_or(0, |position| position + 1);

        self.first_on_screen(start..self.areas.len(), bounds)
    }

    pub fn newer(&self, selection: Option<Rect>, bounds: Rect) -> Option<Recalled> {
        let end = self.position(selection).unwrap_or_default();

        self.first_on_screen((0..end).rev(), bounds)
    }

    pub fn recall(&mut self, recalled: Recalled) {
        self.recalled = Some(recalled);
    }

    pub fn mark(&self, selection: Option<Rect>, area: Rect) -> String {
        let shown = self.position(selection).filter(|_| selection == Some(area));

        shown.map(|position| format!(" · {}/{}", position + 1, self.areas.len())).unwrap_or_default()
    }

    fn position(&self, selection: Option<Rect>) -> Option<usize> {
        let (position, area) = self.recalled?;

        (selection == Some(area)).then_some(position)
    }

    fn first_on_screen(&self, mut positions: impl Iterator<Item = usize>, bounds: Rect) -> Option<Recalled> {
        positions.find_map(|position| {
            let area = self.areas.get(position).and_then(|area| on_screen(*area, bounds));
            area.map(|area| (position, area))
        })
    }
}

pub fn on_screen(area: Rect, bounds: Rect) -> Option<Rect> {
    area.intersection(bounds).filter(|area| !area.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1000, bottom: 800 };
    const FIRST: Rect = Rect { left: 10, top: 10, right: 110, bottom: 60 };
    const GONE: Rect = Rect { left: 2000, top: 10, right: 2100, bottom: 60 };
    const THIRD: Rect = Rect { left: 200, top: 200, right: 300, bottom: 260 };

    #[test]
    fn recalling_walks_the_areas_still_on_screen_and_marks_the_one_shown() {
        let mut recent = RecentAreas::default();
        recent.keep(vec![FIRST, GONE, THIRD]);
        let newest = recent.newest(SCREEN).unwrap();
        recent.recall(newest);
        let older = recent.older(Some(FIRST), SCREEN).unwrap();
        recent.recall(older);

        assert_eq!((newest, older), ((0, FIRST), (2, THIRD)));
        assert_eq!(recent.mark(Some(THIRD), THIRD), " · 3/3");
        assert_eq!(recent.mark(Some(FIRST), FIRST), "");
        assert_eq!(recent.newer(Some(THIRD), SCREEN), Some((0, FIRST)));
        assert_eq!(recent.older(Some(THIRD), SCREEN), None);
    }
}
