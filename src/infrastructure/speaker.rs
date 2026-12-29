use std::slice;

use windows::{
    Win32::{
        Media::Audio::{
            AUDCLNT_SHAREMODE_SHARED, IAudioClient2, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator,
            MMDeviceEnumerator, eConsole, eRender,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::Result,
};

use super::sound_capture::{CONVERTS, id_of, sound_format};
use crate::domain::sound::{SOUND_CHANNELS, UNITS_PER_SECOND};

const BUFFERED: i64 = UNITS_PER_SECOND as i64 / 4;

pub struct Speaker {
    device: String,
    client: IAudioClient2,
    render: IAudioRenderClient,
    capacity: u32,
}

impl Speaker {
    pub fn open() -> Result<Speaker> {
        let device = default_device()?;

        unsafe {
            let client: IAudioClient2 = device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, CONVERTS, BUFFERED, 0, &sound_format(), None)?;
            let (render, capacity) = (client.GetService()?, client.GetBufferSize()?);

            Ok(Speaker { device: id_of(&device), client, render, capacity })
        }
    }

    pub fn is_ready_again(&self) -> bool {
        let is_the_default = default_device().is_ok_and(|device| id_of(&device) == self.device);

        is_the_default && unsafe { self.client.Reset() }.is_ok()
    }

    pub fn start(&self) -> Result<()> {
        unsafe { self.client.Start() }
    }

    pub fn stop(&self) {
        let _ = unsafe { self.client.Stop() };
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
        self.stop();
    }
}

fn default_device() -> Result<IMMDevice> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;

        devices.GetDefaultAudioEndpoint(eRender, eConsole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    #[test]
    #[ignore]
    fn a_kept_speaker_forgets_what_it_had_to_play_and_is_let_go_when_another_is_the_default() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut speaker = Speaker::open().unwrap();
        let room = speaker.room();
        speaker.write(&vec![0; room]).unwrap();
        speaker.start().unwrap();
        speaker.stop();

        assert!(speaker.room() < room);
        assert!(speaker.is_ready_again());
        assert_eq!(speaker.room(), room);

        speaker.device.push_str(" of before");
        assert!(!speaker.is_ready_again());
    }
}
