use super::viewport::{Viewport, share};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const WIDTHS: [i32; 2] = [5, 9];
const REACH: i32 = 16;
const INSET: i32 = 5;
const SMALLEST: i32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Down,
    Across,
}

pub const BOTH_AXES: &[Axis] = &[Axis::Down, Axis::Across];
pub const ONLY_ACROSS: &[Axis] = &[Axis::Across];

impl Axis {
    fn stood_up(self, area: Rect) -> Rect {
        match self {
            Axis::Down => area,
            Axis::Across => Rect {
                left: area.top,
                top: area.left,
                right: area.bottom,
                bottom: area.right,
            },
        }
    }

    fn along(self, at: Point) -> i32 {
        match self {
            Axis::Down => at.y,
            Axis::Across => at.x,
        }
    }

    fn scrolled_to(self, viewport: Viewport, along: i32) -> Viewport {
        let scroll = viewport.scroll();

        viewport.scrolled_to(match self {
            Axis::Down => Point { y: along, ..scroll },
            Axis::Across => Point { x: along, ..scroll },
        })
    }
}

#[derive(Clone, Copy)]
struct Held {
    axis: Axis,
    grab: i32,
}

#[derive(Clone, Copy)]
struct Bar {
    track: Rect,
    thumb: Rect,
    scroll: i32,
    farthest: i32,
    page: i32,
}

pub struct ScrollBars {
    axes: &'static [Axis],
    scale: Scale,
    hovered: Option<Axis>,
    held: Option<Held>,
}

impl ScrollBars {
    pub fn new(axes: &'static [Axis], scale: Scale) -> ScrollBars {
        ScrollBars { axes, scale, hovered: None, held: None }
    }

    pub fn thumbs(&self, viewport: Viewport) -> Vec<Rect> {
        self.shown(viewport).map(|axis| axis.stood_up(self.bar(axis, viewport).thumb)).collect()
    }

    pub fn tracks(&self, viewport: Viewport) -> Vec<Rect> {
        self.axes.iter().map(|axis| axis.stood_up(self.track(*axis, viewport))).collect()
    }

    pub fn contains(&self, viewport: Viewport, at: Point) -> bool {
        self.axis_at(viewport, at).is_some()
    }

    pub fn press(&mut self, viewport: Viewport, at: Point) -> Option<Viewport> {
        let axis = self.axis_at(viewport, at)?;
        let (bar, along) = (self.bar(axis, viewport), axis.along(at));

        if (bar.thumb.top..bar.thumb.bottom).contains(&along) {
            self.held = Some(Held { axis, grab: along - bar.thumb.top });
            return Some(viewport);
        }

        let direction = [1, -1][usize::from(along < bar.thumb.top)];

        Some(axis.scrolled_to(viewport, bar.scroll + direction * bar.page))
    }

    pub fn drag(&self, viewport: Viewport, at: Point) -> Option<Viewport> {
        let Held { axis, grab } = self.held?;
        let bar = self.bar(axis, viewport);
        let offset = axis.along(at) - grab - bar.track.top;

        Some(axis.scrolled_to(viewport, share(bar.farthest, offset, bar.track.height() - bar.thumb.height())))
    }

    pub fn let_go(&mut self) {
        self.held = None;
    }

    pub fn hover(&mut self, viewport: Viewport, pointer: Option<Point>) -> bool {
        let hovered = pointer.and_then(|at| self.axis_at(viewport, at));

        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    fn axis_at(&self, viewport: Viewport, at: Point) -> Option<Axis> {
        self.shown(viewport).find(|axis| axis.stood_up(self.track(*axis, viewport)).contains(at))
    }

    fn shown(&self, viewport: Viewport) -> impl Iterator<Item = Axis> {
        self.axes.iter().copied().filter(move |axis| axis.along(viewport.farthest()) > 0)
    }

    fn track(&self, axis: Axis, viewport: Viewport) -> Rect {
        let stage = axis.stood_up(viewport.stage());
        let (inset, reach) = (self.scale.px(INSET), self.scale.px(REACH));
        let corner = [inset, reach][usize::from(self.shown(viewport).count() > 1)];

        Rect {
            left: stage.right - reach,
            top: stage.top + inset,
            right: stage.right,
            bottom: stage.bottom - corner,
        }
    }

    fn bar(&self, axis: Axis, viewport: Viewport) -> Bar {
        let (track, page) = (self.track(axis, viewport), axis.stood_up(viewport.stage()).height());
        let (scroll, farthest) = (axis.along(viewport.scroll()), axis.along(viewport.farthest()));
        let length = share(track.height(), page, farthest + page).max(self.scale.px(SMALLEST)).min(track.height());
        let width = self.scale.px(WIDTHS[usize::from(self.hovered == Some(axis))]);

        let corner = Point {
            x: track.right - self.scale.px(INSET) - width,
            y: track.top + share(track.height() - length, scroll, farthest),
        };

        Bar {
            track,
            thumb: Rect::sized(corner, Size { width, height: length }),
            scroll,
            farthest,
            page,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGE: Rect = Rect { left: 0, top: 32, right: 800, bottom: 632 };
    const LARGE: Size = Size { width: 1600, height: 2400 };

    fn point(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    fn shown(picture: Size) -> Viewport {
        Viewport::of_a_pin(picture, STAGE, Scale::from_dpi(96))
    }

    fn bars(axes: &'static [Axis]) -> ScrollBars {
        ScrollBars::new(axes, Scale::from_dpi(96))
    }

    #[test]
    fn the_bars_show_how_much_of_the_picture_is_on_screen_and_do_not_meet_at_the_corner() {
        let thumbs = bars(BOTH_AXES).thumbs(shown(LARGE));

        assert_eq!(thumbs[0], Rect { left: 790, top: 37, right: 795, bottom: 181 });
        assert_eq!(thumbs[1], Rect { left: 5, top: 622, right: 394, bottom: 627 });
        assert!(bars(BOTH_AXES).thumbs(shown(STAGE.size())).is_empty());
        assert_eq!(bars(ONLY_ACROSS).thumbs(shown(LARGE)).len(), 1);
    }

    #[test]
    fn each_bar_scrolls_its_own_way_when_its_thumb_is_dragged() {
        let (mut bars, viewport) = (bars(BOTH_AXES), shown(LARGE));

        assert_eq!(bars.press(viewport, point(100, 625)), Some(viewport));

        let right = bars.drag(viewport, point(10_000, 0)).unwrap();
        bars.let_go();

        assert_eq!(right.scroll(), point(800, 0));
        assert_eq!(bars.drag(right, point(0, 0)), None);
        assert_eq!(bars.press(right, point(792, 60)), Some(right));
        assert_eq!(bars.drag(right, point(0, 10_000)).unwrap().scroll(), point(800, 1800));
        assert_eq!(bars.drag(right, point(0, 60)), Some(right));
    }

    #[test]
    fn a_press_on_the_track_turns_a_page_towards_it_and_holds_nothing() {
        let (mut bars, viewport) = (bars(BOTH_AXES), shown(LARGE));
        let paged = bars.press(viewport, point(792, 500)).unwrap();

        assert_eq!(paged.scroll(), point(0, 600));
        assert_eq!(bars.drag(paged, point(792, 60)), None);
        assert_eq!(bars.press(paged, point(792, 40)), Some(viewport));
    }

    #[test]
    fn only_a_bar_that_is_shown_answers_and_the_one_under_the_pointer_gets_wider() {
        let mut both = bars(BOTH_AXES);

        assert_eq!(bars(ONLY_ACROSS).press(shown(LARGE), point(792, 60)), None);
        assert_eq!(both.press(shown(STAGE.size()), point(792, 60)), None);
        assert!(!both.contains(shown(LARGE), point(400, 300)));
        assert!(both.hover(shown(LARGE), Some(point(100, 625))));
        assert_eq!(both.thumbs(shown(LARGE))[1].height(), 9);
        assert!(both.hover(shown(LARGE), None));
    }
}
