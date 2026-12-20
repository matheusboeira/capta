use std::{
    ffi::c_void,
    path::{Path, PathBuf},
    ptr,
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError},
    thread::{self, JoinHandle},
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        Media::MediaFoundation::{
            IMFAttributes, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSinkWriter, MF_MT_AVG_BITRATE,
            MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE,
            MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
            MF_TRANSCODE_CONTAINERTYPE, MF_VERSION, MFMediaType_Video, MFSTARTUP_LITE, MFTranscodeContainerType_MPEG4,
            MFVideoFormat_H264, MFVideoFormat_HEVC, MFVideoFormat_RGB32, MFVideoInterlace_Progressive,
        },
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
            LibraryLoader::{GetProcAddress, LoadLibraryW},
        },
        UI::Shell::FOLDERID_Videos,
    },
    core::{Error, GUID, HRESULT, HSTRING, Interface, PCSTR, PCWSTR, Result, s, w},
};

use super::screenshots;
use crate::{
    application::ports::{Readiness, SettingsStore, VideoRecorder, VideoTake},
    domain::{
        geometry::Size,
        image::Image,
        settings::{VideoFormat, VideoPlan, file_name},
    },
};

const RECORDINGS_FOLDER: &str = "Screen Recordings";
const EXTENSION: &str = "mp4";
const QUEUED_FRAMES: usize = 8;
const BYTES_PER_PIXEL: usize = 4;
const HUNDRED_NANOSECONDS_PER_SECOND: i64 = 10_000_000;
const NANOSECONDS_PER_UNIT: u128 = 100;
const SQUARE_PIXELS: u64 = 1 << 32 | 1;
const SUBTYPES: [GUID; 2] = [MFVideoFormat_H264, MFVideoFormat_HEVC];
const ENCODERS_TO_TRY: [&[bool]; 2] = [&[true, false], &[false]];
const FORMATS_TO_TRY: [&[VideoFormat]; 2] = [&[VideoFormat::H264], &[VideoFormat::H265, VideoFormat::H264]];
const ATTRIBUTES: u32 = 2;

type Exported = unsafe extern "system" fn() -> isize;
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type CreateAttributes = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
type CreateObject = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateMemoryBuffer = unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT;
type CreateSinkWriter = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;

pub struct VideoFiles {
    settings: Rc<dyn SettingsStore>,
}

impl VideoFiles {
    pub fn new(settings: Rc<dyn SettingsStore>) -> VideoFiles {
        VideoFiles { settings }
    }
}

impl VideoRecorder for VideoFiles {
    fn start(&self, size: Size) -> Option<Box<dyn VideoTake>> {
        let settings = self.settings.load();
        let folder = recordings_folder(settings.video_folder.clone()).ok()?;
        let stem = file_name(&settings.file_name, screenshots::now());
        let path = screenshots::free_path_ending_in(&folder, &stem, EXTENSION, |_| false);

        Some(Box::new(Mp4Take::start(settings.video_plan(size), path)))
    }
}

fn recordings_folder(chosen: Option<PathBuf>) -> Result<PathBuf> {
    let folder = match chosen {
        Some(folder) => folder,
        None => default_recordings_folder()?,
    };

    std::fs::create_dir_all(&folder).map_err(|_| Error::empty())?;

    Ok(folder)
}

struct Shot {
    pixels: Vec<u32>,
    at: Duration,
}

pub fn default_recordings_folder() -> Result<PathBuf> {
    Ok(screenshots::known_folder(&FOLDERID_Videos)?.join(RECORDINGS_FOLDER))
}

struct Mp4Take {
    frames_per_second: u64,
    opened: Receiver<bool>,
    is_open: bool,
    frames: Option<SyncSender<Shot>>,
    writer: Option<JoinHandle<bool>>,
    unfinished: PathBuf,
    path: PathBuf,
}

impl Mp4Take {
    fn start(plan: VideoPlan, path: PathBuf) -> Mp4Take {
        let unfinished = screenshots::unfinished_copy_of(&path);
        let (frames, arriving) = mpsc::sync_channel(QUEUED_FRAMES);
        let (is_ready, opened) = mpsc::channel();
        let target = unfinished.clone();
        let writer = thread::spawn(move || write_video(plan, &target, &arriving, &is_ready));

        Mp4Take {
            frames_per_second: u64::from(plan.frames_per_second),
            opened,
            is_open: false,
            frames: Some(frames),
            writer: Some(writer),
            unfinished,
            path,
        }
    }

    fn end(&mut self) -> bool {
        self.frames.take();

        self.writer.take().is_some_and(|writer| writer.join().unwrap_or(false))
    }
}

impl VideoTake for Mp4Take {
    fn readiness(&mut self) -> Readiness {
        if self.is_open {
            return Readiness::Ready;
        }

        match self.opened.try_recv() {
            Ok(true) => {
                self.is_open = true;
                Readiness::Ready
            }
            Err(TryRecvError::Empty) => Readiness::Opening,
            Ok(false) | Err(TryRecvError::Disconnected) => Readiness::Failed,
        }
    }

    fn frames_per_second(&self) -> u64 {
        self.frames_per_second
    }

    fn add(&mut self, frame: Image, at: Duration) -> bool {
        let Some(frames) = &self.frames else {
            return false;
        };

        match frames.try_send(Shot { pixels: frame.bgra_pixels, at }) {
            Ok(()) | Err(TrySendError::Full(_)) => true,
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    fn finish(mut self: Box<Self>) -> Option<PathBuf> {
        let written = self.end();
        let moved = written && std::fs::rename(&self.unfinished, &self.path).is_ok();

        moved.then(|| self.path.clone())
    }

    fn discard(self: Box<Self>) {}
}

impl Drop for Mp4Take {
    fn drop(&mut self) {
        self.end();
        let _ = std::fs::remove_file(&self.unfinished);
    }
}

fn write_video(plan: VideoPlan, path: &Path, arriving: &Receiver<Shot>, is_ready: &Sender<bool>) -> bool {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let foundation = MediaFoundation::load();
    let written = foundation.as_ref().is_some_and(|foundation| foundation.write(plan, path, arriving, is_ready));
    let _ = is_ready.send(false);
    drop(foundation);
    unsafe { CoUninitialize() };

    written
}

struct Library(HMODULE);

impl Library {
    fn load(name: PCWSTR) -> Option<Library> {
        unsafe { LoadLibraryW(name) }.ok().map(Library)
    }

    fn export<T: Copy>(&self, name: PCSTR) -> Option<T> {
        let found: Exported = unsafe { GetProcAddress(self.0, name) }?;

        Some(unsafe { std::mem::transmute_copy::<Exported, T>(&found) })
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        let _ = unsafe { FreeLibrary(self.0) };
    }
}

struct MediaFoundation {
    shutdown: Shutdown,
    create_attributes: CreateAttributes,
    create_media_type: CreateObject,
    create_sample: CreateObject,
    create_memory_buffer: CreateMemoryBuffer,
    create_sink_writer: CreateSinkWriter,
    _read_write: Library,
    _platform: Library,
}

impl MediaFoundation {
    fn load() -> Option<MediaFoundation> {
        let platform = Library::load(w!("mfplat.dll"))?;
        let read_write = Library::load(w!("mfreadwrite.dll"))?;
        let startup: Startup = platform.export(s!("MFStartup"))?;

        let foundation = MediaFoundation {
            shutdown: platform.export(s!("MFShutdown"))?,
            create_attributes: platform.export(s!("MFCreateAttributes"))?,
            create_media_type: platform.export(s!("MFCreateMediaType"))?,
            create_sample: platform.export(s!("MFCreateSample"))?,
            create_memory_buffer: platform.export(s!("MFCreateMemoryBuffer"))?,
            create_sink_writer: read_write.export(s!("MFCreateSinkWriterFromURL"))?,
            _read_write: read_write,
            _platform: platform,
        };

        unsafe { startup(MF_VERSION, MFSTARTUP_LITE) }.is_ok().then_some(foundation)
    }

    fn write(&self, plan: VideoPlan, path: &Path, arriving: &Receiver<Shot>, is_ready: &Sender<bool>) -> bool {
        let opened = attempts(plan).find_map(|attempt| self.open(attempt, path).ok());

        let Some((writer, stream)) = opened else {
            return false;
        };

        let _ = is_ready.send(true);
        let duration = frame_duration(plan.frames_per_second);
        let written = arriving.iter().all(|shot| self.write_frame(&writer, stream, shot, duration).is_ok());

        written && unsafe { writer.Finalize() }.is_ok()
    }

    fn open(&self, attempt: Attempt, path: &Path) -> Result<(IMFSinkWriter, u32)> {
        let Attempt { plan, format, uses_hardware } = attempt;
        let size = plan.size;
        let attributes: IMFAttributes = made(|raw| unsafe { (self.create_attributes)(raw, ATTRIBUTES) })?;

        unsafe {
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, u32::from(uses_hardware))?;
            attributes.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        }

        let name = HSTRING::from(path);
        let writer: IMFSinkWriter = made(|raw| unsafe {
            (self.create_sink_writer)(PCWSTR(name.as_ptr()), ptr::null_mut(), attributes.as_raw(), raw)
        })?;

        let output = self.media_type(plan, &SUBTYPES[format as usize])?;
        let input = self.media_type(plan, &MFVideoFormat_RGB32)?;

        unsafe {
            output.SetUINT32(&MF_MT_AVG_BITRATE, plan.bitrate)?;
            input.SetUINT32(&MF_MT_DEFAULT_STRIDE, (size.width as usize * BYTES_PER_PIXEL) as u32)?;
            let stream = writer.AddStream(&output)?;
            writer.SetInputMediaType(stream, &input, None)?;
            writer.BeginWriting()?;

            Ok((writer, stream))
        }
    }

    fn media_type(&self, plan: VideoPlan, subtype: &GUID) -> Result<IMFMediaType> {
        let size = plan.size;
        let kind: IMFMediaType = made(|raw| unsafe { (self.create_media_type)(raw) })?;

        unsafe {
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            kind.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            kind.SetUINT64(&MF_MT_FRAME_SIZE, pair(size.width as u64, size.height as u64))?;
            kind.SetUINT64(&MF_MT_FRAME_RATE, pair(u64::from(plan.frames_per_second), 1))?;
            kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, SQUARE_PIXELS)?;
        }

        Ok(kind)
    }

    fn write_frame(&self, writer: &IMFSinkWriter, stream: u32, shot: Shot, duration: i64) -> Result<()> {
        let length = shot.pixels.len() * BYTES_PER_PIXEL;
        let buffer: IMFMediaBuffer = made(|raw| unsafe { (self.create_memory_buffer)(length as u32, raw) })?;
        let sample: IMFSample = made(|raw| unsafe { (self.create_sample)(raw) })?;
        let mut target = ptr::null_mut();

        unsafe {
            buffer.Lock(&mut target, None, None)?;
            ptr::copy_nonoverlapping(shot.pixels.as_ptr().cast::<u8>(), target, length);
            buffer.Unlock()?;
            buffer.SetCurrentLength(length as u32)?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(in_hundred_nanoseconds(shot.at))?;
            sample.SetSampleDuration(duration)?;
            writer.WriteSample(stream, &sample)
        }
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        let _ = unsafe { (self.shutdown)() };
    }
}

fn made<T: Interface>(make: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<T> {
    let mut raw = ptr::null_mut();
    make(&mut raw).ok()?;

    match raw.is_null() {
        true => Err(Error::empty()),
        false => Ok(unsafe { T::from_raw(raw) }),
    }
}

fn pair(high: u64, low: u64) -> u64 {
    high << 32 | low
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Attempt {
    plan: VideoPlan,
    format: VideoFormat,
    uses_hardware: bool,
}

fn attempts(plan: VideoPlan) -> impl Iterator<Item = Attempt> {
    let formats = FORMATS_TO_TRY[plan.format as usize];
    let encoders = ENCODERS_TO_TRY[plan.encoder as usize];

    formats
        .iter()
        .flat_map(move |&format| encoders.iter().map(move |&uses_hardware| Attempt { plan, format, uses_hardware }))
}

fn frame_duration(frames_per_second: u32) -> i64 {
    HUNDRED_NANOSECONDS_PER_SECOND / i64::from(frames_per_second.max(1))
}

fn in_hundred_nanoseconds(at: Duration) -> i64 {
    (at.as_nanos() / NANOSECONDS_PER_UNIT) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::domain::settings::{Settings, VideoEncoder};

    fn tried(settings: Settings) -> Vec<(VideoFormat, bool)> {
        let plan = settings.video_plan(Size { width: 1920, height: 1080 });

        attempts(plan).map(|attempt| (attempt.format, attempt.uses_hardware)).collect()
    }

    #[test]
    fn the_graphics_card_is_tried_first_unless_only_the_processor_is_wanted() {
        let processor = Settings {
            video_encoder: VideoEncoder::Processor,
            ..Settings::default()
        };

        assert_eq!(tried(Settings::default()), [(VideoFormat::H264, true), (VideoFormat::H264, false)]);
        assert_eq!(tried(processor), [(VideoFormat::H264, false)]);
    }

    #[test]
    fn h265_falls_back_to_h264_when_this_computer_cannot_write_it() {
        let h265 = Settings { video_format: VideoFormat::H265, ..Settings::default() };
        let formats: Vec<VideoFormat> = tried(h265).into_iter().map(|(format, _)| format).collect();

        assert_eq!(formats, [VideoFormat::H265, VideoFormat::H265, VideoFormat::H264, VideoFormat::H264]);
    }

    #[test]
    fn frames_last_as_long_as_their_rate_says() {
        assert_eq!([frame_duration(30), frame_duration(15), frame_duration(0)], [333_333, 666_666, 10_000_000]);
        assert_eq!(pair(1920, 1080), 1920 << 32 | 1080);
        assert_eq!(in_hundred_nanoseconds(Duration::from_millis(1_500)), 15_000_000);
    }
}
