use std::{array, ffi::c_void, iter, ops::Range, ptr, slice, sync::Mutex, thread};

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

use super::workers;
use crate::domain::{
    geometry::{Point, Rect, Size},
    image::Image,
};

const OPAQUE: u32 = 0xFF00_0000;
const QUARTER_OF_EACH_CHANNEL: u32 = 0x003F_3F3F;
const EIGHTH_OF_EACH_CHANNEL: u32 = 0x001F_1F1F;
const CHANNEL: u32 = 0xFF;
const ALPHA_SHIFT: u32 = 24;
const CHANNEL_SHIFTS: [u32; 4] = [0, 8, 16, ALPHA_SHIFT];
const COLOR_SHIFTS: [u32; 3] = [0, 8, 16];
const WHOLE_SHARE: u32 = 1 << 16;
const BITS_PER_PIXEL: u16 = 32;
const MOST_THREADS: usize = 8;
const PIXELS_PER_THREAD: usize = 10_000;
const COPIES_PER_SHADE: usize = 4;
const ROWS_SUMMED: usize = 64;
const AREAS_AVERAGED: usize = 64;
const SCREEN_COPY_WITH_LAYERED_WINDOWS: ROP_CODE = ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0);

pub fn dim(pixel: u32) -> u32 {
    let three_eighths = ((pixel >> 2) & QUARTER_OF_EACH_CHANNEL) + ((pixel >> 3) & EIGHTH_OF_EACH_CHANNEL);

    three_eighths | OPAQUE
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

    pub fn kept_or_blank(kept: Option<Frame>, size: Size) -> Result<Frame> {
        kept.filter(|frame| frame.size() == size).map_or_else(|| Frame::blank(size), Ok)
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

    fn copy_of_screen(area: Rect, operation: ROP_CODE) -> Result<Frame> {
        let frame = Frame::blank(area.size())?;
        frame.copy_screen(area, operation)?;

        Ok(frame)
    }

    pub fn recapture(&self, area: Rect) -> Result<()> {
        self.copy_screen(area, SRCCOPY)
    }

    fn copy_screen(&self, area: Rect, operation: ROP_CODE) -> Result<()> {
        unsafe {
            let screen = GetDC(None);
            let copied =
                BitBlt(self.dc, 0, 0, area.width(), area.height(), Some(screen), area.left, area.top, operation);
            ReleaseDC(None, screen);

            copied
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn bounds(&self) -> Rect {
        Rect::sized(Point::default(), self.size)
    }

    pub fn copy_area(&mut self, source: &Frame, area: Rect, origin: Point, pixel: impl Fn(u32) -> u32 + Sync) {
        let (from, width) = (source.pixels(), source.size.width);

        self.rewrite(area, origin, |row, targets| {
            let read = (row * width + area.left) as usize;
            let values = &from[read..read + targets.len()];

            for (target, value) in targets.iter_mut().zip(values) {
                *target = pixel(*value);
            }
        });
    }

    fn rewrite(&mut self, area: Rect, origin: Point, write: impl Fn(i32, &mut [u32]) + Sync) {
        if area.is_empty() {
            return;
        }

        let local = area.translated(origin.opposite());
        let columns = local.left as usize..local.right as usize;
        let effort = area.pixel_count() as usize / COPIES_PER_SHADE;

        self.each_row(local.top..local.bottom, effort, |row, pixels| {
            write(origin.y + row, &mut pixels[columns.clone()]);
        });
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

    pub fn darken(&mut self, area: Rect, origin: Point, darkness: impl Fn(Point) -> f32 + Sync) {
        self.repaint(area, origin, |at, pixel| shaded(pixel, 1.0 - darkness(at)));
    }

    pub fn tone(&mut self, area: Rect, origin: Point, tone: impl Fn(Point) -> f32 + Sync) {
        self.repaint(area, origin, |at, pixel| toned(pixel, tone(at)));
    }

    pub fn repaint(&mut self, area: Rect, origin: Point, repainted: impl Fn(Point, u32) -> u32 + Sync) {
        if area.is_empty() {
            return;
        }

        let local = area.translated(origin.opposite());
        let columns = local.left as usize..local.right as usize;
        let pixel_count = area.pixel_count() as usize;

        self.each_row(local.top..local.bottom, pixel_count, |row, pixels| {
            for (x, pixel) in (area.left..).zip(&mut pixels[columns.clone()]) {
                *pixel = repainted(Point { x, y: origin.y + row }, *pixel);
            }
        });
    }

    pub fn each_strip(&mut self, rows: Range<i32>, pixel_count: usize, paint: impl Fn(i32, &mut PixmapMut<'_>) + Sync) {
        let width = self.size.width as usize;

        self.each_piece(rows, pixel_count, |top, piece| {
            if let Some(mut pixmap) = pixmap_over(piece, width) {
                paint(top, &mut pixmap);
            }
        });
    }

    pub fn each_piece(&mut self, rows: Range<i32>, pixel_count: usize, paint: impl Fn(i32, &mut [u32]) + Sync) {
        let (width, start) = (self.size.width as usize, rows.start);

        each_band(self.rows_mut(rows), width, pixel_count, |first, band| paint(start + first, band));
    }

    fn rows_mut(&mut self, rows: Range<i32>) -> &mut [u32] {
        let width = self.size.width as usize;

        &mut self.pixels_mut()[rows.start as usize * width..rows.end as usize * width]
    }

    pub fn each_row(&mut self, rows: Range<i32>, pixel_count: usize, paint: impl Fn(i32, &mut [u32]) + Sync) {
        let width = self.size.width as usize;

        self.each_piece(rows, pixel_count, |top, piece| {
            for (row, pixels) in (top..).zip(piece.chunks_mut(width)) {
                paint(row, pixels);
            }
        });
    }

    pub fn cut_to(&mut self, shape: &Frame) {
        for (pixel, kept) in self.pixels_mut().iter_mut().zip(shape.pixels()) {
            let coverage = kept >> ALPHA_SHIFT;
            let part = |shift: u32| ((*pixel >> shift & CHANNEL) * coverage / CHANNEL) << shift;
            *pixel = coverage << ALPHA_SHIFT | part(16) | part(8) | part(0);
        }
    }

    pub fn fade(&mut self, opacity: u8) {
        if opacity == u8::MAX {
            return;
        }

        let faded = |shift: &u32, pixel: u32| (((pixel >> shift) & CHANNEL) * u32::from(opacity) / CHANNEL) << shift;

        for pixel in self.pixels_mut() {
            *pixel = CHANNEL_SHIFTS.iter().map(|shift| faded(shift, *pixel)).sum();
        }
    }

    pub fn make_opaque(&mut self, area: Rect) {
        let Some(area) = area.intersection(self.bounds()) else {
            return;
        };

        let width = self.size.width;
        let pixels = self.pixels_mut();

        for row in area.top..area.bottom {
            let start = (row * width + area.left) as usize;
            pixels[start..start + area.width() as usize].iter_mut().for_each(|pixel| *pixel |= CHANNEL << ALPHA_SHIFT);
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
        average_of(self.pixels(), self.size, area)
    }

    pub fn averages(&self, areas: &[Rect]) -> Vec<u32> {
        let (pixels, size) = (self.pixels(), self.size);
        let count: i64 = areas.iter().map(|area| area.pixel_count()).sum();
        let mut averages = vec![OPAQUE; areas.len()];
        let pieces = averages.chunks_mut(AREAS_AVERAGED).zip(areas.chunks(AREAS_AVERAGED));

        workers::share(pieces, threads_for(count as usize / COPIES_PER_SHADE), |(averages, areas)| {
            for (average, area) in averages.iter_mut().zip(areas) {
                *average = average_of(pixels, size, *area);
            }
        });

        averages
    }

    pub fn tile(&mut self, tiles: &[(Rect, u32)], origin: Point) {
        let target_width = self.size.width;
        let to = self.pixels_mut();

        for (tile, pixel) in tiles {
            for row in tile.top..tile.bottom {
                let write = ((row - origin.y) * target_width + tile.left - origin.x) as usize;
                to[write..write + tile.width() as usize].fill(*pixel);
            }
        }
    }

    pub fn fill(&mut self, area: Rect, origin: Point, pixel: u32) {
        self.rewrite(area, origin, |_, targets| targets.fill(pixel));
    }

    pub fn paste(&mut self, area: Rect, origin: Point, pixels: &[u32]) {
        self.rewrite(area, origin, |row, targets| {
            let read = (row - area.top) as usize * targets.len();
            targets.copy_from_slice(&pixels[read..read + targets.len()]);
        });
    }

    pub fn region(&self, area: Rect) -> Result<Frame> {
        let mut region = Frame::blank(area.size())?;
        region.copy_area(self, area, area.origin(), std::convert::identity);

        Ok(region)
    }

    pub fn image(&self) -> Image {
        self.image_on(Vec::new())
    }

    pub fn image_on(&self, mut bgra_pixels: Vec<u32>) -> Image {
        bgra_pixels.clear();
        bgra_pixels.extend(self.pixels().iter().map(|pixel| pixel | OPAQUE));

        Image {
            width: self.size.width,
            height: self.size.height,
            bgra_pixels,
        }
    }

    pub fn pixmap(&mut self) -> Option<PixmapMut<'_>> {
        let width = self.size.width as usize;

        pixmap_over(self.pixels_mut(), width)
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    fn pixel_count(&self) -> usize {
        (self.size.width * self.size.height) as usize
    }

    pub fn pixels(&self) -> &[u32] {
        let _ = unsafe { GdiFlush() };

        unsafe { slice::from_raw_parts(self.pixels, self.pixel_count()) }
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        let _ = unsafe { GdiFlush() };

        unsafe { slice::from_raw_parts_mut(self.pixels, self.pixel_count()) }
    }
}

pub fn shrunk(image: &Image, size: Size) -> Result<Image> {
    let picture = Frame::from_image(image)?;
    let mut shrunk = Frame::blank(size)?;
    shrunk.stretch(&picture, picture.bounds(), shrunk.bounds());
    shrunk.make_opaque(shrunk.bounds());

    Ok(shrunk.image())
}

pub fn each_band(pixels: &mut [u32], width: usize, pixel_count: usize, paint: impl Fn(i32, &mut [u32]) + Sync) {
    if pixels.is_empty() {
        return;
    }

    let threads = threads_for(pixel_count);
    let share = (pixels.len() / width).div_ceil(threads);
    let bands = (0..).step_by(share).zip(pixels.chunks_mut(share * width));

    workers::share(bands, threads, |(first, band): (i32, &mut [u32])| paint(first, band));
}

fn pixmap_over(pixels: &mut [u32], width: usize) -> Option<PixmapMut<'_>> {
    let height = pixels.len().checked_div(width)?;
    let bytes = unsafe { slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), size_of_val(pixels)) };

    PixmapMut::from_bytes(bytes, width as u32, height as u32)
}

fn average_of(pixels: &[u32], size: Size, area: Rect) -> u32 {
    let Some(inside) = area.intersection(Rect::sized(Point::default(), size)) else {
        return OPAQUE;
    };

    let count = inside.pixel_count() as usize;
    let total = Mutex::new([0u64; 3]);
    let tops = (inside.top..inside.bottom).step_by(ROWS_SUMMED);

    workers::share(tops, threads_for(count / COPIES_PER_SHADE), |top| {
        let rows = (top..inside.bottom).take(ROWS_SUMMED).map(|row| (row * size.width + inside.left) as usize);
        let lines = rows.map(|start| &pixels[start..start + inside.width() as usize]);
        let sums = lines.fold([0; 3], |sums, line| added(sums, sum_of(line)));

        if let Ok(mut total) = total.lock() {
            *total = array::from_fn(|channel| total[channel] + sums[channel]);
        }
    });

    let sums = total.into_inner().unwrap_or_default().into_iter();

    OPAQUE | sums.zip(COLOR_SHIFTS).map(|(sum, shift)| ((sum / count as u64) as u32) << shift).sum::<u32>()
}

fn threads_for(pixel_count: usize) -> usize {
    let busy = thread::available_parallelism().map_or(1, usize::from).min(MOST_THREADS);

    pixel_count.div_ceil(PIXELS_PER_THREAD).clamp(1, busy)
}

fn over(top: u32, bottom: u32) -> u32 {
    let uncovered = CHANNEL - (top >> ALPHA_SHIFT);
    let faded = |shift: &u32| (((bottom >> shift) & CHANNEL) * uncovered / CHANNEL) << shift;

    top + CHANNEL_SHIFTS.iter().map(faded).sum::<u32>()
}

fn shaded(pixel: u32, kept: f32) -> u32 {
    let [blue, green, red, alpha] = pixel.to_le_bytes();
    let [blue, green, red] = [blue, green, red].map(|level| (f32::from(level) * kept) as u8);

    u32::from_le_bytes([blue, green, red, alpha])
}

fn toned(pixel: u32, tone: f32) -> u32 {
    let moved = (tone.abs() * WHOLE_SHARE as f32) as u32;
    let toward = u32::from(tone > 0.0) * CHANNEL * moved + WHOLE_SHARE / 2;
    let channel = |shift: &u32| (((pixel >> shift & CHANNEL) * (WHOLE_SHARE - moved) + toward) / WHOLE_SHARE) << shift;

    (pixel & OPAQUE) | COLOR_SHIFTS.iter().map(channel).sum::<u32>()
}

fn sum_of(line: &[u32]) -> [u32; 3] {
    COLOR_SHIFTS.map(|shift| line.iter().map(|pixel| pixel >> shift & CHANNEL).sum())
}

fn added(sums: [u64; 3], line: [u32; 3]) -> [u64; 3] {
    array::from_fn(|channel| sums[channel] + u64::from(line[channel]))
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
    fn toning_goes_toward_black_below_zero_and_toward_white_above_it() {
        let grey = OPAQUE | 0x0080_8080;
        let mut frame = frame_of(3, &[grey; 3]);
        frame.tone(Rect { left: 0, top: 0, right: 3, bottom: 1 }, Point::default(), |at| {
            [-0.5, 0.0, 0.5][at.x as usize]
        });

        assert_eq!(frame.pixels(), &[OPAQUE | 0x0040_4040, grey, OPAQUE | 0x00C0_C0C0]);
    }

    #[test]
    fn dimming_keeps_three_eighths_of_every_channel_and_stays_opaque() {
        assert_eq!(dim(0x00FF_8040), OPAQUE | 0x005E_3018);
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

    const DEPTH_COLORS: [u32; 4] = [0xFFFF_3B30, 0xFFFF_CC00, 0xFF34_C759, 0xFFFF_2DFF];
    const LINE_COLOR: u32 = 0xFF00_C7FF;
    const GROUP_COLOR: u32 = 0xFFFF_9500;
    const DASH: i32 = 4;

    fn outline_region(image: &mut Image, area: Rect, color: u32) {
        let width = image.width;
        let mut mark = |x: i32, y: i32| image.bgra_pixels[(y * width + x) as usize] = color;

        for x in area.left..area.right {
            mark(x, area.top);
            mark(x, area.bottom - 1);
        }

        for y in area.top..area.bottom {
            mark(area.left, y);
            mark(area.right - 1, y);
        }
    }

    fn dash_region(image: &mut Image, area: Rect, color: u32) {
        let width = image.width;
        let bounds = Rect { left: 0, top: 0, right: width, bottom: image.height };
        let mut mark = |x: i32, y: i32| {
            if (x + y) / DASH % 2 == 0 && bounds.contains(Point { x, y }) {
                image.bgra_pixels[(y * width + x) as usize] = color;
            }
        };

        for x in area.left..area.right {
            mark(x, area.top);
            mark(x, area.bottom - 1);
        }

        for y in area.top..area.bottom {
            mark(area.left, y);
            mark(area.right - 1, y);
        }
    }

    fn depth_of(area: Rect, all: &[Rect]) -> usize {
        let holds = |other: &&Rect| **other != area && other.union(area) == **other;

        all.iter().filter(holds).count()
    }

    #[test]
    #[ignore]
    fn shows_every_region_found_on_the_screen() {
        let _ = unsafe {
            windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            )
        };

        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
        };

        let delay = std::env::var("DELAY").ok().and_then(|seconds| seconds.parse().ok()).unwrap_or(0);
        std::thread::sleep(std::time::Duration::from_secs(delay));
        let screen = match std::env::var("SOURCE") {
            Ok(file) => crate::infrastructure::saved_captures::read(std::path::Path::new(&file)).unwrap(),
            Err(_) => Frame::capture_screen().unwrap().0.image(),
        };

        let timed = |pixels: &[u32], width: i32| {
            let times = (0..5).map(|_| {
                let started = std::time::Instant::now();
                let found = crate::domain::regions::regions(pixels, width);
                (started.elapsed(), found)
            });

            times.min_by_key(|(elapsed, _)| *elapsed).unwrap()
        };

        let tiled: Vec<u32> = (0..screen.height * 2)
            .flat_map(|y| {
                let row = &screen.bgra_pixels[((y % screen.height) * screen.width) as usize..][..screen.width as usize];
                row.iter().chain(row).copied().collect::<Vec<u32>>()
            })
            .collect();

        let (elapsed_twice, _) = timed(&tiled, screen.width * 2);
        let (elapsed, found) = timed(&screen.bgra_pixels, screen.width);
        let size = (screen.width, screen.height);
        let groups = crate::domain::groups::groups(&found.boxes, &found.lines);
        println!(
            "{} boxes, {} lines, {} groups on {size:?} in {elapsed:?}, twice as wide and tall in {elapsed_twice:?}",
            found.boxes.len(),
            found.lines.len(),
            groups.len()
        );

        let mut debug = Image {
            bgra_pixels: screen.bgra_pixels.iter().map(|pixel| dim(*pixel)).collect(),
            ..screen
        };
        groups.iter().for_each(|group| dash_region(&mut debug, group.inflated(2), GROUP_COLOR));
        found.lines.iter().for_each(|line| outline_region(&mut debug, *line, LINE_COLOR));

        for area in &found.boxes {
            outline_region(&mut debug, *area, DEPTH_COLORS[depth_of(*area, &found.boxes) % DEPTH_COLORS.len()]);
        }

        let folder = std::path::PathBuf::from(std::env::var("RENDER_DIR").unwrap());
        let write = |image: &Image, name: &str| {
            crate::infrastructure::screenshots::tests::write_png(
                image,
                &folder.join(name),
                crate::infrastructure::screenshots::SCREENSHOT,
            )
            .unwrap()
        };

        write(&screen, "screen.png");
        write(&debug, "regions.png");
    }

    const LOST_COLOR: u32 = 0xFFFF_3B30;
    const GAINED_COLOR: u32 = 0xFF34_C759;
    const NEAR_EDGE: i32 = 2;
    const TIMED_RUNS: usize = 3;

    fn regions_as_text(found: &crate::domain::regions::Regions) -> String {
        let row =
            |kind: &str, area: &Rect| format!("{kind} {} {} {} {}\n", area.left, area.top, area.right, area.bottom);
        let boxes = found.boxes.iter().map(|area| row("box", area));
        let groups = crate::domain::groups::groups(&found.boxes, &found.lines);
        let lines = found.lines.iter().map(|area| row("line", area));

        boxes.chain(lines).chain(groups.iter().map(|area| row("group", area))).collect()
    }

    fn areas_of(text: &str, kind: &str) -> Vec<Rect> {
        let numbers = |line: &str| -> Vec<i32> { line.split(' ').skip(1).map(|part| part.parse().unwrap()).collect() };
        let of_kind = text.lines().filter(|line| line.split(' ').next() == Some(kind)).map(numbers);

        of_kind
            .map(|edges| Rect {
                left: edges[0],
                top: edges[1],
                right: edges[2],
                bottom: edges[3],
            })
            .collect()
    }

    fn missing_from(areas: &[Rect], others: &[Rect]) -> Vec<Rect> {
        let is_near = |first: &Rect, second: &Rect| {
            let edges = [first.left - second.left, first.top - second.top, first.right - second.right];
            edges.into_iter().chain([first.bottom - second.bottom]).all(|edge| edge.abs() <= NEAR_EDGE)
        };

        areas.iter().copied().filter(|area| !others.iter().any(|other| is_near(area, other))).collect()
    }

    fn outline_thick(image: &mut Image, area: Rect, color: u32) {
        let bounds = Rect { left: 0, top: 0, right: image.width, bottom: image.height };

        for ring in [area, area.inflated(1), area.inflated(2)].into_iter().filter_map(|ring| ring.intersection(bounds))
        {
            outline_region(image, ring, color);
        }
    }

    fn fastest_regions(screen: &Image) -> (std::time::Duration, crate::domain::regions::Regions) {
        let runs = (0..TIMED_RUNS).map(|_| {
            let started = std::time::Instant::now();
            let found = crate::domain::regions::regions(&screen.bgra_pixels, screen.width);
            (started.elapsed(), found)
        });

        runs.min_by_key(|(elapsed, _)| *elapsed).unwrap()
    }

    #[test]
    #[ignore]
    fn compares_the_regions_found_with_a_reference() {
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
        };

        let folder = |name: &str| std::path::PathBuf::from(std::env::var(name).unwrap());
        let (images, output) = (folder("IMAGES"), folder("OUTPUT"));
        let reference = std::env::var("REFERENCE").ok().map(std::path::PathBuf::from);
        std::fs::create_dir_all(&output).unwrap();
        let mut files: Vec<_> = std::fs::read_dir(&images).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        let (mut all_lost, mut all_gained) = (0, 0);

        for file in files.iter().filter(|file| file.extension().is_some_and(|extension| extension == "png")) {
            let name = file.file_stem().unwrap().to_string_lossy().to_string();
            let screen = crate::infrastructure::saved_captures::read(file).unwrap();
            let (elapsed, found) = fastest_regions(&screen);
            std::fs::write(output.join(format!("{name}.txt")), regions_as_text(&found)).unwrap();
            let before =
                reference.as_ref().and_then(|folder| std::fs::read_to_string(folder.join(format!("{name}.txt"))).ok());

            let Some(before) = before else {
                println!("{name}: {} boxes, {} lines in {elapsed:?}", found.boxes.len(), found.lines.len());
                continue;
            };

            let (old_boxes, old_lines) = (areas_of(&before, "box"), areas_of(&before, "line"));
            let (lost, gained) = (missing_from(&old_boxes, &found.boxes), missing_from(&found.boxes, &old_boxes));
            let lines_lost = missing_from(&old_lines, &found.lines).len();
            let lines_gained = missing_from(&found.lines, &old_lines).len();
            let (old_groups, groups) =
                (areas_of(&before, "group"), crate::domain::groups::groups(&found.boxes, &found.lines));
            let (groups_lost, groups_gained) = (missing_from(&old_groups, &groups), missing_from(&groups, &old_groups));
            (all_lost, all_gained) = (all_lost + lost.len(), all_gained + gained.len());

            println!(
                "{name}: boxes {} -> {} (lost {}, gained {}), lines {} -> {} (lost {lines_lost}, gained {lines_gained}), groups {} -> {} (lost {}, gained {}) in {elapsed:?}",
                old_boxes.len(),
                found.boxes.len(),
                lost.len(),
                gained.len(),
                old_lines.len(),
                found.lines.len(),
                old_groups.len(),
                groups.len(),
                groups_lost.len(),
                groups_gained.len()
            );

            let mut diff = Image {
                bgra_pixels: screen.bgra_pixels.iter().map(|pixel| dim(*pixel)).collect(),
                ..screen
            };
            lost.iter().for_each(|area| outline_thick(&mut diff, *area, LOST_COLOR));
            gained.iter().for_each(|area| outline_thick(&mut diff, *area, GAINED_COLOR));
            groups_lost.iter().for_each(|area| dash_region(&mut diff, area.inflated(2), LOST_COLOR));
            groups_gained.iter().for_each(|area| dash_region(&mut diff, area.inflated(2), GAINED_COLOR));
            let diff_file = output.join(format!("{name}-diferenca.png"));
            crate::infrastructure::screenshots::tests::write_png(
                &diff,
                &diff_file,
                crate::infrastructure::screenshots::SCREENSHOT,
            )
            .unwrap();
        }

        println!("total: lost {all_lost} boxes, gained {all_gained}");
    }
}
