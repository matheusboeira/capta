use std::{collections::HashMap, ops::Range, thread};

use super::{
    elements::{Element, elements},
    geometry::Rect,
    groups::groups,
};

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
const GROWN_ROWS: usize = LINE_GAP + 1;
const LARGEST_SPECK: i32 = 2;
const SAME_EDGE: i32 = 2;
const FILLED_PERCENT: i64 = 80;
const MOST_BANDS: usize = 8;
const FEWEST_BAND_ROWS: usize = 64;
const NO_SLOT: u32 = u32::MAX;
const EQUAL_CHUNK: usize = 16;
const PAPER: u8 = 0;
const SPECK: u8 = 1;
const INK: u8 = 2;
const GROUND: u8 = 0;
const FIGURE: u8 = 1;
const BACKDROP_SHARE: i64 = 16;
const GROUND_SHARE: i64 = 16;
const LONG_RUN: usize = 32;
const SOLID_PERCENT: i64 = 95;
const DOMINANT_PERCENT: i64 = 50;
const BUSY_PERCENT: i64 = 15;
const SHORT_RUN: u32 = 3;
const COARSE_SHIFT: u32 = 3;
const COARSE_BITS: u32 = 5;
const COARSE_COLORS: usize = 1 << (3 * COARSE_BITS);
const SHADE_TOLERANCE: u32 = 1;
const FAINT_STEP: u32 = 3;
const CLEAR_SIDE_PERCENT: usize = 80;
const SIDE_ENDS_SHARE: i32 = 8;

pub struct Regions {
    pub boxes: Vec<Rect>,
    pub lines: Vec<Rect>,
    pub screen: Rect,
}

impl Regions {
    pub fn elements(self) -> Vec<Element> {
        let groups = groups(&self.boxes, &self.lines);
        let mut lines = self.lines;
        lines.sort_unstable_by_key(|line| line.top);
        let is_told = told_by_their_box(&self.boxes, &lines);
        let kept = lines.into_iter().zip(is_told).filter(|(_, is_told)| !is_told).map(|(line, _)| line);

        elements(&self.boxes, kept.chain(groups).collect(), self.screen)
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

    fn add_row(&mut self, pixels: &[T], y: i32, is_alike: impl Fn(T, T) -> bool + Copy)
    where
        T: PartialEq,
    {
        self.add_runs(pixels, y, 0..pixels.len(), is_alike);
        self.end_row();
    }

    fn add_runs(&mut self, pixels: &[T], y: i32, columns: Range<usize>, is_alike: impl Fn(T, T) -> bool + Copy)
    where
        T: PartialEq,
    {
        let mut left = columns.start;

        while left < columns.end {
            let right = run_end(&pixels[..columns.end], left, is_alike);
            self.add_run(left..right, y, pixels[left]);
            left = right;
        }
    }

    fn add_run(&mut self, columns: Range<usize>, y: i32, value: T) {
        let label = self.parents.len() as u32;
        self.parents.push(label);
        self.areas.push(Rect {
            left: columns.start as i32,
            top: y,
            right: columns.end as i32,
            bottom: y + 1,
        });
        self.values.push(value);
        self.runs.push(Run { left: columns.start as u32, right: columns.end as u32, label });
    }

    fn end_row(&mut self) {
        self.row_starts.push(self.runs.len());
    }

    fn join_rows(
        &mut self,
        (upper, lower): (Range<usize>, Range<usize>),
        is_touching: impl Fn(&[T], (Run, Run), Range<usize>) -> bool,
    ) {
        let (mut top, mut bottom) = (upper.start, lower.start);

        while top < upper.end && bottom < lower.end {
            let (over, under) = (self.runs[top], self.runs[bottom]);
            let overlap = over.left.max(under.left) as usize..over.right.min(under.right) as usize;

            if is_touching(&self.values, (over, under), overlap) {
                self.join(over.label, under.label);
            }

            let is_over_done = over.right <= under.right;
            top += usize::from(is_over_done);
            bottom += usize::from(!is_over_done);
        }
    }

    fn join_alike_runs(&mut self, row: usize)
    where
        T: PartialEq,
    {
        if row == 0 {
            return;
        }

        let rows = (self.row_runs(row - 1), self.row_runs(row));
        let is_alike =
            |values: &[T], (over, under): (Run, Run)| values[over.label as usize] == values[under.label as usize];
        self.join_rows(rows, |values, runs, overlap| !overlap.is_empty() && is_alike(values, runs));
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

    fn joined(parts: Vec<Labeling<T>>) -> Labeling<T>
    where
        T: Send + Sync,
    {
        let mut whole = Labeling::with_room_for(&parts);

        let offsets = parts.iter().scan(0, |labels, part| {
            let offset = *labels;
            *labels += part.parents.len();

            Some(offset)
        });

        let shifted: Vec<(&Labeling<T>, usize)> = parts.iter().zip(offsets).collect();
        let Labeling { parents, areas, values, runs, row_starts } = &mut whole;

        thread::scope(|scope| {
            scope.spawn(|| shifted.iter().for_each(|(part, offset)| part.shift_parents(*offset, parents)));
            scope.spawn(|| shifted.iter().for_each(|(part, _)| areas.extend_from_slice(&part.areas)));
            scope.spawn(|| shifted.iter().for_each(|(part, _)| values.extend_from_slice(&part.values)));
            shifted.iter().for_each(|(part, offset)| part.shift_runs(*offset, runs));
        });

        shifted
            .iter()
            .for_each(|(part, offset)| row_starts.extend(part.row_starts[1..].iter().map(|start| start + offset)));

        whole
    }

    fn shift_parents(&self, offset: usize, parents: &mut Vec<u32>) {
        parents.extend(self.parents.iter().map(|parent| parent + offset as u32));
    }

    fn shift_runs(&self, offset: usize, runs: &mut Vec<Run>) {
        runs.extend(self.runs.iter().map(|run| Run { label: run.label + offset as u32, ..*run }));
    }

    fn clipped(&self, row: usize, columns: &Range<usize>, is_counted: impl Fn(&Run) -> bool) -> i64 {
        let runs = &self.runs[self.row_runs(row)];
        let first = runs.partition_point(|run| run.right as usize <= columns.start);
        let overlapping = runs[first..].iter().take_while(|run| (run.left as usize) < columns.end);
        let counted = overlapping.filter(|run| is_counted(run));
        let clipped = counted.map(|run| (run.right as usize).min(columns.end) - (run.left as usize).max(columns.start));

        clipped.sum::<usize>() as i64
    }

    fn roots(&mut self) -> Vec<u32> {
        (0..self.parents.len() as u32).map(|label| self.root(label)).collect()
    }
}

pub fn regions(pixels: &[u32], width: i32) -> Regions {
    let width = width.max(1) as usize;
    let mut colors = label(pixels, width);
    let roots = colors.roots();
    let is_box = filled_labels(&colors, &roots, |label| is_large_enough(&colors.areas[label]), Rect::pixel_count);
    let marking = Marking { colors: &colors, roots: &roots, is_box: &is_box, width };

    let (pictures, lines) = thread::scope(|scope| {
        let pictures = scope.spawn(|| pictures(&colors, &roots, (pixels, width)));
        let lines = marking.lines(pixels.len() / width);

        (pictures.join().unwrap_or_default(), lines)
    });

    let photos: Vec<Rect> = pictures.iter().filter(|picture| picture.is_photo).map(|picture| picture.area).collect();

    let room = Room {
        colors: &colors,
        may_hold_a_box: roots.iter().map(|root| is_large_enough(&colors.areas[*root as usize])).collect(),
        cuts: photos.iter().chain(&lines).copied().collect(),
    };

    let faint = faint_boxes(&room, (pixels, width));
    let boxes: Vec<Rect> = (0..roots.len()).filter(|label| is_box[*label]).map(|label| colors.areas[label]).collect();
    let others = pictures.iter().map(|picture| picture.area).chain(faint);
    let boxes = others.fold(boxes, with_new_box);
    let boxes: Vec<Rect> = boxes.into_iter().filter(|area| !is_inside_any(*area, &photos)).collect();
    let lines = lines.into_iter().filter(|line| !is_inside_any(*line, &photos));

    let screen = Rect {
        left: 0,
        top: 0,
        right: width as i32,
        bottom: (pixels.len() / width) as i32,
    };

    Regions {
        boxes: distinct(boxes),
        lines: distinct(lines.collect()),
        screen,
    }
}

fn is_inside_any(area: Rect, photos: &[Rect]) -> bool {
    photos.iter().any(|photo| *photo != area && photo.union(area) == *photo)
}

fn with_new_box(mut known: Vec<Rect>, area: Rect) -> Vec<Rect> {
    if !known.iter().any(|other| is_same_box(*other, area)) {
        known.push(area);
    }

    known
}

fn label(pixels: &[u32], width: usize) -> Labeling<u32> {
    label_alike(pixels, width, is_similar)
}

fn label_alike(pixels: &[u32], width: usize, is_alike: impl Fn(u32, u32) -> bool + Copy + Sync) -> Labeling<u32> {
    let bands = bands_of(pixels.len() / width);
    let band_pixels = |rows: &Range<usize>| &pixels[rows.start * width..rows.end * width];
    let parts = in_parallel(&bands, |rows| label_band(band_pixels(&rows), width, rows.start, is_alike));

    stitched(parts, &bands, |whole, row| join_to_row_above(whole, pixels, (width, row, row), is_alike))
}

struct Room<'a> {
    colors: &'a Labeling<u32>,
    may_hold_a_box: Vec<bool>,
    cuts: Vec<Rect>,
}

impl Room<'_> {
    fn uncut_pixels(&self, area: Rect) -> i64 {
        let cut = self.cuts.iter().filter_map(|cut| cut.intersection(area)).map(Rect::pixel_count).sum::<i64>();

        (area.pixel_count() - cut).max(1)
    }

    fn cuts_in(&self, rows: &Range<usize>) -> Vec<Rect> {
        let is_crossing = |cut: &&Rect| cut.top < rows.end as i32 && cut.bottom > rows.start as i32;

        self.cuts.iter().filter(is_crossing).copied().collect()
    }

    fn spans_in(&self, row: usize, cuts: &[Rect]) -> Vec<Range<usize>> {
        let runs =
            self.colors.runs[self.colors.row_runs(row)].iter().filter(|run| self.may_hold_a_box[run.label as usize]);

        let crossing = cuts.iter().filter(|cut| (cut.top..cut.bottom).contains(&(row as i32)));
        let mut cuts: Vec<Range<usize>> = crossing.map(|cut| cut.left as usize..cut.right as usize).collect();
        cuts.sort_unstable_by_key(|cut| cut.start);
        let spans = runs.map(|run| run.left as usize..run.right as usize);

        spans.flat_map(|span| outside(span, &cuts)).collect()
    }
}

fn outside(span: Range<usize>, cuts: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut kept = Vec::new();
    let mut start = span.start;

    for cut in cuts.iter().filter(|cut| cut.start < span.end && cut.end > span.start) {
        if cut.start > start {
            kept.push(start..cut.start);
        }

        start = start.max(cut.end);
    }

    if start < span.end {
        kept.push(start..span.end);
    }

    kept
}

fn faint_boxes(room: &Room, (pixels, width): (&[u32], usize)) -> Vec<Rect> {
    let mut shades = label_shades(room, (pixels, width));
    let roots = shades.roots();

    let is_box =
        filled_labels(&shades, &roots, |label| is_large_enough(&shades.areas[label]), |area| room.uncut_pixels(area));

    let filled = (0..roots.len()).filter(|label| is_box[*label]).map(|label| shades.areas[label]);

    let image = Shades {
        pixels,
        width: width as i32,
        height: (pixels.len() / width) as i32,
    };

    filled.filter(|area| image.has_clear_sides(*area)).collect()
}

fn label_shades(room: &Room, (pixels, width): (&[u32], usize)) -> Labeling<u32> {
    let bands = bands_of(pixels.len() / width);
    let parts = in_parallel(&bands, |rows| shades_in_band(room, (pixels, width), rows));

    stitched(parts, &bands, |whole, row| join_to_row_above(whole, pixels, (width, row, row), is_same_shade))
}

fn shades_in_band(room: &Room, (pixels, width): (&[u32], usize), rows: Range<usize>) -> Labeling<u32> {
    let mut labeling = Labeling::new();
    let cuts = room.cuts_in(&rows);

    for (row, y) in rows.enumerate() {
        let line = &pixels[y * width..(y + 1) * width];
        let spans = room.spans_in(y, &cuts);
        spans.into_iter().for_each(|span| labeling.add_runs(line, y as i32, span, is_same_shade));
        labeling.end_row();
        join_to_row_above(&mut labeling, pixels, (width, row, y), is_same_shade);
    }

    labeling
}

struct Shades<'a> {
    pixels: &'a [u32],
    width: i32,
    height: i32,
}

impl Shades<'_> {
    fn has_clear_sides(&self, area: Rect) -> bool {
        let columns = || without_ends(area.left, area.right);
        let rows = || without_ends(area.top, area.bottom);

        self.is_clear(columns().map(|x| ((x, area.top), (x, area.top - 1))))
            && self.is_clear(columns().map(|x| ((x, area.bottom - 1), (x, area.bottom))))
            && self.is_clear(rows().map(|y| ((area.left, y), (area.left - 1, y))))
            && self.is_clear(rows().map(|y| ((area.right - 1, y), (area.right, y))))
    }

    fn is_clear(&self, side: impl Iterator<Item = ((i32, i32), (i32, i32))>) -> bool {
        let steps: Vec<bool> = side.map(|(inside, outside)| self.is_step(inside, outside)).collect();
        let clear = steps.iter().filter(|is_step| **is_step).count();

        clear * 100 >= steps.len() * CLEAR_SIDE_PERCENT
    }

    fn is_step(&self, inside: (i32, i32), outside: (i32, i32)) -> bool {
        let Some(beyond) = self.at(outside) else {
            return true;
        };

        self.at(inside).is_some_and(|within| difference(within, beyond) >= FAINT_STEP)
    }

    fn at(&self, (x, y): (i32, i32)) -> Option<u32> {
        let is_on_screen = (0..self.width).contains(&x) && (0..self.height).contains(&y);

        is_on_screen.then(|| self.pixels[(y * self.width + x) as usize])
    }
}

fn without_ends(start: i32, end: i32) -> Range<i32> {
    let end_size = (end - start) / SIDE_ENDS_SHARE;

    start + end_size..end - end_size
}

fn difference(first: u32, second: u32) -> u32 {
    COLOR_SHIFTS.map(|shift| ((first >> shift) & CHANNEL).abs_diff((second >> shift) & CHANNEL)).iter().sum()
}

fn is_same_shade(first: u32, second: u32) -> bool {
    COLOR_SHIFTS
        .iter()
        .all(|shift| ((first >> shift) & CHANNEL).abs_diff((second >> shift) & CHANNEL) <= SHADE_TOLERANCE)
}

fn label_drawn<P: FnMut(usize, &mut [u8])>(
    width: usize,
    height: usize,
    painter: impl Fn(usize) -> P + Sync,
) -> Labeling<u8> {
    let bands = bands_of(height);
    let parts = in_parallel(&bands, |rows| label_painted(width, rows.clone(), painter(rows.start)));

    stitched(parts, &bands, |whole, row| whole.join_alike_runs(row))
}

fn label_painted(width: usize, rows: Range<usize>, mut paint: impl FnMut(usize, &mut [u8])) -> Labeling<u8> {
    let mut labeling = Labeling::new();
    let mut line = vec![u8::default(); width];

    for (row, y) in rows.enumerate() {
        paint(y, &mut line);
        labeling.add_row(&line, y as i32, is_same);
        labeling.join_alike_runs(row);
    }

    labeling
}

fn stitched<T: Copy + Send + Sync>(
    parts: Vec<Labeling<T>>,
    bands: &[Range<usize>],
    join_to_row_above: impl Fn(&mut Labeling<T>, usize),
) -> Labeling<T> {
    let mut whole = Labeling::joined(parts);
    bands.iter().for_each(|rows| join_to_row_above(&mut whole, rows.start));

    whole
}

fn label_band<T: Copy + PartialEq>(
    band: &[T],
    width: usize,
    first_row: usize,
    is_alike: impl Fn(T, T) -> bool + Copy,
) -> Labeling<T> {
    let mut labeling = Labeling::new();

    for (row, pixels) in band.chunks(width).enumerate() {
        labeling.add_row(pixels, (first_row + row) as i32, is_alike);
        join_to_row_above(&mut labeling, band, (width, row, row), is_alike);
    }

    labeling
}

fn run_end<T: Copy + PartialEq>(pixels: &[T], left: usize, is_alike: impl Fn(T, T) -> bool) -> usize {
    let first = pixels[left];
    let mut right = left + 1;

    loop {
        right += equal_count(&pixels[right..], first);

        if right == pixels.len() || !is_alike(first, pixels[right]) {
            return right;
        }

        right += 1;
    }
}

fn equal_count<T: Copy + PartialEq>(pixels: &[T], value: T) -> usize {
    if pixels.first() != Some(&value) {
        return 0;
    }

    let is_all_equal = |chunk: &&[T; EQUAL_CHUNK]| chunk.iter().fold(true, |all, pixel| all & (*pixel == value));
    let whole = pixels.as_chunks::<EQUAL_CHUNK>().0.iter().take_while(is_all_equal).count() * EQUAL_CHUNK;
    let rest = &pixels[whole..];

    whole + rest.iter().position(|pixel| *pixel != value).unwrap_or(rest.len())
}

fn join_to_row_above<T: Copy + PartialEq>(
    labeling: &mut Labeling<T>,
    pixels: &[T],
    (width, row, y): (usize, usize, usize),
    is_alike: impl Fn(T, T) -> bool + Copy,
) {
    if row == 0 {
        return;
    }

    let rows = (labeling.row_runs(row - 1), labeling.row_runs(row));
    let above = &pixels[(y - 1) * width..y * width];
    let below = &pixels[y * width..(y + 1) * width];
    labeling.join_rows(rows, |_, _, mut overlap| overlap.any(|x| above[x] == below[x] || is_alike(above[x], below[x])));
}

fn in_parallel<R: Send>(ranges: &[Range<usize>], work: impl Fn(Range<usize>) -> R + Sync) -> Vec<R> {
    let Some((first, rest)) = ranges.split_first() else {
        return Vec::new();
    };

    let work = &work;

    thread::scope(|scope| {
        let workers: Vec<_> = rest.iter().map(|range| scope.spawn(move || work(range.clone()))).collect();
        let first = work(first.clone());

        std::iter::once(first).chain(workers.into_iter().filter_map(|worker| worker.join().ok())).collect()
    })
}

fn bands_of(height: usize) -> Vec<Range<usize>> {
    shares_of(height, height / FEWEST_BAND_ROWS)
}

fn shares_of(length: usize, most: usize) -> Vec<Range<usize>> {
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let size = length.div_ceil(most.clamp(1, MOST_BANDS.min(cores))).max(1);

    (0..length).step_by(size).map(|start| start..(start + size).min(length)).collect()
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

fn filled_labels<T: Copy>(
    labeling: &Labeling<T>,
    roots: &[u32],
    is_candidate: impl Fn(usize) -> bool,
    room: impl Fn(Rect) -> i64,
) -> Vec<bool> {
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
    let filled = candidates.iter().zip(&spans).filter(|(label, span)| is_filled(room(labeling.areas[**label]), span));
    filled.for_each(|(label, _)| is_filled_root[*label] = true);

    is_filled_root
}

struct Picture {
    area: Rect,
    is_photo: bool,
}

fn pictures(colors: &Labeling<u32>, roots: &[u32], (pixels, width): (&[u32], usize)) -> Vec<Picture> {
    let grounds = grounds_of(colors, roots, (pixels, width));
    let backdrop = Backdrop { colors, roots, grounds: &grounds, pixels, width };
    let height = pixels.len() / width;
    let mut figures = label_drawn(width, height, |_| |row, line: &mut [u8]| backdrop.paint(row, line));
    let roots = figures.roots();
    let is_picture_sized = |label: usize| figures.values[label] == FIGURE && is_picture_sized(&figures.areas[label]);
    let is_picture = filled_labels(&figures, &roots, is_picture_sized, Rect::pixel_count);
    let areas: Vec<Rect> =
        (0..roots.len()).filter(|label| is_picture[*label]).map(|label| figures.areas[label]).collect();
    let photos = Scene { colors, figures: &figures, pixels, width }.photos_among(&areas);

    areas.iter().zip(photos).map(|(area, is_photo)| Picture { area: *area, is_photo }).collect()
}

struct Scene<'a> {
    colors: &'a Labeling<u32>,
    figures: &'a Labeling<u8>,
    pixels: &'a [u32],
    width: usize,
}

impl Scene<'_> {
    fn photos_among(&self, areas: &[Rect]) -> Vec<bool> {
        let photos_in = |share: Range<usize>| -> Vec<bool> {
            let mut counts = vec![0; COARSE_COLORS];

            areas[share].iter().map(|area| self.is_photo(*area, &mut counts)).collect()
        };

        in_parallel(&shares_of(areas.len(), areas.len()), photos_in).concat()
    }

    fn is_photo(&self, area: Rect, counts: &mut [u32]) -> bool {
        let pixels = area.pixel_count();
        let rows = area.top as usize..area.bottom as usize;
        let columns = area.left as usize..area.right as usize;
        let is_standing = |run: &Run| self.figures.values[run.label as usize] == FIGURE;
        let solid: i64 = rows.clone().map(|row| self.figures.clipped(row, &columns, is_standing)).sum();

        if solid * 100 < pixels * SOLID_PERCENT {
            return false;
        }

        let is_short = |run: &Run| run.right - run.left <= SHORT_RUN;
        let busy: i64 = rows.clone().map(|row| self.colors.clipped(row, &columns, is_short)).sum();

        busy * 100 >= pixels * BUSY_PERCENT
            && self.dominant_color_pixels(rows, columns, counts) * 100 < pixels * DOMINANT_PERCENT
    }

    fn dominant_color_pixels(&self, rows: Range<usize>, columns: Range<usize>, counts: &mut [u32]) -> i64 {
        counts.fill(0);
        let in_area = rows.flat_map(|row| self.pixels[row * self.width..][columns.clone()].iter());
        in_area.for_each(|pixel| counts[coarse(*pixel)] += 1);

        counts.iter().max().map_or(0, |most| i64::from(*most))
    }
}

fn coarse(pixel: u32) -> usize {
    let channels = COLOR_SHIFTS.map(|shift| ((pixel >> shift) & CHANNEL) >> COARSE_SHIFT);

    channels.iter().fold(0, |index, channel| (index << COARSE_BITS) | *channel as usize)
}

struct Backdrop<'a> {
    colors: &'a Labeling<u32>,
    roots: &'a [u32],
    grounds: &'a [Ground],
    pixels: &'a [u32],
    width: usize,
}

struct Ground {
    root: u32,
    colors: Vec<u32>,
}

fn grounds_of(colors: &Labeling<u32>, roots: &[u32], (pixels, width): (&[u32], usize)) -> Vec<Ground> {
    let bands = bands_of(colors.row_starts.len() - 1);
    let parts = in_parallel(&bands, |rows| Census::of(colors, roots, (pixels, width), rows));

    parts.into_iter().fold(Census::default(), Census::merged).grounds(screen_size(colors, width))
}

fn screen_size(colors: &Labeling<u32>, width: usize) -> i64 {
    (width * (colors.row_starts.len() - 1)) as i64
}

fn is_backdrop_sized(size: i64, screen: i64) -> bool {
    size * BACKDROP_SHARE >= screen
}

#[derive(Default)]
struct Census {
    roots: Vec<u32>,
    sizes: Vec<i64>,
    flat: HashMap<(u32, u32), i64>,
}

impl Census {
    fn of(colors: &Labeling<u32>, roots: &[u32], (pixels, width): (&[u32], usize), rows: Range<usize>) -> Census {
        let screen = screen_size(colors, width);
        let mut census = Census::default();

        for row in rows {
            for run in &colors.runs[colors.row_runs(row)] {
                let root = roots[run.label as usize];

                if is_backdrop_sized(colors.areas[root as usize].pixel_count(), screen) {
                    census.count(root, &pixels[row * width..][run.left as usize..run.right as usize]);
                }
            }
        }

        census
    }

    fn count(&mut self, root: u32, span: &[u32]) {
        let slot = self.slot_of(root);
        self.sizes[slot] += span.len() as i64;

        if span.len() >= LONG_RUN && span.iter().all(|pixel| *pixel == span[0]) {
            *self.flat.entry((root, span[0])).or_default() += span.len() as i64;
        }
    }

    fn slot_of(&mut self, root: u32) -> usize {
        if let Some(slot) = self.roots.iter().position(|known| *known == root) {
            return slot;
        }

        self.roots.push(root);
        self.sizes.push(0);

        self.roots.len() - 1
    }

    fn merged(mut self, other: Census) -> Census {
        for (root, size) in other.roots.iter().zip(other.sizes) {
            let slot = self.slot_of(*root);
            self.sizes[slot] += size;
        }

        other.flat.into_iter().for_each(|(key, total)| *self.flat.entry(key).or_default() += total);

        self
    }

    fn grounds(&self, screen: i64) -> Vec<Ground> {
        let backdrops = self.roots.iter().zip(&self.sizes).filter(|(_, size)| is_backdrop_sized(**size, screen));

        backdrops.map(|(root, size)| Ground { root: *root, colors: self.covering(*root, *size) }).collect()
    }

    fn covering(&self, root: u32, size: i64) -> Vec<u32> {
        let ground = self.flat.iter().filter(|((owner, _), total)| *owner == root && **total * GROUND_SHARE >= size);

        ground.map(|((_, color), _)| *color).collect()
    }
}

impl Backdrop<'_> {
    fn paint(&self, row: usize, line: &mut [u8]) {
        let colors_in_row = &self.pixels[row * self.width..(row + 1) * self.width];
        line.fill(FIGURE);

        for run in &self.colors.runs[self.colors.row_runs(row)] {
            let root = self.roots[run.label as usize];

            let Some(ground) = self.grounds.iter().find(|ground| ground.root == root) else {
                continue;
            };

            let mut left = run.left as usize;

            for stretch in colors_in_row[left..run.right as usize].chunk_by(|one, other| one == other) {
                if ground.colors.contains(&stretch[0]) {
                    line[left..left + stretch.len()].fill(GROUND);
                }

                left += stretch.len();
            }
        }
    }
}

fn is_picture_sized(area: &Rect) -> bool {
    area.width() > TALLEST_LINE_HEIGHT && area.height() > TALLEST_LINE_HEIGHT
}

fn is_filled(room: i64, span: &RowSpan) -> bool {
    span.filled() * 100 >= room * FILLED_PERCENT
}

struct Marking<'a> {
    colors: &'a Labeling<u32>,
    roots: &'a [u32],
    is_box: &'a [bool],
    width: usize,
}

impl Marking<'_> {
    fn lines(&self, height: usize) -> Vec<Rect> {
        let mut inked = label_drawn(self.width, height, |first_row| self.painter(first_row));
        let roots = inked.roots();
        let is_inked_root = |label: &usize| roots[*label] as usize == *label && inked.values[*label] == INK;
        let lines = (0..roots.len()).filter(is_inked_root).map(|label| without_line_gap(inked.areas[label]));

        lines.filter(is_a_line).collect()
    }

    fn painter(&self, first_row: usize) -> impl FnMut(usize, &mut [u8]) {
        let mut recent = vec![PAPER; GROWN_ROWS * self.width];
        (first_row.saturating_sub(LINE_GAP)..first_row).for_each(|row| self.mark(row, &mut recent));

        move |row, line| {
            self.mark(row, &mut recent);
            let (first, rest) = recent.split_at(self.width);
            let (second, third) = rest.split_at(self.width);
            let sources = first.iter().zip(second).zip(third);
            let is_inked = |((one, two), three): ((&u8, &u8), &u8)| (*one == INK) | (*two == INK) | (*three == INK);
            line.iter_mut().zip(sources).for_each(|(pixel, marks)| *pixel = if is_inked(marks) { INK } else { PAPER });
        }
    }

    fn mark(&self, row: usize, recent: &mut [u8]) {
        let slot = row % GROWN_ROWS;
        let line = &mut recent[slot * self.width..(slot + 1) * self.width];

        let mut last_mark: Option<usize> = None;

        for run in &self.colors.runs[self.colors.row_runs(row)] {
            let root = self.roots[run.label as usize] as usize;
            let (left, right) = (run.left as usize, run.right as usize);
            let mark = mark_of(&self.colors.areas[root], self.is_box[root]);
            line[left..right].fill(mark);

            if mark != PAPER {
                let joined = last_mark.filter(|previous| left - previous - 1 <= WORD_GAP).unwrap_or(left);
                line[joined..right].fill(if right - joined > 1 { INK } else { mark });
                last_mark = Some(right - 1);
            }
        }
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

fn is_same(first: u8, second: u8) -> bool {
    first == second
}

fn is_similar(first: u32, second: u32) -> bool {
    first == second || is_near(first, second)
}

fn is_near(first: u32, second: u32) -> bool {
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
    fn many_pictures_are_shared_among_a_few_threads_without_losing_any() {
        let shares = shares_of(641, 641);

        assert!(shares.len() <= MOST_BANDS);
        assert_eq!(shares.into_iter().flatten().collect::<Vec<usize>>(), (0..641).collect::<Vec<usize>>());
        assert_eq!(shares_of(0, 0), []);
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
    fn a_button_too_faint_to_tell_from_its_background_by_color_is_found_by_its_sides() {
        let mut image = Image { bgra_pixels: vec![0xFF1C_1C1C; 300 * 200], ..blank(300, 200) };
        let button = Rect { left: 40, top: 40, right: 180, bottom: 72 };
        paint(&mut image, button, 0xFF20_2020);

        assert!(found(&image).boxes.contains(&button));
    }

    #[test]
    fn a_gradient_never_splits_into_faint_boxes() {
        let mut image = blank(300, 200);

        for row in 0..image.height {
            let shade = 0x40 + (row / 3) as u32;

            paint(
                &mut image,
                Rect { left: 0, top: row, right: 300, bottom: row + 1 },
                0xFF00_0000 | (shade * 0x01_0101),
            );
        }

        assert!(found(&image).boxes.iter().all(|area| area.width() == image.width && area.height() == image.height));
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

    #[test]
    fn a_line_crossing_from_one_band_into_the_next_is_one_line() {
        let mut image = blank(120, 400);
        let seam = bands_of(400).get(1).map_or(200, |band| band.start as i32);

        for left in [10, 16, 22] {
            paint(&mut image, Rect { left, top: seam - 8, right: left + 4, bottom: seam }, BLACK);
        }

        assert_eq!(found(&image).lines, vec![Rect { left: 10, top: seam - 8, right: 26, bottom: seam }]);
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
        let screen = Rect { left: 0, top: 0, right: 800, bottom: 600 };
        let regions = Regions {
            boxes: vec![button, card],
            lines: vec![body, label, title],
            screen,
        };

        let areas: Vec<Rect> = regions.elements().iter().map(|element| element.area).collect();

        assert_eq!(areas, vec![button, card, title, body]);
    }
}
