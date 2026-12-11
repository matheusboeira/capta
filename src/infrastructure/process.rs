use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            Threading::CreateMutexW,
        },
        UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
    },
    core::{PCWSTR, Result, w},
};

const SINGLE_INSTANCE_NAME: PCWSTR = w!("Local\\capta.single-instance");

pub struct SingleInstance {
    mutex: HANDLE,
}

impl SingleInstance {
    pub fn claim() -> Result<Option<SingleInstance>> {
        let mutex = unsafe { CreateMutexW(None, false, SINGLE_INSTANCE_NAME)? };
        let is_taken = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;

        if is_taken {
            let _ = unsafe { CloseHandle(mutex) };
            return Ok(None);
        }

        Ok(Some(SingleInstance { mutex }))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.mutex) };
    }
}

pub fn use_physical_pixels_and_com() -> Result<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }
}
