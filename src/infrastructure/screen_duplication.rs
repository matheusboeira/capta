use std::{ffi::c_void, ptr, slice};

use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL},
            Direct3D11::{
                D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG,
                D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE,
                D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
            },
            Dxgi::{
                Common::{
                    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED,
                    DXGI_SAMPLE_DESC,
                },
                DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1,
                IDXGIOutputDuplication,
            },
        },
    },
    core::{Error, GUID, HRESULT, Interface, Result, s, w},
};

use super::{
    frame::Frame,
    gdi::from_win_rect,
    library::{Library, made},
};
use crate::domain::geometry::{Point, Rect, Size};

const NO_WAIT: u32 = 0;
const FIRST_PICTURE_WAIT_MS: u32 = 50;
const FIRST_PICTURE_TRIES: usize = 10;
const ONE_SAMPLE: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };

type CreateFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
type CreateDevice = unsafe extern "system" fn(
    *mut c_void,
    D3D_DRIVER_TYPE,
    HMODULE,
    D3D11_CREATE_DEVICE_FLAG,
    *const D3D_FEATURE_LEVEL,
    u32,
    u32,
    *mut *mut c_void,
    *mut D3D_FEATURE_LEVEL,
    *mut *mut c_void,
) -> HRESULT;

pub struct ScreenDuplication {
    screens: Vec<Screen>,
    create_device: CreateDevice,
    _direct3d: Library,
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
    whole: ID3D11Texture2D,
    part: Option<(Size, ID3D11Texture2D)>,
}

impl ScreenDuplication {
    pub fn of(area: Rect) -> Option<ScreenDuplication> {
        let graphics = Library::load(w!("dxgi.dll"))?;
        let direct3d = Library::load(w!("d3d11.dll"))?;
        let create_factory: CreateFactory = graphics.export(s!("CreateDXGIFactory1"))?;

        let mut duplication = ScreenDuplication {
            screens: screens_from(create_factory).ok()?,
            create_device: direct3d.export(s!("D3D11CreateDevice"))?,
            _direct3d: direct3d,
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
        let create_device = self.create_device;
        let mut under = self.screens.iter_mut().filter(|screen| screen.place.intersection(area).is_some()).peekable();

        if under.peek().is_none() {
            return Err(Error::empty());
        }

        under.try_for_each(|screen| screen.open(create_device))
    }

    fn parts_under(&mut self, area: Rect) -> impl Iterator<Item = (Rect, &mut ScreenCopy, Point)> {
        self.screens.iter_mut().filter_map(move |screen| {
            let part = screen.place.intersection(area)?;

            Some((part, screen.copy.as_mut()?, screen.place.origin()))
        })
    }
}

impl Screen {
    fn open(&mut self, create_device: CreateDevice) -> Result<()> {
        if self.copy.is_none() {
            self.copy = Some(ScreenCopy::open(create_device, &self.adapter, &self.output)?);
        }

        Ok(())
    }
}

impl ScreenCopy {
    fn open(create_device: CreateDevice, adapter: &IDXGIAdapter1, output: &IDXGIOutput1) -> Result<ScreenCopy> {
        let (device, context) = device_on(create_device, adapter)?;
        let duplication = unsafe { output.DuplicateOutput(&device)? };
        let screen = unsafe { duplication.GetDesc() };
        let is_upright = [DXGI_MODE_ROTATION_UNSPECIFIED, DXGI_MODE_ROTATION_IDENTITY].contains(&screen.Rotation);

        if !is_upright || screen.ModeDesc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
            return Err(Error::empty());
        }

        let size = Size {
            width: screen.ModeDesc.Width as i32,
            height: screen.ModeDesc.Height as i32,
        };

        let whole = texture(&device, size, D3D11_USAGE_DEFAULT)?;
        let copy = ScreenCopy { context, device, duplication, whole, part: None };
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
            unsafe { self.context.CopyResource(&self.whole, &picture.cast::<ID3D11Texture2D>()?) };
        }

        unsafe { self.duplication.ReleaseFrame()? };

        Ok(changed.is_some())
    }

    fn read(&mut self, part: Rect, corner: Point, mut paste: impl FnMut(Rect, &[u32])) -> Result<()> {
        let readable = self.readable(part.size())?;
        let from = box_of(part.translated(corner.opposite()));
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();

        unsafe {
            self.context.CopySubresourceRegion(&readable, 0, 0, 0, 0, &self.whole, 0, Some(&from));
            self.context.Map(&readable, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        }

        for (index, top) in (part.top..part.bottom).enumerate() {
            let row = Rect { top, bottom: top + 1, ..part };
            paste(row, unsafe { row_of(&mapped, index, part.width() as usize) });
        }

        unsafe { self.context.Unmap(&readable, 0) };

        Ok(())
    }

    fn readable(&mut self, size: Size) -> Result<ID3D11Texture2D> {
        if let Some((_, kept)) = self.part.as_ref().filter(|(kept_size, _)| *kept_size == size) {
            return Ok(kept.clone());
        }

        let made = texture(&self.device, size, D3D11_USAGE_STAGING)?;
        self.part = Some((size, made.clone()));

        Ok(made)
    }
}

unsafe fn row_of(mapped: &D3D11_MAPPED_SUBRESOURCE, index: usize, width: usize) -> &[u32] {
    unsafe {
        let start = mapped.pData.cast::<u8>().add(index * mapped.RowPitch as usize);

        slice::from_raw_parts(start.cast::<u32>(), width)
    }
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

fn device_on(create_device: CreateDevice, adapter: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let device: ID3D11Device = made(|raw| unsafe {
        create_device(
            adapter.as_raw(),
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            ptr::null(),
            0,
            D3D11_SDK_VERSION,
            raw,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    })?;

    let context = unsafe { device.GetImmediateContext()? };

    Ok((device, context))
}

fn texture(device: &ID3D11Device, size: Size, usage: D3D11_USAGE) -> Result<ID3D11Texture2D> {
    let is_read = usage == D3D11_USAGE_STAGING;

    let description = D3D11_TEXTURE2D_DESC {
        Width: size.width as u32,
        Height: size.height as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: ONE_SAMPLE,
        Usage: usage,
        CPUAccessFlags: [0, D3D11_CPU_ACCESS_READ.0 as u32][usize::from(is_read)],
        ..Default::default()
    };

    let mut texture = None;
    unsafe { device.CreateTexture2D(&description, None, Some(&mut texture))? };

    texture.ok_or_else(Error::empty)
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
    use super::*;

    const MOSTLY: usize = 95;

    fn share_alike(one: &Frame, other: &Frame) -> usize {
        let (one, other) = (one.image().bgra_pixels, other.image().bgra_pixels);
        let alike = one.iter().zip(&other).filter(|(one, other)| one == other).count();

        alike * 100 / one.len()
    }

    #[test]
    #[ignore]
    fn the_card_sees_what_windows_shows_also_after_the_area_moves() {
        let areas = [(0, 0), (301, 157), (640, 361)]
            .map(|(x, y)| Rect::sized(Point { x, y }, Size { width: 962, height: 540 }));
        let mut card = ScreenDuplication::of(areas[0]).unwrap();

        for area in areas {
            let (mut copied, shown) = (Frame::blank(area.size()).unwrap(), Frame::blank(area.size()).unwrap());
            shown.recapture(area).unwrap();
            card.copy(area, &mut copied).unwrap();
            let alike = share_alike(&copied, &shown);

            println!("{area:?}: {alike}% alike");
            assert!(alike >= MOSTLY);
        }
    }

    #[test]
    #[ignore]
    fn an_area_off_every_screen_is_left_to_windows() {
        let nowhere = Rect::sized(Point { x: -90_000, y: -90_000 }, Size { width: 64, height: 64 });

        assert!(ScreenDuplication::of(nowhere).is_none());
    }
}
