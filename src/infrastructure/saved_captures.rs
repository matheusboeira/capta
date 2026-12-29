use std::{fs::File, io::Read, ops::RangeInclusive, os::windows::fs::MetadataExt, path::Path, ptr, slice};

use windows::{
    Win32::{
        Foundation::{FILETIME, GENERIC_READ, SYSTEMTIME},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
            IWICBitmapFrameDecode, IWICBitmapSource, IWICFormatConverter, IWICImagingFactory, WICBitmapDitherTypeNone,
            WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
        },
    },
    core::{GUID, HSTRING, Result},
};

use super::screenshots::moment_of;
use crate::domain::{
    geometry::{Point, Rect, Size},
    image::Image,
    settings::Moment,
};

const HEADER_LIMIT: u64 = 16 * 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_WIDTH_AT: usize = 16;
const PNG_HEIGHT_AT: usize = 20;
const JPEG_SIGNATURE: &[u8] = &[0xFF, 0xD8];
const JPEG_MARKER_START: u8 = 0xFF;
const JPEG_FRAME_MARKERS: RangeInclusive<u8> = 0xC0..=0xCF;
const JPEG_MARKERS_THAT_ARE_NOT_FRAMES: [u8; 3] = [0xC4, 0xC8, 0xCC];
const JPEG_MARKER_LENGTH: usize = 2;
const JPEG_HEIGHT_AT: usize = 5;
const JPEG_WIDTH_AT: usize = 7;
const HIGH_HALF_SHIFT: u32 = 32;
const FIRST_FRAME: u32 = 0;
const BYTES_PER_PIXEL: u32 = 4;
const NO_ALPHA_THRESHOLD: f64 = 0.0;

pub struct SavedCapture {
    pub size: Size,
    pub saved_at: Moment,
}

pub fn details(file: &Path) -> Option<SavedCapture> {
    Some(SavedCapture { size: image_size(file)?, saved_at: written_at(file)? })
}

fn image_size(file: &Path) -> Option<Size> {
    let mut header = Vec::new();
    File::open(file).ok()?.take(HEADER_LIMIT).read_to_end(&mut header).ok()?;

    png_size(&header).or_else(|| jpeg_size(&header))
}

fn png_size(header: &[u8]) -> Option<Size> {
    if !header.starts_with(PNG_SIGNATURE) {
        return None;
    }

    Some(Size {
        width: four_bytes_at(header, PNG_WIDTH_AT)?,
        height: four_bytes_at(header, PNG_HEIGHT_AT)?,
    })
}

fn jpeg_size(header: &[u8]) -> Option<Size> {
    if !header.starts_with(JPEG_SIGNATURE) {
        return None;
    }

    let mut at = JPEG_SIGNATURE.len();

    while let [JPEG_MARKER_START, marker, ..] = header.get(at..)? {
        if is_frame(*marker) {
            return Some(Size {
                width: two_bytes_at(header, at + JPEG_WIDTH_AT)?,
                height: two_bytes_at(header, at + JPEG_HEIGHT_AT)?,
            });
        }

        at += JPEG_MARKER_LENGTH + two_bytes_at(header, at + JPEG_MARKER_LENGTH)? as usize;
    }

    None
}

fn is_frame(marker: u8) -> bool {
    JPEG_FRAME_MARKERS.contains(&marker) && !JPEG_MARKERS_THAT_ARE_NOT_FRAMES.contains(&marker)
}

fn four_bytes_at(header: &[u8], at: usize) -> Option<i32> {
    let bytes = header.get(at..at + 4)?;

    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as i32)
}

fn two_bytes_at(header: &[u8], at: usize) -> Option<i32> {
    let bytes = header.get(at..at + 2)?;

    Some(i32::from(u16::from_be_bytes([bytes[0], bytes[1]])))
}

pub fn written_at(file: &Path) -> Option<Moment> {
    let written = file.metadata().ok()?.last_write_time();
    let file_time = FILETIME {
        dwLowDateTime: written as u32,
        dwHighDateTime: (written >> HIGH_HALF_SHIFT) as u32,
    };
    let mut universal = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();

    unsafe {
        FileTimeToSystemTime(&file_time, &mut universal).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &universal, &mut local).ok()?;
    }

    Some(moment_of(local))
}

pub fn read(file: &Path) -> Result<Image> {
    let (factory, frame) = decode(file)?;
    let converter = converted(&factory, &frame, &GUID_WICPixelFormat32bppBGRA)?;

    image_from(&converter)
}

pub fn thumbnail(file: &Path, frame: Size) -> Result<Image> {
    let (factory, picture) = decode(file)?;
    let converter = converted(&factory, &picture, &GUID_WICPixelFormat32bppPBGRA)?;
    let (mut width, mut height) = (0, 0);
    unsafe { converter.GetSize(&mut width, &mut height)? };
    let whole = Size { width: width as i32, height: height as i32 };
    let part = whole.part_to_fill(frame);
    let shown = part.map_or_else(|| whole.shrunk_to_fit(frame), |_| frame);
    let part = part.unwrap_or(Rect::sized(Point::default(), whole));
    let clipper = unsafe { factory.CreateBitmapClipper()? };
    let scaler = unsafe { factory.CreateBitmapScaler()? };

    let clip = WICRect {
        X: part.left,
        Y: part.top,
        Width: part.width(),
        Height: part.height(),
    };

    unsafe {
        clipper.Initialize(&converter, &clip)?;
        scaler.Initialize(&clipper, shown.width as u32, shown.height as u32, WICBitmapInterpolationModeFant)?;
    }

    image_from(&scaler)
}

fn decode(file: &Path) -> Result<(IWICImagingFactory, IWICBitmapFrameDecode)> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let name = HSTRING::from(file);
        let decoder = factory.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(FIRST_FRAME)?;

        Ok((factory, frame))
    }
}

fn converted(
    factory: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
    format: &GUID,
) -> Result<IWICFormatConverter> {
    unsafe {
        let converter = factory.CreateFormatConverter()?;

        converter.Initialize(
            frame,
            format,
            WICBitmapDitherTypeNone,
            None,
            NO_ALPHA_THRESHOLD,
            WICBitmapPaletteTypeCustom,
        )?;

        Ok(converter)
    }
}

fn image_from(source: &IWICBitmapSource) -> Result<Image> {
    let (mut width, mut height) = (0, 0);
    unsafe { source.GetSize(&mut width, &mut height)? };
    let mut pixels = vec![0u32; (width * height) as usize];
    let bytes = unsafe { slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), size_of_val(pixels.as_slice())) };
    unsafe { source.CopyPixels(ptr::null(), width * BYTES_PER_PIXEL, bytes)? };

    Ok(Image {
        width: width as i32,
        height: height as i32,
        bgra_pixels: pixels,
    })
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    use super::*;
    use crate::{
        domain::settings::DEFAULT_JPEG_QUALITY,
        infrastructure::screenshots::{
            SCREENSHOT, now,
            tests::{write_jpeg, write_png},
        },
    };

    const OPAQUE: u32 = 0xFF00_0000;

    #[test]
    fn a_saved_capture_gives_back_its_size_day_and_pixels() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let file = std::env::temp_dir().join(format!("capta-test-saved-capture-{}.png", std::process::id()));
        let pixels = vec![0x0012_3456, 0x00AB_CDEF, 0x0000_00FF, 0x00FF_0000, 0x0000_FF00, 0x0080_8080];
        let image = Image { width: 3, height: 2, bgra_pixels: pixels.clone() };
        write_png(&image, &file, SCREENSHOT).unwrap();
        let found = details(&file).unwrap();
        let read_back = read(&file).unwrap();
        let today = now();
        std::fs::remove_file(&file).unwrap();

        assert_eq!(found.size, Size { width: 3, height: 2 });
        assert_eq!(
            (found.saved_at.year, found.saved_at.month, found.saved_at.day),
            (today.year, today.month, today.day)
        );
        assert_eq!((read_back.width, read_back.height), (3, 2));
        assert_eq!(read_back.bgra_pixels, pixels.iter().map(|pixel| pixel | OPAQUE).collect::<Vec<_>>());
    }

    #[test]
    fn a_thumbnail_fills_its_frame_from_the_top_and_a_small_picture_keeps_its_size() {
        const INK: u32 = 0x0033_6699;
        const TOP_INK: u32 = 0x00CC_8844;
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let file = std::env::temp_dir().join(format!("capta-test-thumbnail-{}.png", std::process::id()));
        let mut bgra_pixels = vec![INK; 800];
        bgra_pixels[..400].fill(TOP_INK);
        write_png(&Image { width: 20, height: 40, bgra_pixels }, &file, SCREENSHOT).unwrap();
        let filling = thumbnail(&file, Size { width: 10, height: 10 }).unwrap();
        let whole = thumbnail(&file, Size { width: 40, height: 50 }).unwrap();
        std::fs::remove_file(&file).unwrap();

        assert_eq!((filling.width, filling.height), (10, 10));
        assert!(filling.bgra_pixels.iter().all(|pixel| *pixel == TOP_INK | OPAQUE));
        assert_eq!((whole.width, whole.height), (20, 40));
        assert_eq!(whole.bgra_pixels.last(), Some(&(INK | OPAQUE)));
    }

    #[test]
    fn the_size_of_a_jpeg_is_read_from_its_frame_header_past_the_other_segments() {
        let header = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46, 0xFF, 0xDB, 0x00, 0x03, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08,
            0x04, 0x38, 0x07, 0x80,
        ];

        assert_eq!(jpeg_size(&header), Some(Size { width: 1920, height: 1080 }));
        assert_eq!(jpeg_size(&header[..18]), None);
        assert_eq!(png_size(&header), None);
    }

    #[test]
    fn a_saved_jpeg_gives_back_its_size_and_pixels() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let file = std::env::temp_dir().join(format!("capta-test-saved-jpeg-{}.jpg", std::process::id()));
        let image = Image { width: 30, height: 20, bgra_pixels: vec![0xFF80_8080; 600] };
        write_jpeg(&image, &file, DEFAULT_JPEG_QUALITY);
        let found = details(&file).unwrap();
        let read_back = read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();

        assert_eq!(found.size, Size { width: 30, height: 20 });
        assert_eq!((read_back.width, read_back.height), (30, 20));
    }

    #[test]
    fn a_missing_file_has_no_details_and_cannot_be_read() {
        let file = Path::new("C:\\capta-test-no-such-folder\\gone.png");

        assert!(details(file).is_none());
        assert!(read(file).is_err());
        assert!(thumbnail(file, Size { width: 10, height: 10 }).is_err());
    }
}
