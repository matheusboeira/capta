use std::{
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    ptr,
    rc::Rc,
    slice,
};

use windows::{
    Win32::{
        Foundation::{GENERIC_WRITE, HGLOBAL, SYSTEMTIME},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR,
            GUID_WICPixelFormat32bppBGR, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
            IWICImagingFactory, WICBitmapEncoderNoCache,
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IStream,
                StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream, IPropertyBag2, PROPBAG2},
            },
            SystemInformation::GetLocalTime,
            Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_R4},
        },
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            Shell::{FOLDERID_LocalAppData, FOLDERID_Screenshots, KF_FLAG_CREATE, SHGetKnownFolderPath},
        },
    },
    core::{Error, GUID, HSTRING, Interface, PCWSTR, PWSTR, Result, w},
};

use super::folder_picker;
use crate::{
    application::ports::{DeliveryFailure, Destination, Overwrite, Receipt, SettingsStore},
    domain::{
        geometry::Rect,
        image::Image,
        picture::Picture,
        settings::{DEFAULT_FILE_NAME, ImageFormat, Moment, Settings, file_name},
    },
};

pub const SCREENSHOT: PixelLayout = PixelLayout {
    source: GUID_WICPixelFormat32bppBGR,
    stored: GUID_WICPixelFormat24bppBGR,
};

const BYTES_PER_PIXEL: u32 = 4;
const PERCENT: f32 = 100.0;
const IMAGE_QUALITY: PCWSTR = w!("ImageQuality");
const APP_FOLDER: &str = "capta";
const UNFINISHED_SUFFIX: &str = ".capta-tmp";
const SEE_THROUGH: PixelLayout = PixelLayout {
    source: GUID_WICPixelFormat32bppPBGRA,
    stored: GUID_WICPixelFormat32bppBGRA,
};
const PNG: Encoding = Encoding { container: GUID_ContainerFormatPng, quality: None };

pub struct PixelLayout {
    pub source: GUID,
    pub stored: GUID,
}

#[derive(Clone, Copy)]
struct Encoding {
    container: GUID,
    quality: Option<f32>,
}

fn encoding_of(settings: &Settings) -> Encoding {
    let quality = f32::from(settings.jpeg_quality) / PERCENT;
    let jpeg = Encoding { container: GUID_ContainerFormatJpeg, quality: Some(quality) };

    [PNG, jpeg][settings.format as usize]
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
        let file = FileToWrite { stem, settings: &settings };
        let chosen = settings.folder.clone().ok_or_else(Error::empty);

        chosen.and_then(|folder| save_in(image, &folder, &file)).or_else(|_| save_in(image, &(self.fallback)()?, &file))
    }

    fn save_where_asked(&self, image: &Image) -> std::result::Result<Receipt, DeliveryFailure> {
        let settings = self.settings.load();
        let stem = file_name(&settings.file_name, now());
        let start = settings.folder.clone().ok_or_else(Error::empty).or_else(|_| (self.fallback)()).ok();
        let owner = unsafe { GetActiveWindow() };
        let picked = folder_picker::pick_image_file(owner, start.as_deref(), &stem, settings.format);
        let path = picked.ok_or(DeliveryFailure::Cancelled)?;
        let written = write_without_leftovers(image, &path, &settings);

        written.map(|_| Receipt::Saved(path)).map_err(|_| DeliveryFailure::NotSavedWhereAsked)
    }
}

struct FileToWrite<'a> {
    stem: String,
    settings: &'a Settings,
}

fn save_in(image: &Image, folder: &Path, file: &FileToWrite) -> Result<PathBuf> {
    let path = free_path(folder, &file.stem, file.settings.format, |_| false);

    write_without_leftovers(image, &path, file.settings).map(|_| path)
}

fn write_without_leftovers(image: &Image, path: &Path, settings: &Settings) -> Result<()> {
    write_whole(image, path, &encoding_of(settings))
}

fn write_whole(image: &Image, path: &Path, encoding: &Encoding) -> Result<()> {
    let unfinished = unfinished_copy_of(path);
    let written = write_image(image, &unfinished, SCREENSHOT, encoding);
    let moved = written.and_then(|_| std::fs::rename(&unfinished, path).map_err(|_| Error::empty()));

    if moved.is_err() {
        let _ = std::fs::remove_file(&unfinished);
    }

    moved
}

pub fn unfinished_copy_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(UNFINISHED_SUFFIX);

    PathBuf::from(name)
}

impl Destination for ScreenshotsFolder {
    fn deliver(&self, picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        if self.asks_first() {
            return self.save_where_asked(&picture.image);
        }

        self.save(&picture.image).map(Receipt::Saved).map_err(|_| DeliveryFailure::NotSaved)
    }

    fn asks_first(&self) -> bool {
        self.settings.load().asks_where_to_save
    }
}

impl Overwrite for ScreenshotsFolder {
    fn write_over(&self, picture: &Picture, file: &Path) -> std::result::Result<Receipt, DeliveryFailure> {
        let written = write_without_leftovers(&picture.image, file, &self.settings.load());

        written.map(|_| Receipt::Saved(file.to_path_buf())).map_err(|_| DeliveryFailure::NotSaved)
    }
}

pub fn write_png_in(image: &Image, folder: &Path) -> Result<PathBuf> {
    let path = free_png_path(folder, |_| false)?;

    write_png(image, &path).map(|_| path)
}

pub fn free_png_path(folder: &Path, is_taken: impl Fn(&Path) -> bool) -> Result<PathBuf> {
    std::fs::create_dir_all(folder).map_err(|_| Error::empty())?;

    Ok(free_path(folder, &file_name(DEFAULT_FILE_NAME, now()), ImageFormat::Png, is_taken))
}

pub fn write_png(image: &Image, path: &Path) -> Result<()> {
    write_whole(image, path, &PNG)
}

pub fn finished_path_of(unfinished: &Path) -> Option<PathBuf> {
    let name = unfinished.to_str()?.strip_suffix(UNFINISHED_SUFFIX)?;

    Some(PathBuf::from(name))
}

pub fn app_data_folder() -> PathBuf {
    known_folder(&FOLDERID_LocalAppData).unwrap_or_else(|_| std::env::temp_dir()).join(APP_FOLDER)
}

pub fn default_folder() -> Result<PathBuf> {
    known_folder(&FOLDERID_Screenshots)
}

pub fn known_folder(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None)?;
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

fn free_path(folder: &Path, stem: &str, format: ImageFormat, is_taken: impl Fn(&Path) -> bool) -> PathBuf {
    free_path_ending_in(folder, stem, format.extension(), is_taken)
}

pub fn free_path_ending_in(folder: &Path, stem: &str, extension: &str, is_taken: impl Fn(&Path) -> bool) -> PathBuf {
    let mut path = folder.join(format!("{stem}.{extension}"));
    let mut number = 1;

    while path.exists() || is_taken(&path) {
        number += 1;
        path = folder.join(format!("{stem} ({number}).{extension}"));
    }

    path
}

fn write_image(image: &Image, path: &Path, layout: PixelLayout, encoding: &Encoding) -> Result<()> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;

        encode(&factory, &stream.cast()?, image, layout, encoding)
    }
}

pub fn see_through_png_in_memory(image: &Image) -> Result<HGLOBAL> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = CreateStreamOnHGlobal(HGLOBAL::default(), false)?;
        let encoded = encode(&factory, &stream, image, SEE_THROUGH, &PNG);
        let memory = GetHGlobalFromStream(&stream)?;

        encoded.map(|_| memory).inspect_err(|_| {
            let _ = windows::Win32::Foundation::GlobalFree(Some(memory));
        })
    }
}

fn encode(
    factory: &IWICImagingFactory,
    stream: &IStream,
    image: &Image,
    layout: PixelLayout,
    encoding: &Encoding,
) -> Result<()> {
    let (width, height) = (image.width as u32, image.height as u32);
    let pixels = image.bgra_pixels.as_slice();
    let bytes = unsafe { slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), size_of_val(pixels)) };

    unsafe {
        let encoder = factory.CreateEncoder(&encoding.container, ptr::null())?;
        encoder.Initialize(stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or_else(Error::empty)?;
        set_quality(options.as_ref(), encoding.quality)?;
        frame.Initialize(options.as_ref())?;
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

fn set_quality(options: Option<&IPropertyBag2>, quality: Option<f32>) -> Result<()> {
    let (Some(options), Some(quality)) = (options, quality) else {
        return Ok(());
    };

    let property = PROPBAG2 {
        pstrName: PWSTR(IMAGE_QUALITY.as_ptr().cast_mut()),
        ..Default::default()
    };

    let value = VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_R4,
                Anonymous: VARIANT_0_0_0 { fltVal: quality },
                ..Default::default()
            }),
        },
    };

    unsafe { options.Write(1, &property, &value) }
}

#[cfg(test)]
pub mod tests {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    use super::*;
    use crate::{application::ports::SettingsNotSaved, domain::settings::Settings};

    struct MissingFolder(Settings);

    impl MissingFolder {
        fn saving_as(format: ImageFormat) -> MissingFolder {
            let folder = std::env::temp_dir().join("capta-test-missing-folder").join("gone");

            MissingFolder(Settings { folder: Some(folder), format, ..Settings::default() })
        }
    }

    impl SettingsStore for MissingFolder {
        fn load(&self) -> Settings {
            self.0.clone()
        }

        fn save(&self, _settings: &Settings) -> std::result::Result<(), SettingsNotSaved> {
            Ok(())
        }
    }

    fn fallback_folder() -> Result<PathBuf> {
        Ok(scratch_folder("fallback"))
    }

    fn jpeg_fallback_folder() -> Result<PathBuf> {
        Ok(scratch_folder("jpeg-fallback"))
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
        let first = free_path(&folder, "shot", ImageFormat::Png, |_| false);
        std::fs::write(folder.join("shot.png"), b"").unwrap();
        std::fs::write(folder.join("shot (2).png"), b"").unwrap();
        let is_taken = |path: &Path| path == folder.join("shot (3).png");

        assert_eq!(first, folder.join("shot.png"));
        assert_eq!(free_path(&folder, "shot", ImageFormat::Png, |_| false), folder.join("shot (3).png"));
        assert_eq!(free_path(&folder, "shot", ImageFormat::Jpeg, |_| false), folder.join("shot.jpg"));
        assert_eq!(free_path(&folder, "shot", ImageFormat::Png, is_taken), folder.join("shot (4).png"));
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
        let settings = Settings::default();
        let saved = save_in(&image, &folder, &FileToWrite { stem: "broken".into(), settings: &settings });
        let is_left_behind = folder.join("broken.png").exists();
        std::fs::remove_dir_all(folder).unwrap();

        assert!(saved.is_err());
        assert!(!is_left_behind);
    }

    #[test]
    fn a_failed_write_removes_the_file_it_started_and_keeps_the_one_that_was_there_whole() {
        let folder = scratch_folder("leftovers");
        let (started, chosen) = (folder.join("started.png"), folder.join("chosen.png"));
        std::fs::write(&chosen, b"kept").unwrap();
        let broken = Image { width: 4, height: 4, bgra_pixels: vec![0xFF00_0000] };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let settings = Settings::default();
        let results = [&started, &chosen].map(|path| write_without_leftovers(&broken, path, &settings).is_err());
        let is_started_left = started.exists();
        let chosen_bytes = std::fs::read(&chosen).unwrap();
        let files_left = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(folder).unwrap();

        assert_eq!(results, [true, true]);
        assert!(!is_started_left);
        assert_eq!(chosen_bytes, b"kept");
        assert_eq!(files_left, 1);
    }

    #[test]
    fn writing_over_a_file_replaces_it_whole() {
        let folder = scratch_folder("over");
        let chosen = folder.join("chosen.png");
        std::fs::write(&chosen, b"old").unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let written = write_without_leftovers(&noisy_image(), &chosen, &Settings::default());
        let bytes = std::fs::read(&chosen).unwrap();
        let files_left = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(folder).unwrap();

        assert!(written.is_ok());
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(files_left, 1);
    }

    #[test]
    fn a_missing_chosen_folder_saves_in_the_fallback_instead() {
        let screenshots = ScreenshotsFolder {
            settings: Rc::new(MissingFolder::saving_as(ImageFormat::Png)),
            fallback: fallback_folder,
        };

        let image = Image { width: 1, height: 1, bgra_pixels: vec![0xFF00_0000] };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let saved = screenshots.save(&image).unwrap();
        let folder = saved.parent().unwrap().to_path_buf();

        assert!(saved.exists());
        assert_eq!(folder, std::env::temp_dir().join(format!("capta-test-fallback-{}", std::process::id())));
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn noisy_image() -> Image {
        let bgra_pixels = (0..64 * 64u32).map(|index| 0xFF00_0000 | index.wrapping_mul(2_654_435_761) >> 8).collect();

        Image { width: 64, height: 64, bgra_pixels }
    }

    pub fn write_png(image: &Image, path: &Path, layout: PixelLayout) -> Result<()> {
        write_image(image, path, layout, &PNG)
    }

    pub fn write_jpeg(image: &Image, path: &Path, jpeg_quality: u8) {
        let settings = Settings {
            format: ImageFormat::Jpeg,
            jpeg_quality,
            ..Settings::default()
        };

        write_image(image, path, SCREENSHOT, &encoding_of(&settings)).unwrap();
    }

    fn jpeg_of(image: &Image, path: &Path, jpeg_quality: u8) -> Vec<u8> {
        write_jpeg(image, path, jpeg_quality);

        std::fs::read(path).unwrap()
    }

    #[test]
    fn a_capture_saved_as_jpeg_gets_its_extension_and_the_jpeg_signature() {
        let screenshots = ScreenshotsFolder {
            settings: Rc::new(MissingFolder::saving_as(ImageFormat::Jpeg)),
            fallback: jpeg_fallback_folder,
        };

        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let saved = screenshots.save(&noisy_image()).unwrap();
        let bytes = std::fs::read(&saved).unwrap();
        std::fs::remove_dir_all(saved.parent().unwrap()).unwrap();

        assert_eq!(saved.extension().unwrap(), "jpg");
        assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    }

    #[test]
    fn a_lower_jpeg_quality_writes_a_smaller_file() {
        let folder = scratch_folder("quality");
        let image = noisy_image();
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let low = jpeg_of(&image, &folder.join("low.jpg"), 20);
        let high = jpeg_of(&image, &folder.join("high.jpg"), 100);
        std::fs::remove_dir_all(folder).unwrap();

        assert!(low.len() * 2 < high.len(), "{} vs {}", low.len(), high.len());
    }
}
