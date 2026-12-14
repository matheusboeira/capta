use std::iter;

use super::geometry::Rect;

const SMALLEST_GUTTER: i32 = 3;
const LEVEL_SHARE_PERCENT: i32 = 70;

#[derive(Clone, Copy)]
enum Axis {
    Rows,
    Columns,
}

impl Axis {
    fn span(self, area: Rect) -> (i32, i32) {
        match self {
            Axis::Rows => (area.top, area.bottom),
            Axis::Columns => (area.left, area.right),
        }
    }
}

struct Gutter {
    middle: i32,
    size: i32,
}

pub fn groups(boxes: &[Rect], lines: &[Rect]) -> Vec<Rect> {
    let Some(bounds) = boxes.iter().chain(lines).copied().reduce(Rect::union) else {
        return Vec::new();
    };

    let containers: Vec<Rect> = iter::once(bounds).chain(boxes.iter().copied()).collect();
    let mut children = vec![Vec::new(); containers.len()];

    for item in boxes.iter().chain(lines) {
        children[parent_of(*item, &containers)].push(*item);
    }

    let mut found = Vec::new();
    children.iter().for_each(|inside| cut(inside, &mut found));

    found
}

fn parent_of(item: Rect, containers: &[Rect]) -> usize {
    let holding = containers.iter().enumerate().filter(|(_, container)| holds(**container, item));

    holding.min_by_key(|(_, container)| container.pixel_count()).map_or(0, |(index, _)| index)
}

fn holds(container: Rect, item: Rect) -> bool {
    container != item && container.union(item) == container
}

fn cut(items: &[Rect], found: &mut Vec<Rect>) {
    let Some((axis, gutters)) = widest_cut(items) else {
        return;
    };

    for band in bands(items, axis, &gutters).into_iter().filter(|band| band.len() > 1) {
        found.extend(band.iter().copied().reduce(Rect::union));
        cut(&band, found);
    }
}

fn widest_cut(items: &[Rect]) -> Option<(Axis, Vec<Gutter>)> {
    let widest = |axis: Axis| {
        let gutters = gutters(items, axis);
        let size = gutters.iter().map(|gutter| gutter.size).max().unwrap_or(0);

        (size, axis, gutters)
    };

    let (size, axis, gutters) =
        [widest(Axis::Rows), widest(Axis::Columns)].into_iter().max_by_key(|(size, ..)| *size)?;
    let threshold = (size * LEVEL_SHARE_PERCENT / 100).max(SMALLEST_GUTTER);
    let kept: Vec<Gutter> = gutters.into_iter().filter(|gutter| gutter.size >= threshold).collect();

    (!kept.is_empty()).then_some((axis, kept))
}

fn gutters(items: &[Rect], axis: Axis) -> Vec<Gutter> {
    let mut spans: Vec<(i32, i32)> = items.iter().map(|item| axis.span(*item)).collect();
    spans.sort_unstable();
    let mut reach = spans.first().map_or(0, |(_, end)| *end);
    let mut gutters = Vec::new();

    for (start, end) in spans {
        if start - reach >= SMALLEST_GUTTER {
            gutters.push(Gutter { middle: (reach + start) / 2, size: start - reach });
        }

        reach = reach.max(end);
    }

    gutters
}

fn bands(items: &[Rect], axis: Axis, gutters: &[Gutter]) -> Vec<Vec<Rect>> {
    let mut bands = vec![Vec::new(); gutters.len() + 1];

    for item in items {
        let (start, _) = axis.span(*item);
        bands[gutters.partition_point(|gutter| gutter.middle < start)].push(*item);
    }

    bands
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(left: i32, top: i32, width: i32) -> Rect {
        Rect { left, top, right: left + width, bottom: top + 12 }
    }

    #[test]
    fn lines_close_together_make_a_paragraph_apart_from_the_next_one() {
        let first = [line(20, 20, 300), line(20, 36, 280), line(20, 52, 200)];
        let second = [line(20, 100, 300), line(20, 116, 150)];
        let lines: Vec<Rect> = first.iter().chain(&second).copied().collect();
        let found = groups(&[], &lines);

        assert!(found.contains(&Rect { left: 20, top: 20, right: 320, bottom: 64 }));
        assert!(found.contains(&Rect { left: 20, top: 100, right: 320, bottom: 128 }));
    }

    #[test]
    fn an_icon_and_its_label_make_one_item_apart_from_a_far_column() {
        let icon = Rect { left: 20, top: 20, right: 36, bottom: 36 };
        let label = line(48, 22, 120);
        let far = line(600, 22, 100);
        let found = groups(&[], &[icon, label, far]);

        assert!(found.contains(&icon.union(label)));
        assert!(!found.iter().any(|group| group.union(far) == *group && group.union(icon) == *group));
    }

    #[test]
    fn groups_inside_a_box_never_reach_the_lines_outside_it() {
        let card = Rect { left: 10, top: 10, right: 400, bottom: 200 };
        let inside = [line(30, 30, 200), line(30, 46, 200), line(30, 120, 200), line(30, 136, 200)];
        let outside = [line(30, 230, 200), line(30, 246, 200)];
        let lines: Vec<Rect> = inside.iter().chain(&outside).copied().collect();
        let found = groups(&[card], &lines);

        assert!(found.contains(&inside[0].union(inside[1])));
        assert!(found.contains(&inside[2].union(inside[3])));
        assert!(found.iter().all(|group| card.union(*group) == card || group.top >= card.bottom));
    }
}
