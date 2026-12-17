use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    selection::{Handle, handle_at},
};

const EDGE_REACH: i32 = 5;
const CORNER_REACH: i32 = 14;

pub fn edge_at(window: Size, at: Point, scale: Scale) -> Option<Handle> {
    let window = Rect::sized(Point::default(), window);
    let edge = handle_at(window, at, scale.px(EDGE_REACH)).filter(|handle| *handle != Handle::BODY)?;
    let corner = handle_at(window, at, scale.px(CORNER_REACH)).filter(|handle| handle.is_corner());

    Some(corner.unwrap_or(edge))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::selection::Side;

    const WINDOW: Size = Size { width: 800, height: 432 };

    fn edge(x: i32, y: i32) -> Option<(Option<Side>, Option<Side>)> {
        edge_at(WINDOW, Point { x, y }, Scale::from_dpi(96)).map(|handle| (handle.horizontal, handle.vertical))
    }

    #[test]
    fn the_thin_strip_around_the_window_resizes_it_and_the_inside_does_not() {
        assert_eq!(edge(797, 200), Some((Some(Side::End), None)));
        assert_eq!(edge(400, 3), Some((None, Some(Side::Start))));
        assert_eq!(edge(400, 200), None);
        assert_eq!(edge(790, 200), None);
    }

    #[test]
    fn a_corner_is_found_a_little_before_the_edges_meet() {
        assert_eq!(edge(788, 429), Some((Some(Side::End), Some(Side::End))));
        assert_eq!(edge(2, 10), Some((Some(Side::Start), Some(Side::Start))));
        assert_eq!(edge(788, 420), None);
    }
}
