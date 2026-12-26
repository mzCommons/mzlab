//! Keeps the computer from idle sleep while a long job runs (`busy.rs` counts the jobs): `Awake::step` takes the system hold when the count goes above 0 and
//! drops it when it returns to 0, so the hold never outlives the last job, whichever way that job ended. The display is never kept on.

/// What a system gives for staying awake. `take` and `release` are called from the one thread that owns the `Awake`.
pub trait Hold {
    /// True when the system accepted the hold.
    fn take(&mut self) -> bool;
    fn release(&mut self);
}

/// The state of the hold between two looks at the job count.
pub struct Awake<H: Hold> {
    hold: H,
    held: bool,
    /// the refusal of these jobs was already told
    told: bool,
}

/// What a step did, for the app log.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Taken,
    Refused,
    Released,
}

impl<H: Hold> Awake<H> {
    pub fn new(hold: H) -> Self {
        Awake {
            hold,
            held: false,
            told: false,
        }
    }

    pub fn held(&self) -> bool {
        self.held
    }

    /// Looks at the number of jobs running now. A refused hold is asked again at the next look, and told once.
    pub fn step(&mut self, jobs: usize) -> Option<Change> {
        if jobs == 0 {
            self.told = false;
        }
        match (jobs > 0, self.held) {
            (true, false) if self.hold.take() => {
                self.held = true;
                Some(Change::Taken)
            }
            (true, false) => (!std::mem::replace(&mut self.told, true)).then_some(Change::Refused),
            (false, true) => {
                self.hold.release();
                self.held = false;
                Some(Change::Released)
            }
            _ => None,
        }
    }
}

impl<H: Hold> Drop for Awake<H> {
    fn drop(&mut self) {
        if self.held {
            self.hold.release();
        }
    }
}

#[cfg(windows)]
mod os {
    // `SetThreadExecutionState` holds for the calling thread: the watcher thread lives as long as the app
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;

    #[derive(Default)]
    pub struct System(());

    impl super::Hold for System {
        fn take(&mut self) -> bool {
            // SAFETY: a plain call with flag values; it reads no memory of ours
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) != 0 }
        }
        fn release(&mut self) {
            // SAFETY: as above; ES_CONTINUOUS alone clears the request
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(target_os = "macos")]
mod os {
    use std::ffi::{c_char, c_void};

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMAssertionCreateWithName(
            kind: *const c_void,
            level: u32,
            name: *const c_void,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(
            alloc: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> *const c_void;
        fn CFRelease(any: *const c_void);
    }
    const UTF8: u32 = 0x0800_0100;
    const LEVEL_ON: u32 = 255;

    /// `PreventUserIdleSystemSleep`: the system does not idle-sleep, the display may (what `pmset -g assertions` shows while a job runs).
    #[derive(Default)]
    pub struct System(Option<u32>);

    impl super::Hold for System {
        fn take(&mut self) -> bool {
            // SAFETY: both strings are NUL-ended literals and released after the call; `id` is a local the call fills
            unsafe {
                let kind = CFStringCreateWithCString(
                    std::ptr::null(),
                    c"PreventUserIdleSystemSleep".as_ptr(),
                    UTF8,
                );
                let name = CFStringCreateWithCString(
                    std::ptr::null(),
                    c"mzLab: a job is running".as_ptr(),
                    UTF8,
                );
                let mut id = 0u32;
                let ok = !kind.is_null()
                    && !name.is_null()
                    && IOPMAssertionCreateWithName(kind, LEVEL_ON, name, &mut id) == 0;
                for s in [kind, name] {
                    if !s.is_null() {
                        CFRelease(s);
                    }
                }
                self.0 = ok.then_some(id);
                ok
            }
        }
        fn release(&mut self) {
            if let Some(id) = self.0.take() {
                // SAFETY: `id` is the one `take` got from the system
                unsafe { IOPMAssertionRelease(id) };
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
#[path = "awake_linux.rs"]
mod os;

pub use os::System;

/// The hold of this system (the thread that calls it must be the one that keeps the `Awake`).
pub fn system() -> Awake<System> {
    Awake::new(System::default())
}

#[cfg(test)]
#[path = "awake_tests.rs"]
mod tests;
