use std::slice;

use windows::{
    Win32::{
        Media::Audio::{
            AUDCLNT_SHAREMODE_SHARED, IAudioClient2, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator,
            eConsole, eRender,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::Result,
};

use super::sound_capture::{CONVERTS, sound_format};
use crate::domain::sound::{SOUND_CHANNELS, UNITS_PER_SECOND};

const BUFFERED: i64 = UNITS_PER_SECOND as i64 / 4;

pub struct Speaker {
    client: IAudioClient2,
    render: IAudioRenderClient,
    capacity: u32,
}

impl Speaker {
    pub fn open() -> Result<Speaker> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient2 =
                devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, CONVERTS, BUFFERED, 0, &sound_format(), None)?;
            let (render, capacity) = (client.GetService()?, client.GetBufferSize()?);

            Ok(Speaker { client, render, capacity })
        }
    }

    pub fn start(&self) -> Result<()> {
        unsafe { self.client.Start() }
    }

    pub fn room(&self) -> usize {
        let waiting = unsafe { self.client.GetCurrentPadding() }.unwrap_or(self.capacity);

        (self.capacity - waiting) as usize * SOUND_CHANNELS
    }

    pub fn write(&self, samples: &[i16]) -> Result<()> {
        let frames = (samples.len() / SOUND_CHANNELS) as u32;

        unsafe {
            let target = self.render.GetBuffer(frames)?.cast::<i16>();
            slice::from_raw_parts_mut(target, frames as usize * SOUND_CHANNELS).copy_from_slice(samples);
            self.render.ReleaseBuffer(frames, 0)
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}
