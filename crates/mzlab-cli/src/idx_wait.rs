//! What a long index build says while it runs, and the scratch folders a stopped one leaves. The index of a file of some GB takes minutes: after
//! `QUIET` the build tells the share read on stderr, one line every `QUIET`, so a wait can be told from a hang; a short build says nothing.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const QUIET: Duration = Duration::from_secs(5);

/// The `(done, total)` callback of the index of `name`: its lines go to `say`, the first one after `quiet`. The pass that reads the file ends with a line of
/// its own when something was said, since the write that follows takes its time too.
fn telling<'a>(
    name: &'a str,
    quiet: Duration,
    mut say: impl FnMut(String) + 'a,
) -> impl FnMut(usize, usize) + 'a {
    let (mut last, mut said) = (Instant::now(), false);
    move |done, total| {
        let end = done >= total;
        if (end && !said) || (!end && last.elapsed() < quiet) {
            return;
        }
        (last, said) = (Instant::now(), !end);
        let pct = done as u128 * 100 / total.max(1) as u128;
        let key = if end {
            "note.cli.indexWriting"
        } else {
            "note.cli.indexReading"
        };
        let mut params = vec![("name".into(), name.into())];
        if !end {
            params.push(("pct".into(), pct.to_string()));
        }
        say(crate::error_text::notice_text(key, params));
    }
}

/// `telling` for the file at `path`, on stderr.
pub(crate) fn on_stderr(name: &str) -> impl FnMut(usize, usize) + '_ {
    telling(name, QUIET, |line| eprintln!("{line}"))
}

/// A file read whole for its fingerprint, which says the share read as `telling` does: two such reads come before the first answer from a cached index.
pub(crate) struct Checked<R, F: FnMut(String)> {
    inner: R,
    name: String,
    total: u64,
    done: u64,
    quiet: Duration,
    last: Instant,
    say: F,
}

/// `file` at `path`, told on stderr.
pub(crate) fn checked(file: std::fs::File, path: &Path) -> Checked<std::fs::File, fn(String)> {
    Checked {
        total: file.metadata().map_or(0, |m| m.len()),
        inner: file,
        name: (path.file_name()).map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        done: 0,
        quiet: QUIET,
        last: Instant::now(),
        say: |line| eprintln!("{line}"),
    }
}

impl<R: Read, F: FnMut(String)> Read for Checked<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.done += n as u64;
        if n > 0 && self.last.elapsed() >= self.quiet {
            self.last = Instant::now();
            let pct = (u128::from(self.done) * 100 / u128::from(self.total.max(1))).min(100);
            let params = vec![
                ("name".into(), self.name.clone()),
                ("pct".into(), pct.to_string()),
            ];
            (self.say)(crate::error_text::notice_text(
                "note.cli.fileChecking",
                params,
            ));
        }
        Ok(n)
    }
}

/// The process that made the scratch folder `mzlab-cli-<pid>-<tag>`.
fn maker(name: &str) -> Option<u32> {
    name.strip_prefix("mzlab-cli-")?
        .split_once('-')?
        .0
        .parse()
        .ok()
}

/// Is the process gone? Known on Linux only; elsewhere the age alone decides (`stale`).
fn gone(pid: u32) -> Option<bool> {
    cfg!(target_os = "linux").then(|| !Path::new("/proc").join(pid.to_string()).exists())
}

/// A folder nobody uses any more: its process is gone and nothing was written for 10 minutes, or, where that cannot be asked, for a day.
fn stale(gone: Option<bool>, idle: Duration) -> bool {
    match gone {
        Some(true) => idle > Duration::from_secs(600),
        Some(false) => false,
        None => idle > Duration::from_secs(86_400),
    }
}

/// The time since something was last written in `dir` (none: it cannot be read, so it is left alone).
fn idle(dir: &Path) -> Option<Duration> {
    let of = |p: PathBuf| std::fs::symlink_metadata(p).and_then(|m| m.modified()).ok();
    let newest = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| of(e.path()))
        .chain(of(dir.to_path_buf()))
        .max()?;
    SystemTime::now().duration_since(newest).ok()
}

/// Removes from `temp` the scratch folders of commands stopped halfway (Ctrl-C, a closed terminal): each can hold twice the size of its file.
fn sweep_in(temp: &Path, gone: impl Fn(u32) -> Option<bool>) {
    for e in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        // `file_type` does not follow a link: a link with such a name is never entered
        let ours = e.file_type().is_ok_and(|t| t.is_dir());
        let Some(pid) =
            maker(&e.file_name().to_string_lossy()).filter(|p| ours && *p != std::process::id())
        else {
            continue;
        };
        if idle(&e.path()).is_some_and(|t| stale(gone(pid), t)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// `sweep_in` of the temporary folder, once per process; WASI has no such folder (`temp_dir` panics there).
pub(crate) fn sweep() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if cfg!(target_os = "wasi") {
        return;
    }
    ONCE.call_once(|| sweep_in(&std::env::temp_dir(), gone));
}

#[cfg(test)]
#[path = "idx_wait_tests.rs"]
mod tests;
