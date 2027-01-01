//! How many centroid builds of large profile files are held at once. Each holds memory with its profile points, and the threads of a series would
//! otherwise make one each: a build waits while the others hold the budget of this computer, and one alone always runs. No result depends on it.

#[cfg(not(target_family = "wasm"))]
mod imp {
    use std::cell::Cell;
    use std::sync::{Condvar, Mutex, OnceLock};
    use std::time::Duration;

    /// Nothing waits longer than this: a build that could never get its turn goes on over the budget rather than stop the program.
    const PATIENCE: Duration = Duration::from_secs(600);

    pub(crate) struct Gate {
        used: Mutex<u64>,
        freed: Condvar,
    }

    thread_local! {
        /// Rooms the thread holds: one that holds a room never waits for another, which it might be keeping from itself.
        static MINE: Cell<usize> = const { Cell::new(0) };
    }

    /// A build from this size on is worth returning to the system once it is dropped.
    const LARGE: u64 = 256 << 20;

    static RETURN: OnceLock<fn()> = OnceLock::new();

    /// What the program does after a large build is dropped, to hand the freed pages back (the core calls no allocator itself). The first one stays.
    pub fn after_large_build(f: fn()) {
        let _ = RETURN.set(f);
    }

    /// The memory of one build, given back when it drops.
    pub struct Room {
        gate: &'static Gate,
        bytes: u64,
    }

    impl Gate {
        pub(crate) const fn new() -> Gate {
            Gate {
                used: Mutex::new(0),
                freed: Condvar::new(),
            }
        }

        pub(crate) fn enter(&'static self, bytes: u64, budget: u64) -> Room {
            let mut used = self.used.lock().unwrap_or_else(|e| e.into_inner());
            if MINE.get() == 0 {
                used = self
                    .freed
                    .wait_timeout_while(used, PATIENCE, |u| {
                        *u > 0 && u.saturating_add(bytes) > budget
                    })
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            *used = used.saturating_add(bytes);
            MINE.set(MINE.get() + 1);
            Room { gate: self, bytes }
        }
    }

    impl Drop for Room {
        fn drop(&mut self) {
            // before a waiting build starts: it can use what this one held only once the system has it back
            if self.bytes >= LARGE
                && let Some(f) = RETURN.get()
            {
                f();
            }
            let mut used = self.gate.used.lock().unwrap_or_else(|e| e.into_inner());
            *used = used.saturating_sub(self.bytes);
            MINE.set(MINE.get().saturating_sub(1));
            drop(used);
            self.gate.freed.notify_all();
        }
    }

    /// The room for a build of `bytes`, within the budget of this computer (`budget_auto::native_auto_mb`).
    pub(crate) fn room(bytes: u64) -> Room {
        static GATE: Gate = Gate::new();
        static BUDGET: OnceLock<u64> = OnceLock::new();
        let budget = *BUDGET.get_or_init(|| (crate::budget_auto::native_auto_mb() as u64) << 20);
        GATE.enter(bytes, budget)
    }
}

/// The browser runs one build at a time in each worker, which has its own budget.
#[cfg(target_family = "wasm")]
mod imp {
    pub struct Room;

    /// The memory of the module in the browser never shrinks: nothing to hand back.
    pub fn after_large_build(_: fn()) {}

    pub(crate) fn room(_: u64) -> Room {
        Room
    }
}

pub use imp::after_large_build;
pub(crate) use imp::room;
use imp::Room;

use crate::error::Result;
use crate::idxread::ReadAt;

/// The bytes of a centroid index with the room of its build: both go together, the bytes first (fields drop in this order).
pub(crate) struct Held {
    pub(crate) bytes: Box<dyn ReadAt>,
    pub(crate) _room: Room,
}

impl ReadAt for Held {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.bytes.read_at(off, buf)
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::imp::Gate;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn a_second_large_build_waits_and_a_thread_that_holds_one_does_not() {
        static GATE: Gate = Gate::new();
        static IN: AtomicBool = AtomicBool::new(false);
        let first = GATE.enter(10, 15);
        drop(GATE.enter(10, 15));
        let other = std::thread::spawn(|| {
            let r = GATE.enter(10, 15);
            IN.store(true, Ordering::SeqCst);
            drop(r);
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!IN.load(Ordering::SeqCst));
        drop(first);
        other.join().unwrap();
        assert!(IN.load(Ordering::SeqCst));
    }
}
