//! What is left when the app ends by an error: one line in `crash.txt` beside the settings, for the bug report. Nothing is sent; the page shows the lines
//! in «Report a bug» and the user decides. A line holds the time, the versions, the kind of the running jobs and the place in the
//! code, never a name, a path of the user or a value of the data: the message of a panic can hold them, so only the texts known to be safe are kept.
//! A file `running` says that the app is open: one found at the start means that the last run did not close by itself (killed by the system, out of memory,
//! power cut), which no hook can see.

use std::any::Any;
use std::fs;
use std::io::Write;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "crash.txt";
const RUNNING: &str = "running";
/// Lines kept in the file, the newest last.
const KEEP: usize = 5;

static HERE: OnceLock<Notes> = OnceLock::new();
/// The app is closing: a job that ends meanwhile must not write `running` again.
static CLOSED: AtomicBool = AtomicBool::new(false);

/// The notes of one settings folder.
pub struct Notes {
    dir: PathBuf,
    /// the versions, such as `mzLab X.Y.Z, windows x86_64, web view 143.0`
    about: String,
}

impl Notes {
    pub fn new(dir: &Path, about: &str) -> Self {
        Notes {
            dir: dir.to_path_buf(),
            about: about.to_string(),
        }
    }

    /// The app starts: a `running` left by the last run becomes a note.
    pub fn start(&self) {
        if let Ok(left) = fs::read_to_string(self.dir.join(RUNNING)) {
            self.write(&left);
        }
        self.running("");
    }

    /// Says that the app is open and what it is doing (`jobs`, empty when idle): the line that the next start finds if this run is cut.
    pub fn running(&self, jobs: &str) {
        let line = self.line("the app did not close by itself", jobs);
        let _ = fs::write(self.dir.join(RUNNING), line);
    }

    /// The app closes as it should.
    pub fn closed(&self) {
        let _ = fs::remove_file(self.dir.join(RUNNING));
    }

    pub fn add(&self, what: &str, jobs: &str) {
        self.write(&self.line(what, jobs));
    }

    fn line(&self, what: &str, jobs: &str) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let during = if jobs.is_empty() { "" } else { ", during " };
        format!("{now} {}: {what}{during}{jobs}", self.about)
    }

    fn write(&self, line: &str) {
        let mut all = self.last();
        all.push(line.lines().next().unwrap_or("").to_string());
        let from = all.len().saturating_sub(KEEP);
        if let Ok(mut f) = fs::File::create(self.dir.join(FILE)) {
            let _ = f.write_all((all[from..].join("\n") + "\n").as_bytes());
        }
    }

    /// The notes, the newest last: `<unix seconds> <text>`.
    pub fn last(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join(FILE))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

/// The settings folder is known: from here on an error leaves a note.
pub fn start(dir: &Path, about: &str) {
    HERE.get_or_init(|| Notes::new(dir, about)).start();
}

pub fn running(jobs: &str) {
    if let Some(n) = HERE.get().filter(|_| !CLOSED.load(Ordering::SeqCst)) {
        n.running(jobs);
    }
}

pub fn closed() {
    CLOSED.store(true, Ordering::SeqCst);
    if let Some(n) = HERE.get() {
        n.closed();
    }
}

pub fn add(what: &str) {
    if let Some(n) = HERE.get() {
        n.add(what, &crate::busy::jobs(0).describe());
    }
}

pub fn last() -> Vec<String> {
    HERE.get().map(Notes::last).unwrap_or_default()
}

/// The note of a panic, and its text. The program ends right after: `running` goes, or the next start would tell the same end twice.
pub fn panicked(payload: &(dyn Any + Send), at: Option<&Location>) -> String {
    let text = panic_text(payload, at);
    add(&text);
    closed();
    text
}

fn panic_text(payload: &(dyn Any + Send), at: Option<&Location>) -> String {
    let at = at.map_or("?".into(), |l| {
        format!("{}:{}:{}", place(l.file()), l.line(), l.column())
    });
    match message(payload) {
        Some(m) => format!("the engine stopped at {at} ({m})"),
        None => format!("the engine stopped at {at}"),
    }
}

/// The message when it can hold nothing of the user: a text fixed in the code, or a wrong index of the standard library (two numbers of places in a
/// list). A message built while running can hold a file name or a value: left out, the place in the code says which one it was.
fn message(payload: &(dyn Any + Send)) -> Option<&str> {
    const INDEX: [&str; 4] = [
        "index out of bounds: the len is ",
        "range start index ",
        "range end index ",
        "slice index starts at ",
    ];
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        return s.lines().next();
    }
    let s = payload.downcast_ref::<String>()?;
    INDEX.iter().any(|i| s.starts_with(i)).then_some(s)
}

/// A source path without the folders of the computer that built the program.
fn place(file: &str) -> String {
    let f = file.replace('\\', "/");
    for start in ["crates/", "library/"] {
        if let Some(i) = f.find(start) {
            return f[i..].to_string();
        }
    }
    // a dependency: `<registry>/<crate>-<version>/src/…`
    let parts: Vec<&str> = f.split('/').collect();
    match parts.iter().rposition(|p| *p == "src") {
        Some(i) if i > 0 => parts[i - 1..].join("/"),
        _ => parts.last().unwrap_or(&"?").to_string(),
    }
}

#[cfg(test)]
#[path = "crash_note_tests.rs"]
mod tests;
