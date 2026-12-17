use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO, LoadIconW, SM_CXSMICON},
        },
    },
    core::{Error, PCWSTR, Result},
};

use tiny_skia::{
    BlendMode, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, PixmapMut, SpreadMode, Stroke, Transform,
};

use super::{
    chrome_canvas::{ChromeCanvas, Tint},
    frame::Frame,
    icons::{self, Icon},
    renderer::{in_bgra_order, paint_of, push_rounded, traced},
    theme::Theme,
};
use crate::domain::{
    geometry::{Point, Size, Vector},
    shapes::{Color, FULL_OPACITY},
};

const BLUE: Coat = Coat {
    top: Color { red: 0x3B, green: 0x7B, blue: 0xF6 },
    bottom: Color { red: 0x1D, green: 0x3F, blue: 0x9A },
    petal: Color { red: 0x9C, green: 0xC0, blue: 0xFF },
};

const ORANGE: Coat = Coat {
    top: Color { red: 0xF9, green: 0x80, blue: 0x16 },
    bottom: Color { red: 0xB2, green: 0x3A, blue: 0x0E },
    petal: Color { red: 0xFF, green: 0xD9, blue: 0xA8 },
};

const COAT: Coat = [BLUE, ORANGE][cfg!(feature = "test-build") as usize];
const OVERLAP: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const ICON_PETALS: Petals = Petals { each: COAT.petal, overlap: OVERLAP };
const MARK_PETALS: [Petals; 2] = [ICON_PETALS, Petals { each: COAT.top, overlap: COAT.bottom }];
const DIGIT: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const GRID: f32 = 100.0;
const MIDDLE: f32 = GRID / 2.0;
const CORNER_RADIUS: f32 = GRID * 7.0 / 30.0;
const PETALS: usize = 6;
const PETAL_TURN: f32 = 360.0 / PETALS as f32;
const PETAL_REACH: f32 = 17.5;
const PETAL_HALF_WIDTH: f32 = 16.0;
const PETAL_HALF_LENGTH: f32 = 19.0;
const HOLE_RADIUS: f32 = 5.77;
const FIRST_HOLE_CORNER: f32 = -90.0;
const CUT_HEADING: f32 = 30.0;
const CUT_LENGTH: f32 = 52.0;
const CUT_WIDTH: f32 = 2.8;
const COLOR_BITS: u32 = 32;
const MASK_BITS: u32 = 1;
const PLANES: u32 = 1;
const ALPHA_SHIFT: u32 = 24;
const CHANNEL_MAX: u32 = 0xFF;
const COLOR_SHIFTS: [u32; 3] = [0, 8, 16];
const EXECUTABLE_ICON_ID: usize = 1;

#[derive(Clone, Copy)]
struct Coat {
    top: Color,
    bottom: Color,
    petal: Color,
}

#[derive(Clone, Copy)]
struct Petals {
    each: Color,
    overlap: Color,
}

pub struct AppIcon {
    handle: HICON,
    side: i32,
}

impl AppIcon {
    pub fn for_window(window: HWND) -> Result<AppIcon> {
        AppIcon::for_dpi(unsafe { GetDpiForWindow(window) })
    }

    pub fn for_dpi(dpi: u32) -> Result<AppIcon> {
        AppIcon::sized(small_icon_side(dpi), flower)
    }

    pub fn counting(window: HWND, seconds: usize) -> Result<AppIcon> {
        let digit = seconds.checked_sub(1).and_then(|index| icons::DIGITS.get(index)).ok_or_else(Error::empty)?;

        AppIcon::sized(small_icon_side(unsafe { GetDpiForWindow(window) }), digit_mark(*digit))
    }

    pub fn fits(&self, dpi: u32) -> bool {
        self.side == small_icon_side(dpi)
    }

    fn sized(side: i32, mark: impl FnOnce(&mut Frame)) -> Result<AppIcon> {
        let pixels = drawn(side, mark)?;
        let color = unsafe { CreateBitmap(side, side, PLANES, COLOR_BITS, Some(pixels.as_ptr().cast())) };
        let transparent_mask = vec![0_u8; pixels.len()];
        let mask = unsafe { CreateBitmap(side, side, PLANES, MASK_BITS, Some(transparent_mask.as_ptr().cast())) };
        let handle = icon_from(color, mask);

        unsafe {
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
        }

        Ok(AppIcon { handle: handle?, side })
    }

    pub fn handle(&self) -> HICON {
        self.handle
    }
}

impl Drop for AppIcon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.handle) };
    }
}

pub fn executable_icon() -> Result<HICON> {
    let instance = unsafe { GetModuleHandleW(None)? };

    unsafe { LoadIconW(Some(instance.into()), PCWSTR(EXECUTABLE_ICON_ID as *const u16)) }
}

pub fn small_icon_side(dpi: u32) -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }
}

pub fn flower_mark(side: i32, theme: Theme) -> Result<Frame> {
    let mut frame = Frame::blank(Size { width: side, height: side })?;
    let through = Paint { blend_mode: BlendMode::DestinationOut, ..paint_of(OVERLAP, FULL_OPACITY) };
    draw_flower(&mut frame, MARK_PETALS[theme as usize], &through);

    Ok(frame)
}

fn drawn(side: i32, mark: impl FnOnce(&mut Frame)) -> Result<Vec<u32>> {
    let mut frame = Frame::blank(Size { width: side, height: side })?;
    background(&mut frame);
    mark(&mut frame);

    Ok(frame.pixels().iter().map(|pixel| straight_alpha(*pixel)).collect())
}

fn background(frame: &mut Frame) {
    let grid = on_grid(frame);
    let mut square = PathBuilder::new();
    push_rounded(&mut square, Vector::default(), Vector { x: GRID, y: GRID }, CORNER_RADIUS);

    let (Some(paint), Some(square), Some(mut pixmap)) = (background_paint(), square.finish(), frame.pixmap()) else {
        return;
    };

    pixmap.fill_path(&square, &paint, FillRule::Winding, grid, None);
}

fn flower(frame: &mut Frame) {
    if let Some(background) = background_paint() {
        draw_flower(frame, ICON_PETALS, &background);
    }
}

fn draw_flower(frame: &mut Frame, colors: Petals, cut: &Paint) {
    let grid = on_grid(frame);
    let petals: Vec<Path> = (0..PETALS).filter_map(petal).collect();

    let Some(mut pixmap) = frame.pixmap() else {
        return;
    };

    let light = paint_of(colors.each, FULL_OPACITY);
    petals.iter().for_each(|petal| pixmap.fill_path(petal, &light, FillRule::Winding, grid, None));
    let bright = paint_of(colors.overlap, FULL_OPACITY);
    paint_overlaps(&mut pixmap, &petals, &bright, grid);
    cut_blades(&mut pixmap, cut, grid);
}

fn digit_mark(digit: Icon) -> impl FnOnce(&mut Frame) {
    move |frame| {
        let area = frame.bounds();
        ChromeCanvas::new(frame, Point::default()).icon(digit, area, Tint::opaque(DIGIT));
    }
}

fn paint_overlaps(pixmap: &mut PixmapMut, petals: &[Path], paint: &Paint, grid: Transform) {
    let neighbors = petals.iter().cycle().skip(1);

    for (petal, neighbor) in petals.iter().zip(neighbors) {
        let Some(mut inside_neighbor) = Mask::new(pixmap.width(), pixmap.height()) else {
            return;
        };

        inside_neighbor.fill_path(neighbor, FillRule::Winding, true, grid);
        pixmap.fill_path(petal, paint, FillRule::Winding, grid, Some(&inside_neighbor));
    }
}

fn cut_blades(pixmap: &mut PixmapMut, paint: &Paint, grid: Transform) {
    let (Some(hole), Some(cuts)) = (hole(), cuts()) else {
        return;
    };

    pixmap.fill_path(&hole, paint, FillRule::Winding, grid, None);
    pixmap.stroke_path(&cuts, paint, &Stroke { width: CUT_WIDTH, ..Default::default() }, grid, None);
}

fn petal(index: usize) -> Option<Path> {
    let (left, top) = (MIDDLE - PETAL_HALF_WIDTH, MIDDLE - PETAL_REACH - PETAL_HALF_LENGTH);
    let oval = tiny_skia::Rect::from_xywh(left, top, 2.0 * PETAL_HALF_WIDTH, 2.0 * PETAL_HALF_LENGTH)?;
    let turn = Transform::from_rotate_at(index as f32 * PETAL_TURN, MIDDLE, MIDDLE);

    PathBuilder::from_oval(oval)?.transform(turn)
}

fn hole() -> Option<Path> {
    let mut hexagon = traced((0..PETALS).map(hole_corner))?;
    hexagon.close();

    hexagon.finish()
}

fn cuts() -> Option<Path> {
    let mut path = PathBuilder::new();

    for index in 0..PETALS {
        let from = hole_corner(index);
        let (sin, cos) = (index as f32 * PETAL_TURN + CUT_HEADING).to_radians().sin_cos();
        path.move_to(from.x, from.y);
        path.line_to(from.x + CUT_LENGTH * cos, from.y + CUT_LENGTH * sin);
    }

    path.finish()
}

fn hole_corner(index: usize) -> Vector {
    let (sin, cos) = (index as f32 * PETAL_TURN + FIRST_HOLE_CORNER).to_radians().sin_cos();

    Vector { x: MIDDLE + HOLE_RADIUS * cos, y: MIDDLE + HOLE_RADIUS * sin }
}

fn background_paint() -> Option<Paint<'static>> {
    let stops = vec![
        GradientStop::new(0.0, in_bgra_order(COAT.top, FULL_OPACITY)),
        GradientStop::new(1.0, in_bgra_order(COAT.bottom, FULL_OPACITY)),
    ];

    let (start, end) = (tiny_skia::Point::from_xy(MIDDLE, 0.0), tiny_skia::Point::from_xy(MIDDLE, GRID));
    let shader = LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity())?;

    Some(Paint { shader, anti_alias: true, ..Paint::default() })
}

fn on_grid(frame: &Frame) -> Transform {
    let scale = frame.size().width as f32 / GRID;

    Transform::from_scale(scale, scale)
}

fn icon_from(color: HBITMAP, mask: HBITMAP) -> Result<HICON> {
    let info = ICONINFO {
        fIcon: true.into(),
        hbmMask: mask,
        hbmColor: color,
        ..Default::default()
    };

    unsafe { CreateIconIndirect(&info) }
}

fn straight_alpha(pixel: u32) -> u32 {
    let alpha = pixel >> ALPHA_SHIFT;

    if alpha == 0 {
        return 0;
    }

    let channels = COLOR_SHIFTS.iter().map(|shift| ((pixel >> shift & CHANNEL_MAX) * CHANNEL_MAX / alpha) << shift);

    channels.fold(alpha << ALPHA_SHIFT, |straight, channel| straight | channel)
}

#[cfg(test)]
mod tests {
    use windows::Win32::{
        Graphics::Imaging::GUID_WICPixelFormat32bppBGRA,
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    };

    use super::*;
    use crate::{
        domain::image::Image,
        infrastructure::screenshots::{PixelLayout, tests::write_png},
    };

    const ICON_FILE: &str = [
        concat!(env!("CARGO_MANIFEST_DIR"), "/assets/capta.ico"),
        concat!(env!("CARGO_MANIFEST_DIR"), "/assets/capta-test.ico"),
    ][cfg!(feature = "test-build") as usize];
    const README_ICON_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/capta.png");
    const README_ICON_SIDE: i32 = 256;
    const BITMAP_SIDES: [i32; 7] = [16, 20, 24, 32, 40, 48, 64];
    const PNG_SIDES: [i32; 3] = [96, 128, 256];
    const ICON_TYPE: u16 = 1;
    const DIRECTORY_SIZE: usize = 6;
    const ENTRY_SIZE: usize = 16;
    const BITMAP_HEADER_SIZE: i32 = 40;
    const BITMAP_HEADER_ZEROS: usize = 6;
    const COLOR_AND_MASK: i32 = 2;
    const WITH_ALPHA: PixelLayout = PixelLayout {
        source: GUID_WICPixelFormat32bppBGRA,
        stored: GUID_WICPixelFormat32bppBGRA,
    };

    fn icon_file(images: &[(i32, Vec<u8>)]) -> Vec<u8> {
        let mut file: Vec<u8> = [0, ICON_TYPE, images.len() as u16].into_iter().flat_map(u16::to_le_bytes).collect();
        let mut offset = DIRECTORY_SIZE + ENTRY_SIZE * images.len();

        for (side, image) in images {
            let side = u8::try_from(*side).unwrap_or(0);
            file.extend([side, side, 0, 0]);
            file.extend([PLANES as u16, COLOR_BITS as u16].into_iter().flat_map(u16::to_le_bytes));
            file.extend([image.len() as u32, offset as u32].into_iter().flat_map(u32::to_le_bytes));
            offset += image.len();
        }

        images.iter().for_each(|(_, image)| file.extend(image));

        file
    }

    fn bitmap_image(side: i32) -> Vec<u8> {
        let header = [BITMAP_HEADER_SIZE, side, COLOR_AND_MASK * side].into_iter().flat_map(i32::to_le_bytes);
        let planes_and_bits = [PLANES as u16, COLOR_BITS as u16].into_iter().flat_map(u16::to_le_bytes);
        let zeros = [0_u32; BITMAP_HEADER_ZEROS].into_iter().flat_map(u32::to_le_bytes);
        let pixels = drawn(side, flower).unwrap();
        let bottom_up = pixels.chunks(side as usize).rev().flatten().flat_map(|pixel| pixel.to_le_bytes());
        let mask_row = (side as usize).div_ceil(u32::BITS as usize) * size_of::<u32>();
        let mask = vec![0_u8; mask_row * side as usize];

        header.chain(planes_and_bits).chain(zeros).chain(bottom_up).chain(mask).collect()
    }

    fn png_image(side: i32) -> Vec<u8> {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let image = Image {
            width: side,
            height: side,
            bgra_pixels: drawn(side, flower).unwrap(),
        };
        let path = std::env::temp_dir().join(format!("capta-icon-{}.png", std::process::id()));
        write_png(&image, &path, WITH_ALPHA).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();

        bytes
    }

    #[test]
    #[ignore]
    fn writes_the_executable_icon() {
        let bitmaps = BITMAP_SIDES.map(|side| (side, bitmap_image(side)));
        let pngs = PNG_SIDES.map(|side| (side, png_image(side)));
        let images: Vec<(i32, Vec<u8>)> = bitmaps.into_iter().chain(pngs).collect();

        std::fs::write(ICON_FILE, icon_file(&images)).unwrap();
    }

    #[test]
    #[ignore]
    fn writes_the_readme_icon() {
        std::fs::write(README_ICON_FILE, png_image(README_ICON_SIDE)).unwrap();
    }

    #[test]
    fn an_icon_file_points_each_entry_at_its_image() {
        let file = icon_file(&[(16, vec![1; 10]), (256, vec![2; 5])]);
        let entry = |index: usize| file[DIRECTORY_SIZE + index * ENTRY_SIZE..][..ENTRY_SIZE].to_vec();

        assert_eq!(file[..DIRECTORY_SIZE], [0, 0, 1, 0, 2, 0]);
        assert_eq!(entry(0), [16, 16, 0, 0, 1, 0, 32, 0, 10, 0, 0, 0, 38, 0, 0, 0]);
        assert_eq!(entry(1), [0, 0, 0, 0, 1, 0, 32, 0, 5, 0, 0, 0, 48, 0, 0, 0]);
        assert_eq!(file[38..], [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2]);
    }

    #[test]
    fn a_bitmap_image_holds_its_header_its_pixels_bottom_up_and_an_empty_mask() {
        let side = 20;
        let image = bitmap_image(side);
        let top_left = drawn(side, flower).unwrap()[0].to_le_bytes();
        let last_row = 40 + (side * (side - 1) * 4) as usize;

        assert_eq!(image.len(), 40 + 20 * 20 * 4 + 20 * 4);
        assert_eq!(image[4..12], [20, 0, 0, 0, 40, 0, 0, 0]);
        assert_eq!(image[last_row..last_row + 4], top_left);
        assert!(image[40 + 20 * 20 * 4..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn an_icon_fits_only_the_scale_it_was_drawn_for() {
        let icon = AppIcon::for_dpi(96).unwrap();

        assert!(icon.fits(96));
        assert!(!icon.fits(144));
        assert_eq!(AppIcon::for_dpi(144).unwrap().side, 24);
    }

    #[test]
    fn half_covered_pixels_get_their_full_color_back() {
        assert_eq!(straight_alpha(0x8040_2010), 0x807F_3F1F);
        assert_eq!(straight_alpha(0xFF3B_82F6), 0xFF3B_82F6);
        assert_eq!(straight_alpha(0x0000_0000), 0);
    }

    #[test]
    fn the_icon_is_a_flower_with_white_overlaps_a_hole_in_the_middle_and_clear_corners() {
        let side = 64;
        let pixels = drawn(side, flower).unwrap();
        let at = |x: i32, y: i32| pixels[(y * side + x) as usize];
        let Color { red, green, blue } = COAT.petal;

        assert_eq!(at(0, 0) >> ALPHA_SHIFT, 0);
        assert_eq!(at(31, 10), u32::from_be_bytes([0xFF, red, green, blue]));
        assert_eq!(at(39, 17), 0xFFFF_FFFF);
        assert_eq!(at(32, 32) >> ALPHA_SHIFT, CHANNEL_MAX);
        assert_eq!(at(32, 32), at(1, 32));
    }
}
