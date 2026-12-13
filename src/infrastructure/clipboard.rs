use std::{ptr, rc::Rc, thread, time::Duration};

use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::{CF_DIB, CF_UNICODETEXT},
        },
    },
    core::{Error, Result},
};

use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{geometry::Rect, image::Image, shapes::Color},
};

const OPEN_ATTEMPTS: u32 = 10;
const RETRY_DELAY: Duration = Duration::from_millis(20);
const BYTES_PER_PIXEL: usize = 4;
const BITS_PER_PIXEL: u16 = 32;

pub struct Clipboard {
    owner: HWND,
}

impl Clipboard {
    pub fn new(owner: HWND) -> Clipboard {
        Clipboard { owner }
    }
}

impl Destination for Clipboard {
    fn deliver(&self, image: &Image, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        copy(self.owner, image).map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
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
    fn deliver(&self, image: &Image, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        let format = self.settings.load().color_format;
        let color = image.bgra_pixels.first().map(|pixel| format.write(Color::from_bgra(*pixel)));
        let copied = color.ok_or_else(Error::empty).and_then(|color| copy_text(self.owner, &color));

        copied.map(|_| Receipt::Copied).map_err(|_| DeliveryFailure::ClipboardBusy)
    }
}

fn copy(owner: HWND, image: &Image) -> Result<()> {
    place(owner, bottom_up_dib(image)?, CF_DIB.0)
}

pub fn copy_text(owner: HWND, text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, size_of_val(units.as_slice()))? };
    let target = unsafe { GlobalLock(memory).cast::<u16>() };

    if target.is_null() {
        let _ = unsafe { GlobalFree(Some(memory)) };
        return Err(Error::from_thread());
    }

    unsafe {
        ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
        let _ = GlobalUnlock(memory);
    }

    place(owner, memory, CF_UNICODETEXT.0)
}

fn place(owner: HWND, memory: HGLOBAL, format: u16) -> Result<()> {
    let placed = with_clipboard(owner, || unsafe {
        EmptyClipboard()?;
        SetClipboardData(format.into(), Some(HANDLE(memory.0))).map(|_| ())
    });

    if placed.is_err() {
        let _ = unsafe { GlobalFree(Some(memory)) };
    }

    placed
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
}
