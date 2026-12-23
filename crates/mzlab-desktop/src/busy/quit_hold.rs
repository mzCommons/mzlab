//! The decision of the quit guard (`quit_guard.rs`), apart from the window: the library builds without Tauri, so `cargo test` of the workspace runs its
//! tests.

/// Why an exit is held, if it is: the jobs first (their question comes before the drawing's).
#[derive(Debug, PartialEq, Eq)]
pub enum Hold {
    No,
    Jobs,
    Drawing,
}

/// Only a user quit (no exit code) with a window left to ask in is held, and not after the user answered.
pub fn must_hold(
    guard: bool,
    confirmed: bool,
    user_quit: bool,
    windows: usize,
    jobs: usize,
    jobs_ok: bool,
) -> Hold {
    if confirmed || !user_quit || windows == 0 {
        Hold::No
    } else if jobs > 0 && !jobs_ok {
        Hold::Jobs
    } else if guard {
        Hold::Drawing
    } else {
        Hold::No
    }
}

/// The close button of the last window with jobs running: asked while the window is still there. The exit that follows a closed window finds none left
/// to ask in (`must_hold`), so without this the jobs would be lost unasked.
pub fn close_asks(confirmed: bool, windows: usize, jobs: usize, jobs_ok: bool) -> bool {
    windows == 1 && must_hold(false, confirmed, true, windows, jobs, jobs_ok) == Hold::Jobs
}

#[cfg(test)]
#[path = "quit_hold_tests.rs"]
mod tests;
