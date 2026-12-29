use std::{
    ffi::c_void,
    fs::{DirEntry, File},
    mem,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr,
    rc::Rc,
    slice,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime},
};

use windows::{
    Win32::{
        Graphics::Dxgi::IDXGIAdapter1,
        Media::MediaFoundation::{
            CODECAPI_AVEncCommonQuality, CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVGOPSize, IMFAttributes,
            IMFDXGIDeviceManager, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSinkWriter, IMFSourceReader,
            MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT,
            MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE,
            MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO,
            MF_MT_SUBTYPE, MF_PD_DURATION, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SINK_WRITER_D3D_MANAGER,
            MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
            MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE,
            MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_TRANSCODE_CONTAINERTYPE, MF_VERSION,
            MFAudioFormat_AAC, MFAudioFormat_PCM, MFMediaType_Audio, MFMediaType_Video, MFSTARTUP_LITE,
            MFTranscodeContainerType_FMPEG4, MFTranscodeContainerType_MPEG4, MFVideoFormat_AV1, MFVideoFormat_H264,
            MFVideoFormat_HEVC, MFVideoFormat_NV12, MFVideoFormat_RGB32, MFVideoInterlace_Progressive,
            eAVEncCommonRateControlMode_Quality,
        },
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, StructuredStorage::PROPVARIANT},
        UI::Shell::FOLDERID_Videos,
    },
    core::{Error, GUID, HRESULT, HSTRING, Interface, PCWSTR, Result, s, w},
};

use super::{
    direct3d::Direct3D,
    film::{self, Mp4Film},
    fragments,
    graphics_cards::{GraphicsCards, records_av1},
    library::{Library, made},
    nv12, screenshots,
    sound_capture::SoundCapture,
    video_export::{export, export_smaller},
    video_gif::export_gif,
};
use crate::{
    application::ports::{
        EditOrder, Film, FilmFacts, Readiness, SettingsStore, ShrinkJob, Shrinking, VideoRecorder, VideoStudio,
        VideoTake, Wake,
    },
    domain::{
        geometry::Size,
        image::Image,
        settings::{FrameRate, Original, Settings, VideoEncoder, VideoFormat, VideoPlan, file_name, smaller_bytes},
        smaller_copy::{SmallerCopy, TRIES},
        sound::{Heard, Mixer, SMALLER_SOUND_BITRATE, SOUND_BITRATE, SOUND_CHANNELS, SOUND_RATE, frames_in, units_in},
        texts::texts,
    },
};

const RECORDINGS_FOLDER: &str = "Screen Recordings";
const EXTENSION: &str = "mp4";
const GIF_EXTENSION: &str = "gif";
const QUEUED_FRAMES: usize = 8;
const SPARE_FRAMES: usize = 1;
const INTERRUPTED_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
const WAITS_FOR_THE_FILE_MS: [u64; 5] = [0, 100, 200, 300, 400];
const SHARES_NOTHING: u32 = 0;
const BYTES_PER_PIXEL: usize = 4;
const HUNDRED_NANOSECONDS_PER_SECOND: i64 = 10_000_000;
const NANOSECONDS_PER_UNIT: u128 = 100;
const SQUARE_PIXELS: u64 = 1 << 32 | 1;
const FORMAT_LOST_IN_A_CRASH: VideoFormat = VideoFormat::H265;
const SUBTYPES: [GUID; 3] = [MFVideoFormat_H264, MFVideoFormat_HEVC, MFVideoFormat_AV1];
const ENCODERS_TO_TRY: [&[bool]; 2] = [&[true, false], &[false]];
const FORMATS_TO_TRY: [&[VideoFormat]; 3] =
    [&[VideoFormat::H264], &[VideoFormat::H265, VideoFormat::H264], &[VideoFormat::Av1, VideoFormat::H264]];
const ATTRIBUTES: u32 = 2;
const READER_ATTRIBUTES: u32 = 1;
const ENCODER_PARAMETERS: u32 = 3;
pub const FIRST_VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
pub const FIRST_SOUND_STREAM: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const ALL_STREAMS: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
const END_OF_STREAM: u32 = MF_SOURCE_READERF_ENDOFSTREAM.0 as u32;
const WHOLE_FILE: u32 = MF_SOURCE_READER_MEDIASOURCE.0 as u32;
const READ_ERROR: u32 = MF_SOURCE_READERF_ERROR.0 as u32;
const PROGRESS_STEPS: u32 = 1_000;
const LEFT_BY_EACH_TRY: u32 = 5;
const SOUND_LAG: i64 = HUNDRED_NANOSECONDS_PER_SECOND / 5;
const LAST_SOUND_WAIT: Duration = Duration::from_millis(500);
const BITS_PER_BYTE: u32 = 8;
const BITS_PER_SOUND_SAMPLE: u32 = 16;
const BYTES_PER_SOUND_FRAME: u32 = SOUND_CHANNELS as u32 * BITS_PER_SOUND_SAMPLE / BITS_PER_BYTE;
const USUAL_FRAMES_PER_SECOND: u32 = 30;
const LOW_HALF: u64 = u32::MAX as u64;
const HIGH_HALF: u32 = 32;

type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type CreateAttributes = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
type CreateObject = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateManager = unsafe extern "system" fn(*mut u32, *mut *mut c_void) -> HRESULT;
type CreateMemoryBuffer = unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT;
type CreateSinkWriter = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
type CreateSourceReader = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut *mut c_void) -> HRESULT;

pub struct VideoFiles {
    settings: Rc<dyn SettingsStore>,
}

impl VideoFiles {
    pub fn new(settings: Rc<dyn SettingsStore>) -> VideoFiles {
        VideoFiles { settings }
    }
}

impl VideoRecorder for VideoFiles {
    fn start(&self, size: Size, sounds: [bool; 2], fastest: FrameRate) -> Option<Box<dyn VideoTake>> {
        let chosen = self.settings.load();
        let settings = Settings { video_rate: chosen.video_rate.min(fastest), ..chosen };
        let folder = recordings_folder(settings.video_folder.clone()).ok()?;
        forget_interrupted_recordings(&folder);
        let stem = file_name(&settings.file_name, screenshots::now());
        let path = screenshots::free_path_ending_in(&folder, &stem, EXTENSION, |_| false);

        Some(Box::new(Mp4Take::start(settings.recording_plan(size), path, sounds)))
    }

    fn shrink(&self, video: &Path, size: Size, length: Duration) -> Box<dyn ShrinkJob> {
        let settings = self.settings.load();
        let path = path_beside(video, texts(settings.language).smaller_suffix, EXTENSION);
        let bytes = std::fs::metadata(video).map_or(0, |file| file.len());
        let order = ShrinkOrder { source: video.to_path_buf(), size, length, bytes, settings };

        Box::new(RenderJob::start(
            path,
            Box::new(move |foundation, target, progress| foundation.shrink(&order, target, progress)),
        ))
    }
}

impl VideoStudio for VideoFiles {
    fn facts_of(&self, video: &Path) -> Option<FilmFacts> {
        film::facts_of(video)
    }

    fn cover_of(&self, video: &Path) -> Option<(FilmFacts, Image)> {
        film::cover_of(video)
    }

    fn open(&self, video: &Path, wake: Wake) -> Box<dyn Film> {
        Box::new(Mp4Film::open(video, wake))
    }

    fn smaller_bytes(&self, video: &Path) -> u64 {
        let bytes = std::fs::metadata(video).map_or(0, |file| file.len());

        smaller_bytes(bytes, self.settings.load().smaller_share)
    }

    fn render(&self, order: EditOrder) -> Box<dyn ShrinkJob> {
        let settings = self.settings.load();
        let path = path_beside(&order.video, texts(settings.language).video_editor.suffix, EXTENSION);

        Box::new(RenderJob::start(
            path,
            Box::new(move |foundation, target, progress| export(foundation, (&order, &settings), target, progress)),
        ))
    }

    fn render_smaller(&self, order: EditOrder) -> Box<dyn ShrinkJob> {
        let settings = self.settings.load();
        let path = path_beside(&order.video, texts(settings.language).smaller_suffix, EXTENSION);

        Box::new(RenderJob::start(
            path,
            Box::new(move |foundation, target, progress| {
                export_smaller(foundation, (&order, &settings), target, progress)
            }),
        ))
    }

    fn render_gif(&self, order: EditOrder) -> Box<dyn ShrinkJob> {
        let path = path_beside(&order.video, "", GIF_EXTENSION);

        Box::new(RenderJob::start(
            path,
            Box::new(move |foundation, target, progress| export_gif(foundation, &order, target, progress)),
        ))
    }
}

fn path_beside(video: &Path, suffix: &str, extension: &str) -> PathBuf {
    let folder = video.parent().unwrap_or(Path::new(""));
    let stem = video.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();

    screenshots::free_path_ending_in(folder, &format!("{stem}{suffix}"), extension, |_| false)
}

fn patiently<T>(mut attempt: impl FnMut() -> Option<T>) -> Option<T> {
    WAITS_FOR_THE_FILE_MS.into_iter().find_map(|wait| {
        thread::sleep(Duration::from_millis(wait));

        attempt()
    })
}

fn is_made_ordinary(video: &Path) -> bool {
    let opened = patiently(|| File::options().read(true).write(true).open(video).ok());

    opened.is_some_and(|mut video| fragments::make_ordinary(&mut video).is_ok())
}

fn put_in_place(unfinished: &Path, path: &Path) -> Option<PathBuf> {
    match patiently(|| std::fs::rename(unfinished, path).ok()) {
        Some(()) => Some(path.to_path_buf()),
        None => copied_beside(unfinished, path),
    }
}

fn copied_beside(unfinished: &Path, path: &Path) -> Option<PathBuf> {
    let copy = path_beside(path, "", &path.extension()?.to_string_lossy());
    let copied = std::fs::copy(unfinished, &copy);

    if copied.is_err() {
        let _ = std::fs::remove_file(&copy);
    }

    copied.is_ok().then_some(copy)
}

fn recordings_folder(chosen: Option<PathBuf>) -> Result<PathBuf> {
    let folder = match chosen {
        Some(folder) => folder,
        None => default_recordings_folder()?,
    };

    std::fs::create_dir_all(&folder).map_err(|_| Error::empty())?;

    Ok(folder)
}

fn interrupted_recordings(folder: &Path) -> Vec<Interrupted> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();

    let mut interrupted: Vec<Interrupted> = files.filter_map(|file| Interrupted::of(&file)).collect();
    interrupted.sort_by_key(|recording| recording.stopped_at);

    interrupted
}

struct Interrupted {
    unfinished: PathBuf,
    video: PathBuf,
    stopped_at: SystemTime,
}

impl Interrupted {
    fn of(file: &DirEntry) -> Option<Interrupted> {
        let unfinished = file.path();
        let video = unfinished.with_extension("");
        let is_ours = screenshots::unfinished_copy_of(&video) == unfinished;
        video.extension().filter(|extension| is_ours && *extension == EXTENSION)?;

        Some(Interrupted {
            unfinished,
            video,
            stopped_at: file.metadata().and_then(|facts| facts.modified()).ok()?,
        })
    }

    fn is_old(&self) -> bool {
        self.stopped_at.elapsed().is_ok_and(|age| age > INTERRUPTED_AFTER)
    }

    fn recover(self) -> Option<PathBuf> {
        let mut alone = File::options();
        alone.read(true).write(true).share_mode(SHARES_NOTHING);
        let mut held = patiently(|| alone.open(&self.unfinished).ok())?;
        fragments::make_ordinary(&mut held).ok()?;
        drop(held);

        put_in_place(&self.unfinished, &path_beside(&self.video, "", EXTENSION))
    }
}

pub fn has_interrupted_recordings(folder: &Path) -> bool {
    !interrupted_recordings(folder).is_empty()
}

pub fn recover_recordings(folder: &Path) -> Vec<PathBuf> {
    interrupted_recordings(folder).into_iter().filter_map(Interrupted::recover).collect()
}

fn forget_interrupted_recordings(folder: &Path) {
    for recording in interrupted_recordings(folder).iter().filter(|recording| recording.is_old()) {
        let _ = std::fs::remove_file(&recording.unfinished);
    }
}

pub struct Shot<T = u32> {
    pub pixels: Vec<T>,
    pub at: Duration,
}

pub fn folder_of_recordings(settings: &Settings) -> Option<PathBuf> {
    settings.video_folder.clone().or_else(|| default_recordings_folder().ok())
}

pub fn default_recordings_folder() -> Result<PathBuf> {
    Ok(screenshots::known_folder(&FOLDERID_Videos)?.join(RECORDINGS_FOLDER))
}

struct Mp4Take {
    sound: Option<SoundCapture>,
    size: Size,
    frames_per_second: u64,
    opened: Receiver<bool>,
    is_open: bool,
    frames: Option<SyncSender<Shot>>,
    spare: Receiver<Vec<u32>>,
    writer: Option<JoinHandle<bool>>,
    unfinished: PathBuf,
    path: PathBuf,
}

impl Mp4Take {
    fn start(plan: VideoPlan, path: PathBuf, sounds: [bool; 2]) -> Mp4Take {
        let unfinished = screenshots::unfinished_copy_of(&path);
        let (frames, arriving) = mpsc::sync_channel(QUEUED_FRAMES);
        let (encoded, spare) = mpsc::sync_channel(SPARE_FRAMES);
        let (is_ready, opened) = mpsc::channel();
        let target = unfinished.clone();
        let (sound, heard) = sounds.contains(&true).then(|| SoundCapture::start(sounds)).unzip();
        let reel = Reel {
            arriving,
            encoded,
            is_ready,
            soundtrack: heard.map(Soundtrack::new),
        };
        let writer = thread::spawn(move || write_video(plan, &target, reel));

        Mp4Take {
            sound,
            size: plan.size,
            frames_per_second: u64::from(plan.frames_per_second),
            opened,
            is_open: false,
            frames: Some(frames),
            spare,
            writer: Some(writer),
            unfinished,
            path,
        }
    }

    fn end(&mut self) -> bool {
        self.sound.take();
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

    fn size(&self) -> Size {
        self.size
    }

    fn frames_per_second(&self) -> u64 {
        self.frames_per_second
    }

    fn film(&mut self) -> Vec<u32> {
        self.spare.try_recv().unwrap_or_default()
    }

    fn add(&mut self, frame: Image, at: Duration) -> bool {
        self.sound.iter().for_each(SoundCapture::begin);

        let Some(frames) = &self.frames else {
            return false;
        };

        match frames.try_send(Shot { pixels: frame.bgra_pixels, at }) {
            Ok(()) | Err(TrySendError::Full(_)) => true,
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    fn pause(&mut self) {
        self.sound.iter().for_each(SoundCapture::pause);
    }

    fn resume(&mut self) {
        self.sound.iter().for_each(SoundCapture::resume);
    }

    fn misses_microphone(&self) -> bool {
        self.sound.as_ref().is_some_and(SoundCapture::misses_microphone)
    }

    fn take_the_loudest_voice(&self) -> u16 {
        self.sound.as_ref().map_or(0, SoundCapture::take_the_loudest_voice)
    }

    fn finish(mut self: Box<Self>) -> Option<PathBuf> {
        if !self.end() {
            return None;
        }

        put_in_place(&self.unfinished, &self.path).or_else(|| Some(mem::take(&mut self.unfinished)))
    }

    fn discard(self: Box<Self>) {}
}

impl Drop for Mp4Take {
    fn drop(&mut self) {
        self.end();
        let _ = std::fs::remove_file(&self.unfinished);
    }
}

struct ShrinkOrder {
    source: PathBuf,
    size: Size,
    length: Duration,
    bytes: u64,
    settings: Settings,
}

pub struct RenderJob {
    done: Arc<AtomicU32>,
    stops: Arc<AtomicBool>,
    worker: Option<JoinHandle<bool>>,
    unfinished: PathBuf,
    path: PathBuf,
    outcome: Option<Shrinking>,
}

pub type Work = Box<dyn FnOnce(&MediaFoundation, &Path, &Progress) -> bool + Send>;

pub struct Progress {
    done: Arc<AtomicU32>,
    stops: Arc<AtomicBool>,
    from: u32,
    until: u32,
}

impl Default for Progress {
    fn default() -> Progress {
        Progress {
            done: Arc::default(),
            stops: Arc::default(),
            from: 0,
            until: PROGRESS_STEPS,
        }
    }
}

impl Progress {
    pub fn is_stopped(&self) -> bool {
        self.stops.load(Ordering::Relaxed)
    }

    pub fn reach(&self, at: i64, length: i64) {
        let done = (self.until - self.from) * share_done(at, length) / PROGRESS_STEPS;
        self.done.store(self.from + done, Ordering::Relaxed);
    }

    fn of_a_try(&self, index: usize) -> Progress {
        let left_after = |tries: usize| PROGRESS_STEPS / LEFT_BY_EACH_TRY.pow(tries as u32);

        Progress {
            done: Arc::clone(&self.done),
            stops: Arc::clone(&self.stops),
            from: PROGRESS_STEPS - left_after(index),
            until: PROGRESS_STEPS - left_after(index + 1),
        }
    }
}

impl RenderJob {
    pub fn start(path: PathBuf, work: Work) -> RenderJob {
        let unfinished = screenshots::unfinished_copy_of(&path);
        let progress = Progress::default();
        let (done, stops) = (Arc::clone(&progress.done), Arc::clone(&progress.stops));
        let target = unfinished.clone();
        let worker = thread::spawn(move || in_media_foundation(|foundation| work(foundation, &target, &progress)));

        RenderJob {
            done,
            stops,
            worker: Some(worker),
            unfinished,
            path,
            outcome: None,
        }
    }

    fn end(&mut self) -> bool {
        self.worker.take().is_some_and(|worker| worker.join().unwrap_or(false))
    }
}

impl ShrinkJob for RenderJob {
    fn state(&mut self) -> Shrinking {
        if let Some(outcome) = &self.outcome {
            return outcome.clone();
        }

        if self.worker.as_ref().is_some_and(|worker| !worker.is_finished()) {
            return Shrinking::Working(self.done.load(Ordering::Relaxed) as f32 / PROGRESS_STEPS as f32);
        }

        let file = self.end().then(|| put_in_place(&self.unfinished, &self.path)).flatten();
        let outcome = file.map_or(Shrinking::Failed, Shrinking::Done);

        self.outcome = Some(outcome.clone());

        outcome
    }
}

impl Drop for RenderJob {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
        self.end();
        let _ = std::fs::remove_file(&self.unfinished);
    }
}

pub fn write_within(
    copy: SmallerCopy,
    target: &Path,
    progress: &Progress,
    write: impl Fn(u32, &Progress) -> bool,
) -> bool {
    let mut copy = copy;

    for index in 0..TRIES {
        if !write(copy.quality, &progress.of_a_try(index)) {
            return false;
        }

        let written = std::fs::metadata(target).map_or(0, |file| file.len());

        let Some(smaller) = copy.smaller_than(written) else {
            return true;
        };

        copy = smaller;
    }

    true
}

pub fn in_media_foundation(work: impl FnOnce(&MediaFoundation) -> bool) -> bool {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let foundation = MediaFoundation::load();
    let is_done = foundation.as_ref().is_some_and(work);
    drop(foundation);
    unsafe { CoUninitialize() };

    is_done
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub size: Size,
    pub frames_per_second: u32,
}

struct Decoded {
    pixels: Vec<u32>,
    at: i64,
    duration: i64,
}

struct Reel {
    arriving: Receiver<Shot>,
    encoded: SyncSender<Vec<u32>>,
    is_ready: Sender<bool>,
    soundtrack: Option<Soundtrack>,
}

struct Soundtrack {
    heard: Receiver<Heard>,
    mixer: Mixer,
}

impl Soundtrack {
    fn new(heard: Receiver<Heard>) -> Soundtrack {
        Soundtrack { heard, mixer: Mixer::default() }
    }

    fn follow(&mut self, video: i64) -> SoundPiece {
        while let Ok(heard) = self.heard.try_recv() {
            self.mixer.add(&heard);
        }

        self.piece_until(video - SOUND_LAG)
    }

    fn end(&mut self, video: i64) -> SoundPiece {
        while let Ok(heard) = self.heard.recv_timeout(LAST_SOUND_WAIT) {
            self.mixer.add(&heard);
        }

        self.piece_until(video)
    }

    fn piece_until(&mut self, end: i64) -> SoundPiece {
        let start = self.mixer.taken();
        let samples = self.mixer.take_until(frames_in(end.max(0) as u64));

        SoundPiece {
            at: units_in(start) as i64,
            duration: (units_in(self.mixer.taken()) - units_in(start)) as i64,
            samples,
        }
    }
}

pub struct SoundPiece {
    pub samples: Vec<i16>,
    pub at: i64,
    pub duration: i64,
}

pub struct Tape {
    writer: IMFSinkWriter,
    video: u32,
    sound: Option<u32>,
    _card: Option<Card>,
}

struct Card {
    manager: IMFDXGIDeviceManager,
    _direct3d: Direct3D,
}

#[derive(Clone, Copy)]
struct TapeOrder<'a> {
    plan: VideoPlan,
    path: &'a Path,
    sound: Option<&'a SoundTypes>,
    input: &'a IMFMediaType,
}

fn write_video(plan: VideoPlan, path: &Path, reel: Reel) -> bool {
    let is_ready = reel.is_ready.clone();
    let written = in_media_foundation(|foundation| foundation.write(plan, path, reel));
    let _ = is_ready.send(false);

    written
}

pub struct MediaFoundation {
    shutdown: Shutdown,
    create_attributes: CreateAttributes,
    create_media_type: CreateObject,
    create_sample: CreateObject,
    create_memory_buffer: CreateMemoryBuffer,
    create_manager: CreateManager,
    create_sink_writer: CreateSinkWriter,
    create_source_reader: CreateSourceReader,
    _read_write: Library,
    _platform: Library,
}

impl MediaFoundation {
    pub fn load() -> Option<MediaFoundation> {
        let platform = Library::load(w!("mfplat.dll"))?;
        let read_write = Library::load(w!("mfreadwrite.dll"))?;
        let startup: Startup = platform.export(s!("MFStartup"))?;

        let foundation = MediaFoundation {
            shutdown: platform.export(s!("MFShutdown"))?,
            create_attributes: platform.export(s!("MFCreateAttributes"))?,
            create_media_type: platform.export(s!("MFCreateMediaType"))?,
            create_sample: platform.export(s!("MFCreateSample"))?,
            create_memory_buffer: platform.export(s!("MFCreateMemoryBuffer"))?,
            create_manager: platform.export(s!("MFCreateDXGIDeviceManager"))?,
            create_sink_writer: read_write.export(s!("MFCreateSinkWriterFromURL"))?,
            create_source_reader: read_write.export(s!("MFCreateSourceReaderFromURL"))?,
            _read_write: read_write,
            _platform: platform,
        };

        unsafe { startup(MF_VERSION, MFSTARTUP_LITE) }.is_ok().then_some(foundation)
    }

    fn write(&self, plan: VideoPlan, path: &Path, mut reel: Reel) -> bool {
        let Ok(sound) = reel.soundtrack.as_ref().map(|_| self.sound_types(SOUND_BITRATE)).transpose() else {
            return false;
        };

        let Some(tape) = self.start_recording_tape(plan, path, sound.as_ref()) else {
            return false;
        };

        let _ = reel.is_ready.send(true);
        let duration = frame_duration(plan.frames_per_second);
        let mut end = 0;

        for shot in reel.arriving.iter() {
            let at = in_hundred_nanoseconds(shot.at);
            let heard = reel.soundtrack.as_mut().map(|soundtrack| soundtrack.follow(at));
            end = at + duration;

            if self.write_shot(&tape, plan, &shot).and_then(|_| self.write_sound(&tape, heard)).is_err() {
                break;
            }

            let _ = reel.encoded.try_send(shot.pixels);
        }

        let rest = reel.soundtrack.as_mut().map(|soundtrack| soundtrack.end(end));

        let _ = self.write_sound(&tape, rest);
        let is_finished = self.finish(&tape);
        drop(tape);
        let is_ordinary = is_made_ordinary(path);

        is_finished || is_ordinary
    }

    fn shrink(&self, order: &ShrinkOrder, target: &Path, progress: &Progress) -> bool {
        let share = order.settings.smaller_share;
        let copy = SmallerCopy::within(smaller_bytes(order.bytes, share), share);

        write_within(copy, target, progress, |quality, progress| self.shrink_at(quality, order, target, progress))
    }

    fn shrink_at(&self, quality: u32, order: &ShrinkOrder, target: &Path, progress: &Progress) -> bool {
        let Ok((reader, picture)) = self.open_reader(&order.source) else {
            return false;
        };

        let sound = self.sound_of(&reader, SMALLER_SOUND_BITRATE).ok();

        let read = Size {
            width: picture.size.width.min(order.size.width),
            height: picture.size.height.min(order.size.height),
        };
        let original = Original {
            bytes: order.bytes,
            length: order.length,
            has_sound: sound.is_some(),
        };
        let plan = order.settings.smaller_video_plan(read, picture.frames_per_second, (original, quality));

        let Some(tape) = self.start_tape(plan, target, sound.as_ref()) else {
            return false;
        };

        let mut copied = 0;

        let (length, usual) = (in_hundred_nanoseconds(order.length).max(1), frame_duration(plan.frames_per_second));

        while !progress.is_stopped() {
            let decoded = match self.read_frame(&reader, read) {
                Ok(Some(decoded)) => decoded,
                Ok(None) => return self.finish_copy(&reader, &tape, copied),
                Err(_) => return false,
            };

            let shot = Shot {
                pixels: decoded.pixels,
                at: Duration::from_nanos(decoded.at.max(0) as u64 * NANOSECONDS_PER_UNIT as u64),
            };
            let duration = [decoded.duration, usual][usize::from(decoded.duration <= 0)];

            if self.write_frame(&tape, &shot, duration).is_err() {
                return false;
            }

            copied = match copy_sound(&reader, &tape, copied, decoded.at) {
                Ok(copied) => copied,
                Err(_) => return false,
            };

            progress.reach(decoded.at, length);
        }

        false
    }

    fn start_recording_tape(&self, plan: VideoPlan, path: &Path, sound: Option<&SoundTypes>) -> Option<Tape> {
        let plan = readable_here(plan);

        let (colors, bytes_per_pixel) = match plan.is_doubled {
            true => (&MFVideoFormat_NV12, 1),
            false => (&MFVideoFormat_RGB32, BYTES_PER_PIXEL),
        };

        let input = &self.fed_type(plan, colors, bytes_per_pixel).ok()?;
        let order = TapeOrder { plan, path, sound, input };

        self.tape_on_the_strongest_card(order).or_else(|| self.tape_for(order))
    }

    fn tape_on_the_strongest_card(&self, order: TapeOrder) -> Option<Tape> {
        if order.plan.encoder == VideoEncoder::Processor {
            return None;
        }

        GraphicsCards::strongest_first()?.adapters().find_map(|adapter| self.tape_on(adapter, order))
    }

    fn tape_on(&self, adapter: &IDXGIAdapter1, order: TapeOrder) -> Option<Tape> {
        let card = self.card_on(adapter)?;
        let on_the_card = attempts(order.plan).filter(|one| one.uses_hardware && one.format == order.plan.format);
        let on_the_card = on_the_card.map(|one| Attempt { card: Some(&card.manager), ..one });
        let tape = on_the_card.into_iter().find_map(|attempt| self.open(attempt, order).ok())?;

        Some(Tape { _card: Some(card), ..tape })
    }

    fn card_on(&self, adapter: &IDXGIAdapter1) -> Option<Card> {
        let direct3d = Direct3D::load()?;
        let device = direct3d.video_device_on(adapter).ok()?;
        let mut token = 0;
        let manager: IMFDXGIDeviceManager = made(|raw| unsafe { (self.create_manager)(&mut token, raw) }).ok()?;
        unsafe { manager.ResetDevice(&device, token) }.ok()?;

        Some(Card { manager, _direct3d: direct3d })
    }

    fn write_shot(&self, tape: &Tape, plan: VideoPlan, shot: &Shot) -> Result<()> {
        let duration = frame_duration(plan.frames_per_second);

        match plan.is_doubled {
            true => {
                let pixels = nv12::doubled(&shot.pixels, plan.size);
                self.write_frame(tape, &Shot { pixels, at: shot.at }, duration)
            }
            false => self.write_frame(tape, shot, duration),
        }
    }

    pub fn start_tape(&self, plan: VideoPlan, path: &Path, sound: Option<&SoundTypes>) -> Option<Tape> {
        let plan = readable_here(plan);
        let input = &self.fed_type(plan, &MFVideoFormat_RGB32, BYTES_PER_PIXEL).ok()?;

        self.tape_for(TapeOrder { plan, path, sound, input })
    }

    pub fn start_quick_tape(&self, plan: VideoPlan, path: &Path, sound: Option<&SoundTypes>) -> Option<Tape> {
        let plan = readable_here(plan);
        let input = &self.fed_type(plan, &MFVideoFormat_NV12, 1).ok()?;

        self.tape_for(TapeOrder { plan, path, sound, input })
    }

    fn tape_for(&self, order: TapeOrder) -> Option<Tape> {
        attempts(order.plan).find_map(|attempt| self.open(attempt, order).ok())
    }

    fn fed_type(&self, plan: VideoPlan, subtype: &GUID, bytes_per_pixel: usize) -> Result<IMFMediaType> {
        let input = self.media_type(plan, subtype)?;
        unsafe { input.SetUINT32(&MF_MT_DEFAULT_STRIDE, (plan.size.width as usize * bytes_per_pixel) as u32)? };

        Ok(input)
    }

    pub fn finish(&self, tape: &Tape) -> bool {
        unsafe { tape.writer.Finalize() }.is_ok()
    }

    fn finish_copy(&self, reader: &IMFSourceReader, tape: &Tape, copied: i64) -> bool {
        copy_sound(reader, tape, copied, i64::MAX).is_ok() && self.finish(tape)
    }

    pub fn open_reader(&self, source: &Path) -> Result<(IMFSourceReader, Picture)> {
        self.reader_in(source, &MFVideoFormat_RGB32)
    }

    pub fn open_quick_reader(&self, source: &Path) -> Result<(IMFSourceReader, Picture)> {
        self.reader_in(source, &MFVideoFormat_NV12)
    }

    fn reader_in(&self, source: &Path, colors: &GUID) -> Result<(IMFSourceReader, Picture)> {
        let attributes: IMFAttributes = made(|raw| unsafe { (self.create_attributes)(raw, READER_ATTRIBUTES) })?;
        unsafe { attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)? };

        let name = HSTRING::from(source);
        let reader: IMFSourceReader =
            made(|raw| unsafe { (self.create_source_reader)(PCWSTR(name.as_ptr()), attributes.as_raw(), raw) })?;
        let wanted: IMFMediaType = made(|raw| unsafe { (self.create_media_type)(raw) })?;

        unsafe {
            reader.SetStreamSelection(ALL_STREAMS, false)?;
            reader.SetStreamSelection(FIRST_VIDEO_STREAM, true)?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, colors)?;
            reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &wanted)?;

            let current = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM)?;
            let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let rate = current.GetUINT64(&MF_MT_FRAME_RATE).ok();

            let picture = Picture {
                size: Size {
                    width: (size >> HIGH_HALF) as i32,
                    height: (size & LOW_HALF) as i32,
                },
                frames_per_second: rate.map_or(USUAL_FRAMES_PER_SECOND, frames_per_second_of),
            };

            Ok((reader, picture))
        }
    }

    fn read_frame(&self, reader: &IMFSourceReader, read: Size) -> Result<Option<Decoded>> {
        let Some(TimedSample { sample, at, duration }) = next_sample(reader, FIRST_VIDEO_STREAM)? else {
            return Ok(None);
        };

        Ok(Some(Decoded { pixels: pixels_of(reader, &sample, read)?, at, duration }))
    }

    pub fn open_sound(&self, source: &Path, bitrate: u32) -> Result<(IMFSourceReader, SoundTypes)> {
        let (reader, _) = self.open_reader(source)?;
        let types = self.sound_of(&reader, bitrate)?;
        unsafe { reader.SetStreamSelection(FIRST_VIDEO_STREAM, false)? };

        Ok((reader, types))
    }

    fn open(&self, attempt: Attempt, TapeOrder { path, sound, input, .. }: TapeOrder) -> Result<Tape> {
        let Attempt { plan, format, uses_hardware, .. } = attempt;
        let attributes: IMFAttributes = made(|raw| unsafe { (self.create_attributes)(raw, ATTRIBUTES) })?;

        unsafe {
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, u32::from(uses_hardware))?;
            attributes.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &container_of(attempt))?;

            if let Some(card) = attempt.card {
                attributes.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, card)?;
            }
        }

        let name = HSTRING::from(path);
        let writer: IMFSinkWriter = made(|raw| unsafe {
            (self.create_sink_writer)(PCWSTR(name.as_ptr()), ptr::null_mut(), attributes.as_raw(), raw)
        })?;

        let output = self.media_type(plan, &SUBTYPES[format as usize])?;

        unsafe {
            output.SetUINT32(&MF_MT_AVG_BITRATE, plan.bitrate)?;
            let video = writer.AddStream(&output)?;
            writer.SetInputMediaType(video, input, self.encoder_parameters(attempt)?.as_ref())?;
            let sound = sound.map(|types| add_sound(&writer, types)).transpose()?;
            writer.BeginWriting()?;

            Ok(Tape { writer, video, sound, _card: None })
        }
    }

    fn encoder_parameters(&self, attempt: Attempt) -> Result<Option<IMFAttributes>> {
        let Attempt { plan, format, keeps_the_quality, .. } = attempt;

        if !keeps_the_quality {
            return Ok(None);
        }

        let parameters: IMFAttributes = made(|raw| unsafe { (self.create_attributes)(raw, ENCODER_PARAMETERS) })?;
        let constant_quality = eAVEncCommonRateControlMode_Quality.0 as u32;
        let pictures_between_whole_ones = plan.seconds_between_whole_pictures * plan.frames_per_second;

        unsafe {
            parameters.SetUINT32(&CODECAPI_AVEncCommonRateControlMode, constant_quality)?;
            parameters.SetUINT32(&CODECAPI_AVEncCommonQuality, plan.qualities[format as usize])?;
            parameters.SetUINT32(&CODECAPI_AVEncMPVGOPSize, pictures_between_whole_ones)?;
        }

        Ok(Some(parameters))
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

    fn sound_types(&self, bitrate: u32) -> Result<SoundTypes> {
        let written = self.sound_type(&MFAudioFormat_AAC, bitrate / BITS_PER_BYTE)?;
        let heard = self.sound_type(&MFAudioFormat_PCM, SOUND_RATE * BYTES_PER_SOUND_FRAME)?;
        unsafe { heard.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, BYTES_PER_SOUND_FRAME)? };

        Ok(SoundTypes { written, heard })
    }

    pub fn sound_of(&self, reader: &IMFSourceReader, bitrate: u32) -> Result<SoundTypes> {
        let types = self.sound_types(bitrate)?;

        unsafe {
            reader.SetStreamSelection(FIRST_SOUND_STREAM, true)?;
            reader.SetCurrentMediaType(FIRST_SOUND_STREAM, None, &types.heard)?;
        }

        Ok(types)
    }

    fn sound_type(&self, subtype: &GUID, bytes_per_second: u32) -> Result<IMFMediaType> {
        let kind: IMFMediaType = made(|raw| unsafe { (self.create_media_type)(raw) })?;

        unsafe {
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            kind.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            kind.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, BITS_PER_SOUND_SAMPLE)?;
            kind.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, SOUND_RATE)?;
            kind.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, SOUND_CHANNELS as u32)?;
            kind.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_second)?;
        }

        Ok(kind)
    }

    pub fn write_frame<T: Copy>(&self, tape: &Tape, shot: &Shot<T>, duration: i64) -> Result<()> {
        let sample = self.sample(&shot.pixels, in_hundred_nanoseconds(shot.at), duration)?;

        unsafe { tape.writer.WriteSample(tape.video, &sample) }
    }

    pub fn write_sound(&self, tape: &Tape, piece: Option<SoundPiece>) -> Result<()> {
        let (Some(piece), Some(stream)) = (piece.filter(|piece| !piece.samples.is_empty()), tape.sound) else {
            return Ok(());
        };

        let sample = self.sample(&piece.samples, piece.at, piece.duration)?;

        unsafe { tape.writer.WriteSample(stream, &sample) }
    }

    fn sample<T: Copy>(&self, content: &[T], at: i64, duration: i64) -> Result<IMFSample> {
        let length = size_of_val(content);
        let buffer: IMFMediaBuffer = made(|raw| unsafe { (self.create_memory_buffer)(length as u32, raw) })?;
        let sample: IMFSample = made(|raw| unsafe { (self.create_sample)(raw) })?;
        let mut target = ptr::null_mut();

        unsafe {
            buffer.Lock(&mut target, None, None)?;
            ptr::copy_nonoverlapping(content.as_ptr().cast::<u8>(), target, length);
            buffer.Unlock()?;
            buffer.SetCurrentLength(length as u32)?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(at)?;
            sample.SetSampleDuration(duration)?;
        }

        Ok(sample)
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        let _ = unsafe { (self.shutdown)() };
    }
}

pub struct TimedSample {
    pub sample: IMFSample,
    pub at: i64,
    pub duration: i64,
}

pub fn next_sample(reader: &IMFSourceReader, stream: u32) -> Result<Option<TimedSample>> {
    loop {
        let (mut flags, mut at, mut sample) = (0u32, 0i64, None::<IMFSample>);
        unsafe { reader.ReadSample(stream, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample))? };

        if flags & READ_ERROR != 0 {
            return Err(Error::empty());
        }

        if let Some(sample) = sample {
            let duration = unsafe { sample.GetSampleDuration() }.unwrap_or(0);

            return Ok(Some(TimedSample { sample, at, duration }));
        }

        if flags & END_OF_STREAM != 0 {
            return Ok(None);
        }
    }
}

#[derive(Clone, Copy)]
struct StoredRows {
    count: usize,
    stride: i32,
}

fn stored_rows(reader: &IMFSourceReader) -> Result<StoredRows> {
    unsafe {
        let current = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM)?;
        let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let packed = (size >> HIGH_HALF) as i32 * BYTES_PER_PIXEL as i32;
        let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(packed, |stride| stride as i32);

        Ok(StoredRows { count: (size & LOW_HALF) as usize, stride })
    }
}

pub fn pixels_of(reader: &IMFSourceReader, sample: &IMFSample, read: Size) -> Result<Vec<u32>> {
    let rows = stored_rows(reader)?;

    with_bytes_of(sample, |bytes| top_down_pixels(bytes, rows, read))
}

pub fn stored_bytes(sample: &IMFSample, kept: &mut Vec<u8>) -> Result<()> {
    kept.clear();

    with_bytes_of(sample, |bytes| kept.extend_from_slice(bytes))
}

pub fn stored_width(reader: &IMFSourceReader) -> Result<usize> {
    unsafe {
        let current = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM)?;
        let width = current.GetUINT64(&MF_MT_FRAME_SIZE)? >> HIGH_HALF;

        Ok(current.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(width as u32) as usize)
    }
}

pub fn sound_in(sample: &IMFSample) -> Result<Vec<i16>> {
    with_bytes_of(sample, |bytes| bytes.as_chunks().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect())
}

fn with_bytes_of<T>(sample: &IMFSample, read: impl FnOnce(&[u8]) -> T) -> Result<T> {
    let buffer = unsafe { sample.ConvertToContiguousBuffer()? };
    let (mut data, mut length) = (ptr::null_mut(), 0u32);

    unsafe {
        buffer.Lock(&mut data, None, Some(&mut length))?;
        let content = read(slice::from_raw_parts(data, length as usize));
        buffer.Unlock()?;

        Ok(content)
    }
}

pub fn seek(reader: &IMFSourceReader, at: i64) -> Result<()> {
    unsafe { reader.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(at)) }
}

pub fn length_of(reader: &IMFSourceReader) -> Result<i64> {
    let length = unsafe { reader.GetPresentationAttribute(WHOLE_FILE, &MF_PD_DURATION)? };

    Ok(unsafe { length.Anonymous.Anonymous.Anonymous.hVal })
}

pub struct SoundTypes {
    written: IMFMediaType,
    heard: IMFMediaType,
}

fn add_sound(writer: &IMFSinkWriter, types: &SoundTypes) -> Result<u32> {
    unsafe {
        let stream = writer.AddStream(&types.written)?;
        writer.SetInputMediaType(stream, &types.heard, None)?;

        Ok(stream)
    }
}

fn copy_sound(reader: &IMFSourceReader, tape: &Tape, copied: i64, until: i64) -> Result<i64> {
    let Some(stream) = tape.sound else {
        return Ok(i64::MAX);
    };

    let mut copied = copied;

    while copied < until {
        let (mut flags, mut at, mut sample) = (0u32, 0i64, None::<IMFSample>);

        unsafe {
            reader.ReadSample(FIRST_SOUND_STREAM, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample))?;
        }

        if flags & READ_ERROR != 0 {
            return Err(Error::empty());
        }

        if flags & END_OF_STREAM != 0 {
            return Ok(i64::MAX);
        }

        if let Some(sample) = sample {
            unsafe { tape.writer.WriteSample(stream, &sample)? };
            copied = at;
        }
    }

    Ok(copied)
}

fn pair(high: u64, low: u64) -> u64 {
    high << 32 | low
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Attempt<'a> {
    plan: VideoPlan,
    format: VideoFormat,
    uses_hardware: bool,
    keeps_the_quality: bool,
    card: Option<&'a IMFDXGIDeviceManager>,
}

fn readable_here(plan: VideoPlan) -> VideoPlan {
    let is_unreadable = plan.format == VideoFormat::Av1 && !records_av1();
    let format = if is_unreadable { VideoFormat::H264 } else { plan.format };

    VideoPlan { format, ..plan }
}

fn container_of(Attempt { plan, format, .. }: Attempt) -> GUID {
    match plan.survives_a_crash && format != FORMAT_LOST_IN_A_CRASH {
        true => MFTranscodeContainerType_FMPEG4,
        false => MFTranscodeContainerType_MPEG4,
    }
}

fn attempts<'a>(plan: VideoPlan) -> impl Iterator<Item = Attempt<'a>> {
    let formats = FORMATS_TO_TRY[plan.format as usize].iter();
    let encoders = ENCODERS_TO_TRY[plan.encoder as usize].iter();
    let ways = encoders.flat_map(|&uses_hardware| [true, false].map(|keeps| (uses_hardware, keeps)));

    formats.flat_map(move |&format| {
        ways.clone().map(move |(uses_hardware, keeps_the_quality)| Attempt {
            plan,
            format,
            uses_hardware,
            keeps_the_quality,
            card: None,
        })
    })
}

fn top_down_pixels(bytes: &[u8], rows: StoredRows, read: Size) -> Vec<u32> {
    let (width, height) = (read.width.max(0) as usize, read.height.max(0) as usize);
    let step = rows.stride.unsigned_abs() as usize;
    let mut pixels = vec![0u32; width * height];

    for (row, line) in pixels.chunks_exact_mut(width.max(1)).enumerate().take(height) {
        let stored = [row, rows.count.saturating_sub(row + 1)][usize::from(rows.stride < 0)];
        let start = stored * step;
        let source = bytes.get(start..start + width * BYTES_PER_PIXEL).unwrap_or_default();

        for (pixel, channels) in line.iter_mut().zip(source.as_chunks::<BYTES_PER_PIXEL>().0) {
            *pixel = u32::from_le_bytes([channels[0], channels[1], channels[2], channels[3]]);
        }
    }

    pixels
}

fn frames_per_second_of(rate: u64) -> u32 {
    let (frames, seconds) = ((rate >> HIGH_HALF) as u32, (rate & LOW_HALF) as u32);

    match (frames, seconds) {
        (0, _) | (_, 0) => USUAL_FRAMES_PER_SECOND,
        _ => ((frames + seconds / 2) / seconds).max(1),
    }
}

pub fn share_done(at: i64, length: i64) -> u32 {
    (at.max(0) as u128 * u128::from(PROGRESS_STEPS) / length.max(1) as u128).min(u128::from(PROGRESS_STEPS)) as u32
}

pub fn frame_duration(frames_per_second: u32) -> i64 {
    HUNDRED_NANOSECONDS_PER_SECOND / i64::from(frames_per_second.max(1))
}

pub fn in_hundred_nanoseconds(at: Duration) -> i64 {
    (at.as_nanos() / NANOSECONDS_PER_UNIT) as i64
}

#[cfg(test)]
pub mod tests {
    use super::*;

    use crate::domain::{
        settings::{Settings, VIDEO_FORMATS, VideoEncoder, VideoQuality},
        sound::Sound,
    };

    fn tried(settings: Settings) -> Vec<(VideoFormat, bool)> {
        let plan = settings.recording_plan(Size { width: 1920, height: 1080 });
        let (with_the_quality, by_the_bits): (Vec<Attempt>, Vec<Attempt>) =
            attempts(plan).partition(|attempt| attempt.keeps_the_quality);
        let ways = |tries: Vec<Attempt>| tries.iter().map(|one| (one.format, one.uses_hardware)).collect::<Vec<_>>();
        let (ways, repeated) = (ways(with_the_quality), ways(by_the_bits));

        assert_eq!(ways, repeated);

        ways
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
    fn a_format_this_computer_cannot_write_falls_back_to_h264() {
        for format in [VideoFormat::H265, VideoFormat::Av1] {
            let settings = Settings { video_format: format, ..Settings::default() };
            let formats: Vec<VideoFormat> = tried(settings).into_iter().map(|(format, _)| format).collect();

            assert_eq!(formats, [format, format, VideoFormat::H264, VideoFormat::H264]);
        }
    }

    #[test]
    fn a_recording_survives_a_crash_unless_it_is_in_h265() {
        let settings = Settings { video_format: VideoFormat::H265, ..Settings::default() };
        let av1 = Settings { video_format: VideoFormat::Av1, ..Settings::default() };
        let containers = |plan: VideoPlan| attempts(plan).map(container_of).collect::<Vec<GUID>>();
        let (ordinary, in_pieces) = (MFTranscodeContainerType_MPEG4, MFTranscodeContainerType_FMPEG4);

        assert_eq!(containers(settings.recording_plan(SMALL)), [[ordinary; 4], [in_pieces; 4]].concat());
        assert_eq!(containers(av1.recording_plan(SMALL)), [in_pieces; 8]);
        assert_eq!(containers(settings.video_plan(SMALL, 30)), [ordinary; 8]);
    }

    #[test]
    fn decoded_rows_come_out_top_down_and_cropped_to_the_recorded_size() {
        let rows: Vec<u8> =
            [[1u8, 0, 0, 0], [2, 0, 0, 0], [3, 0, 0, 0], [4, 0, 0, 0], [5, 0, 0, 0], [6, 0, 0, 0]].concat();
        let size = Size { width: 3, height: 2 };
        let top_down = StoredRows { count: 2, stride: 12 };
        let bottom_up = StoredRows { stride: -12, ..top_down };

        assert_eq!(top_down_pixels(&rows, top_down, size), [1, 2, 3, 4, 5, 6]);
        assert_eq!(top_down_pixels(&rows, bottom_up, size), [4, 5, 6, 1, 2, 3]);
        assert_eq!(top_down_pixels(&rows, top_down, Size { width: 2, height: 1 }), [1, 2]);
    }

    #[test]
    fn the_smaller_copy_sits_beside_the_original_and_progress_follows_the_clock() {
        let path = path_beside(Path::new("C:\\nowhere-capta\\Gravação 12.mp4"), " (menor)", EXTENSION);

        assert_eq!(path, PathBuf::from("C:\\nowhere-capta\\Gravação 12 (menor).mp4"));
        assert_eq!([share_done(5, 10), share_done(20, 10), share_done(-1, 10)], [500, 1000, 0]);
        assert_eq!(
            [frames_per_second_of(30 << 32 | 1), frames_per_second_of(30_000 << 32 | 1_001), frames_per_second_of(7)],
            [30, 30, 30]
        );
    }

    #[test]
    fn a_copy_that_comes_out_too_large_is_written_again_and_the_progress_never_goes_back() {
        let folder = folder_of("tries");
        let target = folder.join("copy.mp4");
        let progress = Progress::default();
        let seen = std::cell::RefCell::new(Vec::new());

        let is_written = write_within(SmallerCopy::within(100, 50), &target, &progress, |quality, part| {
            let before = part.done.load(Ordering::Relaxed);
            part.reach(1, 1);
            seen.borrow_mut().push((quality, before, part.done.load(Ordering::Relaxed)));

            std::fs::write(&target, vec![0; quality as usize * 2]).is_ok()
        });

        let written = std::fs::metadata(&target).unwrap().len();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!((is_written, written), (true, 100));
        assert_eq!(*seen.borrow(), [(60, 0, 800), (53, 800, 960), (50, 960, 992)]);
        assert!(!write_within(SmallerCopy::within(100, 50), &target, &progress, |_, _| false));
    }

    #[test]
    fn frames_last_as_long_as_their_rate_says() {
        assert_eq!([frame_duration(30), frame_duration(15), frame_duration(0)], [333_333, 666_666, 10_000_000]);
        assert_eq!(pair(1920, 1080), 1920 << 32 | 1080);
        assert_eq!(in_hundred_nanoseconds(Duration::from_millis(1_500)), 15_000_000);
    }

    const SMALL: Size = Size { width: 320, height: 240 };
    const CUE: Duration = Duration::from_secs(1);
    const CUE_ERROR: i64 = HUNDRED_NANOSECONDS_PER_SECOND / 20;
    const LOUD: i16 = 8_000;
    const PACKET: u64 = 480;

    pub fn with_media_foundation<T>(act: impl FnOnce(&MediaFoundation) -> T) -> T {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };

        act(&MediaFoundation::load().unwrap())
    }

    #[test]
    fn a_new_recording_deletes_only_the_unfinished_ones_older_than_a_day() {
        let folder = std::env::temp_dir().join(format!("capta-interrupted-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let names = ["old.mp4.capta-tmp", "new.mp4.capta-tmp", "old.mp4", "old.png.capta-tmp"];

        for (name, days) in names.into_iter().zip([2, 0, 2, 2]) {
            let file = std::fs::File::create(folder.join(name)).unwrap();
            file.set_modified(std::time::SystemTime::now() - days * INTERRUPTED_AFTER).unwrap();
        }

        forget_interrupted_recordings(&folder);
        let left = names.map(|name| folder.join(name).exists());
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!(left, [false, true, true, true]);
    }

    const PLAYABLE: &[u8] = b"\0\0\0\x10moov12345678";

    #[test]
    fn interrupted_recordings_come_back_with_their_names_and_the_newest_last() {
        let folder = folder_of("recovered");
        let names = ["newest.mp4", "oldest.mp4", "held.mp4", "broken.mp4"];
        let contents = [PLAYABLE, PLAYABLE, PLAYABLE, b"nothing to play"];

        for ((name, content), hours) in names.into_iter().zip(contents).zip([0, 3, 1, 1]) {
            let unfinished = screenshots::unfinished_copy_of(&folder.join(name));
            std::fs::write(&unfinished, content).unwrap();
            let stopped_at = SystemTime::now() - Duration::from_secs(hours * 60 * 60);
            File::options().write(true).open(&unfinished).unwrap().set_modified(stopped_at).unwrap();
        }

        std::fs::write(folder.join("oldest.mp4"), b"another video").unwrap();
        let holder = held(&screenshots::unfinished_copy_of(&folder.join("held.mp4")), SHARES_READING);
        let recovered = recover_recordings(&folder);
        drop(holder);
        let left = interrupted_recordings(&folder).len();
        let untouched = std::fs::read(folder.join("oldest.mp4")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!(recovered, ["oldest (2).mp4", "newest.mp4"].map(|name| folder.join(name)));
        assert_eq!((left, untouched.as_slice()), (2, b"another video".as_slice()));
    }

    const VIDEO: &[u8] = b"a whole video";
    const SHARES_READING: u32 = 1;

    fn folder_of(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("capta-take-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();

        folder
    }

    fn written_take(folder: &Path) -> Box<Mp4Take> {
        let path = folder.join("video.mp4");
        let unfinished = screenshots::unfinished_copy_of(&path);
        std::fs::write(&unfinished, VIDEO).unwrap();

        Box::new(Mp4Take {
            sound: None,
            size: SMALL,
            frames_per_second: 30,
            opened: mpsc::channel().1,
            is_open: true,
            frames: None,
            spare: mpsc::channel().1,
            writer: Some(thread::spawn(|| true)),
            unfinished,
            path,
        })
    }

    fn held(file: &Path, share: u32) -> std::fs::File {
        std::fs::OpenOptions::new().read(true).share_mode(share).open(file).unwrap()
    }

    #[test]
    fn a_finished_recording_takes_its_name_and_a_discarded_one_is_deleted() {
        let folder = folder_of("named");
        let video = written_take(&folder).finish().unwrap();
        let written = std::fs::read(&video).unwrap();
        std::fs::remove_file(&video).unwrap();
        written_take(&folder).discard();
        let left = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!((video, written.as_slice()), (folder.join("video.mp4"), VIDEO));
        assert_eq!(left, 0);
    }

    #[test]
    fn a_recording_another_program_holds_for_a_moment_still_takes_its_name() {
        let folder = folder_of("held");
        let take = written_take(&folder);
        let holder = held(&take.unfinished, SHARES_READING);

        let letting_go = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(holder);
        });

        let video = take.finish();
        letting_go.join().unwrap();
        let left = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!((video, left), (Some(folder.join("video.mp4")), 1));
    }

    #[test]
    fn a_recording_refused_its_name_is_copied_beside_it() {
        let folder = folder_of("refused");
        std::fs::create_dir(folder.join("video.mp4")).unwrap();
        let video = written_take(&folder).finish();
        let written = video.as_ref().and_then(|video| std::fs::read(video).ok());
        let left = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!((video, written.as_deref()), (Some(folder.join("video (2).mp4")), Some(VIDEO)));
        assert_eq!(left, 2);
    }

    #[test]
    fn a_recording_that_can_be_neither_renamed_nor_copied_stays_where_it_is() {
        let folder = folder_of("locked");
        let take = written_take(&folder);
        let unfinished = take.unfinished.clone();
        let holder = held(&unfinished, SHARES_NOTHING);
        let video = take.finish();
        drop(holder);
        let written = std::fs::read(&unfinished).ok();
        let left = std::fs::read_dir(&folder).unwrap().count();
        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!((video, written.as_deref(), left), (Some(unfinished), Some(VIDEO), 1));
    }

    #[test]
    #[ignore]
    fn what_was_recorded_before_a_failed_write_can_still_be_played() {
        const FAILED: u64 = 45;

        let folder = folder_of("broken");
        let video = folder.join("video.mp4");
        let (frames, arriving) = mpsc::sync_channel(QUEUED_FRAMES);
        let reel = Reel {
            arriving,
            encoded: mpsc::sync_channel(SPARE_FRAMES).0,
            is_ready: mpsc::channel().0,
            soundtrack: None,
        };
        let (plan, target) = (Settings::default().recording_plan(SMALL), video.clone());
        let writer = thread::spawn(move || write_video(plan, &target, reel));

        for frame in 0..=FAILED {
            let pixels = [(SMALL.width * SMALL.height) as usize, 0][usize::from(frame == FAILED)];
            let shot = Shot {
                pixels: vec![0xFF80_8080; pixels],
                at: Duration::from_millis(frame * 1_000 / 30),
            };
            frames.send(shot).unwrap();
        }

        drop(frames);
        let is_written = writer.join().unwrap();

        let shown = with_media_foundation(|foundation| {
            let (reader, _) = foundation.open_reader(&video).unwrap();

            std::iter::from_fn(|| foundation.read_frame(&reader, SMALL).unwrap()).count()
        });

        std::fs::remove_dir_all(&folder).unwrap();

        assert_eq!((is_written, shown as u64), (true, FAILED));
    }

    fn record_pictures_that_come_when_they_can(path: &Path, settings: &Settings, survives_a_crash: bool) {
        let (frames, arriving) = mpsc::sync_channel(QUEUED_FRAMES);
        let reel = Reel {
            arriving,
            encoded: mpsc::sync_channel(SPARE_FRAMES).0,
            is_ready: mpsc::channel().0,
            soundtrack: None,
        };
        let (plan, target) = (settings.recording_plan(SMALL), path.to_path_buf());
        let writer = thread::spawn(move || write_video(VideoPlan { survives_a_crash, ..plan }, &target, reel));

        for frame in (0..240).filter(|frame| frame % 7 != 3 && !(100..130).contains(frame)) {
            let shade = 0xFF00_0000 | (frame as u32 * 0x01_0101);
            let at = Duration::from_millis(frame * 1_000 / 30 + frame % 5);
            frames
                .send(Shot {
                    pixels: vec![shade; (SMALL.width * SMALL.height) as usize],
                    at,
                })
                .unwrap();
        }

        drop(frames);
        assert!(writer.join().unwrap());
    }

    fn shown_in(foundation: &MediaFoundation, video: &Path) -> (i64, Vec<(i64, u32)>) {
        let (reader, _) = foundation.open_reader(video).unwrap();
        let frames = std::iter::from_fn(|| foundation.read_frame(&reader, SMALL).unwrap());

        (length_of(&reader).unwrap(), frames.map(|frame| (frame.at, frame.pixels[0])).collect())
    }

    #[test]
    #[ignore]
    fn a_recording_that_survives_a_crash_ends_the_same_as_an_ordinary_one() {
        let folder = folder_of("ordinary");
        let videos = ["ordinary.mp4", "crash.mp4"].map(|name| folder.join(name));

        for format in VIDEO_FORMATS {
            let settings = Settings { video_format: format, ..Settings::default() };
            videos
                .iter()
                .zip([false, true])
                .for_each(|(video, survives)| record_pictures_that_come_when_they_can(video, &settings, survives));
            let [ordinary, crash] = with_media_foundation(|read| videos.each_ref().map(|video| shown_in(read, video)));

            println!("{format:?}: {} pictures, {} and {}", crash.1.len(), ordinary.0, crash.0);
            assert!(crash.1.len() > 180);
            assert_eq!(ordinary, crash);
        }

        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    #[ignore]
    fn a_recording_cut_anywhere_plays_until_shortly_before_the_cut() {
        let folder = folder_of("cut");
        let (whole, cut) = (folder.join("whole.mp4"), folder.join("cut.mp4"));
        let being_written = folder.join("being-written.mp4");

        for format in [VideoFormat::H264, VideoFormat::Av1] {
            record_with_sound(&whole, format, |frame| {
                thread::sleep(Duration::from_millis(33));

                if frame == 80 {
                    std::fs::copy(&whole, &being_written).unwrap();
                }
            });

            let (_, all) = with_media_foundation(|foundation| shown_in(foundation, &whole));
            let caught = std::fs::read(&being_written).unwrap();

            for share in [100, 77, 50] {
                std::fs::write(&cut, &caught[..caught.len() * share / 100]).unwrap();
                assert!(is_made_ordinary(&cut));
                let (length, shown) = with_media_foundation(|foundation| shown_in(foundation, &cut));

                println!("{format:?}, {share}% of what was written: {} pictures, {length}", shown.len());
                assert!(shown.len() > 20 && all.starts_with(&shown));
                assert!(film::facts_of(&cut).is_some_and(|facts| facts.length > 700 && facts.has_sound));
            }
        }

        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn tone_after_the_cue(at: u64) -> Heard {
        let is_silent = units_in(at) < in_hundred_nanoseconds(CUE) as u64;
        let sample = |frame: u64| [LOUD, -LOUD][(frame / 24 % 2) as usize] * i16::from(!is_silent);

        Heard {
            sound: Sound::Computer,
            at,
            samples: (at..at + PACKET).flat_map(|frame| [sample(frame); SOUND_CHANNELS]).collect(),
        }
    }

    pub fn record_a_white_screen_with_a_tone_after_the_cue(path: &Path) -> bool {
        record_with_sound(path, VideoFormat::H264, |_| {})
    }

    fn record_with_sound(path: &Path, video_format: VideoFormat, after_each: impl Fn(u64)) -> bool {
        let (frames, arriving) = mpsc::sync_channel(QUEUED_FRAMES);
        let (is_ready, _opened) = mpsc::channel();
        let (sounds, heard) = mpsc::channel();
        let encoded = mpsc::sync_channel(SPARE_FRAMES).0;
        let reel = Reel {
            arriving,
            encoded,
            is_ready,
            soundtrack: Some(Soundtrack::new(heard)),
        };
        let settings = Settings { video_format, ..Settings::default() };
        let (plan, target) = (settings.recording_plan(SMALL), path.to_path_buf());
        let writer = thread::spawn(move || write_video(plan, &target, reel));

        (0..300).for_each(|packet| sounds.send(tone_after_the_cue(packet * PACKET)).unwrap());
        drop(sounds);

        for frame in 0..90 {
            let at = Duration::from_millis(frame * 1_000 / 30);
            let color = [0xFF00_0000, 0xFFFF_FFFF][usize::from(at >= CUE)];
            frames
                .send(Shot {
                    pixels: vec![color; (SMALL.width * SMALL.height) as usize],
                    at,
                })
                .unwrap();
            after_each(frame);
        }

        drop(frames);

        writer.join().unwrap()
    }

    pub fn cues_of(foundation: &MediaFoundation, video: &Path) -> (i64, i64, i64) {
        let (reader, _) = foundation.open_reader(video).unwrap();
        let frames = std::iter::from_fn(|| foundation.read_frame(&reader, SMALL).unwrap());
        let white = frames.into_iter().find(|frame| frame.pixels[0] & 0xFF > 0x80).unwrap().at;

        let (reader, _) = foundation.open_reader(video).unwrap();
        let heard = foundation.sound_types(SOUND_BITRATE).unwrap().heard;

        unsafe {
            reader.SetStreamSelection(ALL_STREAMS, false).unwrap();
            reader.SetStreamSelection(FIRST_SOUND_STREAM, true).unwrap();
            reader.SetCurrentMediaType(FIRST_SOUND_STREAM, None, &heard).unwrap();
        }

        let (loud, end) = loud_and_end_of(&reader);

        (white, loud, end)
    }

    fn loud_and_end_of(reader: &IMFSourceReader) -> (i64, i64) {
        let (mut loud, mut end) = (None, 0);

        loop {
            let (mut flags, mut at, mut sample) = (0u32, 0i64, None::<IMFSample>);

            unsafe {
                reader
                    .ReadSample(FIRST_SOUND_STREAM, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample))
                    .unwrap();
            }

            let Some(sample) = sample else {
                return (loud.unwrap(), end);
            };

            let (mut data, mut length) = (ptr::null_mut(), 0u32);
            let buffer = unsafe { sample.ConvertToContiguousBuffer().unwrap() };
            unsafe { buffer.Lock(&mut data, None, Some(&mut length)).unwrap() };
            let samples = unsafe { slice::from_raw_parts(data.cast::<i16>(), length as usize / 2) };
            let first = samples.iter().position(|sample| sample.unsigned_abs() > LOUD as u16 / 2);
            loud = loud.or(first.map(|index| at + units_in((index / SOUND_CHANNELS) as u64) as i64));
            end = at + units_in((samples.len() / SOUND_CHANNELS) as u64) as i64;
            unsafe { buffer.Unlock().unwrap() };
        }
    }

    fn stripes(size: Size) -> Vec<u32> {
        let colors = [0xFFE5_3935, 0xFFFF_FFFF, 0xFF1E_88E5, 0xFF1E_1E1E];

        (0..size.width * size.height).map(|index| colors[(index % size.width) as usize % colors.len()]).collect()
    }

    fn farthest_channel(one: u32, other: u32) -> i32 {
        let channel = |pixel: u32, shift: u32| (pixel >> shift & 0xFF) as i32;

        [0, 8, 16].map(|shift| (channel(one, shift) - channel(other, shift)).abs()).into_iter().max().unwrap()
    }

    #[test]
    #[ignore]
    fn every_card_records_the_colors_it_was_given_and_the_picture_upright() {
        const COLORS: [u32; 6] = [0xFFE5_3935, 0xFF43_A047, 0xFF1E_88E5, 0xFFFD_D835, 0xFF1E_1E1E, 0xFFFF_FFFF];
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let foundation = MediaFoundation::load().unwrap();
        let cards = GraphicsCards::strongest_first().unwrap();
        let ways = cards.adapters().map(Some).chain([None]);

        for (way, size) in ways.flat_map(|way| [(1_280, 720), (642, 482)].map(|size| (way, size))) {
            let size = Size { width: size.0, height: size.1 };
            let path = std::env::temp_dir().join("capta-card-test.mp4");
            let plan = Settings::default().recording_plan(size);
            let input = &foundation.fed_type(plan, &MFVideoFormat_RGB32, BYTES_PER_PIXEL).unwrap();
            let order = TapeOrder { plan, path: &path, sound: None, input };
            let tape = way.map_or_else(|| foundation.tape_for(order), |card| foundation.tape_on(card, order)).unwrap();
            let band = size.height as usize / COLORS.len() + 1;
            let across = size.width as usize;
            let pixels: Vec<u32> = (0..across * size.height as usize).map(|at| COLORS[at / across / band]).collect();

            for index in 0..30 {
                let at = Duration::from_millis(index * 1_000 / 30);
                let pixels = pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
                foundation.write_frame(&tape, &Shot { pixels, at }, 333_333).unwrap();
            }

            assert!(foundation.finish(&tape));
            drop(tape);
            let mut reel = crate::infrastructure::video_reel::Reel::open(&foundation, &path).unwrap();
            reel.go_to(5_000_000);
            let (shown, _) = reel.image().unwrap();
            let middles =
                std::array::from_fn(|index| shown.bgra_pixels[(index * band + band / 2) * across + across / 2]);
            let strays = |(one, other): (u32, u32)| {
                one.to_le_bytes().into_iter().zip(other.to_le_bytes()).map(|(one, other)| one.abs_diff(other)).max()
            };
            let farthest = COLORS.into_iter().zip::<[u32; 6]>(middles).filter_map(strays).max().unwrap();
            println!("{} at {size:?}: {farthest}", if way.is_some() { "card" } else { "Windows" });
            let _ = std::fs::remove_file(&path);

            assert!(farthest <= 6, "{middles:08X?}");
        }
    }

    #[test]
    #[ignore]
    fn a_sharp_recording_keeps_the_color_of_each_pixel_and_its_smaller_copy_shows_it_whole() {
        let folder = std::env::temp_dir();
        let (video, smaller) = (folder.join("capta-sharp-test.mp4"), folder.join("capta-sharp-test-smaller.mp4"));
        let settings = Settings { video_quality: VideoQuality::Sharp, ..Settings::default() };
        let plan = settings.recording_plan(SMALL);
        let (frames, arriving) = mpsc::sync_channel(QUEUED_FRAMES);
        let (is_ready, _opened) = mpsc::channel();
        let target = video.clone();
        let writer = thread::spawn(move || {
            write_video(
                plan,
                &target,
                Reel {
                    arriving,
                    encoded: mpsc::sync_channel(SPARE_FRAMES).0,
                    is_ready,
                    soundtrack: None,
                },
            )
        });

        for frame in 0..60 {
            frames
                .send(Shot {
                    pixels: stripes(SMALL),
                    at: Duration::from_millis(frame * 1_000 / 30),
                })
                .unwrap();
        }

        drop(frames);
        let was_written = writer.join().unwrap();

        let order = ShrinkOrder {
            source: video.clone(),
            size: plan.size,
            length: 2 * CUE,
            bytes: std::fs::metadata(&video).map_or(0, |file| file.len()),
            settings,
        };

        let was_shrunk = in_media_foundation(|foundation| foundation.shrink(&order, &smaller, &Progress::default()));

        let seen = with_media_foundation(|foundation| {
            [&video, &smaller].map(|file| {
                let (reader, picture) = foundation.open_reader(file).unwrap();
                let last = std::iter::from_fn(|| foundation.read_frame(&reader, plan.size).unwrap()).last().unwrap();

                (picture.size, last.pixels)
            })
        });
        let _ = [&video, &smaller].map(std::fs::remove_file);
        let source = stripes(SMALL);

        assert!(was_written && was_shrunk);

        for ((size, pixels), strays) in seen.into_iter().zip([24, 32]) {
            let across = plan.size.width as usize;
            let farthest = pixels.iter().enumerate().map(|(index, pixel)| {
                let (x, y) = (index % across / 2, index / across / 2);

                farthest_channel(*pixel, source[y * SMALL.width as usize + x])
            });

            assert_eq!(size, Size { width: 640, height: 480 });
            assert!(farthest.max().unwrap() <= strays);
        }
    }

    #[test]
    #[ignore]
    fn the_sound_comes_back_in_time_with_the_picture_also_in_the_smaller_copy_which_is_always_in_h264() {
        let folder = folder_of("sound");
        let (video, smaller) = (folder.join("video.mp4"), folder.join("smaller.mp4"));

        for format in VIDEO_FORMATS {
            assert!(record_with_sound(&video, format, |_| {}));

            let order = ShrinkOrder {
                source: video.clone(),
                size: SMALL,
                length: 3 * CUE,
                bytes: std::fs::metadata(&video).map_or(0, |file| file.len()),
                settings: Settings { video_format: format, ..Settings::default() },
            };

            assert!(in_media_foundation(|foundation| foundation.shrink(&order, &smaller, &Progress::default())));
            let files = [&video, &smaller];
            let cues = with_media_foundation(|foundation| files.map(|file| cues_of(foundation, file)));
            let written_in = with_media_foundation(|foundation| files.map(|file| format_of(foundation, file)));
            println!("{format:?}: white, loud, end of the sound: {cues:?}");

            assert_eq!(written_in, [SUBTYPES[format as usize], MFVideoFormat_H264]);

            for (white, loud, end) in cues {
                assert!((white - loud).abs() <= CUE_ERROR);
                assert!((end - in_hundred_nanoseconds(3 * CUE)).abs() <= CUE_ERROR);
            }
        }

        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn format_of(foundation: &MediaFoundation, video: &Path) -> GUID {
        let (reader, _) = foundation.open_reader(video).unwrap();

        unsafe { reader.GetNativeMediaType(FIRST_VIDEO_STREAM, 0).unwrap().GetGUID(&MF_MT_SUBTYPE).unwrap() }
    }
}
