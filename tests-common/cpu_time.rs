//! The CPU time this thread has used, for the tests that put a limit on a
//! cost. Wall-clock time also counts the time the process is held (the disk
//! governor's SIGSTOP) or waits for a busy machine; the thread's CPU time does
//! not. Work done on other threads is not counted: start the timer on the
//! thread that does the work.
//!
//! Off 64-bit Linux the wall clock is used instead.
use std::time::Duration;

pub struct CpuTimer(Duration);

impl CpuTimer {
    pub fn start() -> Self {
        Self(now())
    }

    /// CPU time of this thread since `start`.
    pub fn elapsed(&self) -> Duration {
        now().saturating_sub(self.0)
    }
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn now() -> Duration {
    #[repr(C)]
    struct Timespec {
        sec: i64,
        nsec: i64,
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    // The C library std already links; no crate is added.
    unsafe extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    let mut time = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `time` is a valid, writable `struct timespec` of 64-bit Linux.
    let status = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(status, 0, "clock_gettime");
    Duration::new(time.sec as u64, time.nsec as u32)
}

#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
fn now() -> Duration {
    static ORIGIN: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    ORIGIN.elapsed()
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
#[test]
fn waiting_costs_no_cpu_time_and_working_does() {
    let timer = CpuTimer::start();
    std::thread::sleep(Duration::from_millis(300));
    assert!(timer.elapsed() < Duration::from_millis(100));
    let wall = std::time::Instant::now();
    let timer = CpuTimer::start();
    let mut x = 0u64;
    while timer.elapsed() < Duration::from_millis(20) {
        x = std::hint::black_box(x.wrapping_add(1));
        assert!(wall.elapsed() < Duration::from_secs(600), "no CPU time");
    }
}
