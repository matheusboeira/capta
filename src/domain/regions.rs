use std::{collections::HashMap, ops::Range, thread};

use super::{geometry::Rect, groups::groups};

const CHANNEL_TOLERANCE: u32 = 6;
const COLOR_TOLERANCE: u32 = 12;
const COLOR_SHIFTS: [u32; 3] = [0, 8, 16];
const CHANNEL: u32 = 0xFF;
const SMALLEST_WIDTH: i32 = 12;
const SMALLEST_HEIGHT: i32 = 8;
const SMALLEST_LINE_WIDTH: i32 = 6;
const SMALLEST_LINE_HEIGHT: i32 = 5;
const TALLEST_LINE_HEIGHT: i32 = 64;
const WORD_GAP: usize = 8;
const LINE_GAP: usize = 2;
const LARGEST_SPECK: i32 = 2;
const SAME_EDGE: i32 = 2;
const FILLED_PERCENT: i64 = 80;
const MOST_BANDS: usize = 8;
const FEWEST_BAND_ROWS: usize = 64;
const NO_SLOT: u32 = u32::MAX;
const PAPER: u8 = 0;
const SPECK: u8 = 1;
const INK: u8 = 2;
const GROUND: u8 = 0;
const FIGURE: u8 = 1;
const BACKDROP_SHARE: i64 = 16;
const GROUND_SHARE: i64 = 16;
const LONG_RUN: u32 = 32;
const SOLID_PERCENT: i64 = 95;
const DOMINANT_PERCENT: i64 = 50;
const BUSY_PERCENT: i64 = 15;
const SHORT_RUN: u32 = 3;
const COARSE_SHIFT: u32 = 3;
const COARSE_BITS: u32 = 5;
const COARSE_COLORS: usize = 1 << (3 * COARSE_BITS);

pub struct Regions {
    pub boxes: Vec<Rect>,
    pub lines: Vec<Rect>,
}

impl Regions {
    pub fn elements(self) -> Vec<Rect> {
        let groups = groups(&self.boxes, &self.lines);
        let mut lines = self.lines;
        lines.sort_unstable_by_key(|line| line.top);
        let is_told = told_by_their_box(&self.boxes, &lines);
        let kept = lines.into_iter().zip(is_told).filter(|(_, is_told)| !is_told).map(|(line, _)| line);

        self.boxes.into_iter().chain(kept).chain(groups).collect()
    }
}

fn told_by_their_box(boxes: &[Rect], lines: &[Rect]) -> Vec<bool> {
    let mut is_told = vec![false; lines.len()];
    boxes.iter().filter_map(|area| only_line_in(*area, lines)).for_each(|line| is_told[line] = true);

    is_told
}

fn only_line_in(area: Rect, lines: &[Rect]) -> Option<usize> {
    let first = lines.partition_point(|line| line.top < area.top);
    let starting_inside = lines[first..].iter().take_while(|line| line.top < area.bottom).enumerate();
    let mut inside = starting_inside.filter(|(_, line)| line.union(area) == area).map(|(index, _)| first + index);
    let only = inside.next()?;

    inside.next().is_none().then_some(only)
}

#[derive(Clone, Copy)]
struct Run {
    left: u32,
    right: u32,
    label: u32,
}

struct Labeling<T> {
    parents: Vec<u32>,
    areas: Vec<Rect>,
    values: Vec<T>,
    runs: Vec<Run>,
    row_starts: Vec<usize>,
}

impl<T: Copy> Labeling<T> {
    fn new() -> Labeling<T> {
        Labeling {
            parents: Vec::new(),
            areas: Vec::new(),
            values: Vec::new(),
            runs: Vec::new(),
            row_starts: vec![0],
        }
    }

    fn with_room_for(parts: &[Labeling<T>]) -> Labeling<T> {
        let labels = parts.iter().map(|part| part.parents.len()).sum();
        let rows = parts.iter().map(|part| part.row_starts.len()).sum();
        let mut row_starts = Vec::with_capacity(rows);
        row_starts.push(0);

        Labeling {
            parents: Vec::with_capacity(labels),
            areas: Vec::with_capacity(labels),
            values: Vec::with_capacity(labels),
            runs: Vec::with_capacity(labels),
            row_starts,
        }
    }

    fn row_runs(&self, row: usize) -> Range<usize> {
        self.row_starts[row]..self.row_starts[row + 1]
    }

    fn add_row(&mut self, pixels: &[T], y: i32, is_alike: fn(T, T) -> bool) {
        let mut left = 0;

        for x in 1..=pixels.len() {
            if x < pixels.len() && is_alike(pixels[left], pixels[x]) {
                continue;
            }

            let label = self.parents.len() as u32;
            self.parents.push(label);
            self.areas.push(Rect { left: left as i32, top: y, right: x as i32, bottom: y + 1 });
            self.values.push(pixels[left]);
            self.runs.push(Run { left: left as u32, right: x as u32, label });
            left = x;
        }

        self.row_starts.push(self.runs.len());
    }

    fn join_rows(
        &mut self,
        (upper, lower): (Range<usize>, Range<usize>),
        (above, below): (&[T], &[T]),
        is_alike: fn(T, T) -> bool,
    ) {
        let (mut top, mut bottom) = (upper.start, lower.start);

        while top < upper.end && bottom < lower.end {
            let (over, under) = (self.runs[top], self.runs[bottom]);
            let mut overlap = over.left.max(under.left)..over.right.min(under.right);

            if overlap.any(|x| is_alike(above[x as usize], below[x as usize])) {
                self.join(over.label, under.label);
            }

            let is_over_done = over.right <= under.right;
            top += usize::from(is_over_done);
            bottom += usize::from(!is_over_done);
        }
    }

    fn root(&mut self, label: u32) -> u32 {
        let mut current = label as usize;

        while self.parents[current] as usize != current {
            self.parents[current] = self.parents[self.parents[current] as usize];
            current = self.parents[current] as usize;
        }

        current as u32
    }

    fn join(&mut self, first: u32, second: u32) {
        let (first, second) = (self.root(first), self.root(second));

        if first == second {
            return;
        }

        self.parents[second as usize] = first;
        self.areas[first as usize] = self.areas[first as usize].union(self.areas[second as usize]);
    }

    fn append(&mut self, part: Labeling<T>) {
        let (label_offset, run_offset) = (self.parents.len() as u32, self.runs.len());
        self.parents.extend(part.parents.iter().map(|parent| parent + label_offset));
        self.areas.extend(part.areas);
        self.values.extend(part.values);
        self.runs.extend(part.runs.iter().map(|run| Run { label: run.label + label_offset, ..*run }));
        self.row_starts.extend(part.row_starts[1..].iter().map(|start| start + run_offset));
    }

    fn roots(&mut self) -> Vec<u32> {
        (0..self.parents.len() as u32).map(|label| self.root(label)).collect()
    }
}

pub fn regions(pixels: &[u32], width: i32) -> Regions {
    let width = width.max(1) as usize;
    let mut colors = label(pixels, width, is_similar);
    let roots = colors.roots();
    let is_box = filled_labels(&colors, &roots, |label| is_large_enough(&colors.areas[label]));
    let boxes: Vec<Rect> = (0..roots.len()).filter(|label| is_box[*label]).map(|label| colors.areas[label]).collect();
    let pictures = pictures(&colors, &roots, (pixels, width));
    let photos: Vec<Rect> = pictures.iter().filter(|picture| picture.is_photo).map(|picture| picture.area).collect();
    let new_pictures = pictures
        .iter()
        .map(|picture| picture.area)
        .filter(|area| !boxes.iter().any(|known| is_same_box(*known, *area)));
    let boxes: Vec<Rect> =
        boxes.iter().copied().chain(new_pictures).filter(|area| !is_inside_any(*area, &photos)).collect();
    let ink = ink_of(&colors, &Marking { roots: &roots, is_box: &is_box, width });
    let mut inked = label(&ink, width, |first, second| first == second);
    let roots = inked.roots();
    let is_inked_root = |label: &usize| roots[*label] as usize == *label && inked.values[*label] == INK;
    let lines = (0..roots.len()).filter(is_inked_root).map(|label| without_line_gap(inked.areas[label]));

    let lines = lines.filter(is_a_line).filter(|line| !is_inside_any(*line, &photos));

    Regions { boxes: distinct(boxes), lines: distinct(lines.collect()) }
}

fn is_inside_any(area: Rect, photos: &[Rect]) -> bool {
    photos.iter().any(|photo| *photo != area && photo.union(area) == *photo)
}

fn label<T: Copy + Send + Sync>(pixels: &[T], width: usize, is_alike: fn(T, T) -> bool) -> Labeling<T> {
    let bands = bands_of(pixels.len() / width);

    let parts: Vec<Labeling<T>> = thread::scope(|scope| {
        let workers: Vec<_> =
            bands.iter().map(|rows| scope.spawn(|| label_band(pixels, width, rows.clone(), is_alike))).collect();

        workers.into_iter().filter_map(|worker| worker.join().ok()).collect()
    });

    let mut whole = Labeling::with_room_for(&parts);

    for (part, rows) in parts.into_iter().zip(&bands) {
        whole.append(part);
        join_to_row_above(&mut whole, pixels, (width, rows.start, rows.start), is_alike);
    }

    whole
}

fn label_band<T: Copy>(pixels: &[T], width: usize, rows: Range<usize>, is_alike: fn(T, T) -> bool) -> Labeling<T> {
    let mut band = Labeling::new();

    for (row, y) in rows.clone().enumerate() {
        band.add_row(&pixels[y * width..(y + 1) * width], y as i32, is_alike);
        join_to_row_above(&mut band, pixels, (width, row, y), is_alike);
    }

    band
}

fn join_to_row_above<T: Copy>(
    labeling: &mut Labeling<T>,
    pixels: &[T],
    (width, row, y): (usize, usize, usize),
    is_alike: fn(T, T) -> bool,
) {
    if row == 0 {
        return;
    }

    let rows = (labeling.row_runs(row - 1), labeling.row_runs(row));
    let above = &pixels[(y - 1) * width..y * width];
    let below = &pixels[y * width..(y + 1) * width];
    labeling.join_rows(rows, (above, below), is_alike);
}

fn bands_of(height: usize) -> Vec<Range<usize>> {
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let count = (height / FEWEST_BAND_ROWS).clamp(1, MOST_BANDS.min(cores));
    let rows = height.div_ceil(count);

    (0..height).step_by(rows.max(1)).map(|top| top..(top + rows).min(height)).collect()
}

#[derive(Clone, Copy, Default)]
struct RowSpan {
    row: u32,
    left: u32,
    right: u32,
    filled: i64,
}

impl RowSpan {
    fn add(&mut self, row: u32, run: &Run) {
        if row != self.row || self.right == 0 {
            *self = RowSpan { row, left: run.left, right: run.right, filled: self.filled() };
            return;
        }

        self.right = run.right;
    }

    fn filled(&self) -> i64 {
        self.filled + i64::from(self.right - self.left)
    }
}

fn filled_labels<T: Copy>(labeling: &Labeling<T>, roots: &[u32], is_candidate: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut slots = vec![NO_SLOT; roots.len()];
    let is_candidate_root = |label: &usize| roots[*label] as usize == *label && is_candidate(*label);
    let candidates: Vec<usize> = (0..roots.len()).filter(is_candidate_root).collect();
    candidates.iter().enumerate().for_each(|(slot, label)| slots[*label] = slot as u32);
    let mut spans = vec![RowSpan::default(); candidates.len()];

    for row in 0..labeling.row_starts.len() - 1 {
        for run in &labeling.runs[labeling.row_runs(row)] {
            let slot = slots[roots[run.label as usize] as usize];

            if slot != NO_SLOT {
                spans[slot as usize].add(row as u32, run);
            }
        }
    }

    let mut is_filled_root = vec![false; roots.len()];
    let filled = candidates.iter().zip(&spans).filter(|(label, span)| is_filled(labeling.areas[**label], span));
    filled.for_each(|(label, _)| is_filled_root[*label] = true);

    is_filled_root
}

struct Picture {
    area: Rect,
    is_photo: bool,
}

fn pictures(colors: &Labeling<u32>, roots: &[u32], (pixels, width): (&[u32], usize)) -> Vec<Picture> {
    let sizes = pixel_counts(colors, roots);
    let screen = (width * (colors.row_starts.len() - 1)) as i64;
    let is_backdrop: Vec<bool> = sizes.iter().map(|size| size * BACKDROP_SHARE >= screen).collect();
    let grounds = ground_colors(colors, (roots, &is_backdrop, &sizes), (pixels, width));
    let backdrop = Backdrop {
        colors,
        roots,
        is_backdrop: &is_backdrop,
        grounds: &grounds,
        pixels,
        width,
    };
    let figure = figure_of(&backdrop);
    let mut figures = label(&figure, width, |first, second| first == second);
    let roots = figures.roots();
    let is_picture_sized = |label: usize| figures.values[label] == FIGURE && is_picture_sized(&figures.areas[label]);
    let is_picture = filled_labels(&figures, &roots, is_picture_sized);

    let scene = Scene { colors, figure: &figure, pixels, width };
    let areas = (0..roots.len()).filter(|label| is_picture[*label]).map(|label| figures.areas[label]);

    let areas: Vec<Rect> = areas.collect();

    thread::scope(|scope| {
        let checks: Vec<_> = areas.iter().map(|area| scope.spawn(|| scene.is_photo(*area))).collect();
        let photos = checks.into_iter().map(|check| check.join().unwrap_or_default());

        areas.iter().zip(photos).map(|(area, is_photo)| Picture { area: *area, is_photo }).collect()
    })
}

struct Scene<'a> {
    colors: &'a Labeling<u32>,
    figure: &'a [u8],
    pixels: &'a [u32],
    width: usize,
}

impl Scene<'_> {
    fn is_photo(&self, area: Rect) -> bool {
        let pixels = area.pixel_count();
        let rows = area.top as usize..area.bottom as usize;
        let columns = area.left as usize..area.right as usize;
        let standing = rows.clone().map(|row| self.figure[row * self.width..][columns.clone()].iter());
        let solid = standing.flatten().filter(|mark| **mark == FIGURE).count() as i64;

        if solid * 100 < pixels * SOLID_PERCENT {
            return false;
        }

        let busy: i64 = rows.clone().map(|row| self.short_run_pixels(row, &columns)).sum();

        busy * 100 >= pixels * BUSY_PERCENT
            && self.dominant_color_pixels(rows, columns) * 100 < pixels * DOMINANT_PERCENT
    }

    fn short_run_pixels(&self, row: usize, columns: &Range<usize>) -> i64 {
        let runs = self.colors.runs[self.colors.row_runs(row)].iter();
        let short = runs.filter(|run| run.right - run.left <= SHORT_RUN);
        let clipped = short
            .map(|run| (run.right as usize).min(columns.end).saturating_sub((run.left as usize).max(columns.start)));

        clipped.sum::<usize>() as i64
    }

    fn dominant_color_pixels(&self, rows: Range<usize>, columns: Range<usize>) -> i64 {
        let mut counts = vec![0; COARSE_COLORS];
        let in_area = rows.flat_map(|row| self.pixels[row * self.width..][columns.clone()].iter());
        in_area.for_each(|pixel| counts[coarse(*pixel)] += 1);

        counts.into_iter().max().unwrap_or_default()
    }
}

fn coarse(pixel: u32) -> usize {
    let channels = COLOR_SHIFTS.map(|shift| ((pixel >> shift) & CHANNEL) >> COARSE_SHIFT);

    channels.iter().fold(0, |index, channel| (index << COARSE_BITS) | *channel as usize)
}

fn pixel_counts(colors: &Labeling<u32>, roots: &[u32]) -> Vec<i64> {
    let mut counts = vec![0; roots.len()];
    colors.runs.iter().for_each(|run| counts[roots[run.label as usize] as usize] += i64::from(run.right - run.left));

    counts
}

struct Backdrop<'a> {
    colors: &'a Labeling<u32>,
    roots: &'a [u32],
    is_backdrop: &'a [bool],
    grounds: &'a HashMap<usize, Vec<u32>>,
    pixels: &'a [u32],
    width: usize,
}

type Sizes<'a> = (&'a [u32], &'a [bool], &'a [i64]);

fn ground_colors(
    colors: &Labeling<u32>,
    (roots, is_backdrop, sizes): Sizes,
    (pixels, width): (&[u32], usize),
) -> HashMap<usize, Vec<u32>> {
    let mut flat: HashMap<(usize, u32), i64> = HashMap::new();

    for row in 0..colors.row_starts.len() - 1 {
        for run in &colors.runs[colors.row_runs(row)] {
            let root = roots[run.label as usize] as usize;
            let span = &pixels[row * width..][run.left as usize..run.right as usize];

            if is_backdrop[root] && run.right - run.left >= LONG_RUN && span.iter().all(|pixel| *pixel == span[0]) {
                *flat.entry((root, span[0])).or_default() += span.len() as i64;
            }
        }
    }

    let mut grounds: HashMap<usize, Vec<u32>> = HashMap::new();
    let covering = flat.into_iter().filter(|((root, _), total)| total * GROUND_SHARE >= sizes[*root]);
    covering.for_each(|((root, color), _)| grounds.entry(root).or_default().push(color));

    grounds
}

fn figure_of(backdrop: &Backdrop) -> Vec<u8> {
    let mut figure = vec![FIGURE; backdrop.pixels.len()];
    let height = backdrop.pixels.len() / backdrop.width;
    let rows_per_band = bands_of(height).first().map_or(height, ExactSizeIterator::len).max(1);

    thread::scope(|scope| {
        for (band, chunk) in figure.chunks_mut(rows_per_band * backdrop.width).enumerate() {
            scope.spawn(move || backdrop.mark_ground(band * rows_per_band, chunk));
        }
    });

    figure
}

impl Backdrop<'_> {
    fn mark_ground(&self, first_row: usize, chunk: &mut [u8]) {
        for (index, line) in chunk.chunks_mut(self.width).enumerate() {
            let row = first_row + index;
            let colors_in_row = &self.pixels[row * self.width..(row + 1) * self.width];

            for run in &self.colors.runs[self.colors.row_runs(row)] {
                let root = self.roots[run.label as usize] as usize;

                let Some(grounds) = self.is_backdrop[root].then(|| self.grounds.get(&root)).flatten() else {
                    continue;
                };

                let span = run.left as usize..run.right as usize;
                let marks = line[span.clone()].iter_mut().zip(&colors_in_row[span]);
                marks.filter(|(_, color)| grounds.contains(color)).for_each(|(mark, _)| *mark = GROUND);
            }
        }
    }
}

fn is_picture_sized(area: &Rect) -> bool {
    area.width() > TALLEST_LINE_HEIGHT && area.height() > TALLEST_LINE_HEIGHT
}

fn is_filled(area: Rect, span: &RowSpan) -> bool {
    span.filled() * 100 >= area.pixel_count() * FILLED_PERCENT
}

struct Marking<'a> {
    roots: &'a [u32],
    is_box: &'a [bool],
    width: usize,
}

fn ink_of(colors: &Labeling<u32>, marking: &Marking) -> Vec<u8> {
    let width = marking.width;
    let height = colors.row_starts.len() - 1;
    let mut marks = vec![PAPER; width * height];
    let rows_per_band = bands_of(height).first().map_or(height, ExactSizeIterator::len).max(1);

    thread::scope(|scope| {
        for (band, chunk) in marks.chunks_mut(rows_per_band * width).enumerate() {
            scope.spawn(move || mark_band(colors, marking, band * rows_per_band, chunk));
        }
    });

    let mut grown = vec![PAPER; marks.len()];

    thread::scope(|scope| {
        for (band, chunk) in grown.chunks_mut(rows_per_band * width).enumerate() {
            let marks = &marks;
            scope.spawn(move || grow_band(marks, width, band * rows_per_band, chunk));
        }
    });

    grown
}

fn mark_band(colors: &Labeling<u32>, marking: &Marking, first_row: usize, chunk: &mut [u8]) {
    for (row, line) in chunk.chunks_mut(marking.width).enumerate() {
        for run in &colors.runs[colors.row_runs(first_row + row)] {
            let root = marking.roots[run.label as usize] as usize;
            line[run.left as usize..run.right as usize].fill(mark_of(&colors.areas[root], marking.is_box[root]));
        }

        close_word_gaps(line);
    }
}

fn grow_band(marks: &[u8], width: usize, first_row: usize, chunk: &mut [u8]) {
    for (row, line) in chunk.chunks_mut(width).enumerate() {
        let y = first_row + row;

        for above in y.saturating_sub(LINE_GAP)..=y {
            let source = &marks[above * width..(above + 1) * width];
            line.iter_mut().zip(source).filter(|(_, mark)| **mark == INK).for_each(|(pixel, _)| *pixel = INK);
        }
    }
}

fn close_word_gaps(row: &mut [u8]) {
    let mut last_mark: Option<usize> = None;

    for x in 0..row.len() {
        if row[x] == PAPER {
            continue;
        }

        if let Some(previous) = last_mark.filter(|previous| x - previous - 1 <= WORD_GAP) {
            row[previous..=x].fill(INK);
        }

        last_mark = Some(x);
    }
}

fn mark_of(area: &Rect, is_box: bool) -> u8 {
    let is_speck = area.width() <= LARGEST_SPECK && area.height() <= LARGEST_SPECK;
    let is_background = is_box || area.height() > TALLEST_LINE_HEIGHT;

    [[INK, SPECK], [PAPER, PAPER]][usize::from(is_background)][usize::from(is_speck)]
}

fn without_line_gap(area: Rect) -> Rect {
    Rect {
        bottom: (area.bottom - LINE_GAP as i32).max(area.top + 1),
        ..area
    }
}

fn is_similar(first: u32, second: u32) -> bool {
    let differences = COLOR_SHIFTS.map(|shift| ((first >> shift) & CHANNEL).abs_diff((second >> shift) & CHANNEL));

    differences.iter().all(|difference| *difference <= CHANNEL_TOLERANCE)
        && differences.iter().sum::<u32>() <= COLOR_TOLERANCE
}

fn is_a_line(area: &Rect) -> bool {
    area.width() >= SMALLEST_LINE_WIDTH && (SMALLEST_LINE_HEIGHT..=TALLEST_LINE_HEIGHT).contains(&area.height())
}

fn is_large_enough(area: &Rect) -> bool {
    area.width() >= SMALLEST_WIDTH && area.height() >= SMALLEST_HEIGHT
}

fn distinct(mut areas: Vec<Rect>) -> Vec<Rect> {
    areas.sort_unstable_by_key(|area| (area.left, area.pixel_count()));
    let mut kept: Vec<Rect> = Vec::with_capacity(areas.len());

    for area in areas {
        let mut nearby = kept.iter().rev().take_while(|other| area.left - other.left <= SAME_EDGE);

        if !nearby.any(|other| is_same_box(area, *other)) {
            kept.push(area);
        }
    }

    kept
}

fn is_same_box(first: Rect, second: Rect) -> bool {
    let edges = [
        (first.left, second.left),
        (first.top, second.top),
        (first.right, second.right),
        (first.bottom, second.bottom),
    ];

    edges.iter().all(|(one, other)| (one - other).abs() <= SAME_EDGE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::image::Image;

    const WHITE: u32 = 0xFFFF_FFFF;
    const GRAY: u32 = 0xFF80_8080;
    const BLUE: u32 = 0xFF3B_82F6;
    const BLACK: u32 = 0xFF00_0000;

    fn blank(width: i32, height: i32) -> Image {
        Image {
            width,
            height,
            bgra_pixels: vec![WHITE; (width * height) as usize],
        }
    }

    fn found(image: &Image) -> Regions {
        regions(&image.bgra_pixels, image.width)
    }

    fn paint(image: &mut Image, area: Rect, color: u32) {
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                image.bgra_pixels[(y * image.width + x) as usize] = color;
            }
        }
    }

    fn outline(image: &mut Image, area: Rect, color: u32) {
        paint(image, Rect { bottom: area.top + 1, ..area }, color);
        paint(image, Rect { top: area.bottom - 1, ..area }, color);
        paint(image, Rect { right: area.left + 1, ..area }, color);
        paint(image, Rect { left: area.right - 1, ..area }, color);
    }

    #[test]
    fn a_bordered_box_on_a_plain_background_is_one_region() {
        let mut image = blank(80, 60);
        let border = Rect { left: 10, top: 12, right: 50, bottom: 40 };
        outline(&mut image, border, GRAY);

        assert!(found(&image).boxes.iter().any(|area| is_same_box(*area, border)));
    }

    #[test]
    fn a_filled_button_keeps_its_box_around_the_text_inside() {
        let mut image = blank(80, 60);
        let button = Rect { left: 8, top: 20, right: 70, bottom: 44 };
        paint(&mut image, button, BLUE);
        paint(&mut image, Rect { left: 20, top: 28, right: 24, bottom: 36 }, WHITE);
        paint(&mut image, Rect { left: 30, top: 28, right: 34, bottom: 36 }, WHITE);

        assert!(found(&image).boxes.contains(&button));
    }

    #[test]
    fn a_gray_card_a_few_shades_off_its_background_is_a_box() {
        let mut image = Image { bgra_pixels: vec![0xFF18_1818; 80 * 60], ..blank(80, 60) };
        let card = Rect { left: 10, top: 12, right: 60, bottom: 44 };
        paint(&mut image, card, 0xFF1E_1E1E);

        assert!(found(&image).boxes.contains(&card));
    }

    #[test]
    fn a_fill_whose_color_slides_in_one_channel_stays_one_box() {
        let mut image = Image { bgra_pixels: vec![0xFF28_000B; 80 * 60], ..blank(80, 60) };
        let icon = Rect { left: 10, top: 10, right: 40, bottom: 40 };

        for row in 0..icon.height() {
            let band = Rect { top: icon.top + row, bottom: icon.top + row + 1, ..icon };
            paint(&mut image, band, 0xFFFF_E2C8 - 6 * row as u32);
        }

        assert!(found(&image).boxes.contains(&icon));
    }

    #[test]
    fn a_glyph_sized_mark_is_not_a_box() {
        let mut image = blank(80, 60);
        paint(&mut image, Rect { left: 30, top: 30, right: 36, bottom: 40 }, BLACK);

        assert_eq!(found(&image).boxes, vec![Rect { left: 0, top: 0, right: 80, bottom: 60 }]);
    }

    #[test]
    fn marks_close_together_join_into_one_line_and_lines_further_apart_stay_apart() {
        let mut image = blank(120, 60);

        for (top, lefts) in [(10, [10, 16, 22, 34, 40]), (30, [10, 16, 22, 28, 34])] {
            lefts
                .iter()
                .for_each(|left| paint(&mut image, Rect { left: *left, top, right: left + 4, bottom: top + 8 }, BLACK));
        }

        let mut lines = found(&image).lines;
        lines.sort_by_key(|line| line.top);

        assert_eq!(
            lines,
            vec![Rect { left: 10, top: 10, right: 44, bottom: 18 }, Rect { left: 10, top: 30, right: 38, bottom: 38 }]
        );
    }

    #[test]
    fn a_dotted_line_does_not_join_the_lines_beside_it() {
        let mut image = blank(120, 60);
        (4..56).step_by(2).for_each(|y| paint(&mut image, Rect { left: 6, top: y, right: 7, bottom: y + 1 }, BLACK));

        for top in [10, 30] {
            (12..40)
                .step_by(6)
                .for_each(|left| paint(&mut image, Rect { left, top, right: left + 4, bottom: top + 8 }, BLACK));
        }

        assert_eq!(found(&image).lines.len(), 2);
    }

    #[test]
    fn an_outline_and_the_fill_inside_it_count_as_one_box() {
        let mut image = blank(80, 60);
        let card = Rect { left: 10, top: 10, right: 60, bottom: 50 };
        paint(&mut image, card.deflated(1), BLUE);
        outline(&mut image, card, GRAY);

        assert_eq!(found(&image).boxes.iter().filter(|area| is_same_box(**area, card)).count(), 1);
    }

    #[test]
    fn a_box_taller_than_a_band_is_still_one_box() {
        let mut image = blank(80, 400);
        let tall = Rect { left: 10, top: 5, right: 60, bottom: 390 };
        paint(&mut image, tall, BLUE);

        assert!(found(&image).boxes.contains(&tall));
    }

    fn paint_noise(image: &mut Image, area: Rect) {
        let mut seed: u32 = 7;

        for y in area.top..area.bottom {
            for x in area.left..area.right {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                image.bgra_pixels[(y * image.width + x) as usize] = 0xFF00_0000 | (seed >> 8);
            }
        }
    }

    #[test]
    fn a_photo_on_a_plain_page_is_one_box_and_hides_the_pieces_inside_it() {
        let mut image = Image { bgra_pixels: vec![0xFF0F_0F0F; 240 * 180], ..blank(240, 180) };
        let photo = Rect { left: 20, top: 20, right: 180, bottom: 140 };
        paint_noise(&mut image, photo);
        paint(&mut image, Rect { left: 40, top: 40, right: 90, bottom: 80 }, BLUE);

        let boxes = found(&image).boxes;

        assert!(boxes.contains(&photo));
        assert!(!boxes.iter().any(|area| *area != photo && photo.union(*area) == photo));
    }

    #[test]
    fn a_card_with_a_plain_inside_keeps_the_pieces_inside_it() {
        let mut image = Image { bgra_pixels: vec![0xFFF3_F4F6; 240 * 180], ..blank(240, 180) };
        let card = Rect { left: 20, top: 20, right: 200, bottom: 150 };
        let button = Rect { left: 40, top: 40, right: 110, bottom: 70 };
        paint(&mut image, card, WHITE);
        outline(&mut image, card, GRAY);
        paint(&mut image, button, BLUE);

        assert!(found(&image).boxes.contains(&button));
    }

    #[test]
    fn a_line_alone_in_its_box_is_told_by_the_box_and_lines_sharing_one_stay() {
        let button = Rect { left: 0, top: 0, right: 60, bottom: 24 };
        let card = Rect { left: 0, top: 40, right: 200, bottom: 120 };
        let label = Rect { left: 10, top: 6, right: 50, bottom: 16 };
        let title = Rect { left: 10, top: 50, right: 90, bottom: 60 };
        let body = Rect { left: 10, top: 70, right: 150, bottom: 80 };
        let regions = Regions { boxes: vec![button, card], lines: vec![body, label, title] };

        assert_eq!(regions.elements(), vec![button, card, title, body]);
    }
}
