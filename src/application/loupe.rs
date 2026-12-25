use super::chrome::{Label, Loupe};
use crate::domain::geometry::{Point, Rect, Scale, Size};

const CELLS: Size = Size { width: 17, height: 13 };
const ZOOM: i32 = 8;
const GAP: i32 = 20;
const FRAME: i32 = 2;
const TEXT_MARGIN: i32 = 6;
const LINE_HEIGHT: i32 = 16;
const CODE_TEXT: i32 = 12;
const POSITION_TEXT: i32 = 11;

pub fn loupe_at(at: Point, scale: Scale, bounds: Rect) -> Loupe {
    let (zoom, frame) = (scale.px(ZOOM), scale.px(FRAME));
    let (margin, line) = (scale.px(TEXT_MARGIN), scale.px(LINE_HEIGHT));
    let seen = Size { width: CELLS.width * zoom, height: CELLS.height * zoom };
    let size = Size {
        width: seen.width + 2 * frame,
        height: seen.height + 2 * (frame + margin + line),
    };
    let panel = Rect::sized(beside(at, size, scale.px(GAP), bounds), size);
    let view = Rect::sized(panel.origin().translated(Point { x: frame, y: frame }), seen);
    let code = Rect {
        top: view.bottom + margin,
        bottom: view.bottom + margin + line,
        ..view
    };
    let to_the_middle = Point { x: CELLS.width / 2 * zoom, y: CELLS.height / 2 * zoom };

    Loupe {
        panel,
        view,
        source: source_around(at),
        pixel: at,
        picked_cell: Rect::sized(view.origin().translated(to_the_middle), Size { width: zoom, height: zoom }),
        code,
        code_height: scale.px(CODE_TEXT),
        position: Label {
            text: position_of(at),
            area: code.translated(Point { x: 0, y: line }),
            text_height: scale.px(POSITION_TEXT),
        },
    }
}

impl Loupe {
    pub fn showing(self, pixel: Point) -> Loupe {
        Loupe {
            source: source_around(pixel),
            pixel,
            position: Label { text: position_of(pixel), ..self.position },
            ..self
        }
    }
}

fn position_of(pixel: Point) -> String {
    format!("{}, {}", pixel.x, pixel.y)
}

fn source_around(pixel: Point) -> Rect {
    Rect::sized(pixel, CELLS).translated(Point { x: -(CELLS.width / 2), y: -(CELLS.height / 2) })
}

fn beside(at: Point, size: Size, gap: i32, bounds: Rect) -> Point {
    Point {
        x: beside_on_axis(at.x, size.width, gap, (bounds.left, bounds.right)),
        y: beside_on_axis(at.y, size.height, gap, (bounds.top, bounds.bottom)),
    }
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

    fn loupe_at_96_dpi(at: Point) -> Loupe {
        loupe_at(at, Scale::from_dpi(96), SCREEN)
    }

    #[test]
    fn the_loupe_sits_below_right_of_the_pointer_and_centers_the_pixel_under_it() {
        let at = Point { x: 300, y: 200 };
        let loupe = loupe_at_96_dpi(at);

        assert_eq!(loupe.panel, Rect { left: 320, top: 220, right: 460, bottom: 372 });
        assert_eq!(loupe.view, Rect { left: 322, top: 222, right: 458, bottom: 326 });
        assert_eq!(loupe.source, Rect { left: 292, top: 194, right: 309, bottom: 207 });
        assert_eq!(loupe.picked_cell, Rect { left: 386, top: 270, right: 394, bottom: 278 });
        assert_eq!(loupe.picked_cell.center(), loupe.view.center());
        assert_eq!((loupe.code.top, loupe.position.area.top), (332, loupe.code.bottom));
        assert_eq!(loupe.position.text, "300, 200");
    }

    #[test]
    fn near_the_right_and_bottom_edges_the_loupe_moves_to_the_other_side_of_the_pointer() {
        let at = Point { x: 1900, y: 1060 };
        let loupe = loupe_at_96_dpi(at);

        assert_eq!(loupe.panel.right, at.x - 20);
        assert_eq!(loupe.panel.bottom, at.y - 20);
    }
}
