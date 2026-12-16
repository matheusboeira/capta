use std::rc::Rc;

use windows::{
    Globalization,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::{OcrEngine, OcrLine, OcrWord},
    Storage::Streams::DataWriter,
    Win32::Foundation::HWND,
    core::{HSTRING, Result},
};

use super::clipboard::copy_text;
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{
        geometry::{Point, Rect},
        image::Image,
        private_data::Word,
        settings::Language,
    },
};

const LINE_BREAK: &str = "\r\n";
const MARGIN: i32 = 16;

pub struct TextCopy {
    owner: HWND,
    settings: Rc<dyn SettingsStore>,
}

impl TextCopy {
    pub fn new(owner: HWND, settings: Rc<dyn SettingsStore>) -> TextCopy {
        TextCopy { owner, settings }
    }
}

impl Destination for TextCopy {
    fn deliver(&self, image: &Image, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        let largest = largest_side().map_err(|_| DeliveryFailure::NotRead)?;

        if image.width > largest {
            return Err(DeliveryFailure::TooWideToRead(largest));
        }

        let text = read(image, self.settings.load().language).map_err(|_| DeliveryFailure::NotRead)?;

        if text.is_empty() {
            return Err(DeliveryFailure::NoText);
        }

        copy_text(self.owner, &text).map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

pub fn read_words(image: &Image, language: Language) -> Result<Vec<Vec<Word>>> {
    let engine = engine(language)?;
    let mut lines = Vec::new();
    let mut top = 0;

    for band in bands(image, largest_side()?) {
        lines.extend(words_of_band(&engine, &band, top)?);
        top += band.height;
    }

    Ok(lines)
}

fn words_of_band(engine: &OcrEngine, band: &Image, top: i32) -> Result<Vec<Vec<Word>>> {
    let recognized = engine.RecognizeAsync(&bitmap(&with_margin(band))?)?.join()?;
    let to_picture = Point { x: -MARGIN, y: top - MARGIN };
    let words_of = |line: OcrLine| line.Words()?.into_iter().map(|word| word_at(&word, to_picture)).collect();

    recognized.Lines()?.into_iter().map(words_of).collect()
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

pub fn read(image: &Image, language: Language) -> Result<String> {
    let engine = engine(language)?;
    let texts =
        bands(image, largest_side()?).iter().map(|band| read_band(&engine, band)).collect::<Result<Vec<_>>>()?;

    Ok(texts.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(LINE_BREAK))
}

fn read_band(engine: &OcrEngine, band: &Image) -> Result<String> {
    let recognized = engine.RecognizeAsync(&bitmap(&with_margin(band))?)?.join()?;
    let lines = recognized.Lines()?.into_iter().map(|line| line.Text().map(|text| text.to_string_lossy()));

    Ok(lines.collect::<Result<Vec<String>>>()?.join(LINE_BREAK))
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

    (start + tallest / 2 + 1..limit).rev().find(|row| is_plain_row(image, *row)).unwrap_or(limit)
}

fn is_plain_row(image: &Image, row: i32) -> bool {
    let pixels = rows_of(image, row, row + 1).bgra_pixels;

    pixels.iter().all(|pixel| Some(pixel) == pixels.first())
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
mod tests {
    use super::*;
    use crate::{
        domain::{
            geometry::{Point, Size},
            shapes::{Canvas, Font, PALETTE},
        },
        infrastructure::{
            fonts::{Fonts, TEXT_FACE},
            frame::Frame,
            renderer::FrameCanvas,
        },
    };

    const WHITE_PAPER: u32 = 0xFFFF_FFFF;
    const DARK_PAPER: u32 = 0xFF19_1919;
    const BLACK_INK: usize = PALETTE.len() - 1;
    const WHITE_INK: usize = PALETTE.len() - 2;

    fn written(lines: &[&str], height: i32) -> Image {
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
