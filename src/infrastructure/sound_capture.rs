use std::{
    slice,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU16, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            AUDIO_STREAM_CATEGORY, AudioCategory_Communications, AudioCategory_Other, AudioClientProperties, EDataFlow,
            IAudioCaptureClient, IAudioClient2, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM,
            WAVEFORMATEX, eCapture, eConsole, eRender,
        },
        System::{
            Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize},
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        },
    },
    core::Result,
};

use crate::domain::{
    sound::{Heard, RollingClock, SOUND_CHANNELS, SOUND_RATE, SOUNDS, Sound, UNITS_PER_SECOND},
    voice::loudest_in,
};

const LISTEN_EVERY: Duration = Duration::from_millis(10);
const CHECK_DEVICE_EVERY: Duration = Duration::from_secs(1);
const BUFFERED: i64 = UNITS_PER_SECOND as i64 / 2;
const BITS_PER_SAMPLE: u16 = 16;
const BYTES_PER_FRAME: u16 = SOUND_CHANNELS as u16 * BITS_PER_SAMPLE / 8;
pub const CONVERTS: u32 = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
const WITHOUT_ECHO: AUDIO_STREAM_CATEGORY = AudioCategory_Communications;
const DEVICES: [(EDataFlow, u32); 2] = [(eRender, CONVERTS | AUDCLNT_STREAMFLAGS_LOOPBACK), (eCapture, CONVERTS)];

pub struct SoundCapture {
    clock: Arc<Mutex<RollingClock>>,
    stops: Arc<AtomicBool>,
    misses_microphone: Arc<AtomicBool>,
    loudest_voice: Arc<AtomicU16>,
}

impl SoundCapture {
    pub fn start(wanted: [bool; 2]) -> (SoundCapture, Receiver<Heard>) {
        let capture = SoundCapture {
            clock: Arc::default(),
            stops: Arc::default(),
            misses_microphone: Arc::new(AtomicBool::new(wanted[Sound::Microphone as usize])),
            loudest_voice: Arc::default(),
        };

        let (heard, arriving) = mpsc::channel();
        let (clock, stops) = (Arc::clone(&capture.clock), Arc::clone(&capture.stops));
        let misses_microphone = Arc::clone(&capture.misses_microphone);
        let loudest_voice = Arc::clone(&capture.loudest_voice);
        thread::spawn(move || Listening { clock, stops, misses_microphone, loudest_voice, heard }.run(wanted));

        (capture, arriving)
    }

    pub fn begin(&self) {
        held(&self.clock).begin(now());
    }

    pub fn pause(&self) {
        held(&self.clock).pause(now());
    }

    pub fn resume(&self) {
        held(&self.clock).resume(now());
    }

    pub fn misses_microphone(&self) -> bool {
        self.misses_microphone.load(Ordering::Relaxed)
    }

    pub fn take_the_loudest_voice(&self) -> u16 {
        self.loudest_voice.swap(0, Ordering::Relaxed)
    }
}

impl Drop for SoundCapture {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
    }
}

struct Listening {
    clock: Arc<Mutex<RollingClock>>,
    stops: Arc<AtomicBool>,
    misses_microphone: Arc<AtomicBool>,
    loudest_voice: Arc<AtomicU16>,
    heard: Sender<Heard>,
}

impl Listening {
    fn run(&self, wanted: [bool; 2]) {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = self.listen(wanted);
        unsafe { CoUninitialize() };
    }

    fn listen(&self, wanted: [bool; 2]) -> Result<()> {
        let devices: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let mut ears: Vec<Ear> =
            SOUNDS.into_iter().filter(|sound| wanted[*sound as usize]).map(|sound| Ear::new(sound, wanted)).collect();
        let mut checked = None::<Instant>;

        loop {
            let is_last = self.stops.load(Ordering::Relaxed);

            if checked.is_none_or(|checked| checked.elapsed() >= CHECK_DEVICE_EVERY) {
                ears.iter_mut().for_each(|ear| ear.follow_the_default_device(&devices));
                self.note_the_microphone(&ears);
                checked = Some(Instant::now());
            }

            for ear in &mut ears {
                self.take_in(ear);
            }

            if is_last {
                return Ok(());
            }

            thread::sleep(LISTEN_EVERY);
        }
    }

    fn note_the_microphone(&self, ears: &[Ear]) {
        let misses = ears.iter().any(|ear| ear.sound == Sound::Microphone && ear.stream.is_none());
        self.misses_microphone.store(misses, Ordering::Relaxed);
    }

    fn take_in(&self, ear: &mut Ear) {
        for packet in ear.packets() {
            let Some(at) = held(&self.clock).frame_at(packet.at) else {
                continue;
            };

            if ear.sound == Sound::Microphone {
                self.loudest_voice.fetch_max(loudest_in(&packet.samples), Ordering::Relaxed);
            }

            let _ = self.heard.send(Heard { sound: ear.sound, at, samples: packet.samples });
        }
    }
}

struct Packet {
    at: u64,
    samples: Vec<i16>,
}

struct Ear {
    sound: Sound,
    category: AUDIO_STREAM_CATEGORY,
    stream: Option<Stream>,
}

impl Ear {
    fn new(sound: Sound, wanted: [bool; 2]) -> Ear {
        let hears_the_speakers_twice = sound == Sound::Microphone && wanted == [true; 2];

        Ear {
            sound,
            category: [AudioCategory_Other, WITHOUT_ECHO][usize::from(hears_the_speakers_twice)],
            stream: None,
        }
    }

    fn follow_the_default_device(&mut self, devices: &IMMDeviceEnumerator) {
        let (flow, _) = DEVICES[self.sound as usize];

        let Ok(device) = (unsafe { devices.GetDefaultAudioEndpoint(flow, eConsole) }) else {
            return;
        };

        let id = id_of(&device);

        if self.stream.as_ref().is_some_and(|stream| stream.device == id) {
            return;
        }

        self.stream = Stream::open(&device, id, self).ok();
    }

    fn packets(&mut self) -> Vec<Packet> {
        let mut packets = Vec::new();

        let Some(stream) = &self.stream else {
            return packets;
        };

        if stream.read_into(&mut packets).is_err() {
            self.stream = None;
        }

        packets
    }
}

struct Stream {
    device: String,
    client: IAudioClient2,
    capture: IAudioCaptureClient,
}

impl Stream {
    fn open(device: &IMMDevice, id: String, ear: &Ear) -> Result<Stream> {
        let (_, flags) = DEVICES[ear.sound as usize];

        let properties = AudioClientProperties {
            cbSize: size_of::<AudioClientProperties>() as u32,
            eCategory: ear.category,
            ..AudioClientProperties::default()
        };

        unsafe {
            let client: IAudioClient2 = device.Activate(CLSCTX_ALL, None)?;
            client.SetClientProperties(&properties)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFERED, 0, &sound_format(), None)?;
            let capture = client.GetService()?;
            client.Start()?;

            Ok(Stream { device: id, client, capture })
        }
    }

    fn read_into(&self, packets: &mut Vec<Packet>) -> Result<()> {
        while unsafe { self.capture.GetNextPacketSize()? } > 0 {
            let (mut data, mut frames, mut flags, mut at) = (std::ptr::null_mut(), 0, 0, 0);

            unsafe { self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut at))? };

            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 {
                let samples = unsafe { slice::from_raw_parts(data.cast::<i16>(), frames as usize * SOUND_CHANNELS) };
                let has_no_time = flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0;
                packets.push(Packet {
                    at: [at, now()][usize::from(has_no_time)],
                    samples: samples.to_vec(),
                });
            }

            unsafe { self.capture.ReleaseBuffer(frames)? };
        }

        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

pub fn sound_format() -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: SOUND_CHANNELS as u16,
        nSamplesPerSec: SOUND_RATE,
        nAvgBytesPerSec: SOUND_RATE * u32::from(BYTES_PER_FRAME),
        nBlockAlign: BYTES_PER_FRAME,
        wBitsPerSample: BITS_PER_SAMPLE,
        cbSize: 0,
    }
}

pub fn id_of(device: &IMMDevice) -> String {
    let Ok(id) = (unsafe { device.GetId() }) else {
        return String::new();
    };

    let name = unsafe { id.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(id.0.cast())) };

    name
}

fn now() -> u64 {
    let (mut counter, mut frequency) = (0, 1);

    unsafe {
        let _ = QueryPerformanceCounter(&mut counter);
        let _ = QueryPerformanceFrequency(&mut frequency);
    }

    (counter as u128 * u128::from(UNITS_PER_SECOND) / frequency.max(1) as u128) as u64
}

fn held(clock: &Mutex<RollingClock>) -> MutexGuard<'_, RollingClock> {
    clock.lock().unwrap_or_else(PoisonError::into_inner)
}
