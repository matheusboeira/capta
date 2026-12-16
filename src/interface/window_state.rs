use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            DefWindowProcW, GWLP_USERDATA, GWLP_WNDPROC, GetWindowLongPtrW, PostMessageW, RegisterClassExW,
            SetWindowLongPtrW, WM_CLOSE, WM_NCDESTROY, WNDCLASSEXW,
        },
    },
    core::{Error, Result},
};

pub type Procedure = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[derive(Clone, Copy)]
pub struct Message {
    pub window: HWND,
    pub id: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
}

pub fn register_class(class: WNDCLASSEXW) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        hInstance: unsafe { GetModuleHandleW(None)?.into() },
        ..class
    };

    match unsafe { RegisterClassExW(&class) } {
        0 => Err(Error::from_thread()),
        _ => Ok(()),
    }
}

pub fn attach<T>(window: HWND, state: T) {
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(Box::new(state)) as isize) };
}

pub fn detach<T>(window: HWND) -> Option<T> {
    let state = unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) } as *mut T;

    (!state.is_null()).then(|| *unsafe { Box::from_raw(state) })
}

pub fn become_window_of<T>(window: HWND, state: T, procedure: Procedure) {
    unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, procedure as usize as isize) };
    attach(window, state);
}

pub fn state_of<'a, T>(window: HWND) -> Option<&'a T> {
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const T;

    unsafe { state.as_ref() }
}

pub fn release_on_destroy<T>(message: Message) {
    if message.id == WM_NCDESTROY {
        drop(detach::<T>(message.window));
    }
}

pub fn dispatch<T>(message: Message, handle: impl FnOnce(&T) -> Option<LRESULT>) -> LRESULT {
    release_on_destroy::<T>(message);
    let handled = state_of::<T>(message.window).and_then(handle);

    handled.unwrap_or_else(|| default_handling(message))
}

pub fn default_handling(message: Message) -> LRESULT {
    unsafe { DefWindowProcW(message.window, message.id, message.wparam, message.lparam) }
}

pub fn close(window: HWND) {
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}
