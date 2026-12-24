pub mod baselines;
pub mod common_font;
pub mod indents;
pub mod ink;
pub mod letter_grid;
pub mod line_numbers;
pub mod symbols;

use std::{collections::BTreeMap, mem, ops::RangeInclusive};

use self::{
    baselines::{MIDDLE_ABOVE_BASELINE, baselines},
    indents::{Indents, Line, TAB},
    ink::{Ink, paper_of},
    letter_grid::{LetterGrid, PlacedText, median},
    line_numbers::{Margin, complete_numbers, split_numbers},
    symbols::Glyphs,
};
use super::{
    geometry::{Point, Rect, Size},
    image::Image,
};

const LONGEST_RULE: f32 = 3.2;
const LONGEST_DASH: f32 = 8.0;
const SHEET_ROW: f32 = 1.1;
const SHEET_ASCENT: f32 = 0.78;
const GUIDE_LETTERS: RangeInclusive<usize> = 4..=8;
const BEST_GUIDE: usize = 6;
const LONGEST_PART: i32 = 5;
const LONGEST_GAP: i32 = 40;
const MOST_GAPS: usize = 400;
const TALL_LETTERS: [&str; 4] = ["d", "b", "h", "k"];
const SHORTER_THAN_L: [&str; 2] = ["t", "1"];
const SHORTER: f32 = 0.06;
const FEWEST_SHORTER_PERCENT: usize = 30;
const SMALL_LIKE_THEIR_CAPITALS: &str = "cosuvwxz";
const SHORTEST_CAPITAL: f32 = 0.82;
const QUOTE: &str = "'";
const BACKTICK: &str = "`";
const LONGEST_DOUBTED_ALONE: usize = 2;
const MOST_SYMBOLS_LEFT_OUT: usize = 2;
const DOUBTFUL: &str = "Il1!|—–-=•*+_~>C(tJ^ ";
const ROUND_LETTERS: &str = "C(";
const DASHES: [char; 4] = ['-', '—', '–', '='];
const CLOSERS: &str = "}]);,";
const LINE_BREAK: &str = "\r\n";

pub struct ScreenText {
    ink: Ink,
    grid: LetterGrid,
    numbers_edge: f32,
    rows: Vec<Row>,
    guide: Option<PlacedText>,
    doubted: Vec<PlacedText>,
}

struct Row {
    baseline: f32,
    margin: Margin,
    cells: BTreeMap<i32, String>,
    misfits: Vec<Piece>,
}

struct Piece {
    start: i32,
    cells: i32,
    letters: Vec<char>,
}

#[derive(Clone, Copy, Debug)]
pub struct Gap {
    row: usize,
    start: i32,
    cells: i32,
}

pub struct Sheet {
    pub image: Image,
    gaps: Vec<Gap>,
    guide: String,
    row_height: i32,
}

impl ScreenText {
    pub fn new(image: &Image, words: Vec<PlacedText>) -> Option<ScreenText> {
        let (numbers, words) = split_numbers(words.into_iter().filter(|word| !word.text.is_empty()).collect());
        let grid = LetterGrid::fitted(&words)?;
        let left = words.iter().map(|word| word.left).min_by(f32::total_cmp)?;
        let ink =
            Ink::of(image).without_rules_over((LONGEST_DASH * grid.width) as i32, (LONGEST_RULE * grid.width) as i32);
        let (pitch, baselines) = baselines(numbers.iter().chain(&words), grid.width, image.height as f32);
        let grid = LetterGrid { pitch, ..grid.aligned_to(&ink, left) };
        let guide = guide_of(&words, grid.width);
        let numbers_edge = numbers.iter().map(|number| number.right).fold(0.0, f32::max);
        let mut text = ScreenText {
            ink,
            grid,
            numbers_edge,
            rows: baselines.into_iter().map(Row::at).collect(),
            guide,
            doubted: Vec::new(),
        };

        for number in numbers {
            let row = text.row_of(&number);
            text.rows[row].margin.number = number.text;
        }

        let doubted = text.doubted_alone(&words);
        words.iter().zip(&doubted).filter(|(_, is_doubted)| !**is_doubted).for_each(|(word, _)| text.place(word));
        text.doubted =
            words.into_iter().zip(doubted).filter(|(_, is_doubted)| *is_doubted).map(|(word, _)| word).collect();
        text.draw_symbols();

        Some(text)
    }

    pub fn sheet(&self, image: &Image) -> Option<Sheet> {
        let guide = self.guide.as_ref()?;
        let gaps = with_parts(self.gaps());
        let row_height = (SHEET_ROW * self.grid.pitch).round() as i32;
        let margin = self.grid.width.round() as i32;
        let guide_cells = guide.text.chars().count() as i32;
        let widest = gaps.iter().map(|gap| gap.cells).max()?;
        let size = Size {
            width: ((guide_cells + widest) as f32 * self.grid.width).ceil() as i32 + 2 * margin,
            height: row_height * gaps.len() as i32 + 2 * margin,
        };
        let mut sheet = paper(image, size);
        let guide_cell = self.grid.first_cell(guide.left);
        let guide_area = self.cut(guide_cell, guide_cells, self.rows[self.row_of(guide)].baseline, row_height);

        for (gap, top) in gaps.iter().zip((margin..).step_by(row_height.max(1) as usize)) {
            let gap_area = self.cut(gap.start, gap.cells, self.rows[gap.row].baseline, row_height);
            copy(image, guide_area, &mut sheet, Point { x: margin, y: top });
            copy(image, gap_area, &mut sheet, Point { x: margin + guide_area.width(), y: top });
        }

        Some(Sheet {
            image: sheet,
            gaps,
            guide: guide.text.to_lowercase(),
            row_height,
        })
    }

    pub fn fill_from_sheet(&mut self, sheet: &Sheet, words: &[PlacedText]) {
        let margin = self.grid.width.round();
        let mut lines: BTreeMap<usize, Vec<&PlacedText>> = BTreeMap::new();

        for word in words {
            let line = ((word.middle() - margin) / sheet.row_height as f32).max(0.0) as usize;
            lines.entry(line).or_default().push(word);
        }

        for (line, mut words) in lines {
            words.sort_by(|one, other| one.left.total_cmp(&other.left));
            let read: String = words.iter().map(|word| word.text.as_str()).collect();

            if let (Some(gap), true) = (sheet.gaps.get(line), read.to_lowercase().starts_with(&sheet.guide)) {
                self.fill_gap(*gap, read.chars().skip(sheet.guide.chars().count()).collect());
            }
        }
    }

    pub fn finished(mut self) -> String {
        mem::take(&mut self.doubted).iter().for_each(|word| self.place(word));
        self.rows.iter_mut().for_each(Row::settle_misfits);
        self.draw_symbols();
        self.restore_capitals();
        SHORTER_THAN_L.iter().for_each(|letter| self.restore_l_read_as(letter));

        let lines: Vec<Line> = self.rows.iter().map(Row::line).collect();
        let indents = Indents::of(&lines);
        let texts: Vec<String> = lines.iter().map(|line| indents.with_tabs(line)).collect();
        let numbered = self.with_numbers(texts);
        let is_written = |line: &String| !line.is_empty();
        let first = numbered.iter().position(is_written).unwrap_or(0);
        let last = numbered.iter().rposition(is_written).map_or(0, |last| last + 1);

        numbered[first..last].join(LINE_BREAK)
    }

    fn with_numbers(&self, texts: Vec<String>) -> Vec<String> {
        let margin_of = |(row, text): (&Row, &String)| Margin { has_text: !text.is_empty(), ..row.margin.clone() };
        let mut margins: Vec<Margin> = self.rows.iter().zip(&texts).map(margin_of).collect();

        if margins.iter().all(|margin| margin.number.is_empty()) {
            return texts;
        }

        complete_numbers(&mut margins);
        let numbered = margins.iter().zip(&texts).map(|(margin, text)| format!("{}{TAB}{text}", margin.number));

        numbered.map(|line| line.trim_end().to_owned()).collect()
    }

    fn row_of(&self, word: &PlacedText) -> usize {
        let baseline = word.middle() + MIDDLE_ABOVE_BASELINE * self.grid.width;
        let distance = |row: &Row| (row.baseline - baseline).abs();
        let nearest = self.rows.iter().enumerate().min_by(|one, other| distance(one.1).total_cmp(&distance(other.1)));

        nearest.map_or(0, |(index, _)| index)
    }

    fn doubted_alone(&self, words: &[PlacedText]) -> Vec<bool> {
        let rows: Vec<usize> = words.iter().map(|word| self.row_of(word)).collect();
        let is_alone = |row: &usize| rows.iter().filter(|other| *other == row).count() == 1;
        let is_short = |word: &PlacedText| word.text.chars().count() <= LONGEST_DOUBTED_ALONE;
        let is_closing = |word: &PlacedText| word.text.chars().all(|letter| CLOSERS.contains(letter));

        words.iter().zip(&rows).map(|(word, row)| is_short(word) && !is_closing(word) && is_alone(row)).collect()
    }

    fn place(&mut self, word: &PlacedText) {
        let start = self.grid.first_cell(word.left);
        let cells = (self.grid.last_cell(word.right) - start + 1).max(1);
        let row = self.row_of(word);

        self.rows[row].place(Piece { start, cells, letters: word.text.chars().collect() });
    }

    fn fill_gap(&mut self, gap: Gap, letters: Vec<char>) {
        let is_outside =
            self.numbers_edge > 0.0 && gap.start < 0 && !letters.iter().all(|letter| CLOSERS.contains(*letter));

        if !letters.is_empty() && !is_outside {
            self.rows[gap.row].place(Piece { start: gap.start, cells: gap.cells, letters });
        }
    }

    fn gaps(&self) -> Vec<Gap> {
        let first = self.grid.first_cell(self.numbers_edge) + 1;
        let last = self.grid.last_cell(self.ink.size.width as f32);

        let gaps = (0..self.rows.len()).flat_map(|row| self.gaps_in(row, first..=last));

        gaps.filter(|gap| gap.cells <= LONGEST_GAP).collect()
    }

    fn gaps_in(&self, row: usize, cells: RangeInclusive<i32>) -> Vec<Gap> {
        let unread: Vec<i32> = cells.filter(|cell| self.is_unread(row, *cell)).collect();
        let runs = unread.chunk_by(|one, next| one + 1 == *next);

        runs.map(|run| Gap { row, start: run[0], cells: run.len() as i32 }).collect()
    }

    fn is_unread(&self, row: usize, cell: i32) -> bool {
        let Row { baseline, cells, .. } = &self.rows[row];
        let glyphs = Glyphs { ink: &self.ink, grid: self.grid, baseline: *baseline };

        !cells.contains_key(&cell) && glyphs.is_written(cell)
    }

    fn draw_symbols(&mut self) {
        let last = self.grid.last_cell(self.ink.size.width as f32);

        for row in &mut self.rows {
            let glyphs = Glyphs { ink: &self.ink, grid: self.grid, baseline: row.baseline };
            row.draw_symbols(&glyphs, last);
            row.fit_around_symbols();
        }
    }

    fn restore_l_read_as(&mut self, letter: &str) {
        let spots: Vec<(usize, i32, bool)> =
            (0..self.rows.len()).flat_map(|row| self.heights_in(row, letter)).collect();
        let shorter = spots.iter().filter(|(_, _, is_tall)| !is_tall).count();

        if shorter * 100 < spots.len() * FEWEST_SHORTER_PERCENT {
            return;
        }

        for (row, cell, _) in spots.into_iter().filter(|(_, _, is_tall)| *is_tall) {
            self.rows[row].cells.insert(cell, "l".to_owned());
        }
    }

    fn heights_in(&self, index: usize, letter: &str) -> Vec<(usize, i32, bool)> {
        let Some(tall) = self.tall_in(index) else {
            return Vec::new();
        };
        let tops = self.tops_in(index, |read| read == letter);

        tops.into_iter().map(|(cell, top)| (index, cell, top > tall - SHORTER)).collect()
    }

    fn restore_capitals(&mut self) {
        for index in 0..self.rows.len() {
            let shortest = self.tall_in(index).map_or(f32::MAX, |tall| tall * SHORTEST_CAPITAL);
            let row = &self.rows[index];
            let glyphs = Glyphs { ink: &self.ink, grid: self.grid, baseline: row.baseline };
            let is_doubted = |letter: &str| !letter.is_empty() && SMALL_LIKE_THEIR_CAPITALS.contains(letter);
            let is_tall = |cell: i32| glyphs.top_away_from_the_neighbors(cell).is_some_and(|top| top > shortest);
            let doubted = row.cells.iter().filter(|(_, letter)| is_doubted(letter)).map(|(cell, _)| *cell);
            let capitals: Vec<i32> = doubted.filter(|cell| is_tall(*cell)).collect();

            for cell in capitals {
                self.rows[index].cells.entry(cell).and_modify(|letter| *letter = letter.to_uppercase());
            }
        }
    }

    fn tall_in(&self, index: usize) -> Option<f32> {
        let tops = self.tops_in(index, |read| TALL_LETTERS.contains(&read));

        median(&tops.into_iter().map(|(_, top)| top).collect::<Vec<_>>())
    }

    fn tops_in(&self, index: usize, is_wanted: impl Fn(&str) -> bool) -> Vec<(i32, f32)> {
        let row = &self.rows[index];
        let glyphs = Glyphs { ink: &self.ink, grid: self.grid, baseline: row.baseline };
        let cells = row.cells.iter().filter(|(_, read)| is_wanted(read));

        cells.filter_map(|(cell, _)| glyphs.top(*cell).map(|top| (*cell, top))).collect()
    }

    fn cut(&self, cell: i32, cells: i32, baseline: f32, height: i32) -> Rect {
        let left = self.grid.left_of(cell).round() as i32;
        let top = (baseline - SHEET_ASCENT * height as f32).round() as i32;

        Rect {
            left,
            top,
            right: self.grid.left_of(cell + cells).round() as i32,
            bottom: top + height,
        }
    }
}

impl Row {
    fn at(baseline: f32) -> Row {
        Row {
            baseline,
            margin: Margin::default(),
            cells: BTreeMap::new(),
            misfits: Vec::new(),
        }
    }

    fn place(&mut self, piece: Piece) {
        let Piece { start, cells, letters } = &piece;
        let is_dash = letters.iter().all(|letter| DASHES.contains(letter) && *letter == letters[0]);

        if letters.len() as i32 != *cells && !is_dash {
            self.misfits.push(piece);
            return;
        }

        for (cell, index) in (*start..start + cells).zip(0..) {
            let letter = letters.get(index).unwrap_or(&letters[0]);
            self.cells.entry(cell).or_insert_with(|| letter.to_string());
        }
    }

    fn fit_around_symbols(&mut self) {
        for piece in mem::take(&mut self.misfits) {
            let range = piece.start..piece.start + piece.cells;
            let free: Vec<i32> = range.clone().filter(|cell| !self.cells.contains_key(cell)).collect();
            let drawn: String = range.filter_map(|cell| self.cells.get(&cell)).map(String::as_str).collect();
            let is_left_out = |symbol: char| !piece.letters.contains(&symbol);

            if free.len() != piece.letters.len()
                || drawn.len() > MOST_SYMBOLS_LEFT_OUT
                || !drawn.chars().all(is_left_out)
            {
                self.misfits.push(piece);
                continue;
            }

            self.cells.extend(free.into_iter().zip(piece.letters.iter().map(char::to_string)));
        }
    }

    fn settle_misfits(&mut self) {
        for Piece { start, cells, letters } in mem::take(&mut self.misfits) {
            let range = start..start + cells;

            if range.clone().filter(|cell| self.cells.contains_key(cell)).count() as i32 * 2 > cells {
                continue;
            }

            for (cell, index) in range.zip(0..) {
                let letter = letters.get(index).map(char::to_string).unwrap_or_default();
                self.cells.insert(cell, letter);
            }

            let rest: String = letters.iter().skip(cells as usize).collect();
            self.cells.entry(start + cells - 1).and_modify(|last| last.push_str(&rest));
        }
    }

    fn draw_symbols(&mut self, glyphs: &Glyphs, last: i32) {
        let mut cell = 0;

        while cell <= last {
            cell += self.draw_symbol(glyphs, cell);
        }
    }

    fn draw_symbol(&mut self, glyphs: &Glyphs, cell: i32) -> i32 {
        if self.cells.get(&cell).is_some_and(|letter| letter == QUOTE) && glyphs.is_slanted_backtick(cell) {
            self.cells.insert(cell, BACKTICK.to_owned());
        }

        if !self.is_doubtful(glyphs, cell) {
            return 1;
        }

        if self.is_doubtful(glyphs, cell + 1) && glyphs.is_arrow(cell) {
            self.cells.insert(cell, "-".to_owned());
            self.cells.insert(cell + 1, ">".to_owned());
            return 2;
        }

        let is_beside_text = self.cells.contains_key(&(cell - 1)) || glyphs.is_written(cell + 1);
        let symbol = glyphs.symbol(cell).filter(|symbol| *symbol != '`' || is_beside_text);

        if let Some(symbol) = symbol.or_else(|| self.opening(glyphs, cell)) {
            self.cells.insert(cell, symbol.to_string());
        }

        1
    }

    fn opening(&self, glyphs: &Glyphs, cell: i32) -> Option<char> {
        let is_round = self.cells.get(&cell).is_some_and(|letter| ROUND_LETTERS.contains(letter.as_str()));

        if is_round { glyphs.opening(cell) } else { None }
    }

    fn is_doubtful(&self, glyphs: &Glyphs, cell: i32) -> bool {
        self.cells.get(&cell).map_or(glyphs.is_written(cell), |letter| DOUBTFUL.contains(letter.as_str()))
    }

    fn line(&self) -> Line {
        let first = self.cells.keys().next().copied().unwrap_or(0);
        let last = self.cells.keys().last().map_or(first, |last| last + 1);
        let text = (first..last).map(|cell| self.cells.get(&cell).map_or(" ", String::as_str)).collect();

        Line { indent: first, text }
    }
}

fn with_parts(gaps: Vec<Gap>) -> Vec<Gap> {
    let parts_of = |gap: &Gap| {
        let Gap { row, start, cells } = *gap;
        let starts = (start..start + cells).step_by(LONGEST_PART as usize);

        starts.map(move |part| Gap {
            row,
            start: part,
            cells: LONGEST_PART.min(start + cells - part),
        })
    };
    let parts: Vec<Gap> = gaps.iter().filter(|gap| gap.cells > LONGEST_PART).flat_map(parts_of).collect();

    gaps.into_iter().chain(parts).take(MOST_GAPS).collect()
}

fn guide_of(words: &[PlacedText], width: f32) -> Option<PlacedText> {
    let guides = words.iter().flat_map(|word| {
        let length = word.text.len();

        plain_parts(word, width).into_iter().map(move |part| {
            let is_whole = part.text.len() == length;
            (part, is_whole)
        })
    });

    let guides = guides.filter(|(part, _)| GUIDE_LETTERS.contains(&part.text.len()));

    guides.min_by_key(|(part, is_whole)| (!is_whole, part.text.len().abs_diff(BEST_GUIDE))).map(|(part, _)| part)
}

fn plain_parts(word: &PlacedText, width: f32) -> Vec<PlacedText> {
    let letters: Vec<(usize, char)> = word.text.chars().enumerate().collect();
    let runs = letters.chunk_by(|(_, one), (_, next)| one.is_ascii_lowercase() == next.is_ascii_lowercase());

    runs.filter(|run| run[0].1.is_ascii_lowercase())
        .map(|run| PlacedText {
            text: run.iter().map(|(_, letter)| letter).collect(),
            left: word.left + run[0].0 as f32 * width,
            ..*word
        })
        .collect()
}

fn paper(image: &Image, size: Size) -> Image {
    let pixels = (size.width * size.height) as usize;

    Image {
        width: size.width,
        height: size.height,
        bgra_pixels: vec![paper_of(image); pixels],
    }
}

fn copy(source: &Image, area: Rect, target: &mut Image, at: Point) {
    let bounds = Rect { left: 0, top: 0, right: source.width, bottom: source.height };

    let Some(seen) = area.intersection(bounds) else {
        return;
    };

    let (left, length) = (at.x + seen.left - area.left, seen.width() as usize);

    for y in seen.top..seen.bottom {
        let from = (y * source.width + seen.left) as usize;
        let to = ((at.y + y - area.top) * target.width + left) as usize;
        target.bgra_pixels[to..to + length].copy_from_slice(&source.bgra_pixels[from..from + length]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 10;
    const PITCH: i32 = 24;
    const LETTER: (i32, i32) = (8, 8);
    const SMALL_LETTER: i32 = 6;

    fn left_of(cell: usize) -> i32 {
        WIDTH * (cell as i32 + 1) + 1
    }

    fn baseline_of(row: usize) -> i32 {
        PITCH * (row as i32 + 1)
    }

    fn drawn(rows: &[&str]) -> Image {
        let longest = rows.iter().map(|row| row.len()).max().unwrap_or(0);
        let (width, height) = (left_of(longest + 1), baseline_of(rows.len()));
        let mut image = Image {
            width,
            height,
            bgra_pixels: vec![0xFFFF_FFFF; (width * height) as usize],
        };

        for (row, text) in rows.iter().enumerate() {
            for (cell, letter) in text.char_indices().filter(|(_, letter)| *letter != ' ') {
                let (above, below, wide) = match letter {
                    '`' => (12, 9, 3),
                    ',' => (2, -3, 3),
                    'a' | 'c' | 'e' | 'i' | 'm'..='o' | 'r' | 's' | 'u'..='x' | 'z' => (SMALL_LETTER, 0, LETTER.0),
                    _ => (LETTER.1, 0, LETTER.0),
                };

                for y in baseline_of(row) - above..baseline_of(row) - below {
                    let start = (y * width + left_of(cell)) as usize;
                    image.bgra_pixels[start..start + wide as usize].fill(0xFF00_0000);
                }
            }
        }

        image
    }

    fn words(rows: &[&str]) -> Vec<PlacedText> {
        let words_of = |(row, text): (usize, &&str)| -> Vec<PlacedText> {
            let starts = text
                .char_indices()
                .filter(|(at, letter)| *letter != ' ' && !text[..*at].ends_with(|before| before != ' '));

            starts
                .map(|(start, _)| {
                    let word = text[start..].split(' ').next().unwrap_or_default();

                    PlacedText {
                        text: word.to_owned(),
                        left: left_of(start) as f32,
                        top: (baseline_of(row) - LETTER.1) as f32,
                        right: (left_of(start + word.len() - 1) + LETTER.0) as f32,
                        bottom: baseline_of(row) as f32,
                    }
                })
                .collect()
        };

        rows.iter().enumerate().flat_map(words_of).collect()
    }

    const CODE: [&str; 7] = [
        "57    impl Pattern {",
        "58        fn starts(&self, groups: &[Group]) -> bool {",
        "59            let Some(groups) = groups.get(..self.digits.len()) else {",
        "60                return false;",
        "61            };",
        "62",
        "63            true",
    ];

    const COPIED: [&str; 7] = [
        "57\timpl Pattern {",
        "58\t\tfn starts(&self, groups: &[Group]) -> bool {",
        "59\t\t\tlet Some(groups) = groups.get(..self.digits.len()) else {",
        "60\t\t\t\treturn false;",
        "61\t\t\t};",
        "62",
        "63\t\t\ttrue",
    ];

    #[test]
    fn each_number_stays_beside_its_line_and_each_level_is_a_tab() {
        let text = ScreenText::new(&drawn(&CODE), words(&CODE)).unwrap();

        assert!(text.sheet(&drawn(&CODE)).is_none());
        assert_eq!(text.finished(), COPIED.join(LINE_BREAK));
    }

    #[test]
    fn a_piece_not_read_goes_to_a_sheet_beside_a_word_that_was() {
        let image = drawn(&CODE);
        let read = words(&CODE).into_iter().filter(|word| word.text != "};").collect();
        let mut text = ScreenText::new(&image, read).unwrap();
        let sheet = text.sheet(&image).unwrap();
        let middle = WIDTH as f32 + sheet.row_height as f32 / 2.0;
        let line = |text: &str| PlacedText {
            text: text.to_owned(),
            left: 0.0,
            top: middle,
            right: 90.0,
            bottom: middle,
        };

        assert_eq!((sheet.gaps.len(), sheet.gaps[0].cells), (1, 2));

        text.fill_from_sheet(&sheet, &[line("};")]);
        text.fill_from_sheet(&sheet, &[line(&format!("{}}};", sheet.guide))]);

        assert_eq!(text.finished(), COPIED.join(LINE_BREAK));
    }

    #[test]
    fn a_lone_sign_that_closes_nothing_is_read_again_and_kept_when_that_shows_nothing() {
        let image = drawn(&CODE);
        let mut read = words(&CODE);
        read.iter_mut().filter(|word| word.text == "};").for_each(|word| word.text = "}i".to_owned());
        let kept = ScreenText::new(&image, read.clone()).unwrap().finished();
        let mut text = ScreenText::new(&image, read).unwrap();
        let sheet = text.sheet(&image).unwrap();
        let line = PlacedText {
            text: format!("{}}};", sheet.guide),
            left: 0.0,
            top: WIDTH as f32,
            right: 90.0,
            bottom: WIDTH as f32,
        };
        text.fill_from_sheet(&sheet, &[line]);

        assert_eq!(sheet.gaps.len(), 1);
        assert!(kept.contains("61\t\t\t}i"), "{kept}");
        assert_eq!(text.finished(), COPIED.join(LINE_BREAK));
    }

    #[test]
    fn a_small_letter_as_tall_as_a_capital_is_one() {
        let rows = ["57    def loads(JSON, own):", CODE[1], CODE[2], CODE[3]];
        let mut read = words(&rows);
        read.iter_mut().for_each(|word| word.text = word.text.replace("JSON", "JSoN"));
        let text = ScreenText::new(&drawn(&rows), read).unwrap().finished();

        assert!(text.starts_with("57\tdef loads(JSON, own):"), "{text}");
    }

    #[test]
    fn a_backtick_left_out_of_a_word_is_drawn_and_the_letters_go_around_it() {
        let rows = ["57    let path = join(`/api/users/9`);", CODE[1], CODE[2], CODE[3]];
        let missing = |text: &str| text.replace('`', "");
        let mut read = words(&rows);
        read.iter_mut().for_each(|word| word.text = missing(&word.text));
        let text = ScreenText::new(&drawn(&rows), read).unwrap();

        assert_eq!(text.rows[0].line().text, rows[0][6..]);
    }

    #[test]
    fn a_word_short_of_another_letter_does_not_slide_over_the_symbol_drawn_in_it() {
        let rows = ["57    use path, join;", CODE[1], CODE[2], CODE[3]];
        let mut read = words(&rows);
        read.iter_mut().filter(|word| word.text == "path,").for_each(|word| word.text = "ath,".to_owned());
        let text = ScreenText::new(&drawn(&rows), read).unwrap();

        assert_eq!((text.rows[0].misfits.len(), text.rows[0].cells[&8].as_str()), (1, ","));
    }

    #[test]
    fn a_word_read_with_letters_missing_is_kept() {
        let mut read = words(&CODE);
        read.iter_mut().filter(|word| word.text == "&[Group])").for_each(|word| word.text = "&)".to_owned());
        let text = ScreenText::new(&drawn(&CODE), read).unwrap().finished();

        assert!(text.contains("fn starts(&self, groups: &) -> bool {"), "{text}");
    }

    #[test]
    fn beside_the_numbers_only_a_closing_bracket_counts_as_text() {
        let mut text = ScreenText::new(&drawn(&CODE), words(&CODE)).unwrap();
        let gap = |row: usize| Gap { row, start: -2, cells: 1 };
        text.fill_gap(gap(0), vec!['v']);
        text.fill_gap(gap(5), vec!['}']);

        assert!(text.rows[0].cells.keys().all(|cell| *cell >= 0));
        assert_eq!(text.rows[5].cells[&-2], "}");
    }

    #[test]
    fn a_picture_in_the_area_is_not_read_again() {
        let picture = "x".repeat(90);
        let rows = [CODE[0], CODE[1], CODE[2], &picture];
        let image = drawn(&rows);
        let text = ScreenText::new(&image, words(&rows[..3])).unwrap();

        assert!(text.sheet(&image).is_none());
    }

    #[test]
    fn an_area_with_nothing_read_gives_no_text() {
        assert!(ScreenText::new(&drawn(&[""]), Vec::new()).is_none());
    }
}
