use std::{
    path::{Path, PathBuf},
    ptr,
    rc::Rc,
    slice,
};

use windows::{
    Win32::{
        Foundation::GENERIC_WRITE,
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGR,
            IWICImagingFactory, WICBitmapEncoderNoCache,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            SystemInformation::GetLocalTime,
        },
        UI::Shell::{FOLDERID_Screenshots, KF_FLAG_CREATE, SHGetKnownFolderPath},
    },
    core::{Error, GUID, HSTRING, Result},
};

use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{
        image::Image,
        settings::{Moment, file_name},
    },
};

const BYTES_PER_PIXEL: u32 = 4;
const SCREENSHOT: PngLayout = PngLayout {
    source: GUID_WICPixelFormat32bppBGR,
    stored: GUID_WICPixelFormat24bppBGR,
};

pub struct PngLayout {
    pub source: GUID,
    pub stored: GUID,
}

pub struct ScreenshotsFolder {
    settings: Rc<dyn SettingsStore>,
}

impl ScreenshotsFolder {
    pub fn new(settings: Rc<dyn SettingsStore>) -> ScreenshotsFolder {
        ScreenshotsFolder { settings }
    }

    fn save(&self, image: &Image) -> Result<PathBuf> {
        let settings = self.settings.load();
        let folder = settings.folder.map_or_else(default_folder, Ok)?;
        let path = free_path(&folder, &file_name(&settings.file_name, now()));
        write_png(image, &path, SCREENSHOT)?;

        Ok(path)
    }
}

impl Destination for ScreenshotsFolder {
    fn deliver(&self, image: &Image) -> std::result::Result<Receipt, DeliveryFailure> {
        self.save(image).map(Receipt::Saved).map_err(|_| DeliveryFailure::NotSaved)
    }
}

pub fn default_folder() -> Result<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None)?;
        let folder = PathBuf::from(String::from_utf16_lossy(path.as_wide()));
        CoTaskMemFree(Some(path.0 as _));

        Ok(folder)
    }
}

pub fn now() -> Moment {
    let now = unsafe { GetLocalTime() };

    Moment {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
        hour: now.wHour,
        minute: now.wMinute,
        second: now.wSecond,
    }
}

fn free_path(folder: &Path, stem: &str) -> PathBuf {
    let mut path = folder.join(format!("{stem}.png"));
    let mut number = 1;

    while path.exists() {
        number += 1;
        path = folder.join(format!("{stem} ({number}).png"));
    }

    path
}

pub fn write_png(image: &Image, path: &Path, layout: PngLayout) -> Result<()> {
    let (width, height) = (image.width as u32, image.height as u32);
    let pixels = image.bgra_pixels.as_slice();
    let bytes = unsafe { slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), size_of_val(pixels)) };

    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut format = layout.stored;
        frame.SetPixelFormat(&mut format)?;
        let stride = width * BYTES_PER_PIXEL;
        let source = factory.CreateBitmapFromMemory(width, height, &layout.source, stride, bytes)?;
        frame.WriteSource(&source, ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    use super::*;

    fn scratch_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("capta-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();

        folder
    }

    #[test]
    fn a_taken_name_gets_the_next_number() {
        let folder = scratch_folder("names");
        let first = free_path(&folder, "shot");
        std::fs::write(folder.join("shot.png"), b"").unwrap();
        std::fs::write(folder.join("shot (2).png"), b"").unwrap();

        assert_eq!(first, folder.join("shot.png"));
        assert_eq!(free_path(&folder, "shot"), folder.join("shot (3).png"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_saved_png_starts_with_the_png_signature() {
        let folder = scratch_folder("png");
        let path = folder.join("tiny.png");
        let bgra_pixels = vec![0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF, 0xFFFF_FFFF];
        let image = Image { width: 2, height: 2, bgra_pixels };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        write_png(&image, &path, SCREENSHOT).unwrap();

        assert!(std::fs::read(&path).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
