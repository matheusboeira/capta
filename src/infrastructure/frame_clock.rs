use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        System::Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
            TIMER_ALL_ACCESS, WaitForSingleObject,
        },
    },
    core::{PCWSTR, Result},
};

const NANOSECONDS_PER_UNIT: u128 = 100;
const ONCE: i32 = 0;

pub struct FrameClock {
    timer: HANDLE,
    is_over: Arc<AtomicBool>,
    waiting: Option<JoinHandle<()>>,
}

impl FrameClock {
    pub fn start(ring: impl Fn() + Send + 'static) -> Result<FrameClock> {
        let timer = fine_timer()?;
        let is_over = Arc::new(AtomicBool::new(false));
        let (watched, is_stopped) = (timer.0 as isize, Arc::clone(&is_over));

        let waiting = thread::spawn(move || {
            while has_rung(HANDLE(watched as _)) && !is_stopped.load(Ordering::Relaxed) {
                ring();
            }
        });

        Ok(FrameClock { timer, is_over, waiting: Some(waiting) })
    }

    pub fn ring_in(&self, wait: Duration) {
        let from_now = -((wait.as_nanos() / NANOSECONDS_PER_UNIT) as i64);
        let _ = unsafe { SetWaitableTimer(self.timer, &from_now, ONCE, None, None, false) };
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
        self.ring_in(Duration::ZERO);
        let _ = self.waiting.take().map(JoinHandle::join);
        let _ = unsafe { CloseHandle(self.timer) };
    }
}

fn fine_timer() -> Result<HANDLE> {
    unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }
}

fn has_rung(timer: HANDLE) -> bool {
    unsafe { WaitForSingleObject(timer, INFINITE) == WAIT_OBJECT_0 }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Instant};

    use super::*;

    const LONGEST_WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn it_rings_once_for_each_time_asked_and_never_before_the_wait() {
        let (rung, rings) = mpsc::channel();
        let clock = FrameClock::start(move || _ = rung.send(Instant::now())).unwrap();

        for wait in [Duration::from_millis(16), Duration::ZERO] {
            let asked_at = Instant::now();
            clock.ring_in(wait);

            let rang_at = rings.recv_timeout(LONGEST_WAIT).unwrap();

            assert!(rang_at - asked_at + Duration::from_millis(1) >= wait);
        }

        assert!(rings.recv_timeout(Duration::from_millis(50)).is_err());
    }

    #[test]
    fn it_stops_without_ringing_again() {
        let (rung, rings) = mpsc::channel();
        let clock = FrameClock::start(move || _ = rung.send(())).unwrap();
        clock.ring_in(Duration::from_secs(60));
        drop(clock);

        assert!(rings.recv().is_err());
    }
}
