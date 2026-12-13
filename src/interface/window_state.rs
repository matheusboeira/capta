use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::WindowsAndMessaging::{
        DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW, PostMessageW, SetWindowLongPtrW, WM_CLOSE, WM_NCDESTROY,
    },
};

#[derive(Clone, Copy)]
pub struct Message {
    pub window: HWND,
    pub id: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
}

pub fn attach<T>(window: HWND, state: T) {
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(Box::new(state)) as isize) };
}

pub fn state_of<'a, T>(window: HWND) -> Option<&'a T> {
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const T;

    unsafe { state.as_ref() }
}

pub fn release_on_destroy<T>(message: Message) {
    if message.id != WM_NCDESTROY {
        return;
    }

    let state = unsafe { GetWindowLongPtrW(message.window, GWLP_USERDATA) } as *mut T;

    unsafe {
        SetWindowLongPtrW(message.window, GWLP_USERDATA, 0);
        drop((!state.is_null()).then(|| Box::from_raw(state)));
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
