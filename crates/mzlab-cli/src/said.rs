//! The warnings, notes and hints a command writes on stderr while it runs. They always reach the terminal; a caller with no terminal (the MCP server)
//! listens and hands them on with the answer.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

pub(crate) type Heard = Arc<Mutex<Vec<String>>>;

thread_local! {
    /// Who listens to the command running on this thread; `idx_cache::carry` passes it on to the workers of a pool.
    static EAR: RefCell<Option<Heard>> = const { RefCell::new(None) };
}

pub(crate) fn ear() -> Option<Heard> {
    EAR.with(|e| e.borrow().clone())
}

pub(crate) fn set(ear: Option<Heard>) {
    EAR.with(|e| *e.borrow_mut() = ear);
}

/// `text` (one or more lines) on stderr, and to the listener.
pub(crate) fn say(text: &str) {
    let text = text.trim_end_matches('\n');
    if text.is_empty() {
        return;
    }
    eprintln!("{text}");
    if let Some(h) = ear() {
        h.lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(notable(text));
    }
}

/// Warns, when `unknown`, that a UV answer is in counts of a scale the file does not give.
pub(crate) fn uv_counts(unknown: bool) {
    if unknown {
        say(mzlab_core::mzmlhead::UV_COUNTS_WARNING);
    }
}

/// The lines of `text` a reader of the result has to know (`warn.file.truncated: ...` is the line of a read in part): progress, recipes and timings are
/// left out.
pub(crate) fn notable(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines()
        .filter(|l| {
            ["warning: ", "note: ", "hint: ", "warn."]
                .iter()
                .any(|k| l.starts_with(k))
        })
        .map(str::to_string)
}

/// What `f` gives, and the lines said while it ran, in order and once each.
pub(crate) fn listen<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let heard = Heard::default();
    let before = ear();
    set(Some(heard.clone()));
    let made = f();
    set(before);
    let mut lines: Vec<String> = Vec::new();
    for l in heard.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        if !lines.contains(&l) {
            lines.push(l);
        }
    }
    (made, lines)
}
