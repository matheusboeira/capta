use std::{os::windows::ffi::OsStrExt, path::Path, ptr, rc::Rc, thread, time::Duration};

use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        Graphics::Gdi::{BI_BITFIELDS, BI_RGB, BITMAPINFOHEADER},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT, CLIPBOARD_FORMAT},
        },
        UI::Shell::DROPFILES,
    },
    core::{Error, Result, w},
};

use super::screenshots;
use crate::{
    application::ports::{CodeOutlet, DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{geometry::Rect, image::Image, picture::Picture, shapes::Color},
};

const OPEN_ATTEMPTS: u32 = 10;
const RETRY_DELAY: Duration = Duration::from_millis(20);
const BYTES_PER_PIXEL: usize = 4;
const BITS_PER_PIXEL: u16 = 32;
const INFO_HEADER_BYTES: usize = 40;
const BITFIELDS_MASK_BYTES: usize = 12;
const STANDARD_MASKS: [u32; 3] = [0x00FF_0000, 0x0000_FF00, 0x0000_00FF];
const PALETTE_ENTRY_BYTES: usize = 4;
const LARGEST_SIDE: i32 = 32_768;
const ALPHA: u32 = 0xFF00_0000;
const ALPHA_SHIFT: u32 = 24;

pub struct Clipboard {
    owner: HWND,
}

impl Clipboard {
    pub fn new(owner: HWND) -> Clipboard {
        Clipboard { owner }
    }
}

impl Destination for Clipboard {
    fn deliver(&self, picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        copy(self.owner, &picture.image).map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

impl CodeOutlet for Clipboard {
    fn take(&self, text: &str) -> std::result::Result<Receipt, DeliveryFailure> {
        copy_text(self.owner, text).map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

pub struct SeeThroughClipboard {
    owner: HWND,
}

impl SeeThroughClipboard {
    pub fn new(owner: HWND) -> SeeThroughClipboard {
        SeeThroughClipboard { owner }
    }
}

impl Destination for SeeThroughClipboard {
    fn deliver(&self, picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        copy_see_through(self.owner, &picture.image)
            .map(|_| Receipt::Copied)
            .map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

pub struct ColorClipboard {
    owner: HWND,
    settings: Rc<dyn SettingsStore>,
}

impl ColorClipboard {
    pub fn new(owner: HWND, settings: Rc<dyn SettingsStore>) -> ColorClipboard {
        ColorClipboard { owner, settings }
    }
}

impl Destination for ColorClipboard {
    fn deliver(&self, picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        let format = self.settings.load().color_format;
        let color = picture.image.bgra_pixels.first().map(|pixel| format.write(Color::from_bgra(*pixel)));
        let copied = color.ok_or_else(Error::empty).and_then(|color| copy_text(self.owner, &color));

        copied.map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

fn copy_see_through(owner: HWND, image: &Image) -> Result<()> {
    let png_format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    let png = screenshots::see_through_png_in_memory(image)?;

    let Ok(dib) = bottom_up_dib(&over_white(image)) else {
        let _ = unsafe { GlobalFree(Some(png)) };
        return Err(Error::from_thread());
    };

    place_all(owner, &[(dib, u32::from(CF_DIB.0)), (png, png_format)])
}

fn over_white(image: &Image) -> Image {
    let flattened = image.bgra_pixels.iter().map(|pixel| {
        let clear = 0xFF - (pixel >> ALPHA_SHIFT);

        (pixel + (clear | clear << 8 | clear << 16)) | ALPHA
    });

    Image {
        width: image.width,
        height: image.height,
        bgra_pixels: flattened.collect(),
    }
}

pub fn has_image() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_DIB.0.into()) }.is_ok()
}

pub fn pasted_image(owner: HWND) -> Option<Image> {
    let mut pasted = None;

    with_clipboard(owner, || {
        pasted = bytes_on_clipboard(CF_DIB).and_then(|bytes| image_from_dib(&bytes));
        Ok(())
    })
    .ok()?;

    pasted
}

pub fn pasted_text(owner: HWND) -> Option<String> {
    let mut pasted = None;

    with_clipboard(owner, || {
        pasted = bytes_on_clipboard(CF_UNICODETEXT);
        Ok(())
    })
    .ok()?;

    pasted.map(|bytes| text_from_utf16(&bytes))
}

fn text_from_utf16(bytes: &[u8]) -> String {
    let units = bytes.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair));
    let written: Vec<u16> = units.take_while(|unit| *unit != 0).collect();

    String::from_utf16_lossy(&written)
}

fn bytes_on_clipboard(format: CLIPBOARD_FORMAT) -> Option<Vec<u8>> {
    let memory = HGLOBAL(unsafe { GetClipboardData(format.0.into()) }.ok()?.0);
    let size = unsafe { GlobalSize(memory) };
    let start = unsafe { GlobalLock(memory).cast::<u8>() };

    if start.is_null() {
        return None;
    }

    let bytes = unsafe { std::slice::from_raw_parts(start, size) }.to_vec();
    let _ = unsafe { GlobalUnlock(memory) };

    Some(bytes)
}

struct DibLayout {
    width: usize,
    height: usize,
    is_bottom_up: bool,
    pixel_bytes: usize,
    first_pixel: usize,
}

fn image_from_dib(bytes: &[u8]) -> Option<Image> {
    let layout = dib_layout(bytes)?;
    let stride = (layout.width * layout.pixel_bytes).div_ceil(4) * 4;
    let rows = bytes.get(layout.first_pixel..)?;

    if rows.len() < stride * layout.height {
        return None;
    }

    let row_at = |index: usize| match layout.is_bottom_up {
        true => layout.height - 1 - index,
        false => index,
    };

    let pixel = |row: usize, column: usize| {
        let start = row_at(row) * stride + column * layout.pixel_bytes;
        let [blue, green, red] = [rows[start], rows[start + 1], rows[start + 2]];
        let alpha = rows.get(start + 3).copied().filter(|_| layout.pixel_bytes == 4).unwrap_or(0xFF);

        u32::from_le_bytes([blue, green, red, alpha])
    };

    let mut pixels: Vec<u32> = (0..layout.height)
        .flat_map(|row| (0..layout.width).map(move |column| (row, column)))
        .map(|(row, column)| pixel(row, column))
        .collect();

    if pixels.iter().all(|pixel| pixel & ALPHA == 0) {
        pixels.iter_mut().for_each(|pixel| *pixel |= ALPHA);
    }

    Some(Image {
        width: layout.width as i32,
        height: layout.height as i32,
        bgra_pixels: pixels,
    })
}

fn dib_layout(bytes: &[u8]) -> Option<DibLayout> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let half = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let header_bytes = word(0)? as usize;
    let (width, height) = (word(4)? as i32, word(8)? as i32);
    let (bits, compression, palette) = (half(14)?, word(16)?, word(32)? as usize);
    let is_standard_bitfields = compression == BI_BITFIELDS.0 && bits == BITS_PER_PIXEL;
    let masks = [40, 44, 48].map(|at| word(at).unwrap_or_default());

    let is_readable = header_bytes >= INFO_HEADER_BYTES
        && (1..=LARGEST_SIDE).contains(&width)
        && (1..=LARGEST_SIDE).contains(&height.abs())
        && (bits == 24 || bits == BITS_PER_PIXEL)
        && (compression == BI_RGB.0 || (is_standard_bitfields && masks == STANDARD_MASKS));

    if !is_readable {
        return None;
    }

    let has_trailing_masks = compression == BI_BITFIELDS.0 && header_bytes == INFO_HEADER_BYTES;
    let masks_bytes = usize::from(has_trailing_masks) * BITFIELDS_MASK_BYTES;

    Some(DibLayout {
        width: width as usize,
        height: height.unsigned_abs() as usize,
        is_bottom_up: height > 0,
        pixel_bytes: usize::from(bits / 8),
        first_pixel: header_bytes + masks_bytes + palette * PALETTE_ENTRY_BYTES,
    })
}

fn copy(owner: HWND, image: &Image) -> Result<()> {
    place(owner, bottom_up_dib(image)?, CF_DIB.0)
}

pub fn copy_text(owner: HWND, text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();

    place(owner, in_global_memory(&utf16_bytes(&units))?, CF_UNICODETEXT.0)
}

pub fn copy_file(owner: HWND, file: &Path) -> Result<()> {
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: true.into(),
        ..Default::default()
    };
    let header_bytes = unsafe { std::slice::from_raw_parts((&raw const header).cast::<u8>(), size_of::<DROPFILES>()) };
    let units: Vec<u16> = file.as_os_str().encode_wide().chain([0, 0]).collect();
    let bytes = [header_bytes, &utf16_bytes(&units)].concat();

    place(owner, in_global_memory(&bytes)?, CF_HDROP.0)
}

fn utf16_bytes(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
}

fn in_global_memory(bytes: &[u8]) -> Result<HGLOBAL> {
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len())? };
    let target = unsafe { GlobalLock(memory).cast::<u8>() };

    if target.is_null() {
        let _ = unsafe { GlobalFree(Some(memory)) };
        return Err(Error::from_thread());
    }

    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
        let _ = GlobalUnlock(memory);
    }

    Ok(memory)
}

fn place(owner: HWND, memory: HGLOBAL, format: u16) -> Result<()> {
    place_all(owner, &[(memory, u32::from(format))])
}

fn place_all(owner: HWND, contents: &[(HGLOBAL, u32)]) -> Result<()> {
    let mut placed = 0;

    let result = with_clipboard(owner, || unsafe {
        EmptyClipboard()?;

        for (memory, format) in contents {
            SetClipboardData(*format, Some(HANDLE(memory.0)))?;
            placed += 1;
        }

        Ok(())
    });

    for (memory, _) in &contents[placed..] {
        let _ = unsafe { GlobalFree(Some(*memory)) };
    }

    result
}

fn bottom_up_dib(image: &Image) -> Result<HGLOBAL> {
    let width = image.width as usize;
    let header_bytes = size_of::<BITMAPINFOHEADER>();
    let pixel_bytes = image.bgra_pixels.len() * BYTES_PER_PIXEL;

    let header = BITMAPINFOHEADER {
        biSize: header_bytes as u32,
        biWidth: image.width,
        biHeight: image.height,
        biPlanes: 1,
        biBitCount: BITS_PER_PIXEL,
        biCompression: BI_RGB.0,
        biSizeImage: pixel_bytes as u32,
        ..Default::default()
    };

    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, header_bytes + pixel_bytes)? };
    let target = unsafe { GlobalLock(memory).cast::<u8>() };

    if target.is_null() {
        let _ = unsafe { GlobalFree(Some(memory)) };
        return Err(Error::from_thread());
    }

    unsafe {
        target.cast::<BITMAPINFOHEADER>().write_unaligned(header);
        let rows = target.add(header_bytes).cast::<u32>();

        for (index, row) in image.bgra_pixels.chunks_exact(width).rev().enumerate() {
            ptr::copy_nonoverlapping(row.as_ptr(), rows.add(index * width), width);
        }

        let _ = GlobalUnlock(memory);
    }

    Ok(memory)
}

fn with_clipboard(owner: HWND, place: impl FnOnce() -> Result<()>) -> Result<()> {
    let is_open = (0..OPEN_ATTEMPTS).any(|_| open_or_wait(owner));

    if !is_open {
        return Err(Error::from_thread());
    }

    let placed = place();
    let _ = unsafe { CloseClipboard() };

    placed
}

fn open_or_wait(owner: HWND) -> bool {
    let is_open = unsafe { OpenClipboard(Some(owner)) }.is_ok();

    if !is_open {
        thread::sleep(RETRY_DELAY);
    }

    is_open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_image_is_stored_bottom_row_first_under_its_header() {
        let image = Image { width: 2, height: 2, bgra_pixels: vec![1, 2, 3, 4] };
        let memory = bottom_up_dib(&image).unwrap();

        let (header, pixels) = unsafe {
            let bytes = GlobalLock(memory).cast::<u8>();
            let header = bytes.cast::<BITMAPINFOHEADER>().read_unaligned();
            let rows = bytes.add(size_of::<BITMAPINFOHEADER>()).cast::<u32>();
            let pixels: Vec<u32> = (0..4).map(|index| rows.add(index).read_unaligned()).collect();
            let _ = GlobalUnlock(memory);
            let _ = GlobalFree(Some(memory));

            (header, pixels)
        };

        assert_eq!((header.biWidth, header.biHeight, header.biBitCount, header.biSizeImage), (2, 2, 32, 16));
        assert_eq!(pixels, [3, 4, 1, 2]);
    }

    #[test]
    fn a_pasted_text_ends_at_its_first_zero() {
        let units: Vec<u16> = "#1A73E8\0lixo".encode_utf16().collect();

        assert_eq!(text_from_utf16(&utf16_bytes(&units)), "#1A73E8");
    }

    fn dib(header_bytes: u32, width: i32, height: i32, bits: u16, compression: u32, rest: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; header_bytes as usize];
        bytes[0..4].copy_from_slice(&header_bytes.to_le_bytes());
        bytes[4..8].copy_from_slice(&width.to_le_bytes());
        bytes[8..12].copy_from_slice(&height.to_le_bytes());
        bytes[12..14].copy_from_slice(&1u16.to_le_bytes());
        bytes[14..16].copy_from_slice(&bits.to_le_bytes());
        bytes[16..20].copy_from_slice(&compression.to_le_bytes());
        bytes.extend_from_slice(rest);

        bytes
    }

    #[test]
    fn a_pasted_24_bit_picture_is_read_bottom_row_first_past_the_padding_of_each_row() {
        let bottom = [1, 2, 3, 4, 5, 6, 0, 0];
        let top = [7, 8, 9, 10, 11, 12, 0, 0];
        let image = image_from_dib(&dib(40, 2, 2, 24, BI_RGB.0, &[bottom, top].concat())).unwrap();

        assert_eq!((image.width, image.height), (2, 2));
        assert_eq!(image.bgra_pixels, [0xFF09_0807, 0xFF0C_0B0A, 0xFF03_0201, 0xFF06_0504]);
    }

    #[test]
    fn a_pasted_32_bit_picture_stored_top_down_keeps_its_alpha_unless_every_pixel_has_none() {
        let see_through = [1, 2, 3, 0x80, 4, 5, 6, 0xFF];
        let without_alpha = [1, 2, 3, 0, 4, 5, 6, 0];

        let kept = image_from_dib(&dib(40, 2, -1, 32, BI_RGB.0, &see_through)).unwrap();
        let filled = image_from_dib(&dib(40, 2, -1, 32, BI_RGB.0, &without_alpha)).unwrap();

        assert_eq!(kept.bgra_pixels, [0x8003_0201, 0xFF06_0504]);
        assert_eq!(filled.bgra_pixels, [0xFF03_0201, 0xFF06_0504]);
    }

    #[test]
    fn a_32_bit_picture_with_its_color_masks_after_the_header_starts_past_them() {
        let masks: Vec<u8> = STANDARD_MASKS.iter().flat_map(|mask| mask.to_le_bytes()).collect();
        let bytes = dib(40, 1, 1, 32, BI_BITFIELDS.0, &[masks, vec![1, 2, 3, 0xFF]].concat());

        assert_eq!(image_from_dib(&bytes).unwrap().bgra_pixels, [0xFF03_0201]);
    }

    #[test]
    fn a_see_through_picture_goes_to_older_apps_laid_over_white() {
        let clear = 0x0000_0000;
        let half_black = 0x8000_0000;
        let half_red = 0x8080_0000;
        let solid = 0xFF12_3456;
        let image = Image {
            width: 4,
            height: 1,
            bgra_pixels: vec![clear, half_black, half_red, solid],
        };

        assert_eq!(over_white(&image).bgra_pixels, [0xFFFF_FFFF, 0xFF7F_7F7F, 0xFFFF_7F7F, 0xFF12_3456]);
    }

    #[test]
    fn a_paletted_cut_short_or_odd_mask_picture_is_not_read() {
        let paletted = dib(40, 1, 1, 8, BI_RGB.0, &[0, 0, 0, 0, 0, 0, 0, 0]);
        let cut_short = dib(40, 4, 4, 32, BI_RGB.0, &[1, 2, 3, 4]);
        let odd_masks: Vec<u8> = [0xF800_u32, 0x07E0, 0x001F].iter().flat_map(|mask| mask.to_le_bytes()).collect();
        let odd = dib(40, 1, 1, 32, BI_BITFIELDS.0, &[odd_masks, vec![1, 2, 3, 4]].concat());

        assert!([paletted, cut_short, odd].iter().all(|bytes| image_from_dib(bytes).is_none()));
    }
}
