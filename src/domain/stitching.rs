use super::image::Image;

const COLOR_BITS: u32 = 0x00FF_FFFF;
const HASH_START: u64 = 0xCBF2_9CE4_8422_2325;
const HASH_PRIME: u64 = 0x0000_0100_0000_01B3;
const HASH_LANES: usize = 4;
const SMALLEST_OVERLAP_SHARE: usize = 4;
const TOLERATED_MISMATCH_SHARE: usize = 4;
const IGNORED_RIGHT_EDGE: usize = 40;
const SMALLEST_BAND: usize = 16;
const TAKING_LINE_SHARE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Moved,
    Still,
    Lost,
    Full,
}

pub struct Strip {
    width: i32,
    frame_height: usize,
    limit: usize,
    pixels: Vec<u32>,
    last: Vec<u32>,
    spare: Vec<u32>,
    last_rows: Vec<u64>,
    taken_to: usize,
    shift: usize,
}

struct Band {
    top: usize,
    bottom: usize,
}

impl Strip {
    pub fn new(first: Image, limit: i32) -> Strip {
        let frame_height = first.height as usize;
        let taken_to = frame_height / TAKING_LINE_SHARE;
        let taken = taken_to * first.width.max(0) as usize;

        Strip {
            width: first.width,
            frame_height,
            limit: limit.max(first.height) as usize,
            pixels: first.bgra_pixels[..taken].to_vec(),
            last_rows: row_hashes(&first),
            last: first.bgra_pixels,
            spare: Vec::new(),
            taken_to,
            shift: 0,
        }
    }

    pub fn height(&self) -> i32 {
        (self.rows() + self.frame_height - self.taken_to) as i32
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

        if self.height() as usize + shift > self.limit {
            return Progress::Full;
        }

        let still_bottom = band.map_or(0, |band| self.frame_height - band.bottom);
        self.take_rows(&frame, shift, still_bottom);
        self.spare = std::mem::replace(&mut self.last, frame.bgra_pixels);
        self.last_rows = rows;

        if shift == 0 {
            return Progress::Still;
        }

        self.shift = shift;

        Progress::Moved
    }

    pub fn spare(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.spare)
    }

    pub fn into_image(mut self) -> Image {
        let last = std::mem::take(&mut self.last);
        self.push_rows(&last, self.taken_to, self.frame_height);

        Image {
            width: self.width,
            height: self.rows() as i32,
            bgra_pixels: self.pixels,
        }
    }

    fn rows(&self) -> usize {
        self.pixels.len() / self.width.max(1) as usize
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

    fn best_shift(&self, rows: &[u64], band: &Band) -> Option<usize> {
        let height = band.bottom - band.top;
        let largest = (height - height / SMALLEST_OVERLAP_SHARE).min(self.taken_to);

        let mismatches = |shift: usize| {
            (band.top..band.bottom - shift).filter(|index| rows[*index] != self.last_rows[index + shift]).count()
        };

        let fits = |(shift, missed): &(usize, usize)| missed * TOLERATED_MISMATCH_SHARE <= height - shift;
        let closeness = |(shift, missed): &(usize, usize)| (*missed, shift.abs_diff(self.shift));
        let best = (0..=largest).map(|shift| (shift, mismatches(shift))).filter(fits).min_by_key(closeness);

        best.map(|(shift, _)| shift)
    }

    fn take_rows(&mut self, frame: &Image, shift: usize, still_bottom: usize) {
        let from = self.taken_to - shift;
        let to = (self.frame_height / TAKING_LINE_SHARE).min(self.frame_height - still_bottom).max(from);
        self.push_rows(&frame.bgra_pixels, from, to);
        self.taken_to = to;
    }

    fn push_rows(&mut self, pixels: &[u32], from: usize, to: usize) {
        let width = self.width as usize;
        self.pixels.extend_from_slice(&pixels[from * width..to * width]);
    }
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
    let (lanes, tail) = row.as_chunks::<HASH_LANES>();
    let tail = tail.iter().fold(HASH_START, |hash, pixel| mixed(hash, u64::from(*pixel & COLOR_BITS)));
    let start = [HASH_START; HASH_LANES];

    let hashes = lanes.iter().fold(start, |hashes, pixels| {
        std::array::from_fn(|lane| mixed(hashes[lane], u64::from(pixels[lane] & COLOR_BITS)))
    });

    hashes.into_iter().fold(tail, mixed)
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
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT);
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
            let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT);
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
        let mut strip = Strip::new(frame(0), NO_LIMIT);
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

        let mut strip = Strip::new(button(0), NO_LIMIT);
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

        let mut strip = Strip::new(frame(0), NO_LIMIT);
        let progress: Vec<Progress> = [12, 24, 36].iter().map(|top| strip.add(frame(*top))).collect();

        assert_eq!(progress, [Progress::Moved; 3]);
        assert_eq!(strip.height(), 36 + VIEW);
    }

    #[test]
    fn a_jump_past_half_the_area_is_lost_until_the_page_comes_back() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT);
        strip.add(view_of(&page, 10));

        assert_eq!(strip.add(view_of(&page, 10 + VIEW / 2 + 1)), Progress::Lost);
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

        assert_eq!(Strip::new(blank(), NO_LIMIT).add(blank()), Progress::Still);
        assert_eq!(Strip::new(view_of(&page, 0), NO_LIMIT).add(caret), Progress::Still);
    }

    #[test]
    fn the_strip_stops_before_passing_its_limit() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), VIEW + 15);

        assert_eq!(strip.add(view_of(&page, 10)), Progress::Moved);
        assert_eq!(strip.add(view_of(&page, 20)), Progress::Full);
        assert_eq!(strip.into_image().bgra_pixels, rows_of(&page, 0, 10 + VIEW));
    }

    #[test]
    fn a_frame_of_another_size_is_lost() {
        let page = page(300);
        let mut strip = Strip::new(view_of(&page, 0), NO_LIMIT);
        let other = Image {
            width: WIDTH + 1,
            height: VIEW,
            bgra_pixels: vec![0; ((WIDTH + 1) * VIEW) as usize],
        };

        assert_eq!(strip.add(other), Progress::Lost);
    }
}
