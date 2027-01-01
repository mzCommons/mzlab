//! The opt-in index cache (`--cache DIR`, `MZLAB_CACHE`): a `.mzidx` built once is kept under the SHA-256 of its file, the sample, the index format
//! and the engine version, and handed to the next call that asks the same question. Nothing is written where it was not asked. Native only: the site
//! keeps its indexes in OPFS.

use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::Head;

#[path = "idx_trim.rs"]
mod cap;
#[path = "idx_sum.rs"]
mod sum;

/// The cache of the running command and the stderr lines it has to report (the outcome carries them: `index reused` is evidence, not a log).
#[derive(Clone)]
pub(crate) struct Ctx {
    dir: PathBuf,
    notes: Arc<Mutex<Vec<String>>>,
}

thread_local! {
    /// The context of the command running on this thread; the pools of `par.rs` pass it on to their workers.
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

pub(crate) fn set(ctx: Option<Ctx>) {
    CTX.with(|c| *c.borrow_mut() = ctx);
}

pub(crate) fn ctx() -> Option<Ctx> {
    CTX.with(|c| c.borrow().clone())
}

pub(crate) fn dir() -> Option<PathBuf> {
    ctx().map(|c| c.dir)
}

thread_local! {
    static JOINING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `job` with every index it builds made on the joined windows of a file whose isolation window moves at every mobility scan
/// (`Reader::join_moving_windows`): for a caller that asks what a file holds and not its scans. Never with a cache, which keeps the scans of the file.
pub(crate) fn joining<R>(job: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            JOINING.set(self.0);
        }
    }
    let _back = Back(JOINING.replace(dir().is_none()));
    job()
}

/// Whether an index is built on the joined windows (`joining`).
pub(crate) fn joins() -> bool {
    JOINING.get()
}

/// `f` for a thread of a pool: it runs there with the cache of the thread that called `carry`.
pub(crate) fn carry<T>(f: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let (c, l) = (ctx(), crate::flow_out::limit::current());
    let asked = crate::functions_opt::current();
    let off = crate::lock_mass_opt::current();
    let ear = crate::said::ear();
    move || {
        set(c);
        crate::said::set(ear);
        crate::flow_out::limit::set(l);
        crate::functions_opt::set(asked);
        crate::lock_mass_opt::set(off);
        f()
    }
}

/// The index of (`path`, `label`) at `idx`, through the cache when there is one; a cache that cannot be used is reported and skipped.
pub(crate) fn through(path: &Path, label: &str, idx: &Path, budget: usize) -> Result<()> {
    crate::idx_wait::sweep();
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let build = || {
        let mut told = crate::idx_wait::on_stderr(&name);
        crate::flow_pace::build_index_with(path, label, idx, budget, &mut told, &None).map(|_| ())
    };
    match dir() {
        Some(d) => make(&d, path, label, idx, false, build).map(|_| ()),
        None => crate::flow_out::limit::guard().and_then(|_| build()),
    }?;
    // the entry of the cache keeps the automatic reading: the correction goes into this call's copy
    crate::functions_opt::apply(path, idx)
}

fn note(line: String) {
    match ctx() {
        Some(c) => c.notes.lock().unwrap_or_else(|e| e.into_inner()).push(line),
        None => crate::said::say(&line),
    }
}

/// The lines noted since the cache was set, for the stderr of the outcome.
pub(crate) fn take_notes() -> String {
    ctx().map_or(String::new(), |c| {
        let mut n = c.notes.lock().unwrap_or_else(|e| e.into_inner());
        n.drain(..).map(|l| l + "\n").collect()
    })
}

/// The global flags of the command `name`: `db normative` has its own `--cache` (sources folder), keeps it and never sets the index cache.
pub(crate) fn start(name: &str, args: &mut Vec<String>) -> std::result::Result<(), String> {
    if name.starts_with("db normative") {
        set(None);
    } else {
        take_flag(args)?;
    }
    crate::flow_out::limit::start(name, args)
}

/// Takes `--cache DIR` out of `args` and sets the cache of this thread: the flag, else `MZLAB_CACHE`, else none.
pub(crate) fn take_flag(args: &mut Vec<String>) -> std::result::Result<(), String> {
    let mut found = None;
    while let Some(i) = args.iter().position(|a| a == "--cache") {
        let v = args
            .get(i + 1)
            .filter(|v| !v.starts_with("--"))
            .ok_or("--cache needs a folder")?
            .clone();
        args.drain(i..i + 2);
        if found.is_some() {
            return Err("--cache is given twice: it takes one value".into());
        }
        found = Some(store::folder(&v)?);
    }
    let env = match std::env::var_os("MZLAB_CACHE").filter(|v| !v.is_empty()) {
        Some(v) => Some(store::folder(&v.to_string_lossy())?),
        None => None,
    };
    let dir = found.or(env);
    if dir.is_some() {
        cap::cap()?;
    }
    set(dir.map(|dir| Ctx {
        dir,
        notes: Arc::default(),
    }));
    Ok(())
}

/// The global flags written before the command name (`--json`, `--cache DIR`, `--max-runtime TIME`) move to just after it, where every command reads them: the answer is
/// the one the same flags after the command give. Anything else is returned as it is.
pub(crate) fn hoist(args: &[String]) -> Vec<String> {
    let (mut globals, mut i) = (Vec::new(), 0);
    while i < args.len() {
        match args[i].as_str() {
            "--json" => i += 1,
            "--cache" | "--max-runtime" | "--function" | "--lock-mass"
                if args.get(i + 1).is_some_and(|v| !v.starts_with("--")) =>
            {
                i += 2
            }
            _ => break,
        }
        globals.extend(args[globals.len()..i].iter().cloned());
    }
    let rest = &args[i..];
    if globals.is_empty() || rest.is_empty() {
        return args.to_vec();
    }
    // an unknown command keeps the flags after it, so its error is still the JSON one under --json
    let n = crate::cmd::find(rest).map_or(rest.len(), |(_, n)| n);
    let mut v = rest[..n].to_vec();
    v.extend(globals);
    v.extend(rest[n..].iter().cloned());
    v
}

/// What the cache did for one index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Entry {
    pub reused: bool,
    /// The entry's file name in the cache folder.
    pub key: String,
    pub sha256: String,
}

fn cache_error(what: &str, dir: &Path, e: impl std::fmt::Display) -> Error {
    Error::new("err.run.output").with("detail", format!("cache {}: {what}: {e}", dir.display()))
}

thread_local! {
    /// The hash a caller took a moment ago for `path` and has not let go of: `sha_of` of that call hands it back instead of reading the file again.
    static TAKEN: std::cell::RefCell<Option<(PathBuf, String)>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with `sha` as the SHA-256 of `path` that `sha_of` hands back: the caller took it at the start of this very call, so an entry is still named by a hash taken now.
pub(crate) fn with_taken<T>(path: &Path, sha: String, f: impl FnOnce() -> T) -> T {
    TAKEN.with(|t| *t.borrow_mut() = Some((path.to_path_buf(), sha)));
    let r = f();
    TAKEN.with(|t| *t.borrow_mut() = None);
    r
}

/// The SHA-256 of the dataset at `path`, always read from the file: an entry is only ever named by a hash that was taken now (the SHA-1 comes with it in the same read).
pub(crate) fn sha_of(path: &Path) -> Result<String> {
    let taken = TAKEN.with(|t| {
        t.borrow()
            .as_ref()
            .filter(|(p, _)| p == path)
            .map(|(_, s)| s.clone())
    });
    match taken {
        Some(sha) => Ok(sha),
        None => crate::flow_set::digest_for(path, true).map(|(_, sha)| sha),
    }
}

static TMP_N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A scratch name in `dir` that no other thread or process uses.
fn tmp_in(dir: &Path) -> PathBuf {
    let k = TMP_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    dir.join(format!(".tmp-{}-{k}", std::process::id()))
}

/// Removes the `.tmp-*` files a crashed call left (older than an hour: a live writer's file is younger).
fn sweep(dir: &Path) {
    let old = std::time::Duration::from_secs(3600);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let stale = e.file_name().to_string_lossy().starts_with(".tmp-")
            && e.metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > old));
        if stale {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The checksum file of an entry: a hash of the entry's bytes (`idx_sum.rs`), so a body damaged without changing its length is found before use.
pub(crate) fn sum_of(entry: &Path) -> PathBuf {
    entry.with_extension("mzidx.sum")
}

/// `idx` copied to `entry` with its checksum, each renamed into place whole so that no reader sees half of either.
pub(crate) fn keep(dir: &Path, idx: &Path, entry: &Path) -> std::io::Result<()> {
    sweep(dir);
    let (tmp, tmp_sum) = (tmp_in(dir), tmp_in(dir));
    let _held = [&tmp, &tmp_sum].map(|p| mzlab_core::partial::track(p));
    let made = std::fs::copy(idx, &tmp)
        .and_then(|_| sum::sum(File::open(&tmp)?))
        .and_then(|sum| std::fs::write(&tmp_sum, sum))
        .and_then(|_| std::fs::rename(&tmp_sum, sum_of(entry)))
        .and_then(|_| std::fs::rename(&tmp, entry));
    if made.is_err() {
        let _ = (std::fs::remove_file(&tmp), std::fs::remove_file(&tmp_sum));
    }
    made
}

/// `sound_as` for a caller that has no better name than the entry's own.
pub(crate) fn is_sound(entry: &Path) -> bool {
    sound_as(entry, entry)
}

/// Is `entry` a whole index matching `want` with a readable header? A long check is told under the name of `file`.
fn sound_with(entry: &Path, want: &str, file: &Path) -> bool {
    let Ok(mut f) = File::open(entry) else {
        return false;
    };
    let Ok(size) = f.metadata().map(|m| m.len()) else {
        return false;
    };
    let whole = f
        .try_clone()
        .and_then(|g| sum::holds(crate::idx_wait::checked(g, file), want));
    whole.unwrap_or(false) && Head::read(&mut f, size).is_ok()
}

/// Is `entry` a whole index of this program: its bytes are the ones its checksum file recorded and its header reads?
/// A long check is told under the name of `file`.
fn sound_as(entry: &Path, file: &Path) -> bool {
    let Ok(want) = std::fs::read_to_string(sum_of(entry)) else {
        return false;
    };
    sound_with(entry, &want, file)
}

/// The entry name of the dataset of SHA-256 `sha` and sample `label`: file, sample, index format and program version, and the m/z left as measured (`--lock-mass off`).
pub(crate) fn key_of(sha: &str, label: &str) -> String {
    let measured = match crate::lock_mass_opt::current() {
        Some(_) => "-measured",
        None => "",
    };
    format!(
        "{sha}-{}{measured}-f{}-e{}.mzidx",
        &sha256_hex(label.as_bytes())[..12],
        mzlab_core::idx_newer::VERSION_MAX,
        env!("CARGO_PKG_VERSION")
    )
}

/// A sound `entry` copied to `idx` (a copy, never a link: whatever writes `idx` must not reach the entry); false when it is damaged.
/// Copies first and verifies the private `idx` copy so a concurrent writer cannot swap corrupt bytes between check and copy.
fn reuse(entry: &Path, idx: &Path, name: &str) -> bool {
    let _ = std::fs::remove_file(idx);
    let Ok(want) = std::fs::read_to_string(sum_of(entry)) else {
        return false;
    };
    if !entry.is_file() || std::fs::copy(entry, idx).is_err() {
        let _ = std::fs::remove_file(idx);
        return false;
    }
    if !sound_with(idx, &want, Path::new(name)) {
        let _ = std::fs::remove_file(idx);
        return false;
    }
    cap::touch(entry);
    note(format!("index reused: {name}"));
    true
}

/// The index the app kept for the mzML `path` (`store::app_entry`) copied to `idx` and written as `entry`, so that the next call is a hit.
fn from_app(dir: &Path, path: &Path, idx: &Path, entry: &Path) -> bool {
    let Some(from) = store::app_entry(dir, path) else {
        return false;
    };
    let _ = std::fs::remove_file(idx);
    // a correction made in the app stays in the app: an entry holds the automatic reading
    let taken = std::fs::copy(from, idx).is_ok()
        && crate::functions_opt::write(idx, &[]).is_ok()
        && keep(dir, idx, entry).is_ok();
    if taken {
        say_kept(dir, path, idx, entry);
    }
    taken
}

/// What the app's index says of a file read in part, said by this call and written beside `entry` for the next one: no build says it here.
fn say_kept(dir: &Path, path: &Path, idx: &Path, entry: &Path) {
    let lost = std::fs::File::open(idx).ok().and_then(|f| {
        let len = f.metadata().ok()?.len();
        let ix = mzlab_core::idxread::Index::open_lean(f, len).ok()?;
        crate::partial_read::from_note(ix.source.get("lost")?)
    });
    // a record that cannot be written only costs the next call a rebuild
    let _ = record(dir, entry, &crate::partial_read::to_text(lost.as_ref()));
    if let Some(p) = lost {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        crate::partial_read::restore(p, &name, crate::flow_pace::reads_as_mzml(path));
    }
}

/// What the cache of `dir` holds for (`path`, `label`), building and writing nothing: `reused` (a sound entry the next call reuses), `stale`
/// (an entry that would be rebuilt) or `missing`; with the entry's name and the SHA-256 of the file.
pub(crate) fn peek(dir: &Path, path: &Path, label: &str) -> Result<(&'static str, String, String)> {
    std::fs::metadata(path).map_err(|e| {
        Error::new("err.flow.io").with("detail", format!("{}: {e}", path.display()))
    })?;
    let sha = sha_of(path)?;
    let key = key_of(&sha, label);
    let entry = dir.join(&key);
    let status = match (entry.exists(), entry.exists() && sound_as(&entry, path)) {
        (false, _) => "missing",
        (true, true) => "reused",
        (true, false) => "stale",
    };
    Ok((status, key, sha))
}

/// Keeps the index just built as `entry` and writes the record of its completeness; an entry that cannot be kept is an error only with `strict`.
fn settle(
    dir: &Path,
    idx: &Path,
    entry: &Path,
    name: &str,
    strict: bool,
    from_app: bool,
    seen: usize,
) -> Result<()> {
    if from_app {
        return Ok(());
    }
    let lost = crate::partial_read::since(seen).pop();
    let kept = keep(dir, idx, entry)
        .and_then(|_| record(dir, entry, &crate::partial_read::to_text(lost.as_ref())));
    match kept.map_err(|e| cache_error("cannot keep the index", dir, e)) {
        Ok(()) => note(format!("index built: {name}")),
        // an entry that cannot be replaced (another process has it open) costs only this call's keeping: the one there still serves
        Err(e) if strict && !(is_sound(entry) && known_of(entry).is_some()) => return Err(e),
        Err(e) => note(format!(
            "warn.cache.unusable: {name}: {}; index built, not kept",
            crate::error_text::human_error(&e)
        )),
    }
    Ok(())
}

/// The record of completeness of `entry`, written after it: a call between the two finds none and rebuilds.
fn side_of(entry: &Path) -> PathBuf {
    PathBuf::from(format!("{}.partial", entry.display()))
}

fn known_of(entry: &Path) -> Option<crate::partial_read::Known> {
    let text = std::fs::read_to_string(side_of(entry)).ok()?;
    crate::partial_read::from_text(&text)
}

/// `text` written as the record of `entry`, renamed into place whole.
fn record(dir: &Path, entry: &Path, text: &str) -> std::io::Result<()> {
    let tmp = tmp_in(dir);
    let made = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, side_of(entry)));
    if made.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    made
}

/// Puts the index of (`path`, `label`) at `idx`: the entry of `dir` when there is a sound one, else what `build` writes there, which is then kept.
/// With `strict` a cache that cannot be read or written is an error (exit 6); without it the index is built and kept nowhere, and stderr says so.
pub(crate) fn make(
    dir: &Path,
    path: &Path,
    label: &str,
    idx: &Path,
    strict: bool,
    build: impl FnOnce() -> Result<()>,
) -> Result<Entry> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    // a file that is not there is the caller's input error, whatever the cache folder is, and no folder is made for it
    std::fs::metadata(path).map_err(|e| {
        Error::new("err.flow.io").with("detail", format!("{}: {e}", path.display()))
    })?;
    let prepared = std::fs::create_dir_all(dir)
        .map_err(|e| cache_error("cannot create", dir, e))
        .and_then(|_| sha_of(path));
    let sha = match prepared {
        Ok(s) => s,
        Err(e) if strict => return Err(e),
        Err(e) => {
            note(format!(
                "warn.cache.unusable: {name}: {}; index built without the cache",
                crate::error_text::human_error(&e)
            ));
            crate::flow_out::limit::guard()?;
            build()?;
            return Ok(Entry::default());
        }
    };
    let key = key_of(&sha, label);
    let entry = dir.join(&key);
    // an entry with no record of its completeness is rebuilt: it may hold a cut file that a reader would take for a whole one
    let known = entry.exists().then(|| known_of(&entry)).flatten();
    if entry.exists() && known.is_none() {
        note(format!(
            "warn.cache.stale: {name}: entry {key} has no record of its completeness; index rebuilt"
        ));
    } else if entry.exists() {
        if reuse(&entry, idx, &name) {
            if let Some(p) = known.and_then(|k| k.partial) {
                crate::partial_read::restore(p, &name, crate::flow_pace::reads_as_mzml(path));
            }
            return Ok(Entry {
                reused: true,
                key,
                sha256: sha,
            });
        }
        note(format!(
            "warn.cache.stale: {name}: entry {key} is damaged or cannot be read; index rebuilt"
        ));
    }
    let seen = crate::partial_read::count();
    let from_app = label.is_empty() && from_app(dir, path, idx, &entry);
    if from_app {
        note(format!("index reused: {name} (kept by the app)"));
    } else {
        crate::flow_out::limit::guard()?;
        build()?;
    }
    settle(dir, idx, &entry, &name, strict, from_app, seen)?;
    hold_cap(dir, &entry);
    Ok(Entry {
        reused: from_app,
        key,
        sha256: sha,
    })
}

/// The cache of `dir` trimmed to its cap after `entry` was kept, and stderr says what went.
fn hold_cap(dir: &Path, entry: &Path) {
    let Ok(Some(most)) = cap::cap() else { return };
    let (n, bytes) = cap::trim(dir, most, entry);
    if n > 0 {
        note(format!(
            "cache: removed the {n} least recently used indexes ({} MB) to stay under {} GB (MZLAB_CACHE_MAX_GB)",
            bytes >> 20,
            most >> 30
        ));
    }
}

/// The store the desktop app shares (`--cache app`).
#[path = "idx_store.rs"]
pub mod store;

#[cfg(test)]
#[path = "idx_cache_tests.rs"]
mod tests;
