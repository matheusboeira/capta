use std::{ffi::c_void, ptr};

use windows::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    },
    core::{Error, HRESULT, Interface, PCSTR, PCWSTR, Result},
};

type Exported = unsafe extern "system" fn() -> isize;

pub struct Library(HMODULE);

unsafe impl Send for Library {}

impl Library {
    pub fn load(name: PCWSTR) -> Option<Library> {
        unsafe { LoadLibraryW(name) }.ok().map(Library)
    }

    pub fn export<T: Copy>(&self, name: PCSTR) -> Option<T> {
        let found: Exported = unsafe { GetProcAddress(self.0, name) }?;

        Some(unsafe { std::mem::transmute_copy::<Exported, T>(&found) })
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        let _ = unsafe { FreeLibrary(self.0) };
    }
}

pub fn made<T: Interface>(make: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<T> {
    let mut raw = ptr::null_mut();
    make(&mut raw).ok()?;

    match raw.is_null() {
        true => Err(Error::empty()),
        false => Ok(unsafe { T::from_raw(raw) }),
    }
}
