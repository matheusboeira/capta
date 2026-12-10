use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            LibraryLoader::{GetProcAddress, LoadLibraryW},
            Threading::CreateMutexW,
        },
        UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
    },
    core::{PCSTR, PCWSTR, Result, w},
};

const SINGLE_INSTANCE_NAME: PCWSTR = w!("Local\\capta.single-instance");
const SET_PREFERRED_APP_MODE: PCSTR = PCSTR(135 as *const u8);
const FLUSH_MENU_THEMES: PCSTR = PCSTR(136 as *const u8);
const FORCE_DARK: i32 = 2;

type Exported = unsafe extern "system" fn() -> isize;
type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
type FlushMenuThemes = unsafe extern "system" fn();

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

pub fn use_dark_menus() {
    let Ok(theme) = (unsafe { LoadLibraryW(w!("uxtheme.dll")) }) else {
        return;
    };

    let exports = unsafe { (GetProcAddress(theme, SET_PREFERRED_APP_MODE), GetProcAddress(theme, FLUSH_MENU_THEMES)) };

    let (Some(set_mode), Some(flush)) = exports else {
        return;
    };

    unsafe {
        let set_mode = std::mem::transmute::<Exported, SetPreferredAppMode>(set_mode);
        let flush = std::mem::transmute::<Exported, FlushMenuThemes>(flush);
        set_mode(FORCE_DARK);
        flush();
    }
}
