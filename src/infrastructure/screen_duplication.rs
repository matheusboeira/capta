use std::ffi::c_void;

use windows::{
    Win32::Graphics::{
        Direct3D11::{
            D3D11_BOX, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, ID3D11Device,
            ID3D11DeviceContext, ID3D11Texture2D,
        },
        Dxgi::{
            Common::{
                DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_MODE_ROTATION_IDENTITY,
                DXGI_MODE_ROTATION_UNSPECIFIED,
            },
            DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1, IDXGIOutput5,
            IDXGIOutputDuplication,
        },
    },
    core::{Error, GUID, HRESULT, Interface, Result, s, w},
};

use super::{
    bright_screens::white_of_the_screen_at,
    direct3d::{Direct3D, read_rows, texture},
    frame::Frame,
    gdi::from_win_rect,
    library::{Library, made},
};
use crate::domain::{
    bright_colors::{HalfPixel, Shades},
    geometry::{Point, Rect, Size},
};

const PLAIN: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const HALVES: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
const NO_WAIT: u32 = 0;
const FIRST_PICTURE_WAIT_MS: u32 = 50;
const FIRST_PICTURE_TRIES: usize = 10;

type CreateFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;

pub struct ScreenDuplication {
    screens: Vec<Screen>,
    direct3d: Direct3D,
    _graphics: Library,
}

struct Screen {
    place: Rect,
    adapter: IDXGIAdapter1,
    output: IDXGIOutput1,
    copy: Option<ScreenCopy>,
}

struct ScreenCopy {
    context: ID3D11DeviceContext,
    device: ID3D11Device,
    duplication: IDXGIOutputDuplication,
    shades: Option<Shades>,
    whole: ID3D11Texture2D,
    part: Option<(Size, ID3D11Texture2D)>,
}

impl ScreenDuplication {
    pub fn of(area: Rect) -> Option<ScreenDuplication> {
        let graphics = Library::load(w!("dxgi.dll"))?;
        let direct3d = Direct3D::load()?;
        let create_factory: CreateFactory = graphics.export(s!("CreateDXGIFactory1"))?;

        let mut duplication = ScreenDuplication {
            screens: screens_from(create_factory).ok()?,
            direct3d,
            _graphics: graphics,
        };

        duplication.open_under(area).ok()?;

        Some(duplication)
    }

    pub fn ready_for(mut self, area: Rect) -> Option<ScreenDuplication> {
        self.open_under(area).ok()?;
        let follows = self.parts_under(area).all(|(_, copy, _)| copy.follow_the_screen(NO_WAIT).is_ok());

        follows.then_some(self)
    }

    pub fn copy(&mut self, area: Rect, frame: &mut Frame) -> Result<()> {
        self.open_under(area)?;
        let parts: Vec<(Rect, &mut ScreenCopy, Point)> = self.parts_under(area).collect();

        if parts.iter().map(|(part, ..)| pixels_in(*part)).sum::<i64>() < pixels_in(area) {
            frame.fill(area, area.origin(), 0);
        }

        for (part, copy, corner) in parts {
            copy.follow_the_screen(NO_WAIT)?;
            copy.read(part, corner, |row, pixels| frame.paste(row, area.origin(), pixels))?;
        }

        Ok(())
    }

    fn open_under(&mut self, area: Rect) -> Result<()> {
        let mut under = self.screens.iter_mut().filter(|screen| screen.place.intersection(area).is_some()).peekable();

        if under.peek().is_none() {
            return Err(Error::empty());
        }

        under.try_for_each(|screen| screen.open(&self.direct3d))
    }

    fn parts_under(&mut self, area: Rect) -> impl Iterator<Item = (Rect, &mut ScreenCopy, Point)> {
        self.screens.iter_mut().filter_map(move |screen| {
            let part = screen.place.intersection(area)?;

            Some((part, screen.copy.as_mut()?, screen.place.origin()))
        })
    }
}

impl Screen {
    fn open(&mut self, direct3d: &Direct3D) -> Result<()> {
        if self.copy.is_none() {
            self.copy = Some(ScreenCopy::open(direct3d, self)?);
        }

        Ok(())
    }
}

impl ScreenCopy {
    fn open(direct3d: &Direct3D, Screen { place, adapter, output, .. }: &Screen) -> Result<ScreenCopy> {
        let (device, context) = direct3d.device_on(adapter)?;
        let shades = white_of_the_screen_at(*place).map(Shades::with_white_at);

        let duplication = match shades {
            Some(_) => bright_duplication(output, &device)?,
            None => plain_duplication(output, &device)?,
        };

        let screen = unsafe { duplication.GetDesc() };

        if ![DXGI_MODE_ROTATION_UNSPECIFIED, DXGI_MODE_ROTATION_IDENTITY].contains(&screen.Rotation) {
            return Err(Error::empty());
        }

        let size = Size {
            width: screen.ModeDesc.Width as i32,
            height: screen.ModeDesc.Height as i32,
        };

        let whole = texture(&device, size, format_for(&shades), D3D11_USAGE_DEFAULT)?;
        let copy = ScreenCopy { context, device, duplication, shades, whole, part: None };
        copy.wait_for_the_first_picture()?;

        Ok(copy)
    }

    fn wait_for_the_first_picture(&self) -> Result<()> {
        for _ in 0..FIRST_PICTURE_TRIES {
            if self.follow_the_screen(FIRST_PICTURE_WAIT_MS)? {
                return Ok(());
            }
        }

        Err(Error::empty())
    }

    fn follow_the_screen(&self, wait: u32) -> Result<bool> {
        let mut change = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut picture = None;
        let acquired = unsafe { self.duplication.AcquireNextFrame(wait, &mut change, &mut picture) };

        if acquired.as_ref().is_err_and(|error| error.code() == DXGI_ERROR_WAIT_TIMEOUT) {
            return Ok(false);
        }

        acquired?;
        let changed = picture.filter(|_| change.LastPresentTime != 0);

        if let Some(picture) = &changed {
            self.keep(&picture.cast()?)?;
        }

        unsafe { self.duplication.ReleaseFrame()? };

        Ok(changed.is_some())
    }

    fn keep(&self, picture: &ID3D11Texture2D) -> Result<()> {
        if format_of(picture) != format_for(&self.shades) {
            return Err(Error::empty());
        }

        unsafe { self.context.CopyResource(&self.whole, picture) };

        Ok(())
    }

    fn read(&mut self, part: Rect, corner: Point, mut paste: impl FnMut(Rect, &[u32])) -> Result<()> {
        let readable = self.readable(part.size())?;
        let from = box_of(part.translated(corner.opposite()));
        unsafe { self.context.CopySubresourceRegion(&readable, 0, 0, 0, 0, &self.whole, 0, Some(&from)) };
        let mut rows = (part.top..part.bottom).map(|top| Rect { top, bottom: top + 1, ..part });

        let mut paste_next = |pixels: &[u32]| {
            if let Some(row) = rows.next() {
                paste(row, pixels);
            }
        };

        let Some(shades) = &self.shades else {
            return unsafe { read_rows(&self.context, &readable, part.size(), paste_next) };
        };

        let mut shown = Vec::with_capacity(part.width() as usize);

        unsafe {
            read_rows(&self.context, &readable, part.size(), |row: &[HalfPixel]| {
                shown.clear();
                shown.extend(row.iter().map(|pixel| shades.bgra(*pixel)));
                paste_next(&shown);
            })
        }
    }

    fn readable(&mut self, size: Size) -> Result<ID3D11Texture2D> {
        if let Some((_, kept)) = self.part.as_ref().filter(|(kept_size, _)| *kept_size == size) {
            return Ok(kept.clone());
        }

        let made = texture(&self.device, size, format_for(&self.shades), D3D11_USAGE_STAGING)?;
        self.part = Some((size, made.clone()));

        Ok(made)
    }
}

fn plain_duplication(output: &IDXGIOutput1, device: &ID3D11Device) -> Result<IDXGIOutputDuplication> {
    let duplication = unsafe { output.DuplicateOutput(device)? };

    match unsafe { duplication.GetDesc() }.ModeDesc.Format {
        PLAIN => Ok(duplication),
        _ => Err(Error::empty()),
    }
}

fn bright_duplication(output: &IDXGIOutput1, device: &ID3D11Device) -> Result<IDXGIOutputDuplication> {
    unsafe { output.cast::<IDXGIOutput5>()?.DuplicateOutput1(device, 0, &[HALVES, PLAIN]) }
}

fn format_for(shades: &Option<Shades>) -> DXGI_FORMAT {
    [PLAIN, HALVES][usize::from(shades.is_some())]
}

fn format_of(picture: &ID3D11Texture2D) -> DXGI_FORMAT {
    let mut description = D3D11_TEXTURE2D_DESC::default();
    unsafe { picture.GetDesc(&mut description) };

    description.Format
}

fn screens_from(create_factory: CreateFactory) -> Result<Vec<Screen>> {
    let factory: IDXGIFactory1 = made(|raw| unsafe { create_factory(&IDXGIFactory1::IID, raw) })?;
    let adapters = (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok());

    Ok(adapters.flat_map(|adapter| screens_on(&adapter)).collect())
}

fn screens_on(adapter: &IDXGIAdapter1) -> Vec<Screen> {
    let outputs = (0..).map_while(|index| unsafe { adapter.EnumOutputs(index) }.ok());

    let screens = outputs.filter_map(|output| {
        let place = from_win_rect(unsafe { output.GetDesc() }.ok()?.DesktopCoordinates);

        Some(Screen {
            place,
            adapter: adapter.clone(),
            output: output.cast().ok()?,
            copy: None,
        })
    });

    screens.collect()
}

fn box_of(area: Rect) -> D3D11_BOX {
    D3D11_BOX {
        left: area.left as u32,
        top: area.top as u32,
        front: 0,
        right: area.right as u32,
        bottom: area.bottom as u32,
        back: 1,
    }
}

fn pixels_in(area: Rect) -> i64 {
    i64::from(area.width()) * i64::from(area.height())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::infrastructure::process::use_physical_pixels_and_com;

    const MOSTLY: usize = 95;
    const COPIES: usize = 60;

    fn share_alike(one: &Frame, other: &Frame) -> usize {
        let (one, other) = (one.image().bgra_pixels, other.image().bgra_pixels);
        let alike = one.iter().zip(&other).filter(|(one, other)| one == other).count();

        alike * 100 / one.len()
    }

    #[test]
    #[ignore]
    fn the_card_sees_what_windows_shows_also_after_the_area_moves() {
        let _ = use_physical_pixels_and_com();
        let areas = [(0, 0), (301, 157), (640, 361)]
            .map(|(x, y)| Rect::sized(Point { x, y }, Size { width: 962, height: 540 }));
        let mut card = ScreenDuplication::of(areas[0]).unwrap();

        for area in areas {
            let (mut copied, shown) = (Frame::blank(area.size()).unwrap(), Frame::blank(area.size()).unwrap());
            shown.recapture(area).unwrap();
            let started = Instant::now();
            card.copy(area, &mut copied).unwrap();
            let taken = started.elapsed();
            let alike = share_alike(&copied, &shown);

            println!("{area:?}: {alike}% alike in {taken:?}");
            assert!(alike >= MOSTLY);
        }
    }

    #[test]
    #[ignore]
    fn the_whole_screen_is_copied_within_a_picture_of_a_recording() {
        let _ = use_physical_pixels_and_com();
        let mut card = ScreenDuplication::of(Rect::sized(Point::default(), Size { width: 64, height: 64 })).unwrap();
        let area = card.screens.iter().find(|screen| screen.copy.is_some()).unwrap().place;
        let mut frame = Frame::blank(area.size()).unwrap();

        let mut taken: Vec<Duration> = (0..COPIES)
            .map(|_| {
                let started = Instant::now();
                card.copy(area, &mut frame).unwrap();

                started.elapsed()
            })
            .collect();

        taken.sort();
        println!("{area:?}: {:?} in the middle, {:?} at most", taken[COPIES / 2], taken[COPIES - 1]);
        assert!(taken[COPIES / 2] < Duration::from_millis(16));
    }

    #[test]
    #[ignore]
    fn an_area_off_every_screen_is_left_to_windows() {
        let nowhere = Rect::sized(Point { x: -90_000, y: -90_000 }, Size { width: 64, height: 64 });

        assert!(ScreenDuplication::of(nowhere).is_none());
    }
}
