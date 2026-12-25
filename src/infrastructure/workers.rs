use std::{ffi::c_void, sync::Mutex};

use windows::Win32::System::Threading::{
    CloseThreadpoolWork, CreateThreadpoolWork, PTP_CALLBACK_INSTANCE, PTP_WORK, SubmitThreadpoolWork,
    WaitForThreadpoolWorkCallbacks,
};

type Help<'a> = &'a (dyn Fn() + Sync);

struct Helpers(PTP_WORK);

pub fn share<T: Send>(pieces: impl Iterator<Item = T> + Send, threads: usize, work: impl Fn(T) + Sync) {
    let pieces = Mutex::new(pieces);
    let next = || pieces.lock().ok().and_then(|mut pieces| pieces.next());

    let help = || {
        while let Some(piece) = next() {
            work(piece);
        }
    };

    with_helpers(threads.saturating_sub(1), &help);
}

fn with_helpers(count: usize, help: Help<'_>) {
    let _helpers = (count > 0).then(|| Helpers::called_to(&help, count)).flatten();

    help();
}

impl Helpers {
    fn called_to(help: &Help<'_>, count: usize) -> Option<Helpers> {
        let help = (&raw const *help).cast_mut().cast();
        let helpers = Helpers(unsafe { CreateThreadpoolWork(Some(lend_a_hand), Some(help), None) }.ok()?);

        for _ in 0..count {
            unsafe { SubmitThreadpoolWork(helpers.0) };
        }

        Some(helpers)
    }
}

impl Drop for Helpers {
    fn drop(&mut self) {
        unsafe {
            WaitForThreadpoolWorkCallbacks(self.0, true);
            CloseThreadpoolWork(self.0);
        }
    }
}

unsafe extern "system" fn lend_a_hand(_: PTP_CALLBACK_INSTANCE, help: *mut c_void, _: PTP_WORK) {
    let help = unsafe { *help.cast::<Help<'_>>() };

    help();
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn every_piece_is_done_once_and_before_the_call_returns() {
        for threads in [0, 1, 3, 8] {
            let mut done = vec![0; 1000];
            let count = AtomicUsize::new(0);

            share(done.iter_mut().enumerate(), threads, |(index, piece)| {
                *piece += index;
                count.fetch_add(1, Ordering::Relaxed);
            });

            assert_eq!(count.into_inner(), 1000);
            assert!(done.iter().copied().eq(0..1000), "{threads} threads");
        }
    }

    #[test]
    fn pieces_shared_inside_a_piece_are_all_done() {
        let count = AtomicUsize::new(0);

        share(0..20, 8, |_| {
            share(0..50, 8, |_| {
                count.fetch_add(1, Ordering::Relaxed);
            });
        });

        assert_eq!(count.into_inner(), 1000);
    }
}
