use std::rc::Rc;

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
    keep(window, Rc::new(state));
}

fn keep<T>(window: HWND, state: Rc<T>) {
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Rc::into_raw(state) as isize) };
}

pub fn detach<T>(window: HWND) -> Option<T> {
    let state = taken_from::<T>(window)?;

    Rc::try_unwrap(state).map_err(|still_answering| keep(window, still_answering)).ok()
}

fn taken_from<T>(window: HWND) -> Option<Rc<T>> {
    let state = unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) } as *const T;

    (!state.is_null()).then(|| unsafe { Rc::from_raw(state) })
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
        drop(taken_from::<T>(message.window));
    }
}

pub fn dispatch<T>(message: Message, handle: impl FnOnce(&T) -> Option<LRESULT>) -> LRESULT {
    release_on_destroy::<T>(message);
    let handled = held_state_of::<T>(message.window).as_deref().and_then(handle);

    handled.unwrap_or_else(|| default_handling(message))
}

fn held_state_of<T>(window: HWND) -> Option<Rc<T>> {
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const T;

    (!state.is_null()).then(|| unsafe {
        Rc::increment_strong_count(state);

        Rc::from_raw(state)
    })
}

pub fn default_handling(message: Message) -> LRESULT {
    unsafe { DefWindowProcW(message.window, message.id, message.wparam, message.lparam) }
}

pub fn close(window: HWND) {
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
        },
        core::{PCWSTR, w},
    };

    use super::*;

    const CLASS: PCWSTR = w!("capta.test.watched");
    const CLOSE_WHILE_ANSWERING: u32 = WM_APP;
    const DETACH_WHILE_ANSWERING: u32 = WM_APP + 1;

    struct Watched(Rc<Cell<bool>>);

    impl Drop for Watched {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    unsafe extern "system" fn watched_proc(window: HWND, id: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        dispatch(Message { window, id, wparam, lparam }, |watched: &Watched| {
            let is_gone = Rc::clone(&watched.0);

            if id == DETACH_WHILE_ANSWERING {
                return Some(LRESULT(detach::<Watched>(window).is_some().into()));
            }

            (id == CLOSE_WHILE_ANSWERING).then(|| {
                unsafe { DestroyWindow(window) }.unwrap();

                LRESULT(is_gone.get().into())
            })
        })
    }

    fn watched_window() -> (HWND, Rc<Cell<bool>>) {
        let _ = register_class(WNDCLASSEXW {
            lpfnWndProc: Some(watched_proc),
            lpszClassName: CLASS,
            ..Default::default()
        });
        let (style, extended) = (WINDOW_STYLE::default(), WINDOW_EX_STYLE::default());
        let parent = Some(HWND_MESSAGE);
        let window =
            unsafe { CreateWindowExW(extended, CLASS, w!(""), style, 0, 0, 0, 0, parent, None, None, None) }.unwrap();
        let is_gone = Rc::new(Cell::new(false));
        attach(window, Watched(Rc::clone(&is_gone)));

        (window, is_gone)
    }

    #[test]
    fn a_window_closed_while_it_answers_keeps_its_state_until_the_answer_and_no_longer() {
        let (window, is_gone) = watched_window();

        let was_gone_while_answering = unsafe { SendMessageW(window, CLOSE_WHILE_ANSWERING, None, None) };

        assert_eq!((was_gone_while_answering, is_gone.get()), (LRESULT(0), true));
    }

    #[test]
    fn a_state_leaves_its_window_only_when_no_answer_is_using_it() {
        let (window, is_gone) = watched_window();

        let has_left_while_answering = unsafe { SendMessageW(window, DETACH_WHILE_ANSWERING, None, None) };

        assert_eq!((has_left_while_answering, is_gone.get()), (LRESULT(0), false));
        assert!(state_of::<Watched>(window).is_some());
        assert!(detach::<Watched>(window).is_some() && state_of::<Watched>(window).is_none());

        unsafe { DestroyWindow(window) }.unwrap();
    }
}
