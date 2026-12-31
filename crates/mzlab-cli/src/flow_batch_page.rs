//! `flow batch` for the Flow page of the desktop app: the files, options and libraries come from the page instead of the command line, the events of the
//! steps go to the page, and Cancel is a flag. The groups, the runs and the bytes written are those of the command.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mzlab_core::flow::auto::{Facts, Options, Skipped};
use mzlab_core::flow::Room;
use mzlab_core::{error::intern, Error, Result};

/// The spectra of a saved run for a search with a new library (`flow report --lib`), made again from the indexes the app holds.
pub use super::super::flow_report_libraries::packed_rows as library_rows;

/// Told every `flowlive/1` event: the id of the group and the event as one line.
pub type Tell = Box<dyn Fn(&str, &str) + Send + Sync>;

/// How the page follows a batch and stops it.
pub struct Host {
    pub stop: Arc<AtomicBool>,
    pub tell: Tell,
}

impl Host {
    pub(super) fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

/// What the page asks for. `files` has each file with its facts: the name of the page is the name of the run, the path may have another one.
pub struct Request {
    pub files: Vec<(PathBuf, Facts)>,
    pub unreadable: Vec<Skipped>,
    pub opts: Options,
    /// The library files; the name of each is the one the plan gives it.
    pub libs: Vec<PathBuf>,
    /// The suspect lists, as the libraries.
    pub suspects: Vec<PathBuf>,
    /// The regulatory lists, as the libraries: the package first.
    pub lists: Vec<PathBuf>,
    /// The group and the file of each plan the user made (`--plan`).
    pub plans: Vec<(String, PathBuf)>,
    /// The output folders of other runs, whose finished steps count as done.
    pub lent: Vec<PathBuf>,
    pub out: PathBuf,
}

/// The memory of one job and how many run at once when nothing is set by hand.
pub fn room() -> Room {
    let workers = crate::flow::live::default_workers();
    Room {
        budget_mb: super::share_mb(workers),
        workers,
    }
}

/// Runs the batch in `out` and answers the `flowbatch/1` document. A group that failed or was stopped is in the document, not an error.
pub fn run(mut q: Request, host: Host) -> Result<String> {
    // the facts of the page may lack the hash of the source; the record of the run needs it
    for (path, f) in &mut q.files {
        if let Ok((bytes, sha)) = crate::flow_set::digest_for(path, false) {
            (f.bytes, f.sha256) = (Some(bytes), sha);
        }
    }
    let mut a = super::args_of(vec![
        "page".into(),
        "--out".into(),
        q.out.display().to_string(),
    ])
    .map_err(|m| Error::new("err.cli.usage").with("message", m))?;
    // `run_with` reads the libraries again from their files
    q.opts.libraries.clear();
    q.opts.suspects.clear();
    q.opts.lists.clear();
    (a.opts, a.plans) = (q.opts, q.plans);
    (a.libs, a.suspects, a.lists) = (q.libs, q.suspects, q.lists);
    (a.json, a.host, a.lent) = (true, Some(host), q.lent);
    let o = super::run_with(a, q.files, q.unreadable);
    if let Some(f) = o.error.filter(|_| o.stdout.is_empty()) {
        let mut e = Error::new(intern(&f.key));
        for (k, v) in f.params {
            e = e.with(intern(&k), v);
        }
        return Err(e);
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
