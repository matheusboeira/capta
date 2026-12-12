use std::{ffi::c_void, iter, mem::ManuallyDrop, ptr, slice};

use tiny_skia::PixmapMut;
use windows::{
    Win32::{
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HALFTONE, HBITMAP, HDC, HGDIOBJ, ROP_CODE,
            ReleaseDC, SRCCOPY, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
        },
        UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        },
    },
    core::{Error, Result},
};

use crate::domain::{
    geometry::{Point, Rect, Size},
    image::Image,
};

const OPAQUE: u32 = 0xFF00_0000;
const HALF_OF_EACH_CHANNEL: u32 = 0x007F_7F7F;
const CHANNEL: u32 = 0xFF;
const ALPHA_SHIFT: u32 = 24;
const CHANNEL_SHIFTS: [u32; 4] = [0, 8, 16, ALPHA_SHIFT];
const BITS_PER_PIXEL: u16 = 32;
const SCREEN_COPY_WITH_LAYERED_WINDOWS: ROP_CODE = ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0);

pub fn dim(pixel: u32) -> u32 {
    (pixel >> 1) & HALF_OF_EACH_CHANNEL | OPAQUE
}

pub struct Frame {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    size: Size,
}

impl Frame {
    pub fn blank(size: Size) -> Result<Frame> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.width,
            biHeight: -size.height,
            biPlanes: 1,
            biBitCount: BITS_PER_PIXEL,
            biCompression: BI_RGB.0,
            ..Default::default()
        };

        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits: *mut c_void = ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)? };
        let dc = unsafe { CreateCompatibleDC(None) };

        if dc.is_invalid() {
            let _ = unsafe { DeleteObject(bitmap.into()) };
            return Err(Error::from_thread());
        }

        let previous = unsafe { SelectObject(dc, bitmap.into()) };

        Ok(Frame { dc, bitmap, previous, pixels: bits.cast(), size })
    }

    pub fn from_image(image: &Image) -> Result<Frame> {
        let mut frame = Frame::blank(Size { width: image.width, height: image.height })?;
        let pixels = frame.pixels_mut();

        if pixels.len() != image.bgra_pixels.len() {
            return Err(Error::empty());
        }

        pixels.copy_from_slice(&image.bgra_pixels);

        Ok(frame)
    }

    pub fn capture_screen() -> Result<(Frame, Point)> {
        let origin = unsafe {
            Point {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            }
        };

        let size = unsafe {
            Size {
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        };

        let frame = Frame::copy_of_screen(Rect::sized(origin, size), SCREEN_COPY_WITH_LAYERED_WINDOWS)?;

        Ok((frame, origin))
    }

    pub fn capture_area(area: Rect) -> Result<Frame> {
        Frame::copy_of_screen(area, SRCCOPY)
    }

    fn copy_of_screen(area: Rect, operation: ROP_CODE) -> Result<Frame> {
        let frame = Frame::blank(area.size())?;

        unsafe {
            let screen = GetDC(None);
            let copied =
                BitBlt(frame.dc, 0, 0, area.width(), area.height(), Some(screen), area.left, area.top, operation);
            ReleaseDC(None, screen);
            copied?;
        }

        Ok(frame)
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn bounds(&self) -> Rect {
        Rect::sized(Point::default(), self.size)
    }

    pub fn copy_area(&mut self, source: &Frame, area: Rect, origin: Point, pixel: impl Fn(u32) -> u32) {
        if area.is_empty() {
            return;
        }

        let width = area.width() as usize;
        let target_width = self.size.width;
        let from = source.pixels();
        let to = self.pixels_mut();

        for row in area.top..area.bottom {
            let read = (row * source.size.width + area.left) as usize;
            let write = ((row - origin.y) * target_width + area.left - origin.x) as usize;
            let targets = to[write..write + width].iter_mut();

            for (target, value) in targets.zip(&from[read..read + width]) {
                *target = pixel(*value);
            }
        }
    }

    pub fn blend(&mut self, layer: &Frame, at: Point, origin: Point) {
        let Some(visible) = layer.bounds().translated(at).intersection(self.bounds().translated(origin)) else {
            return;
        };

        let width = visible.width() as usize;
        let (layer_width, target_width) = (layer.size.width, self.size.width);
        let from = layer.pixels();
        let to = self.pixels_mut();

        for row in visible.top..visible.bottom {
            let read = ((row - at.y) * layer_width + visible.left - at.x) as usize;
            let write = ((row - origin.y) * target_width + visible.left - origin.x) as usize;
            let targets = to[write..write + width].iter_mut();

            for (target, value) in targets.zip(&from[read..read + width]) {
                *target = over(*value, *target);
            }
        }
    }

    pub fn stretch(&mut self, source: &Frame, from: Rect, to: Rect) {
        unsafe {
            SetStretchBltMode(self.dc, HALFTONE);
            let _ = SetBrushOrgEx(self.dc, 0, 0, None);
            let _ = StretchBlt(
                self.dc,
                to.left,
                to.top,
                to.width(),
                to.height(),
                Some(source.dc),
                from.left,
                from.top,
                from.width(),
                from.height(),
                SRCCOPY,
            );
        }
    }

    pub fn magnify(&mut self, source: &Frame, from: Rect, to: Rect, origin: Point) {
        let Some(visible) = to.intersection(self.bounds().translated(origin)) else {
            return;
        };

        let zoom = to.width() / from.width();
        let width = self.size.width;
        let colors = source.pixels();
        let read = |at: Point| source.bounds().contains(at).then(|| colors[(at.y * source.size.width + at.x) as usize]);
        let pixels = self.pixels_mut();
        let skipped = visible.left - to.left;
        let lead = (zoom - skipped % zoom).min(visible.width()) as usize;
        let first_column = from.left + skipped / zoom;

        for y in visible.top..visible.bottom {
            let start = ((y - origin.y) * width + visible.left - origin.x) as usize;
            let (first, rest) = pixels[start..start + visible.width() as usize].split_at_mut(lead);
            let runs = iter::once(first).chain(rest.chunks_mut(zoom as usize));
            let source_row = from.top + (y - to.top) / zoom;

            for (column, run) in (first_column..).zip(runs) {
                run.fill(read(Point { x: column, y: source_row }).unwrap_or(OPAQUE));
            }
        }
    }

    pub fn pixel(&self, at: Point) -> Option<u32> {
        let is_inside = self.bounds().contains(at);

        is_inside.then(|| self.pixels()[(at.y * self.size.width + at.x) as usize])
    }

    pub fn average(&self, area: Rect) -> u32 {
        let Some(inside) = area.intersection(self.bounds()) else {
            return OPAQUE;
        };

        let width = self.size.width;
        let pixels = self.pixels();
        let rows = (inside.top..inside.bottom).map(|row| (row * width + inside.left) as usize);
        let values = rows.flat_map(|start| &pixels[start..start + inside.width() as usize]);
        let (sums, count) = values.fold(([0u64; 3], 0u64), |(sums, count), pixel| (added(sums, *pixel), count + 1));

        OPAQUE | sums.iter().enumerate().map(|(channel, sum)| ((sum / count) as u32) << (8 * channel)).sum::<u32>()
    }

    pub fn fill(&mut self, area: Rect, origin: Point, pixel: u32) {
        let width = area.width() as usize;
        let target_width = self.size.width;
        let to = self.pixels_mut();

        for row in area.top..area.bottom {
            let write = ((row - origin.y) * target_width + area.left - origin.x) as usize;
            to[write..write + width].fill(pixel);
        }
    }

    pub fn region(&self, area: Rect) -> Result<Frame> {
        let mut region = Frame::blank(area.size())?;
        region.copy_area(self, area, area.origin(), std::convert::identity);

        Ok(region)
    }

    pub fn image(&self) -> Image {
        let bgra_pixels = self.pixels().iter().map(|pixel| pixel | OPAQUE).collect();

        Image {
            width: self.size.width,
            height: self.size.height,
            bgra_pixels,
        }
    }

    pub fn pixmap(&mut self) -> Option<PixmapMut<'_>> {
        let (width, height) = (self.size.width as u32, self.size.height as u32);
        let pixels = self.pixels_mut();
        let bytes = unsafe { slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), size_of_val(pixels)) };

        PixmapMut::from_bytes(bytes, width, height)
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    pub fn into_bitmap(self) -> HBITMAP {
        let frame = ManuallyDrop::new(self);

        unsafe {
            SelectObject(frame.dc, frame.previous);
            let _ = DeleteDC(frame.dc);
        }

        frame.bitmap
    }

    fn pixel_count(&self) -> usize {
        (self.size.width * self.size.height) as usize
    }

    pub fn pixels(&self) -> &[u32] {
        let _ = unsafe { GdiFlush() };

        unsafe { slice::from_raw_parts(self.pixels, self.pixel_count()) }
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        let _ = unsafe { GdiFlush() };

        unsafe { slice::from_raw_parts_mut(self.pixels, self.pixel_count()) }
    }
}

fn over(top: u32, bottom: u32) -> u32 {
    let uncovered = CHANNEL - (top >> ALPHA_SHIFT);
    let faded = |shift: &u32| (((bottom >> shift) & CHANNEL) * uncovered / CHANNEL) << shift;

    top + CHANNEL_SHIFTS.iter().map(faded).sum::<u32>()
}

fn added(sums: [u64; 3], pixel: u32) -> [u64; 3] {
    let channel = |index: usize| u64::from((pixel >> (8 * index)) & 0xFF);

    [sums[0] + channel(0), sums[1] + channel(1), sums[2] + channel(2)]
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn frame_of(width: i32, pixels: &[u32]) -> Frame {
        let mut frame = Frame::blank(Size { width, height: pixels.len() as i32 / width }).unwrap();
        frame.pixels_mut().copy_from_slice(pixels);

        frame
    }

    pub fn pixel_at(frame: &Frame, at: Point) -> u32 {
        frame.pixels()[(at.y * frame.size.width + at.x) as usize]
    }

    #[test]
    fn magnifying_repeats_each_source_pixel_and_paints_outside_the_screen_black() {
        let source = frame_of(2, &[1, 2, 3, 4]);
        let mut scene = frame_of(4, &[0; 16]);
        let from = Rect { left: 1, top: 0, right: 3, bottom: 2 };
        let to = Rect { left: 10, top: 10, right: 14, bottom: 14 };
        scene.magnify(&source, from, to, Point { x: 10, y: 10 });

        assert_eq!(
            scene.pixels(),
            [2, 2, OPAQUE, OPAQUE, 2, 2, OPAQUE, OPAQUE, 4, 4, OPAQUE, OPAQUE, 4, 4, OPAQUE, OPAQUE]
        );
        assert_eq!(source.pixel(Point { x: 2, y: 0 }), None);
    }

    #[test]
    fn a_magnified_view_cut_by_the_scene_edge_keeps_each_pixel_in_its_place() {
        let source = frame_of(3, &[1, 2, 3, 4, 5, 6]);
        let mut scene = frame_of(4, &[0; 4]);
        let from = Rect { left: 0, top: 1, right: 3, bottom: 2 };
        let to = Rect { left: 10, top: 10, right: 19, bottom: 13 };
        scene.magnify(&source, from, to, Point { x: 12, y: 11 });

        assert_eq!(scene.pixels(), [4, 5, 5, 5]);
    }

    #[test]
    fn blending_mixes_a_layer_by_its_coverage_and_stops_at_the_edge() {
        let grey = OPAQUE | 0x0080_8080;
        let mut target = frame_of(3, &[grey; 3]);
        let half_blue = 0x8000_0040;
        let layer = frame_of(2, &[half_blue, OPAQUE | 0x00FF_0000]);
        target.blend(&layer, Point { x: 2, y: 0 }, Point::default());

        assert_eq!(target.pixels(), &[grey, grey, OPAQUE | 0x003F_3F7F]);
    }

    #[test]
    fn dimming_halves_every_channel_and_stays_opaque() {
        assert_eq!(dim(0x00FF_8040), OPAQUE | 0x007F_4020);
    }

    #[test]
    fn a_region_is_cut_from_its_place_and_its_image_is_opaque() {
        let frame = frame_of(3, &[0, 1, 2, 3, 4, 0x0010_2030]);
        let region = frame.region(Rect { left: 1, top: 1, right: 3, bottom: 2 }).unwrap();

        assert_eq!(region.image().bgra_pixels, vec![OPAQUE | 4, OPAQUE | 0x0010_2030]);
    }

    #[test]
    fn copying_an_area_lands_where_this_frame_sits_in_the_source() {
        let source = frame_of(3, &[0, 1, 2, 3, 4, 5]);
        let mut target = Frame::blank(Size { width: 2, height: 2 }).unwrap();
        target.copy_area(&source, Rect { left: 2, top: 0, right: 3, bottom: 2 }, Point { x: 1, y: 0 }, dim);

        assert_eq!(target.pixels(), &[0, dim(2), 0, dim(5)]);
    }

    #[test]
    fn the_average_mixes_each_channel_and_ignores_what_lies_outside() {
        let frame = frame_of(2, &[0x0000_0010, 0x0000_0030, 0x0020_0000, 0x0040_0000]);
        let whole = Rect { left: -5, top: 0, right: 2, bottom: 2 };

        assert_eq!(frame.average(whole), OPAQUE | 0x0018_0010);
    }

    #[test]
    #[ignore]
    fn capturing_the_screen_is_fast() {
        let _ = unsafe {
            windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            )
        };

        for _ in 0..5 {
            let started = std::time::Instant::now();
            let (frame, origin) = Frame::capture_screen().unwrap();
            println!("{:?} at {origin:?}: {:?}", frame.size(), started.elapsed());
        }
    }
}
