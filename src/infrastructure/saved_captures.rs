use std::{fs::File, io::Read, os::windows::fs::MetadataExt, path::Path, ptr, slice};

use windows::{
    Win32::{
        Foundation::{FILETIME, GENERIC_READ, SYSTEMTIME},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
            WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
        },
    },
    core::{HSTRING, Result},
};

use super::screenshots::moment_of;
use crate::domain::{geometry::Size, image::Image, settings::Moment};

const PNG_HEADER_LENGTH: usize = 24;
const PNG_WIDTH_AT: usize = 16;
const PNG_HEIGHT_AT: usize = 20;
const HIGH_HALF_SHIFT: u32 = 32;
const FIRST_FRAME: u32 = 0;
const BYTES_PER_PIXEL: u32 = 4;
const NO_ALPHA_THRESHOLD: f64 = 0.0;

pub struct SavedCapture {
    pub size: Size,
    pub saved_at: Moment,
}

pub fn details(file: &Path) -> Option<SavedCapture> {
    Some(SavedCapture { size: png_size(file)?, saved_at: written_at(file)? })
}

fn png_size(file: &Path) -> Option<Size> {
    let mut header = [0u8; PNG_HEADER_LENGTH];
    File::open(file).ok()?.read_exact(&mut header).ok()?;

    Some(Size {
        width: number_at(&header, PNG_WIDTH_AT),
        height: number_at(&header, PNG_HEIGHT_AT),
    })
}

fn number_at(header: &[u8; PNG_HEADER_LENGTH], at: usize) -> i32 {
    u32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]) as i32
}

fn written_at(file: &Path) -> Option<Moment> {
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
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let name = HSTRING::from(file);
        let decoder = factory.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(FIRST_FRAME)?;
        let converter = factory.CreateFormatConverter()?;

        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            NO_ALPHA_THRESHOLD,
            WICBitmapPaletteTypeCustom,
        )?;

        let (mut width, mut height) = (0, 0);
        converter.GetSize(&mut width, &mut height)?;
        let mut pixels = vec![0u32; (width * height) as usize];
        let bytes = slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), size_of_val(pixels.as_slice()));
        converter.CopyPixels(ptr::null(), width * BYTES_PER_PIXEL, bytes)?;

        Ok(Image {
            width: width as i32,
            height: height as i32,
            bgra_pixels: pixels,
        })
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    use super::*;
    use crate::infrastructure::screenshots::{SCREENSHOT, now, write_png};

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
    fn a_missing_file_has_no_details_and_cannot_be_read() {
        let file = Path::new("C:\\capta-test-no-such-folder\\gone.png");

        assert!(details(file).is_none());
        assert!(read(file).is_err());
    }
}
