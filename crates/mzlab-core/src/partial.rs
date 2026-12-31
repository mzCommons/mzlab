//! The unfinished files of this process (`.part`, `.tmp`): each is noted while it is being written, so that a process that is told to end
//! (Ctrl-C, a closed terminal, the app closing) can take them away. A file is noted by its temporary name only, never by the final one.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

#[cfg(test)]
#[path = "partial_tests.rs"]
mod tests;

static LIVE: Registry = Registry::new();

struct Registry(Mutex<State>);

struct State {
    paths: Vec<(u64, PathBuf)>,
    next: u64,
    /// The process is ending: nothing more is made or renamed.
    closed: bool,
}

impl Registry {
    const fn new() -> Registry {
        Registry(Mutex::new(State {
            paths: Vec::new(),
            next: 0,
            closed: false,
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The state while the process goes on; a thread that comes after `remove_all` waits here for the end.
    fn open(&self) -> MutexGuard<'_, State> {
        loop {
            let s = self.state();
            if !s.closed {
                return s;
            }
            drop(s);
            std::thread::park();
        }
    }

    fn remove_all(&self) {
        let mut s = self.state();
        s.closed = true;
        for (_, p) in s.paths.drain(..) {
            // a folder goes only when it is empty
            if std::fs::remove_file(&p).is_err() {
                let _ = std::fs::remove_dir(&p);
            }
        }
    }
}

impl State {
    fn note(&mut self, path: &Path) -> u64 {
        self.next += 1;
        // absolute: the clean-up must find it whatever the working folder is then
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.paths.push((self.next, path));
        self.next
    }
}

/// A noted file; dropped when it has been renamed or removed. Dropping removes nothing.
#[must_use = "the file is noted only while this value lives"]
pub struct Partial(u64);

impl Drop for Partial {
    fn drop(&mut self) {
        LIVE.state().paths.retain(|(id, _)| *id != self.0);
    }
}

/// Notes `path`, a temporary name that only this process writes (it carries the process number), before or after it is made.
pub fn track(path: &Path) -> Partial {
    Partial(LIVE.open().note(path))
}

/// `make` creates `path`, which must not exist yet (`create_new`), and the file is noted only when this process made it.
pub fn create<T, E>(path: &Path, make: impl FnOnce() -> Result<T, E>) -> Result<(T, Partial), E> {
    let mut s = LIVE.open();
    let made = make()?;
    let id = s.note(path);
    drop(s);
    Ok((made, Partial(id)))
}

/// Runs a short step (the rename of a finished part) that the clean-up must not cut in half.
pub fn settle<T>(step: impl FnOnce() -> T) -> T {
    let _s = LIVE.open();
    step()
}

/// Removes every noted file. Only for a process that is ending: from here on `track`, `create` and `settle` never return.
pub fn remove_all() {
    LIVE.remove_all();
}
