//! Gives freed memory back to the system once the app rests (Linux). glibc keeps what a thread frees in the arena of that thread, and the index
//! builds run on many threads: with some tens of files open, and also after they are closed, the process held several times what it used. The
//! other systems give the pages back by themselves.

use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Duration;

/// Quiet time before the trim: the builds of a queue follow one another sooner than this, so the whole queue is one trim.
const QUIET: Duration = Duration::from_millis(1500);

/// The last request; 0 when none waits.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// Asks for a trim when nothing else has asked for `QUIET`; returns at once.
pub(crate) fn soon() {
    if cfg!(not(all(target_os = "linux", target_env = "gnu"))) || ASKED.fetch_add(1, SeqCst) > 0 {
        return;
    }
    std::thread::spawn(|| wait(QUIET, trim));
}

/// Waits until no request came for `quiet`, then runs `then`.
fn wait(quiet: Duration, then: impl FnOnce()) {
    loop {
        let seen = ASKED.load(SeqCst);
        std::thread::sleep(quiet);
        if ASKED.compare_exchange(seen, 0, SeqCst, SeqCst).is_ok() {
            return then();
        }
    }
}

fn trim() {
    // SAFETY: `malloc_trim` takes the lock of each arena and only releases pages that hold no allocation
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    use super::*;

    fn resident_mb() -> usize {
        let s = std::fs::read_to_string("/proc/self/status").unwrap();
        let l = s.lines().find(|l| l.starts_with("RssAnon:")).unwrap();
        l.split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<usize>()
            .unwrap()
            / 1024
    }

    /// In a process of its own: the memory of the process is what it measures, and the other tests run beside this one.
    #[test]
    fn a_rest_gives_back_what_another_thread_freed() {
        const ALONE: &str = "MZLAB_TEST_HEAP_REST";
        if std::env::var_os(ALONE).is_none() {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "heap_rest::tests::a_rest_gives_back_what_another_thread_freed",
                ])
                .env(ALONE, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success() && said.contains("1 passed"), "{said}");
            return;
        }
        // blocks under the size glibc maps on its own, with one kept above them: the arena cannot shrink by itself
        let kept = std::thread::spawn(|| {
            let v: Vec<Vec<u8>> = (0..4000).map(|_| vec![1u8; 60_000]).collect();
            let kept = vec![1u8; 1000];
            drop(v);
            kept
        })
        .join()
        .unwrap();
        let before = resident_mb();
        soon();
        soon();
        std::thread::sleep(QUIET * 3);
        let after = resident_mb();
        assert!(before > after + 150, "{before} MB, then {after} MB");
        assert_eq!(ASKED.load(SeqCst), 0);
        assert_eq!(kept.len(), 1000);
    }
}
