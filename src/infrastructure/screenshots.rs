use std::{
    path::{Path, PathBuf},
    ptr,
    rc::Rc,
    slice,
};

use windows::{
    Win32::{
        Foundation::{GENERIC_WRITE, SYSTEMTIME},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGR,
            IWICImagingFactory, WICBitmapEncoderNoCache,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            SystemInformation::GetLocalTime,
        },
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            Shell::{FOLDERID_Screenshots, KF_FLAG_CREATE, SHGetKnownFolderPath},
        },
    },
    core::{Error, GUID, HSTRING, Result},
};

use super::folder_picker;
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt, SettingsStore},
    domain::{
        geometry::Rect,
        image::Image,
        settings::{Moment, file_name},
    },
};

const BYTES_PER_PIXEL: u32 = 4;
pub const SCREENSHOT: PngLayout = PngLayout {
    source: GUID_WICPixelFormat32bppBGR,
    stored: GUID_WICPixelFormat24bppBGR,
};

pub struct PngLayout {
    pub source: GUID,
    pub stored: GUID,
}

pub struct ScreenshotsFolder {
    settings: Rc<dyn SettingsStore>,
    fallback: fn() -> Result<PathBuf>,
}

impl ScreenshotsFolder {
    pub fn new(settings: Rc<dyn SettingsStore>) -> ScreenshotsFolder {
        ScreenshotsFolder { settings, fallback: default_folder }
    }

    fn save(&self, image: &Image) -> Result<PathBuf> {
        let settings = self.settings.load();
        let stem = file_name(&settings.file_name, now());
        let chosen = settings.folder.ok_or_else(Error::empty);

        chosen.and_then(|folder| save_in(image, &folder, &stem)).or_else(|_| save_in(image, &(self.fallback)()?, &stem))
    }

    fn save_where_asked(&self, image: &Image) -> std::result::Result<Receipt, DeliveryFailure> {
        let settings = self.settings.load();
        let stem = file_name(&settings.file_name, now());
        let start = settings.folder.ok_or_else(Error::empty).or_else(|_| (self.fallback)()).ok();
        let owner = unsafe { GetActiveWindow() };
        let path = folder_picker::pick_png_file(owner, start.as_deref(), &stem).ok_or(DeliveryFailure::Cancelled)?;

        write_png(image, &path, SCREENSHOT).map(|_| Receipt::Saved(path)).map_err(|_| DeliveryFailure::NotSaved)
    }
}

fn save_in(image: &Image, folder: &Path, stem: &str) -> Result<PathBuf> {
    let path = free_path(folder, stem);
    let written = write_png(image, &path, SCREENSHOT);

    if written.is_err() {
        let _ = std::fs::remove_file(&path);
    }

    written.map(|_| path)
}

impl Destination for ScreenshotsFolder {
    fn deliver(&self, image: &Image, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        if self.asks_first() {
            return self.save_where_asked(image);
        }

        self.save(image).map(Receipt::Saved).map_err(|_| DeliveryFailure::NotSaved)
    }

    fn asks_first(&self) -> bool {
        self.settings.load().asks_where_to_save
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
    moment_of(unsafe { GetLocalTime() })
}

pub fn moment_of(time: SYSTEMTIME) -> Moment {
    Moment {
        year: time.wYear,
        month: time.wMonth,
        day: time.wDay,
        hour: time.wHour,
        minute: time.wMinute,
        second: time.wSecond,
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
    use crate::{application::ports::SettingsNotSaved, domain::settings::Settings};

    struct MissingFolder;

    impl SettingsStore for MissingFolder {
        fn load(&self) -> Settings {
            let folder = std::env::temp_dir().join("capta-test-missing-folder").join("gone");

            Settings { folder: Some(folder), ..Settings::default() }
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    fn fallback_folder() -> Result<PathBuf> {
        Ok(scratch_folder("fallback"))
    }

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

    #[test]
    fn a_save_that_fails_half_way_leaves_no_file_behind() {
        let folder = scratch_folder("broken");
        let image = Image { width: 4, height: 4, bgra_pixels: vec![0xFF00_0000] };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let saved = save_in(&image, &folder, "broken");
        let is_left_behind = folder.join("broken.png").exists();
        std::fs::remove_dir_all(folder).unwrap();

        assert!(saved.is_err());
        assert!(!is_left_behind);
    }

    #[test]
    fn a_missing_chosen_folder_saves_in_the_fallback_instead() {
        let screenshots = ScreenshotsFolder { settings: Rc::new(MissingFolder), fallback: fallback_folder };
        let image = Image { width: 1, height: 1, bgra_pixels: vec![0xFF00_0000] };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let saved = screenshots.save(&image).unwrap();
        let folder = saved.parent().unwrap().to_path_buf();

        assert!(saved.exists());
        assert_eq!(folder, std::env::temp_dir().join(format!("capta-test-fallback-{}", std::process::id())));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
