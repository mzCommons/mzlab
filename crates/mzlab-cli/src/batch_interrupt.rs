//! Ctrl-C for the process running a batch. Only the CLI entry point installs
//! the handler, so the app and MCP keep control of their own cancellation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();

pub(crate) fn flag() -> Option<Arc<AtomicBool>> {
    STOP.get().cloned()
}

pub(crate) fn stopped() -> bool {
    STOP.get().is_some_and(|s| s.load(Ordering::SeqCst))
}

#[cfg(any(unix, windows))]
extern "C" fn interrupt(_: libc::c_int) {
    // The flag is initialized before registration. No allocation, I/O or locks here.
    if let Some(stop) = STOP.get() {
        stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(any(unix, windows))]
pub(super) fn install(args: &[String]) -> bool {
    let words = crate::idx_cache::hoist(args);
    if crate::cmd::find(&words)
        .is_none_or(|(entry, _)| !matches!(entry.name, "flow batch" | "flow sweep" | "flow queue"))
    {
        return true;
    }
    STOP.get_or_init(Arc::default);
    // SAFETY: the C callback and its flag live for this single-command process.
    let old = unsafe { libc::signal(libc::SIGINT, interrupt as *const () as libc::sighandler_t) };
    #[cfg(windows)]
    let failed = libc::SIG_ERR as libc::sighandler_t;
    #[cfg(unix)]
    let failed = libc::SIG_ERR;
    old != failed
}

#[cfg(not(any(unix, windows)))]
pub(super) fn install(_: &[String]) -> bool {
    true
}
