use super::{geometry::Size, image::Image};

const COLOR_BITS: u32 = 0x00FF_FFFF;
const HASH_START: u64 = 0xCBF2_9CE4_8422_2325;
const HASH_PRIME: u64 = 0x0000_0100_0000_01B3;
const HASH_LANES: usize = 4;
const SMALLEST_OVERLAP_SHARE: usize = 4;
const TOLERATED_MISMATCH_SHARE: usize = 4;
const IGNORED_RIGHT_EDGE: usize = 40;
const SMALLEST_BAND: usize = 16;
const TAKING_LINE_SHARE: usize = 2;
const SAMPLES: usize = 2;
const OPAQUE: u32 = 0xFF00_0000;
const CHANNEL: u32 = 0xFF;
const CHANNEL_SHIFTS: [u32; 3] = [0, 8, 16];
const SAMPLED: u32 = (SAMPLES * SAMPLES) as u32;
const PAIRED_LANES: usize = 2 * HASH_LANES;
const HIGH_HALF: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Moved,
    Still,
    Lost,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Down,
    Up,
    Both,
}

pub struct Strip {
    width: i32,
    frame_height: usize,
    middle: usize,
    limit: usize,
    way: Way,
    origin: isize,
    above: Vec<u32>,
    below: Vec<u32>,
    view: isize,
    highest: isize,
    lowest: isize,
    head: Option<Vec<u32>>,
    tail: Option<Vec<u32>>,
    last: Vec<u32>,
    spare: Vec<u32>,
    last_rows: Vec<u64>,
    shift: isize,
}

struct Band {
    top: usize,
    bottom: usize,
}

impl Strip {
    pub fn new(first: Image, limit: i32, way: Way) -> Strip {
        let frame_height = first.height.max(0) as usize;
        let middle = frame_height / TAKING_LINE_SHARE;

        Strip {
            width: first.width,
            frame_height,
            middle,
            limit: limit.max(first.height) as usize,
            way,
            origin: middle as isize,
            above: Vec::new(),
            below: Vec::new(),
            view: 0,
            highest: 0,
            lowest: 0,
            head: None,
            tail: None,
            last_rows: row_hashes(&first),
            last: first.bgra_pixels,
            spare: Vec::new(),
            shift: 0,
        }
    }

    pub fn height(&self) -> i32 {
        (self.lowest + self.frame_height as isize - self.highest) as i32
    }

    pub fn frame_height(&self) -> i32 {
        self.frame_height as i32
    }

    pub fn newest_top(&self) -> i32 {
        (self.view - self.highest) as i32
    }

    pub fn add(&mut self, frame: Image) -> Progress {
        if frame.width != self.width || frame.height as usize != self.frame_height {
            return Progress::Lost;
        }

        let rows = row_hashes(&frame);
        let band = self.moving_band(&rows);

        let shift_of = |band: &Band| {
            self.best_shift(&rows, band).or_else(|| self.best_shift(&rows, &self.with_the_blank_around(band)))
        };

        let Some(shift) = band.as_ref().map_or(Some(0), shift_of) else {
            return Progress::Lost;
        };

        let view = self.view + shift;
        let (highest, lowest) = (self.highest.min(view), self.lowest.max(view));

        if (lowest + self.frame_height as isize - highest) as usize > self.limit {
            return Progress::Full;
        }

        let stills = band.map_or((0, 0), |band| (band.top, self.frame_height - band.bottom));
        self.keep_the_ends(view);
        self.settle(&frame.bgra_pixels, view, stills);
        (self.view, self.highest, self.lowest) = (view, highest, lowest);
        self.spare = std::mem::replace(&mut self.last, frame.bgra_pixels);
        self.last_rows = rows;

        if shift == 0 {
            return Progress::Still;
        }

        self.shift = shift;

        Progress::Moved
    }

    pub fn shrunk(&self, size: Size) -> Image {
        let (width, height) = (self.width.max(1) as usize, self.height().max(1) as usize);
        let (columns, rows) = (size.width.max(1) as usize, size.height.max(1) as usize);
        let (across, down) = (spots(columns, width), spots(rows, height));
        let (across, ends) = (&across, (self.lo(), self.hi()));

        let shrunk_row = |pair: &[usize]| {
            let lines: [&[u32]; SAMPLES] =
                std::array::from_fn(|part| self.row(self.highest + pair[part] as isize, ends));
            across.chunks(SAMPLES).map(move |xs| averaged(lines.iter().flat_map(|line| xs.iter().map(|x| line[*x]))))
        };

        Image {
            width: columns as i32,
            height: rows as i32,
            bgra_pixels: down.chunks(SAMPLES).flat_map(shrunk_row).collect(),
        }
    }

    pub fn spare(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.spare)
    }

    pub fn into_image(self) -> Image {
        let rows = self.highest..self.lowest + self.frame_height as isize;

        Image {
            width: self.width,
            height: self.height(),
            bgra_pixels: rows.flat_map(|row| self.row(row, (self.lo(), self.hi())).iter().copied()).collect(),
        }
    }

    fn lo(&self) -> isize {
        self.origin - self.settled_rows(&self.above)
    }

    fn hi(&self) -> isize {
        self.origin + self.settled_rows(&self.below)
    }

    fn settled_rows(&self, pixels: &[u32]) -> isize {
        (pixels.len() / self.width.max(1) as usize) as isize
    }

    fn row(&self, page_row: isize, (lo, hi): (isize, isize)) -> &[u32] {
        match (page_row < lo, page_row < hi) {
            (true, _) => line(self.head.as_deref().unwrap_or(&self.last), self.width, page_row - self.highest),
            (false, true) if page_row < self.origin => line(&self.above, self.width, self.origin - 1 - page_row),
            (false, true) => line(&self.below, self.width, page_row - self.origin),
            (false, false) => match &self.tail {
                Some(tail) => line(tail, self.width, page_row - hi),
                None => line(&self.last, self.width, page_row - self.lowest),
            },
        }
    }

    fn keep_the_ends(&mut self, view: isize) {
        let (lo, hi, height) = (self.lo(), self.hi(), self.frame_height as isize);
        let (was_highest, was_lowest) = (self.view == self.highest, self.view == self.lowest);

        if view <= self.highest {
            self.head = None;
        } else if was_highest {
            self.head = Some(self.last_rows_between(0, lo - self.view));
        }

        if view >= self.lowest {
            self.tail = None;
        } else if was_lowest {
            self.tail = Some(self.last_rows_between(hi - self.view, height));
        }
    }

    fn last_rows_between(&self, from: isize, to: isize) -> Vec<u32> {
        let width = self.width as usize;

        self.last[from.max(0) as usize * width..to.max(from).max(0) as usize * width].to_vec()
    }

    fn settle(&mut self, frame: &[u32], view: isize, (still_top, still_bottom): (usize, usize)) {
        let (height, middle, width) = (self.frame_height as isize, self.middle as isize, self.width as usize);
        let rows_of = |pixels: &[u32], from: isize, to: isize| match from < to {
            true => pixels[from as usize * width..to as usize * width].to_vec(),
            false => Vec::new(),
        };

        let (lowest_line, hi) = (view + middle.min(height - still_bottom as isize), self.hi());

        if view >= self.lowest && lowest_line > hi {
            let start = (view + still_top as isize).max(hi).min(lowest_line).min(self.view + height).max(hi);
            let bridged = rows_of(&self.last, hi - self.view, start - self.view);
            let fresh = rows_of(frame, start - view, lowest_line - view);
            self.below.extend(bridged.into_iter().chain(fresh));
        }

        let (highest_line, lo) = (view + middle.max(still_top as isize), self.lo());

        if view <= self.highest && highest_line < lo {
            let cut = (view + height - still_bottom as isize).min(lo).max(highest_line).max(self.view).min(lo);
            let bridged = rows_of(&self.last, cut - self.view, lo - self.view);
            let fresh = rows_of(frame, highest_line - view, cut - view);
            let upward = |pixels: Vec<u32>| pixels.chunks(width).rev().flatten().copied().collect::<Vec<u32>>();
            self.above.extend(upward(bridged).into_iter().chain(upward(fresh)));
        }
    }

    fn moving_band(&self, rows: &[u64]) -> Option<Band> {
        let same = |index: &usize| rows[*index] == self.last_rows[*index];
        let top = (0..self.frame_height).take_while(same).count();
        let bottom = self.frame_height - (top..self.frame_height).rev().take_while(same).count();

        (bottom - top >= SMALLEST_BAND).then_some(Band { top, bottom })
    }

    fn with_the_blank_around(&self, band: &Band) -> Band {
        Band {
            top: band.top - alike_at_the_start(self.last_rows[..band.top].iter().rev()),
            bottom: band.bottom + alike_at_the_start(self.last_rows[band.bottom..].iter()),
        }
    }

    fn best_shift(&self, rows: &[u64], band: &Band) -> Option<isize> {
        let height = band.bottom - band.top;
        let largest = (height - height / SMALLEST_OVERLAP_SHARE).min(self.frame_height) as isize;
        let shifts = match self.way {
            Way::Down => 0..=largest,
            Way::Up => -largest..=0,
            Way::Both => -largest..=largest,
        };

        let fitting_mismatches = |shift: isize| {
            let reach = shift.unsigned_abs();
            let tolerated = (height - reach) / TOLERATED_MISMATCH_SHARE;
            let (from, to) = (band.top + reach * usize::from(shift < 0), band.bottom - reach * usize::from(shift > 0));
            let differs = |index: &usize| rows[*index] != self.last_rows[(*index as isize + shift) as usize];
            let missed = (from..to).filter(differs).take(tolerated + 1).count();

            (missed <= tolerated).then_some((shift, missed))
        };

        let closeness = |(shift, missed): &(isize, usize)| (*missed, shift.abs_diff(self.shift));
        let best = shifts.filter_map(fitting_mismatches).min_by_key(closeness);

        best.map(|(shift, _)| shift)
    }
}

fn line(pixels: &[u32], width: i32, index: isize) -> &[u32] {
    let width = width.max(1) as usize;
    let start = index.max(0) as usize * width;

    &pixels[start..start + width]
}

fn spots(outputs: usize, source: usize) -> Vec<usize> {
    (0..outputs * SAMPLES).map(|step| (step * 2 + 1) * source / (outputs * SAMPLES * 2)).collect()
}

fn averaged(pixels: impl Iterator<Item = u32>) -> u32 {
    let sums = pixels.fold([0; 3], |sums, pixel| {
        std::array::from_fn(|channel| sums[channel] + ((pixel >> CHANNEL_SHIFTS[channel]) & CHANNEL))
    });

    CHANNEL_SHIFTS.iter().zip(sums).fold(OPAQUE, |pixel, (shift, sum)| pixel | ((sum / SAMPLED) << shift))
}

fn alike_at_the_start<'a>(mut rows: impl Iterator<Item = &'a u64>) -> usize {
    let Some(first) = rows.next() else {
        return 0;
    };

    1 + rows.take_while(|row| *row == first).count()
}

fn row_hashes(image: &Image) -> Vec<u64> {
    let width = image.width.max(1) as usize;
    let compared = width.checked_sub(IGNORED_RIGHT_EDGE).filter(|rest| *rest >= IGNORED_RIGHT_EDGE).unwrap_or(width);

    image.bgra_pixels.chunks(width).map(|row| row_hash(&row[..compared])).collect()
}

fn row_hash(row: &[u32]) -> u64 {
    let (lanes, tail) = row.as_chunks::<PAIRED_LANES>();
    let tail = tail.iter().fold(HASH_START, |hash, pixel| mixed(hash, u64::from(*pixel & COLOR_BITS)));
    let start = [HASH_START; HASH_LANES];

    let hashes = lanes.iter().fold(start, |hashes, pixels| {
        std::array::from_fn(|lane| mixed(hashes[lane], paired(pixels[2 * lane], pixels[2 * lane + 1])))
    });

    hashes.into_iter().fold(tail, mixed)
}

fn paired(first: u32, second: u32) -> u64 {
    u64::from(first & COLOR_BITS) | (u64::from(second & COLOR_BITS) << HIGH_HALF)
}

fn mixed(hash: u64, value: u64) -> u64 {
    (hash ^ value).wrapping_mul(HASH_PRIME)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 6;
    const VIEW: i32 = 40;
    const NO_LIMIT: i32 = 100_000;
    const WHITE: u32 = 0x00FF_FFFF;
    const BUTTON_ROWS: i32 = 3;
    const BUTTON_COLUMNS: usize = 2;

    fn page(height: i32) -> Vec<u32> {
        (0..height)
            .flat_map(|row| (0..WIDTH).map(move |column| (row as u32 * 7919 + column as u32) & COLOR_BITS))
            .collect()
    }

    fn view_of(page: &[u32], top: i32) -> Image {
        let start = (top * WIDTH) as usize;

        Image {
            width: WIDTH,
            height: VIEW,
            bgra_pixels: page[start..start + (VIEW * WIDTH) as usize].to_vec(),
        }
    }

    fn rows_of(page: &[u32], from: i32, to: i32) -> Vec<u32> {
        page[(from * WIDTH) as usize..(to * WIDTH) as usize].to_vec()
    }

    fn with_bars(content: &[u32], header: &[u32], footer: &[u32]) -> Image {
        let mut pixels = content.to_vec();
        pixels[..header.len()].copy_from_slice(header);
        let footer_start = pixels.len() - footer.len();
        pixels[footer_start..].copy_from_slice(footer);

        Image { width: WIDTH, height: VIEW, bgra_pixels: pixels }
    }

    fn stamp_button(pixels: &mut [u32], top: i32) {
        for row in top..top + BUTTON_ROWS {
            let start = (row * WIDTH) as usize;
            pixels[start..start + BUTTON_COLUMNS].fill(WHITE - 3);
        }
    }

    #[test]
    fn frames_of_a_page_scrolling_down_stitch_back_into_the_page() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down);
        let tops = [7, 15, 15, 30, 45, 46, 64];
        let progress: Vec<Progress> = tops.iter().map(|top| strip.add(view_of(&page, *top))).collect();
        let image = strip.into_image();

        assert_eq!(progress[..3], [Progress::Moved, Progress::Moved, Progress::Still]);
        assert_eq!(image.height, 64 + VIEW);
        assert_eq!(image.bgra_pixels, rows_of(&page, 0, 64 + VIEW));
    }

    #[test]
    fn a_blank_gap_taller_than_the_area_does_not_end_the_capture() {
        const STEP: i32 = 20;
        const GAP: i32 = VIEW + 4;

        for above in VIEW..VIEW + STEP {
            let mut page = page(above + GAP + 3 * VIEW);
            page[(above * WIDTH) as usize..((above + GAP) * WIDTH) as usize].fill(WHITE);
            let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down);
            let last_top = (above + GAP + 2 * VIEW) / STEP * STEP;

            for top in (STEP..=last_top).step_by(STEP as usize) {
                assert_ne!(strip.add(view_of(&page, top)), Progress::Lost, "{above} rows above, at {top}");
            }

            let written = |pixels: &[u32]| pixels.iter().copied().filter(|pixel| *pixel != WHITE).collect::<Vec<u32>>();

            assert_eq!(written(&strip.into_image().bgra_pixels), written(&rows_of(&page, 0, last_top + VIEW)));
        }
    }

    #[test]
    fn a_sticky_header_and_footer_show_once_around_the_content() {
        let page = page(300);
        let (header, footer) = (vec![WHITE - 1; 5 * WIDTH as usize], vec![WHITE - 2; 4 * WIDTH as usize]);
        let frame = |top: i32| with_bars(&view_of(&page, top).bgra_pixels, &header, &footer);
        let mut strip = Strip::new(frame(0), NO_LIMIT, Way::Down);
        [9, 18, 30, 44].iter().for_each(|top| assert_eq!(strip.add(frame(*top)), Progress::Moved));
        let image = strip.into_image();

        let expected = [header.clone(), rows_of(&page, 5, 44 + VIEW - 4), footer.clone()].concat();
        assert_eq!(image.bgra_pixels, expected);
    }

    #[test]
    fn a_floating_button_low_in_the_area_shows_once_where_it_was_last() {
        let page = page(300);

        let button = |top: i32| {
            let mut frame = view_of(&page, top);
            stamp_button(&mut frame.bgra_pixels, 30);

            frame
        };

        let mut strip = Strip::new(button(0), NO_LIMIT, Way::Down);
        [8, 16, 24, 32].iter().for_each(|top| assert_eq!(strip.add(button(*top)), Progress::Moved));
        let mut expected = rows_of(&page, 0, 32 + VIEW);
        stamp_button(&mut expected, 32 + 30);

        assert_eq!(strip.into_image().bgra_pixels, expected);
    }

    #[test]
    fn a_scrollbar_moving_at_the_right_edge_does_not_break_the_stitch() {
        let wide = 120;
        let page: Vec<u32> = (0..300 * wide).map(|index| (index as u32 * 7919) & COLOR_BITS).collect();
        let thumb = |top: usize| (top as u32 + 1) * 0x0101;

        let frame = |top: usize| {
            let rows = page[top * wide..(top + VIEW as usize) * wide].chunks(wide);
            let pixels = rows.flat_map(|row| [&row[..wide - 10], &[thumb(top); 10][..]].concat()).collect();

            Image { width: wide as i32, height: VIEW, bgra_pixels: pixels }
        };

        let mut strip = Strip::new(frame(0), NO_LIMIT, Way::Down);
        let progress: Vec<Progress> = [12, 24, 36].iter().map(|top| strip.add(frame(*top))).collect();

        assert_eq!(progress, [Progress::Moved; 3]);
        assert_eq!(strip.height(), 36 + VIEW);
    }

    #[test]
    fn a_jump_past_half_the_area_is_still_followed() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down);
        let jumps = [10, 10 + VIEW / 2 + 5, 10 + VIEW + 3];

        assert_eq!(jumps.map(|top| strip.add(view_of(&page, top))), [Progress::Moved; 3]);
        assert_eq!(strip.into_image().bgra_pixels, rows_of(&page, 0, 10 + VIEW + 3 + VIEW));
    }

    #[test]
    fn a_jump_past_three_quarters_of_the_area_is_lost_until_the_page_comes_back() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down);
        strip.add(view_of(&page, 10));

        assert_eq!(strip.add(view_of(&page, 10 + VIEW * 3 / 4 + 1)), Progress::Lost);
        assert_eq!(strip.add(view_of(&page, 20)), Progress::Moved);
        assert_eq!(strip.into_image().bgra_pixels, rows_of(&page, 0, 20 + VIEW));
    }

    #[test]
    fn a_blank_page_or_a_blinking_caret_counts_as_still() {
        let blank = || Image {
            width: WIDTH,
            height: VIEW,
            bgra_pixels: vec![WHITE; (WIDTH * VIEW) as usize],
        };
        let page = page(300);
        let mut caret = view_of(&page, 0);
        caret.bgra_pixels[(20 * WIDTH) as usize] ^= 0xFF;

        assert_eq!(Strip::new(blank(), NO_LIMIT, Way::Down).add(blank()), Progress::Still);
        assert_eq!(Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down).add(caret), Progress::Still);
    }

    #[test]
    fn the_strip_stops_before_passing_its_limit() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), VIEW + 15, Way::Down);

        assert_eq!(strip.add(view_of(&page, 10)), Progress::Moved);
        assert_eq!(strip.add(view_of(&page, 20)), Progress::Full);
        assert_eq!(strip.into_image().bgra_pixels, rows_of(&page, 0, 10 + VIEW));
    }

    #[test]
    fn a_shrunk_strip_averages_spots_of_the_page() {
        let shades = [0x10, 0x20, 0x30, 0x40];
        let pixels = shades.iter().flat_map(|shade| [*shade; 2]).collect();
        let strip = Strip::new(Image { width: 2, height: 4, bgra_pixels: pixels }, NO_LIMIT, Way::Down);
        let size = Size { width: 1, height: 2 };

        assert_eq!(strip.shrunk(size).bgra_pixels, [OPAQUE | 0x18, OPAQUE | 0x38]);
    }

    #[test]
    fn a_shrunk_strip_reads_the_rows_still_held_in_the_last_frame() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down);
        strip.add(view_of(&page, 10));
        let whole = Size { width: WIDTH, height: strip.height() };
        let expected: Vec<u32> = rows_of(&page, 0, 10 + VIEW).iter().map(|pixel| OPAQUE | pixel).collect();

        assert_eq!(strip.shrunk(whole).bgra_pixels, expected);
    }

    fn stitched(way: Way, tops: &[i32]) -> (Vec<Progress>, Image) {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, tops[0]), NO_LIMIT, way);
        let progress = tops[1..].iter().map(|top| strip.add(view_of(&page, *top))).collect();

        (progress, strip.into_image())
    }

    #[test]
    fn frames_of_a_page_scrolling_up_stitch_back_into_the_page() {
        let (progress, image) = stitched(Way::Up, &[200, 190, 175, 175, 150, 120]);

        assert_eq!(progress[..3], [Progress::Moved, Progress::Moved, Progress::Still]);
        assert_eq!(image.bgra_pixels, rows_of(&page(300), 120, 200 + VIEW));
    }

    #[test]
    fn going_one_way_a_turn_the_other_way_is_lost() {
        assert_eq!(stitched(Way::Down, &[100, 90]).0, [Progress::Lost]);
        assert_eq!(stitched(Way::Up, &[100, 110]).0, [Progress::Lost]);
    }

    #[test]
    fn both_ways_the_strip_grows_wherever_the_page_goes_and_keeps_its_order() {
        let tops = [100, 120, 150, 130, 100, 70, 40, 60, 90, 120, 150, 180, 200];
        let (progress, image) = stitched(Way::Both, &tops);

        assert!(progress.iter().all(|step| *step == Progress::Moved));
        assert_eq!(image.bgra_pixels, rows_of(&page(300), 40, 200 + VIEW));
    }

    #[test]
    fn both_ways_a_jump_back_past_the_far_end_adds_each_row_once() {
        assert_eq!(stitched(Way::Both, &[100, 125, 100, 130]).1.bgra_pixels, rows_of(&page(300), 100, 130 + VIEW));
        assert_eq!(stitched(Way::Both, &[100, 75, 100, 70]).1.bgra_pixels, rows_of(&page(300), 70, 100 + VIEW));
    }

    #[test]
    fn both_ways_a_sticky_header_and_footer_show_once_around_the_content() {
        let page = page(300);
        let (header, footer) = (vec![WHITE - 1; 5 * WIDTH as usize], vec![WHITE - 2; 4 * WIDTH as usize]);
        let frame = |top: i32| with_bars(&view_of(&page, top).bgra_pixels, &header, &footer);
        let mut strip = Strip::new(frame(100), NO_LIMIT, Way::Both);
        [112, 124, 100, 80, 60, 84].iter().for_each(|top| assert_eq!(strip.add(frame(*top)), Progress::Moved));
        let image = strip.into_image();

        let expected = [header.clone(), rows_of(&page, 65, 124 + VIEW - 4), footer.clone()].concat();
        assert_eq!(image.bgra_pixels, expected);
    }

    #[test]
    fn the_newest_frame_is_found_inside_the_whole_strip() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 100), NO_LIMIT, Way::Both);
        [120, 140, 110, 80].iter().for_each(|top| {
            strip.add(view_of(&page, *top));
        });

        assert_eq!((strip.newest_top(), strip.height()), (0, 140 + VIEW - 80));
        strip.add(view_of(&page, 100));
        assert_eq!(strip.newest_top(), 20);
    }

    #[test]
    fn a_frame_of_another_size_is_lost() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT, Way::Down);
        let other = Image {
            width: WIDTH + 1,
            height: VIEW,
            bgra_pixels: vec![0; ((WIDTH + 1) * VIEW) as usize],
        };

        assert_eq!(strip.add(other), Progress::Lost);
    }
}
