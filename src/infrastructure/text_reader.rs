use std::{
    rc::Rc,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
};

use windows::{
    Globalization,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::{OcrEngine, OcrLine, OcrWord},
    Storage::Streams::DataWriter,
    Win32::Foundation::HWND,
    core::{HSTRING, Result},
};

use super::{
    clipboard::copy_text, enlarging::twice_as_large, process::release_free_heap_memory, reader_process::ReaderProcess,
};
use crate::{
    application::ports::{DeliveryFailure, Destination, ReadText, Receipt, SettingsStore},
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        picture::Picture,
        private_data::Word,
        qr::{QrCode, read_codes},
        screen_text::{
            ScreenText,
            letter_grid::{PlacedText, has_one_letter_width},
        },
        settings::Language,
    },
};

const LINE_BREAK: &str = "\r\n";
const MARGIN: i32 = 16;
const ENLARGED: f32 = 2.0;
const READERS: i32 = 4;
const SHORTEST_BAND: i32 = 120;
const TALLEST_BAND: i32 = 300;
const MOST_STRAY_LETTERS: usize = 12;
const BESIDE_A_CODE: i32 = 2;
const TALLEST_READ_APART: i32 = 1_100;
const BETWEEN_WORDS: &str = " ";

struct Line {
    text: String,
    words: Vec<Word>,
}

enum Reading {
    Settled(Result<ReadText>),
    Fallback(ReadText),
    NotRebuilt,
}

pub struct ReadingText(Receiver<std::result::Result<ReadText, DeliveryFailure>>);

impl ReadingText {
    pub fn already(read: ReadText) -> ReadingText {
        let (told, reading) = mpsc::channel();
        let _ = told.send(Ok(read));

        ReadingText(reading)
    }

    pub fn read(&self) -> Option<std::result::Result<ReadText, DeliveryFailure>> {
        match self.0.try_recv() {
            Ok(read) => Some(read),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(DeliveryFailure::NotRead)),
        }
    }
}

pub struct TextCopy {
    owner: HWND,
    settings: Rc<dyn SettingsStore>,
}

impl TextCopy {
    pub fn new(owner: HWND, settings: Rc<dyn SettingsStore>) -> TextCopy {
        TextCopy { owner, settings }
    }
}

impl TextCopy {
    pub fn start_reading(&self, image: Image) -> ReadingText {
        let (read, reading) = mpsc::channel();
        let language = self.settings.load().language;

        thread::spawn(move || {
            let _ = read.send(readable_text(&image, language));
        });

        ReadingText(reading)
    }

    pub fn copy(
        &self,
        read: std::result::Result<ReadText, DeliveryFailure>,
    ) -> std::result::Result<Receipt, DeliveryFailure> {
        let ReadText { text, .. } = read?;

        copy_text(self.owner, &text).map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

impl Destination for TextCopy {
    fn deliver(&self, picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        self.copy(readable_text(&picture.image, self.settings.load().language))
    }
}

fn readable_text(image: &Image, language: Language) -> std::result::Result<ReadText, DeliveryFailure> {
    let largest = largest_side().map_err(|_| DeliveryFailure::NotRead)?;

    if image.width > largest {
        return Err(DeliveryFailure::TooWideToRead(largest));
    }

    let read = read_as_on_screen(image, language);
    let may_be_only_a_code = read.as_ref().map_or(true, |read| read.text.chars().count() <= MOST_STRAY_LETTERS);

    if let Some(told) = may_be_only_a_code.then(|| told_by_codes(image, language)).flatten() {
        return Ok(told);
    }

    let read = read.map_err(|_| DeliveryFailure::NotRead)?;

    if read.text.is_empty() {
        return Err(DeliveryFailure::NoText);
    }

    Ok(read)
}

fn told_by_codes(image: &Image, language: Language) -> Option<ReadText> {
    let codes = Some(read_codes(image)).filter(|codes| !codes.is_empty())?;
    let beside = read_as_on_screen(&without(image, &codes), language).ok().filter(|beside| !beside.text.is_empty());

    Some(beside.unwrap_or_else(|| in_words(codes.iter().map(|code| code.text.as_str()))))
}

fn without(image: &Image, codes: &[QrCode]) -> Image {
    let mut left = rows_of(image, 0, image.height);
    let whole = Rect::sized(Point::default(), Size { width: image.width, height: image.height });
    let place = |x: i32, y: i32| (y * image.width + x) as usize;

    for area in codes.iter().filter_map(|code| code.area.inflated(BESIDE_A_CODE).intersection(whole)) {
        let paper = image.bgra_pixels[place(area.left, area.top)];

        for row in area.top..area.bottom {
            left.bgra_pixels[place(area.left, row)..place(area.right, row)].fill(paper);
        }
    }

    left
}

fn in_words<'a>(lines: impl Iterator<Item = &'a str>) -> ReadText {
    ReadText {
        text: lines.collect::<Vec<_>>().join(LINE_BREAK),
        is_code: false,
    }
}

fn as_code(text: ScreenText) -> ReadText {
    ReadText { text: text.finished(), is_code: true }
}

fn read_as_on_screen(image: &Image, language: Language) -> Result<ReadText> {
    let reader = ReaderProcess::installed();

    match reader.and_then(|mut reader| read_by(&mut reader, image)) {
        Some(text) => Ok(text),
        None => read_by_windows(image, language),
    }
}

fn read_by(reader: &mut ReaderProcess, image: &Image) -> Option<ReadText> {
    let rows = rows_read_by(reader, image)?;
    let words = rows.concat();
    let as_on_screen = has_one_letter_width(&words).then(|| ScreenText::new(image, words)).flatten();
    release_free_heap_memory();

    let Some(mut text) = as_on_screen else {
        return Some(in_lines(&rows));
    };

    if let Some(sheet) = text.sheet(image) {
        text.fill_from_sheet(&sheet, &rows_read_by(reader, &sheet.image)?.concat());
    }

    Some(as_code(text))
}

fn rows_read_by(reader: &mut ReaderProcess, image: &Image) -> Option<Vec<Vec<PlacedText>>> {
    let mut rows = Vec::new();
    let mut top = 0;

    for band in bands(image, TALLEST_READ_APART) {
        let read = reader.rows_in(&band).ok()?;
        rows.extend(read.into_iter().map(|row| row.into_iter().map(|word| word.lowered(top as f32)).collect()));
        top += band.height;
    }

    Some(rows)
}

fn in_lines(rows: &[Vec<PlacedText>]) -> ReadText {
    let lines: Vec<String> = rows.iter().map(|row| in_one_line(row)).collect();

    in_words(lines.iter().map(String::as_str))
}

fn in_one_line(row: &[PlacedText]) -> String {
    row.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(BETWEEN_WORDS)
}

fn read_by_windows(image: &Image, language: Language) -> Result<ReadText> {
    let (read, readings) = mpsc::channel();
    let picture = Arc::new(rows_of(image, 0, image.height));

    read_apart(picture.clone(), read.clone(), move |picture| read_plain(picture, language));
    read_apart(picture, read, read_rebuilt);

    first_settled(readings)
}

fn read_apart(picture: Arc<Image>, read: Sender<Reading>, reading: impl FnOnce(&Image) -> Reading + Send + 'static) {
    thread::spawn(move || {
        let _ = read.send(reading(&picture));
        drop(picture);
        release_free_heap_memory();
    });
}

fn first_settled(readings: Receiver<Reading>) -> Result<ReadText> {
    let mut fallback = ReadText::default();

    for reading in readings {
        match reading {
            Reading::Settled(text) => return text,
            Reading::Fallback(text) => fallback = text,
            Reading::NotRebuilt => {}
        }
    }

    Ok(fallback)
}

fn read_plain(image: &Image, language: Language) -> Reading {
    let lines = match read_lines(image, language) {
        Ok(lines) => lines,
        Err(error) => return Reading::Settled(Err(error)),
    };
    let text = in_words(lines.iter().map(|line| line.text.as_str()));

    if has_one_letter_width(&placed(lines, 1.0)) { Reading::Fallback(text) } else { Reading::Settled(Ok(text)) }
}

fn read_rebuilt(image: &Image) -> Reading {
    rebuilt(image).ok().flatten().map_or(Reading::NotRebuilt, |text| Reading::Settled(Ok(text)))
}

fn rebuilt(image: &Image) -> Result<Option<ReadText>> {
    let words = read_enlarged(image)?;

    if !has_one_letter_width(&words) {
        return Ok(None);
    }

    let Some(mut text) = ScreenText::new(image, words) else {
        return Ok(None);
    };

    if let Some(sheet) = text.sheet(image) {
        text.fill_from_sheet(&sheet, &read_enlarged(&sheet.image)?);
    }

    Ok(Some(as_code(text)))
}

fn read_enlarged(image: &Image) -> Result<Vec<PlacedText>> {
    let tallest = (image.height / READERS + 1).clamp(SHORTEST_BAND, TALLEST_BAND);
    let bands = bands(image, tallest);
    let mut words = Vec::new();
    let mut top = 0;

    for batch in bands.chunks(READERS as usize) {
        let read: Vec<_> = thread::scope(|scope| {
            let readers: Vec<_> = batch.iter().map(|band| scope.spawn(|| read_twice_as_large(band))).collect();

            readers.into_iter().map(|reader| reader.join().unwrap_or_else(|_| Ok(Vec::new()))).collect()
        });

        for (band, read) in batch.iter().zip(read) {
            words.extend(read?.into_iter().map(|word| word.lowered(top as f32)));
            top += band.height;
        }
    }

    Ok(words)
}

fn read_twice_as_large(image: &Image) -> Result<Vec<PlacedText>> {
    let picture = bitmap(&with_margin(&twice_as_large(image)))?;

    Ok(placed(lines_in(&engine(Language::English)?, &picture, 0)?, ENLARGED))
}

fn placed(lines: Vec<Line>, zoom: f32) -> Vec<PlacedText> {
    let place = |Word { text, area }| PlacedText {
        text,
        left: area.left as f32 / zoom,
        top: area.top as f32 / zoom,
        right: area.right as f32 / zoom,
        bottom: area.bottom as f32 / zoom,
    };

    lines.into_iter().flat_map(|line| line.words).map(place).collect()
}

pub fn read(image: &Image, language: Language) -> Result<String> {
    let lines = read_lines(image, language)?;

    Ok(in_words(lines.iter().map(|line| line.text.as_str())).text)
}

pub fn read_with(reader: &mut ReaderProcess, image: &Image) -> Option<String> {
    Some(in_lines(&rows_read_by(reader, image)?).text)
}

pub fn read_words(image: &Image, language: Language) -> Result<Vec<Vec<Word>>> {
    Ok(read_lines(image, language)?.into_iter().map(|line| line.words).collect())
}

pub fn read_words_apart(image: &Image) -> Option<Vec<Vec<Word>>> {
    let rows = rows_read_by(&mut ReaderProcess::installed()?, image)?;

    Some(rows.into_iter().map(|row| row.into_iter().map(in_whole_pixels).collect()).collect())
}

fn in_whole_pixels(word: PlacedText) -> Word {
    let area = Rect {
        left: word.left.floor() as i32,
        top: word.top.floor() as i32,
        right: word.right.ceil() as i32,
        bottom: word.bottom.ceil() as i32,
    };

    Word { text: word.text, area }
}

fn read_lines(image: &Image, language: Language) -> Result<Vec<Line>> {
    let engine = engine(language)?;
    let mut lines = Vec::new();
    let mut top = 0;

    for band in bands(image, largest_side()?) {
        lines.extend(lines_in(&engine, &bitmap(&with_margin(&band))?, top)?);
        top += band.height;
    }

    Ok(lines)
}

fn lines_in(engine: &OcrEngine, picture: &SoftwareBitmap, top: i32) -> Result<Vec<Line>> {
    let recognized = engine.RecognizeAsync(picture)?.join()?;
    let to_picture = Point { x: -MARGIN, y: top - MARGIN };

    let line_of = |line: OcrLine| {
        let words = line.Words()?.into_iter().map(|word| word_at(&word, to_picture)).collect::<Result<_>>()?;

        Ok(Line { text: line.Text()?.to_string_lossy(), words })
    };

    recognized.Lines()?.into_iter().map(line_of).collect()
}

fn word_at(word: &OcrWord, to_picture: Point) -> Result<Word> {
    let found = word.BoundingRect()?;

    let area = Rect {
        left: found.X.floor() as i32,
        top: found.Y.floor() as i32,
        right: (found.X + found.Width).ceil() as i32,
        bottom: (found.Y + found.Height).ceil() as i32,
    };

    Ok(Word {
        text: word.Text()?.to_string_lossy(),
        area: area.translated(to_picture),
    })
}

fn largest_side() -> Result<i32> {
    Ok(OcrEngine::MaxImageDimension()? as i32 - 2 * MARGIN)
}

fn bands(image: &Image, tallest: i32) -> Vec<Image> {
    let next_cut = |start: &i32| (*start < image.height).then(|| band_end(image, *start, tallest.max(1)));
    let cuts: Vec<i32> = std::iter::successors(Some(0), next_cut).collect();

    cuts.windows(2).map(|cut| rows_of(image, cut[0], cut[1])).collect()
}

fn band_end(image: &Image, start: i32, tallest: i32) -> i32 {
    let limit = (start + tallest).min(image.height);

    if limit == image.height {
        return limit;
    }

    (start + tallest / 2 + 1..=limit).rev().min_by_key(|row| color_changes(image, *row)).unwrap_or(limit)
}

fn color_changes(image: &Image, row: i32) -> usize {
    let pixels = rows_of(image, row, row + 1).bgra_pixels;

    pixels.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

fn rows_of(image: &Image, top: i32, bottom: i32) -> Image {
    let width = image.width as usize;
    let pixels = image.bgra_pixels.get(top as usize * width..bottom as usize * width).unwrap_or_default();

    Image {
        width: image.width,
        height: bottom - top,
        bgra_pixels: pixels.to_vec(),
    }
}

fn engine(language: Language) -> Result<OcrEngine> {
    let tag = Globalization::Language::CreateLanguage(&HSTRING::from(tag_of(language)));
    let chosen = tag.and_then(|tag| OcrEngine::TryCreateFromLanguage(&tag));

    chosen.or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages()).or_else(|_| first_available_engine())
}

fn tag_of(language: Language) -> &'static str {
    match language {
        Language::Portuguese => "pt-BR",
        Language::English => "en-US",
    }
}

fn first_available_engine() -> Result<OcrEngine> {
    let language = OcrEngine::AvailableRecognizerLanguages()?.GetAt(0)?;

    OcrEngine::TryCreateFromLanguage(&language)
}

fn with_margin(image: &Image) -> Image {
    let background = image.bgra_pixels.first().copied().unwrap_or_default();
    let width = image.width + 2 * MARGIN;
    let above_and_below = vec![background; (width * MARGIN) as usize];
    let beside = [background; MARGIN as usize];
    let row_length = image.width.max(1) as usize;
    let rows = image.bgra_pixels.chunks(row_length).flat_map(|row| beside.iter().chain(row).chain(&beside));
    let pixels = above_and_below.iter().chain(rows).chain(&above_and_below).copied().collect();

    Image {
        width,
        height: image.height + 2 * MARGIN,
        bgra_pixels: pixels,
    }
}

fn bitmap(image: &Image) -> Result<SoftwareBitmap> {
    let bytes: Vec<u8> = image.bgra_pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bytes)?;
    drop(bytes);
    let buffer = writer.DetachBuffer()?;

    SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        image.width,
        image.height,
        BitmapAlphaMode::Ignore,
    )
}

#[cfg(test)]
pub mod tests {
    use windows::Win32::System::Com::CoIncrementMTAUsage;

    use super::*;
    use crate::{
        application::ports::SettingsNotSaved,
        domain::{
            qr::tests::{LINK, PAPER, screen},
            settings::Settings,
            shapes::{Canvas, Font, PALETTE},
        },
        infrastructure::{
            fonts::{CODE_FACE, Fonts, TEXT_FACE, Typeface},
            frame::Frame,
            renderer::FrameCanvas,
        },
    };

    const WHITE_PAPER: u32 = 0xFFFF_FFFF;
    const DARK_PAPER: u32 = 0xFF19_1919;
    const BLACK_INK: usize = PALETTE.len() - 1;
    const WHITE_INK: usize = PALETTE.len() - 2;

    pub fn keep_the_windows_reader_loaded() {
        let _ = unsafe { CoIncrementMTAUsage() };
    }

    pub fn written(lines: &[&str], height: i32) -> Image {
        keep_the_windows_reader_loaded();
        let size = Size { width: 40 * height, height: 3 * height * lines.len() as i32 };
        let mut frame = paper(size, WHITE_PAPER);
        let screen = Frame::blank(size).unwrap();
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let mut canvas = FrameCanvas::new(&mut frame, Point::default(), &screen, &fonts);

        for (line, top) in lines.iter().zip((height..).step_by(3 * height as usize)) {
            canvas.write(Point { x: height, y: top }, line, Font { color: PALETTE[BLACK_INK], height });
        }

        frame.image()
    }

    #[test]
    fn an_area_with_only_a_code_gives_what_the_code_says_and_one_with_text_gives_the_text() {
        let alone = screen(&[(&LINK, Point { x: 40, y: 60 })], [PAPER, 0xFF00_0000]);
        let line = written(&["Mesa 12"], 24);
        let size_of = |image: &Image| Size { width: image.width, height: image.height };
        let below = Point { x: 0, y: line.height };
        let mut labeled = Frame::blank(Size { width: line.width, height: line.height + alone.height }).unwrap();
        labeled.fill(labeled.bounds(), Point::default(), PAPER);
        labeled.paste(Rect::sized(Point::default(), size_of(&line)), Point::default(), &line.bgra_pixels);
        labeled.paste(Rect::sized(below, size_of(&alone)), Point::default(), &alone.bgra_pixels);

        assert_eq!(readable_text(&alone, Language::Portuguese), Ok(in_words(["https://exemplo.com"].into_iter())));
        assert_eq!(readable_text(&labeled.image(), Language::Portuguese), Ok(in_words(["Mesa 12"].into_iter())));
    }

    fn cut_close(line: &str, height: i32) -> Image {
        let size = Size { width: 20 * height, height: 2 * height };
        let mut frame = paper(size, DARK_PAPER);
        let screen = Frame::blank(size).unwrap();
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let font = Font { color: PALETTE[WHITE_INK], height };
        let corner = Point { x: height / 2, y: height / 2 };
        FrameCanvas::new(&mut frame, Point::default(), &screen, &fonts).write(corner, line, font);

        frame.image()
    }

    fn paper(size: Size, color: u32) -> Frame {
        let mut frame = Frame::blank(size).unwrap();
        frame.fill(Rect::sized(Point::default(), size), Point::default(), color);

        frame
    }

    fn striped(rows: &[u32], width: i32) -> Image {
        let bgra_pixels = rows.iter().flat_map(|row| (0..width).map(move |column| row + column as u32 % 2)).collect();

        Image { width, height: rows.len() as i32, bgra_pixels }
    }

    #[test]
    fn a_tall_image_is_cut_into_bands_at_a_plain_row_no_taller_than_the_largest_side() {
        let image = Image { width: 2, height: 10, bgra_pixels: (0..20).collect() };
        let mut ruled = image.bgra_pixels.clone();
        ruled[12..14].fill(5);
        let ruled = Image { bgra_pixels: ruled, ..image };
        let heights = |image: &Image| bands(image, 7).iter().map(|band| band.height).collect::<Vec<_>>();

        assert_eq!(heights(&ruled), [6, 4]);
        assert_eq!(bands(&ruled, 7)[1].bgra_pixels[..2], [5, 5]);
        assert_eq!(heights(&striped(&[0; 10], 2)), [7, 3]);
        assert_eq!(heights(&striped(&[0; 3], 2)), [3]);
        assert!(bands(&Image { width: 0, height: 0, bgra_pixels: Vec::new() }, 7).is_empty());
    }

    struct DefaultSettings;

    impl SettingsStore for DefaultSettings {
        fn load(&self) -> Settings {
            Settings::default()
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    fn sleep_briefly<T>() -> Option<T> {
        thread::sleep(std::time::Duration::from_millis(5));
        None
    }

    #[test]
    fn a_reading_started_in_the_background_arrives_later_with_its_failure() {
        keep_the_windows_reader_loaded();
        let largest = largest_side().unwrap();
        let too_wide = Image {
            width: largest + 1,
            height: 1,
            bgra_pixels: vec![0; largest as usize + 1],
        };
        let reading = TextCopy::new(HWND::default(), Rc::new(DefaultSettings)).start_reading(too_wide);
        let read = std::iter::repeat_with(|| reading.read()).find_map(|read| read.or_else(sleep_briefly));

        assert_eq!(read, Some(Err(DeliveryFailure::TooWideToRead(largest))));
    }

    #[test]
    fn the_margin_takes_the_corner_color_around_the_image() {
        let image = Image { width: 2, height: 1, bgra_pixels: vec![7, 9] };
        let framed = with_margin(&image);
        let row = |y: i32| &framed.bgra_pixels[(y * framed.width) as usize..((y + 1) * framed.width) as usize];

        assert_eq!((framed.width, framed.height), (2 + 2 * MARGIN, 1 + 2 * MARGIN));
        assert!(row(0).iter().all(|pixel| *pixel == 7));
        assert_eq!(row(MARGIN)[MARGIN as usize..MARGIN as usize + 2], [7, 9]);
        assert!(row(MARGIN)[MARGIN as usize + 2..].iter().all(|pixel| *pixel == 7));
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn text_on_the_screen_is_read_line_by_line() {
        let lines = ["Captura de tela salva", "Arquivo 2026-12-10.png"];

        for height in [12, 16, 28] {
            assert_eq!(
                read(&written(&lines, height), Language::Portuguese).unwrap(),
                lines.join(LINE_BREAK),
                "{height}"
            );
        }
    }

    #[test]
    fn the_first_reading_that_settles_wins_and_the_plain_one_waits_for_the_other() {
        let settled = |readings: Vec<Reading>| {
            let (read, coming) = mpsc::channel();
            readings.into_iter().for_each(|reading| read.send(reading).unwrap());
            drop(read);

            first_settled(coming)
        };
        let plain = || Reading::Fallback(in_words(["plain"].into_iter()));
        let rebuilt = || Reading::Settled(Ok(in_words(["rebuilt"].into_iter())));
        let failed = || Reading::Settled(Err(windows::Win32::Foundation::E_FAIL.into()));

        assert_eq!(settled(vec![plain(), rebuilt()]).unwrap().text, "rebuilt");
        assert_eq!(settled(vec![rebuilt(), plain()]).unwrap().text, "rebuilt");
        assert_eq!(settled(vec![plain(), Reading::NotRebuilt]).unwrap().text, "plain");
        assert_eq!(settled(vec![Reading::NotRebuilt, plain()]).unwrap().text, "plain");
        assert!(settled(vec![Reading::NotRebuilt, failed()]).is_err());
    }

    fn written_in(typeface: Typeface, lines: &[&str], height: i32) -> Image {
        let size = Size {
            width: 46 * height,
            height: 2 * height * (lines.len() as i32 + 1),
        };
        let mut frame = paper(size, DARK_PAPER);
        let screen = Frame::blank(size).unwrap();
        let fonts = Fonts::new(typeface).unwrap();
        let mut canvas = FrameCanvas::new(&mut frame, Point::default(), &screen, &fonts);

        for (line, top) in lines.iter().zip((height..).step_by(3 * height as usize / 2)) {
            canvas.write(Point { x: height, y: top }, line, Font { color: PALETTE[WHITE_INK], height });
        }

        frame.image()
    }

    #[test]
    #[ignore = "needs English text recognition in Windows"]
    fn code_keeps_its_line_numbers_and_levels() {
        let code = [
            "57    impl Pattern {",
            "58        fn starts(&self, groups: &[Group]) {",
            "59            let Some(groups) = groups.get(..self.digits.len()) else {",
            "60                return false;",
            "61            };",
        ];
        let copied = [
            "57\timpl Pattern {",
            "58\t\tfn starts(&self, groups: &[Group]) {",
            "59\t\t\tlet Some(groups) = groups.get(..self.digits.len()) else {",
            "60\t\t\t\treturn false;",
            "61\t\t\t};",
        ];

        assert_eq!(
            read_as_on_screen(&written_in(CODE_FACE, &code, 18), Language::Portuguese).unwrap(),
            ReadText { text: copied.join(LINE_BREAK), is_code: true }
        );
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn common_text_is_copied_as_it_was_read_before() {
        let lines = [
            "A reunião de amanhã mudou para as 14:30,",
            "na sala 2. Leve o relatório de vendas",
            "e a lista de clientes, por favor.",
        ];
        let image = written_in(TEXT_FACE, &lines, 18);

        assert_eq!(
            read_as_on_screen(&image, Language::Portuguese).unwrap().text,
            read(&image, Language::Portuguese).unwrap()
        );
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn light_text_cut_close_to_its_edges_is_read() {
        let line = "Quer testar no app para eu commitar";

        for height in [14, 16, 20] {
            assert_eq!(read(&cut_close(line, height), Language::Portuguese).unwrap(), line, "{height}");
        }
    }

    #[test]
    #[ignore = "needs Portuguese text recognition in Windows"]
    fn portuguese_accents_come_out_right_even_with_another_windows_language() {
        let line = "Não testei no app, área de transferência";

        for height in [16, 20] {
            assert_eq!(read(&written(&[line], height), Language::Portuguese).unwrap(), line, "{height}");
        }
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn a_capture_taller_than_the_engine_reads_is_read_whole() {
        let size = Size { width: 600, height: 12_000 };
        let mut frame = paper(size, WHITE_PAPER);
        let screen = Frame::blank(size).unwrap();
        let fonts = Fonts::new(TEXT_FACE).unwrap();
        let mut canvas = FrameCanvas::new(&mut frame, Point::default(), &screen, &fonts);
        let font = Font { color: PALETTE[BLACK_INK], height: 20 };
        canvas.write(Point { x: 20, y: 20 }, "Primeira linha", font);
        canvas.write(Point { x: 20, y: 11_900 }, "Fim da captura", font);

        assert_eq!(
            read(&frame.image(), Language::Portuguese).unwrap(),
            ["Primeira linha", "Fim da captura"].join(LINE_BREAK)
        );
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn each_word_comes_with_the_place_it_was_written() {
        let lines = read_words(&written(&["Ana Exemplo", "ana@exemplo.com"], 24), Language::Portuguese).unwrap();
        let [first, second] = &lines[..] else {
            panic!("{lines:?}");
        };

        assert_eq!([first[0].text.as_str(), &first[1].text, &second[0].text], ["Ana", "Exemplo", "ana@exemplo.com"]);
        assert!(first[0].area.left >= 24 && first[0].area.right < first[1].area.left);
        assert!(first[0].area.top >= 24 && first[0].area.bottom <= 56 && second[0].area.top >= 96);
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn an_area_without_text_reads_as_nothing() {
        assert_eq!(read(&written(&[""], 20), Language::Portuguese).unwrap(), "");
    }
}
