use super::{
    assembly::Strip,
    geometry::{Scale, Size},
};

const SCROLL_BAR: usize = 40;
const LEAST_GROUND: i32 = 6;
const LEAST_GAP: i32 = 24;
const MOST_BETWEEN_CARDS: i32 = 48;
const LINE: i32 = 3;
const CORNERS: i32 = 16;
const PART_OF_THE_WIDTH: f32 = 0.3;
const MOST_OF_THE_WIDTH: f32 = 0.6;
const WHOLE_WIDTH: f32 = 0.97;
const SAME_CHANNEL: u32 = 6;
const SAME_COLOR: u32 = 12;

#[derive(Default)]
pub struct Bands {
    quiet: Vec<Strip>,
    edges: Vec<i32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    OfThePage,
    Content,
    Border,
    WholeWidth,
}

impl Bands {
    pub fn of(pixels: &[u32], size: Size, scale: Scale) -> Bands {
        let width = size.width.max(1) as usize;
        let read = width - [0, SCROLL_BAR][usize::from(width > 2 * SCROLL_BAR)];
        let rows: Vec<&[u32]> = pixels.chunks_exact(width).map(|row| &row[..read]).collect();
        let quiet = quiet_strips(&rows);
        let edges = edges_between(&quiet, &rows, scale);

        Bands { quiet, edges }
    }

    pub fn block_at(&self, row: i32) -> Option<Strip> {
        let around = self.edges.windows(2).map(|pair| Strip { top: pair[0], bottom: pair[1] });

        around.into_iter().find(|block| block.contains(row))
    }

    pub fn settled(&self, row: i32, reach: i32) -> i32 {
        let near = |place: &i32| (place - row).abs() <= reach;
        let distance = |place: &i32| (place - row).abs();
        let edge = self.edges.iter().copied().filter(near).min_by_key(distance);

        if self.quiet.iter().any(|strip| strip.contains(row)) {
            return edge.unwrap_or(row);
        }

        let beside = self.quiet.iter().flat_map(|strip| [strip.top, strip.bottom]);

        edge.or_else(|| beside.filter(near).min_by_key(distance)).unwrap_or(row)
    }
}

fn quiet_strips(rows: &[&[u32]]) -> Vec<Strip> {
    let mut quiet = Vec::new();
    let mut top = 0;

    for row in 1..=rows.len() {
        if row < rows.len() && rows[row] == rows[row - 1] {
            continue;
        }

        if row - top > 1 {
            quiet.push(Strip { top: top as i32, bottom: row as i32 });
        }

        top = row;
    }

    quiet
}

fn edges_between(quiet: &[Strip], rows: &[&[u32]], scale: Scale) -> Vec<i32> {
    let grounds: Vec<Strip> = quiet.iter().copied().filter(|strip| strip.height() >= scale.px(LEAST_GROUND)).collect();
    let borders: Vec<bool> = grounds.windows(2).map(|pair| is_a_border(pair[0], pair[1], rows, scale)).collect();
    let is_a_border = |index: usize| borders.get(index).copied().unwrap_or_default();
    let line = scale.px(LINE);

    let ends = |index: usize| {
        let Strip { top, bottom } = grounds[index];
        let above = end_at(rows, (top, top - line), index > 0 && is_a_border(index - 1));
        let below = end_at(rows, (bottom - 1, bottom - 1 + line), is_a_border(index));

        (above, below)
    };

    let ends: Vec<(End, End)> = (0..grounds.len()).map(ends).collect();
    let is_parted_in_the_middle = |index: usize| match ends[index] {
        (End::Border, End::Border) => grounds[index].height() <= scale.px(MOST_BETWEEN_CARDS),
        (End::Content, End::Content) => grounds[index].height() >= scale.px(LEAST_GAP),
        _ => false,
    };

    let mut edges = vec![0, rows.len() as i32];

    for (index, strip) in grounds.iter().enumerate() {
        let is_parted = is_parted_in_the_middle(index);
        let stands_free = |index: usize| ends[index] != (End::Border, End::Border) || !is_parted_in_the_middle(index);
        let has_a_border_below = is_a_border(index) && stands_free(index) && stands_free(index + 1);
        let another_ground =
            |ground: i32| move |row: &i32| share_changed(rows[ground as usize], rows[*row as usize]) >= WHOLE_WIDTH;

        let above = (ends[index].0 == End::WholeWidth).then_some(strip.top - line..strip.top);
        let below = (ends[index].1 == End::WholeWidth).then_some(strip.bottom..strip.bottom + line);

        edges.extend(is_parted.then_some((strip.top + strip.bottom) / 2));
        edges.extend(has_a_border_below.then_some(strip.bottom));
        edges.extend(above.and_then(|rows| rows.rev().find(another_ground(strip.top))).map(|row| row + 1));
        edges.extend(below.and_then(|mut rows| rows.find(another_ground(strip.bottom - 1))));
    }

    edges.sort_unstable();
    edges.dedup();

    edges
}

fn end_at(rows: &[&[u32]], (quiet, past): (i32, i32), is_a_border: bool) -> End {
    if past < 0 || past >= rows.len() as i32 {
        return End::OfThePage;
    }

    match share_changed(rows[quiet as usize], rows[past as usize]) {
        share if share >= WHOLE_WIDTH => End::WholeWidth,
        share if share >= MOST_OF_THE_WIDTH || is_a_border => End::Border,
        _ => End::Content,
    }
}

fn is_a_border(above: Strip, below: Strip, rows: &[&[u32]], scale: Scale) -> bool {
    let ground = rows[above.bottom as usize - 1];
    let between = &rows[above.bottom as usize..below.top as usize];
    let tall = between.len() as i32;
    let is_a_line = || between.iter().any(|row| share_changed(ground, row) >= MOST_OF_THE_WIDTH);
    let changes_the_ground = || share_changed(ground, rows[below.top as usize]) >= PART_OF_THE_WIDTH;

    tall <= scale.px(LINE) && is_a_line() || tall <= scale.px(CORNERS) && changes_the_ground()
}

fn share_changed(before: &[u32], after: &[u32]) -> f32 {
    let changed = before.iter().zip(after).filter(|(before, after)| looks_different(**before, **after)).count();

    changed as f32 / before.len().max(1) as f32
}

fn looks_different(before: u32, after: u32) -> bool {
    if before == after {
        return false;
    }

    let [before, after] = [before, after].map(u32::to_le_bytes);
    let steps = [0, 1, 2].map(|channel: usize| u32::from(before[channel].abs_diff(after[channel])));

    steps.iter().any(|step| *step > SAME_CHANNEL) || steps.iter().sum::<u32>() > SAME_COLOR
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 200;
    const PAGE: u32 = 0xFFFF_FFFF;
    const CARD: u32 = 0xFFEE_EEEE;
    const HEADER: u32 = 0xFF20_3040;

    enum Part {
        Bare(u32, usize),
        Text(u32, usize),
        Card(usize),
        Fading(usize),
        Photo(usize),
    }

    fn fading_row(row: usize) -> Vec<u32> {
        let shade = |x: usize| (0x30 + (x + row / 3) / 4) as u32;
        let letters = (30..60).contains(&row);

        (0..WIDTH).map(|x| [0xFF00_0000 | shade(x) << 16, PAGE][usize::from(letters && x % 9 == 4)]).collect()
    }

    fn photo_row(row: usize) -> Vec<u32> {
        (0..WIDTH).map(|x| 0xFF00_0000 | ((x * 31 + row * 17) % 160) as u32).collect()
    }

    fn text_row(ground: u32, row: usize) -> Vec<u32> {
        (0..WIDTH).map(|x| [ground, 0xFF00_0000][usize::from((x * 7 + row * 13).is_multiple_of(11))]).collect()
    }

    fn page(parts: &[Part]) -> Vec<u32> {
        let row = |ground: u32| vec![ground; WIDTH];
        let card = |tall: usize| {
            let inside: Vec<u32> = (0..WIDTH).map(|x| [CARD, PAGE][usize::from(!(20..180).contains(&x))]).collect();

            inside.repeat(tall)
        };

        parts
            .iter()
            .flat_map(|part| match part {
                Part::Bare(ground, tall) => row(*ground).repeat(*tall),
                Part::Text(ground, tall) => (0..*tall).flat_map(|at| text_row(*ground, at)).collect(),
                Part::Card(tall) => card(*tall),
                Part::Fading(tall) => (0..*tall).flat_map(fading_row).collect(),
                Part::Photo(tall) => (0..*tall).flat_map(photo_row).collect(),
            })
            .collect()
    }

    fn read(parts: &[Part]) -> Bands {
        let pixels = page(parts);
        let size = Size { width: WIDTH as i32, height: (pixels.len() / WIDTH) as i32 };

        Bands::of(&pixels, size, Scale::from_dpi(96))
    }

    fn block(bands: &Bands, row: i32) -> (i32, i32) {
        bands.block_at(row).map(|strip| (strip.top, strip.bottom)).unwrap()
    }

    #[test]
    fn a_paragraph_is_a_block_and_the_space_between_its_lines_is_not_an_edge() {
        let line = || Part::Text(PAGE, 12);
        let bands = read(&[Part::Bare(PAGE, 20), line(), Part::Bare(PAGE, 8), line(), Part::Bare(PAGE, 40), line()]);

        assert_eq!(block(&bands, 25), (0, 72));
        assert_eq!(block(&bands, 45), (0, 72));
        assert_eq!(block(&bands, 95), (72, 104));
        assert_eq!(bands.block_at(104), None);
    }

    #[test]
    fn a_header_of_another_color_ends_where_its_color_does() {
        let bands = read(&[
            Part::Bare(HEADER, 10),
            Part::Text(HEADER, 12),
            Part::Bare(HEADER, 10),
            Part::Bare(PAGE, 30),
            Part::Text(PAGE, 12),
        ]);

        assert_eq!(block(&bands, 5), (0, 32));
        assert_eq!(block(&bands, 40), (32, 74));
    }

    #[test]
    fn a_card_takes_half_of_the_space_at_each_side() {
        let bands = read(&[
            Part::Text(PAGE, 12),
            Part::Bare(PAGE, 16),
            Part::Card(60),
            Part::Bare(PAGE, 16),
            Part::Card(60),
            Part::Bare(PAGE, 10),
        ]);

        assert_eq!(block(&bands, 50), (28, 96));
        assert_eq!(block(&bands, 120), (96, 164));
    }

    #[test]
    fn a_banner_with_a_fading_color_or_a_photo_is_one_block_that_ends_at_its_edges() {
        for banner in [Part::Fading(90), Part::Photo(90)] {
            let line = || Part::Text(PAGE, 12);
            let bands = read(&[line(), Part::Bare(PAGE, 20), banner, Part::Bare(PAGE, 30), line()]);

            assert_eq!(block(&bands, 40), (32, 122));
            assert_eq!(block(&bands, 80), (32, 122));
            assert_eq!(block(&bands, 5), (0, 32));
        }
    }

    #[test]
    fn a_banner_whose_last_rows_are_alike_or_blended_still_ends_where_it_ends() {
        let blended = 0xFF90_90A0;
        let banner = [Part::Bare(blended, 1), Part::Photo(60), Part::Bare(HEADER, 3), Part::Bare(blended, 1)];
        let around = |bare: usize| [Part::Text(PAGE, 12), Part::Bare(PAGE, bare)];
        let parts: Vec<Part> = around(20).into_iter().chain(banner).chain(around(30).into_iter().rev()).collect();

        assert_eq!(block(&read(&parts), 60), (32, 97));
    }

    #[test]
    fn a_picture_shown_at_twice_its_size_has_no_edges_inside() {
        let doubled = (0..40).flat_map(|row| photo_row(row).repeat(2));
        let pixels: Vec<u32> = page(&[Part::Bare(PAGE, 30)]).into_iter().chain(doubled).collect();
        let bands = Bands::of(&pixels, Size { width: WIDTH as i32, height: 110 }, Scale::from_dpi(96));

        assert_eq!(block(&bands, 60), (30, 110));
    }

    #[test]
    fn a_thin_line_parts_two_items() {
        let line = || Part::Text(PAGE, 12);
        let rule = Part::Bare(0xFFDD_DDDD, 1);
        let bands = read(&[line(), Part::Bare(PAGE, 10), rule, Part::Bare(PAGE, 10), line()]);

        assert_eq!(block(&bands, 5), (0, 22));
        assert_eq!(block(&bands, 40), (22, 45));
    }

    #[test]
    fn an_end_sticks_to_an_edge_or_leaves_the_line_of_text_it_would_cut() {
        let line = || Part::Text(PAGE, 12);
        let bands = read(&[Part::Bare(PAGE, 20), line(), Part::Bare(PAGE, 8), line(), Part::Bare(PAGE, 40), line()]);

        assert_eq!(bands.settled(68, 8), 72);
        assert_eq!(bands.settled(30, 8), 32);
        assert_eq!(bands.settled(36, 3), 36);
        assert_eq!(bands.settled(26, 3), 26);
        assert_eq!(Bands::default().settled(26, 3), 26);
    }

    #[test]
    fn a_scroll_bar_at_the_right_edge_does_not_count() {
        let mut pixels = page(&[Part::Text(PAGE, 12), Part::Bare(PAGE, 40), Part::Text(PAGE, 12)]);
        let last = |row: usize| row * WIDTH + WIDTH - 1;
        (0..64).filter(|row| row % 2 == 0).for_each(|row| pixels[last(row)] = 0);
        let bands = Bands::of(&pixels, Size { width: WIDTH as i32, height: 64 }, Scale::from_dpi(96));

        assert_eq!(bands.block_at(3), Some(Strip { top: 0, bottom: 32 }));
    }
}
