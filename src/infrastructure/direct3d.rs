use std::{ffi::c_void, ptr, slice};

use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL},
            Direct3D11::{
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG,
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION,
                D3D11_TEXTURE2D_DESC, D3D11_USAGE, D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext,
                ID3D11Multithread, ID3D11Texture2D,
            },
            Dxgi::{
                Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC},
                IDXGIAdapter1, IDXGIDevice,
            },
        },
    },
    core::{Error, HRESULT, IInspectable, Interface, Result, s, w},
};

use super::library::{Library, made};
use crate::domain::geometry::Size;

const ONE_SAMPLE: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };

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
type WrapDevice = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;

pub struct Direct3D {
    create_device: CreateDevice,
    library: Library,
}

impl Direct3D {
    pub fn load() -> Option<Direct3D> {
        let library = Library::load(w!("d3d11.dll"))?;

        Some(Direct3D {
            create_device: library.export(s!("D3D11CreateDevice"))?,
            library,
        })
    }

    pub fn device_on(&self, adapter: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
        self.device(adapter.as_raw(), D3D_DRIVER_TYPE_UNKNOWN, D3D11_CREATE_DEVICE_BGRA_SUPPORT)
    }

    pub fn video_device_on(&self, adapter: &IDXGIAdapter1) -> Result<ID3D11Device> {
        let for_video = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let (device, _) = self.device(adapter.as_raw(), D3D_DRIVER_TYPE_UNKNOWN, for_video)?;
        let _ = unsafe { device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };

        Ok(device)
    }

    pub fn device_without_the_card(&self) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
        self.device(ptr::null_mut(), D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT)
    }

    pub fn wrapped<T: Interface>(&self, device: &ID3D11Device) -> Result<T> {
        let wrap: WrapDevice =
            self.library.export(s!("CreateDirect3D11DeviceFromDXGIDevice")).ok_or_else(Error::empty)?;
        let device: IDXGIDevice = device.cast()?;
        let wrapped: IInspectable = made(|raw| unsafe { wrap(device.as_raw(), raw) })?;

        wrapped.cast()
    }

    fn device(
        &self,
        adapter: *mut c_void,
        driver: D3D_DRIVER_TYPE,
        flags: D3D11_CREATE_DEVICE_FLAG,
    ) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
        let device: ID3D11Device = made(|raw| unsafe {
            (self.create_device)(
                adapter,
                driver,
                HMODULE::default(),
                flags,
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
}

pub fn texture(device: &ID3D11Device, size: Size, format: DXGI_FORMAT, usage: D3D11_USAGE) -> Result<ID3D11Texture2D> {
    let is_read = usage == D3D11_USAGE_STAGING;

    let description = D3D11_TEXTURE2D_DESC {
        Width: size.width as u32,
        Height: size.height as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: ONE_SAMPLE,
        Usage: usage,
        CPUAccessFlags: [0, D3D11_CPU_ACCESS_READ.0 as u32][usize::from(is_read)],
        ..Default::default()
    };

    let mut texture = None;
    unsafe { device.CreateTexture2D(&description, None, Some(&mut texture))? };

    texture.ok_or_else(Error::empty)
}

pub unsafe fn read_rows<Pixel>(
    context: &ID3D11DeviceContext,
    readable: &ID3D11Texture2D,
    size: Size,
    mut read: impl FnMut(&[Pixel]),
) -> Result<()> {
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { context.Map(readable, 0, D3D11_MAP_READ, 0, Some(&mut mapped))? };

    for index in 0..size.height as usize {
        let start = unsafe { mapped.pData.cast::<u8>().add(index * mapped.RowPitch as usize) };
        read(unsafe { slice::from_raw_parts(start.cast::<Pixel>(), size.width as usize) });
    }

    unsafe { context.Unmap(readable, 0) };

    Ok(())
}
