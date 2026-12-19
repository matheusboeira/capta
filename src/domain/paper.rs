use super::{
    geometry::{Rect, Scale, Size},
    shapes::Shape,
};

const OVER_THE_EDGE: i32 = 8;
const MARGIN: i32 = 16;

pub fn paper_around<'a>(picture: Rect, shapes: impl Iterator<Item = &'a (dyn Shape + 'static)>, scale: Scale) -> Rect {
    let painted = shapes.filter(|shape| shape.color().is_some());
    let reached = painted.map(Shape::bounds).fold(picture, Rect::union);

    let grown = |past_the_edge: i32| match past_the_edge > scale.px(OVER_THE_EDGE) {
        true => past_the_edge + scale.px(MARGIN),
        false => 0,
    };

    Rect {
        left: picture.left - grown(picture.left - reached.left),
        top: picture.top - grown(picture.top - reached.top),
        right: picture.right + grown(reached.right - picture.right),
        bottom: picture.bottom + grown(reached.bottom - picture.bottom),
    }
}

pub fn paper_color(pixels: &[u32], size: Size) -> Option<u32> {
    let rows: Vec<&[u32]> = pixels.chunks_exact(size.width.max(1) as usize).collect();
    let (first, last) = (rows.first()?, rows.last()?);
    let sides = rows.iter().flat_map(|row| [row.first(), row.last()]).flatten();
    let mut edge: Vec<u32> = first.iter().chain(*last).chain(sides).copied().collect();
    edge.sort_unstable();

    edge.chunk_by(u32::eq).max_by_key(|same| same.len()).map(|same| same[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Point,
        shapes::{FULL_OPACITY, Ink, Stroke, tests::RED},
    };

    const PICTURE: Rect = Rect { left: 0, top: 0, right: 400, bottom: 300 };
    const INK: Ink = Ink { color: RED, width: 4, opacity: FULL_OPACITY };

    fn drawn(stroke: Stroke, from: (i32, i32), to: (i32, i32)) -> Box<dyn Shape> {
        let mut shape = stroke.start(Point { x: from.0, y: from.1 }, INK);
        shape.extend(Point { x: to.0, y: to.1 });

        shape
    }

    fn paper_with(shapes: &[Box<dyn Shape>]) -> Rect {
        paper_around(PICTURE, shapes.iter().map(AsRef::as_ref), Scale::from_dpi(96))
    }

    #[test]
    fn the_paper_grows_only_on_the_sides_drawn_past_and_leaves_a_margin() {
        let line = drawn(Stroke::Line, (-60, 100), (200, 100));
        let reached = line.bounds().left;

        assert_eq!(paper_with(&[]), PICTURE);
        assert_eq!(paper_with(&[line]), Rect { left: reached - 16, ..PICTURE });
    }

    #[test]
    fn a_line_along_the_edge_does_not_change_the_size_of_the_picture() {
        assert_eq!(paper_with(&[drawn(Stroke::Rectangle, (0, 0), (400, 300))]), PICTURE);
    }

    #[test]
    fn what_only_changes_the_picture_adds_no_paper() {
        let around = |stroke| drawn(stroke, (-80, -80), (500, 500));

        assert_eq!(paper_with(&[around(Stroke::Pixelate), around(Stroke::Spotlight), around(Stroke::Blur)]), PICTURE);
    }

    #[test]
    fn the_paper_has_the_commonest_color_of_the_edge_of_the_picture() {
        let pixels = [7, 7, 7, 1, 9, 2, 9, 9, 7];

        assert_eq!(paper_color(&pixels, Size { width: 3, height: 3 }), Some(7));
        assert_eq!(paper_color(&[], Size::default()), None);
    }
}
