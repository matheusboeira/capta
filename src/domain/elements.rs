use super::geometry::Rect;

const SAME_LEVEL_EDGE: i32 = 3;
const LARGEST_HELD_MARK: i32 = 32;
const SCREEN_SHARE_OF_A_WHOLE_BOX: i64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Element {
    pub area: Rect,
    pub is_lit_before_its_inside: bool,
}

impl Element {
    pub fn plain(area: Rect) -> Element {
        Element { area, is_lit_before_its_inside: false }
    }
}

pub fn elements(boxes: &[Rect], contents: Vec<Rect>, screen: Rect) -> Vec<Element> {
    let is_whole = |area: Rect| is_small_enough(area, screen) && !holds_a_box(area, boxes);
    let framed = boxes.iter().map(|area| Element { area: *area, is_lit_before_its_inside: is_whole(*area) });

    without_repeated_levels(framed.chain(contents.into_iter().map(Element::plain)))
}

pub fn first_lit(innermost_first: &[Element]) -> usize {
    innermost_first.iter().position(|element| element.is_lit_before_its_inside).unwrap_or(0)
}

fn is_small_enough(area: Rect, screen: Rect) -> bool {
    area.pixel_count() * SCREEN_SHARE_OF_A_WHOLE_BOX <= screen.pixel_count()
}

fn holds_a_box(area: Rect, boxes: &[Rect]) -> bool {
    let is_held = |other: &&Rect| **other != area && area.union(**other) == area;

    boxes.iter().filter(is_held).any(|other| !is_a_mark(*other))
}

fn is_a_mark(area: Rect) -> bool {
    area.width() <= LARGEST_HELD_MARK && area.height() <= LARGEST_HELD_MARK
}

fn without_repeated_levels(elements: impl Iterator<Item = Element>) -> Vec<Element> {
    let mut kept: Vec<Element> = Vec::new();

    for element in elements {
        if !kept.iter().any(|known| is_same_level(known.area, element.area)) {
            kept.push(element);
        }
    }

    kept
}

fn is_same_level(first: Rect, second: Rect) -> bool {
    let edges = [
        (first.left, second.left),
        (first.top, second.top),
        (first.right, second.right),
        (first.bottom, second.bottom),
    ];

    edges.iter().all(|(one, other)| (one - other).abs() <= SAME_LEVEL_EDGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1000, bottom: 800 };
    const BUTTON: Rect = Rect { left: 100, top: 100, right: 220, bottom: 132 };
    const LABEL: Rect = Rect { left: 120, top: 110, right: 200, bottom: 122 };
    const ICON: Rect = Rect { left: 104, top: 108, right: 120, bottom: 124 };

    #[test]
    fn a_box_holding_only_text_and_marks_lights_before_the_text_inside_it() {
        let found = elements(&[BUTTON, ICON], vec![LABEL], SCREEN);
        let innermost_first = [Element::plain(LABEL), found[0]];

        assert!(found[0].is_lit_before_its_inside);
        assert_eq!(first_lit(&innermost_first), 1);
    }

    #[test]
    fn a_box_holding_another_box_lights_after_the_text_inside_it() {
        let card = Rect { left: 50, top: 50, right: 400, bottom: 300 };
        let found = elements(&[card, BUTTON], vec![LABEL], SCREEN);

        assert!(!found[0].is_lit_before_its_inside);
        assert!(found[1].is_lit_before_its_inside);
    }

    #[test]
    fn a_box_covering_much_of_the_screen_lights_after_the_text_inside_it() {
        let panel = Rect { left: 0, top: 0, right: 500, bottom: 400 };
        let found = elements(&[panel], vec![LABEL], SCREEN);

        assert!(!found[0].is_lit_before_its_inside);
        assert_eq!(first_lit(&[Element::plain(LABEL), found[0]]), 0);
    }

    #[test]
    fn a_level_a_couple_of_pixels_off_another_is_kept_once_and_the_box_wins() {
        let group = Rect { left: 101, top: 98, right: 221, bottom: 133 };
        let found = elements(&[BUTTON], vec![group, LABEL], SCREEN);

        assert_eq!(found.iter().map(|element| element.area).collect::<Vec<_>>(), vec![BUTTON, LABEL]);
    }
}
