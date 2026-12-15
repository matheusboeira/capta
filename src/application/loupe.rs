use super::{chrome::Loupe, ports::TextMeasure};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const SPAN: i32 = 15;
const ZOOM: i32 = 8;
const GAP: i32 = 20;
const PADDING: i32 = 4;
const TEXT_HEIGHT: i32 = 12;
const LINES: i32 = 2;

pub fn loupe_at(at: Point, scale: Scale, bounds: Rect, measure: &dyn TextMeasure) -> Loupe {
    let position = position_of(at);
    let text_height = scale.px(TEXT_HEIGHT);
    let line_height = measure.measure(&position, text_height).height;
    let (zoom, padding) = (scale.px(ZOOM), scale.px(PADDING));
    let side = SPAN * zoom;
    let height = side + 3 * padding + LINES * line_height;
    let size = Size { width: side + 2 * padding, height };
    let panel = Rect::sized(beside(at, size, scale.px(GAP), bounds), size);
    let view = Rect::sized(panel.origin(), square(side)).translated(diagonal(padding));
    let reach = SPAN / 2;

    Loupe {
        panel,
        view,
        source: source_around(at),
        pixel: at,
        picked_cell: Rect::sized(view.origin(), square(zoom)).translated(diagonal(reach * zoom)),
        lines: lines_below(view, padding, line_height),
        position,
        text_height,
    }
}

impl Loupe {
    pub fn showing(self, pixel: Point) -> Loupe {
        Loupe {
            source: source_around(pixel),
            pixel,
            position: position_of(pixel),
            ..self
        }
    }
}

fn position_of(pixel: Point) -> String {
    format!("{}, {}", pixel.x, pixel.y)
}

fn source_around(pixel: Point) -> Rect {
    Rect::sized(pixel, square(SPAN)).translated(diagonal(-(SPAN / 2)))
}

fn square(side: i32) -> Size {
    Size { width: side, height: side }
}

fn diagonal(distance: i32) -> Point {
    Point { x: distance, y: distance }
}

fn beside(at: Point, size: Size, gap: i32, bounds: Rect) -> Point {
    Point {
        x: beside_on_axis(at.x, size.width, gap, (bounds.left, bounds.right)),
        y: beside_on_axis(at.y, size.height, gap, (bounds.top, bounds.bottom)),
    }
}

fn lines_below(view: Rect, padding: i32, height: i32) -> [Rect; LINES as usize] {
    let first = Rect::sized(Point { x: view.left, y: view.bottom + padding }, Size { width: view.width(), height });

    std::array::from_fn(|index| first.translated(Point { x: 0, y: index as i32 * height }))
}

fn beside_on_axis(at: i32, length: i32, gap: i32, (low, high): (i32, i32)) -> i32 {
    let after = at + gap;

    if after + length <= high {
        return after;
    }

    (at - gap - length).max(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const LINE_HEIGHT: i32 = 14;

    struct FixedHeight;

    impl TextMeasure for FixedHeight {
        fn measure(&self, _: &str, _: i32) -> Size {
            Size { width: 0, height: LINE_HEIGHT }
        }
    }

    fn loupe_at_96_dpi(at: Point) -> Loupe {
        loupe_at(at, Scale::from_dpi(96), SCREEN, &FixedHeight)
    }

    #[test]
    fn the_loupe_sits_below_right_of_the_pointer_and_centers_the_pixel_under_it() {
        let at = Point { x: 300, y: 200 };
        let loupe = loupe_at_96_dpi(at);

        assert_eq!(
            loupe.panel,
            Rect {
                left: 320,
                top: 220,
                right: 448,
                bottom: 352 + 2 * LINE_HEIGHT
            }
        );
        assert_eq!(loupe.view, Rect { left: 324, top: 224, right: 444, bottom: 344 });
        assert_eq!(loupe.source, Rect { left: 293, top: 193, right: 308, bottom: 208 });
        assert_eq!(loupe.picked_cell, Rect { left: 380, top: 280, right: 388, bottom: 288 });
        assert_eq!(loupe.lines[1].top, loupe.lines[0].bottom);
        assert_eq!(loupe.position, "300, 200");
    }

    #[test]
    fn near_the_right_and_bottom_edges_the_loupe_moves_to_the_other_side_of_the_pointer() {
        let at = Point { x: 1900, y: 1060 };
        let loupe = loupe_at_96_dpi(at);

        assert_eq!(loupe.panel.right, at.x - 20);
        assert_eq!(loupe.panel.bottom, at.y - 20);
    }
}
