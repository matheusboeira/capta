use std::rc::Rc;

use windows::{
    Globalization,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::Foundation::HWND,
    core::{HSTRING, Result},
};

use super::clipboard::copy_text;
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{geometry::Rect, image::Image, settings::Language},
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
        let text = read(image, self.settings.load().language).map_err(|_| DeliveryFailure::NotRead)?;

        if text.is_empty() {
            return Err(DeliveryFailure::NoText);
        }

        copy_text(self.owner, &text).map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

pub fn read(image: &Image, language: Language) -> Result<String> {
    let recognized = engine(language)?.RecognizeAsync(&bitmap(&with_margin(image))?)?.join()?;
    let lines = recognized.Lines()?.into_iter().map(|line| line.Text().map(|text| text.to_string_lossy()));

    Ok(lines.collect::<Result<Vec<String>>>()?.join(LINE_BREAK))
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
    const BLACK_INK: usize = 5;
    const WHITE_INK: usize = 4;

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
    fn an_area_without_text_reads_as_nothing() {
        assert_eq!(read(&written(&[""], 20), Language::Portuguese).unwrap(), "");
    }
}
