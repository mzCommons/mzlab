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
        found = Some(store::folder(&v)?);
    }
    let env = std::env::var_os("MZLAB_CACHE")
        .filter(|v| !v.is_empty())
        .map(|v| store::folder(&v.to_string_lossy()))
        .transpose()?;
    set(found.or(env).map(|dir| Ctx {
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

/// Writes `src` into `entry` with its checksum (`in_place`: `src` is a temp file in `dir`, renamed with no copy).
fn keep_entry(dir: &Path, src: &Path, entry: &Path, in_place: bool) -> std::io::Result<()> {
    sweep(dir);
    let tmp = if in_place {
        src.to_path_buf()
    } else {
        tmp_in(dir)
    };
    let (tmp_sum, dst_sum) = (tmp_in(dir), sum_of(entry));
    sum::write_entry((src, &tmp, entry), (&tmp_sum, &dst_sum), in_place)
}

/// `idx` copied to `entry` with its checksum computed in the same pass, each renamed into place whole so that no reader sees half of either.
pub(crate) fn keep(dir: &Path, idx: &Path, entry: &Path) -> std::io::Result<()> {
    keep_entry(dir, idx, entry, false)
}

/// `sound_as` for a caller that has no better name than the entry's own.
pub(crate) fn is_sound(entry: &Path) -> bool {
    sound_as(entry, entry)
}

/// Is `entry` a whole index of this program: its bytes are the ones its checksum file recorded and its header reads?
/// A long check is told under the name of `file`.
fn sound_as(entry: &Path, file: &Path) -> bool {
    let Ok(want) = std::fs::read_to_string(sum_of(entry)) else {
        return false;
    };
    let Ok(mut f) = File::open(entry) else {
        return false;
    };
    let Ok(size) = f.metadata().map(|m| m.len()) else {
        return false;
    };
    let whole = f
        .try_clone()
        .and_then(|g| sum::holds(crate::idx_wait::checked(g, file), &want));
    whole.unwrap_or(false) && Head::read(&mut f, size).is_ok()
}

/// The entry name of the dataset of SHA-256 `sha` and sample `label`: file, sample, index format and program version, and the m/z left as measured (`--lock-mass off`).
pub(crate) fn key_of(sha: &str, label: &str) -> String {
    let measured = if crate::lock_mass_opt::current().is_some() {
        "-measured"
    } else {
        ""
    };
    format!(
        "{sha}-{}{measured}-f{}-e{}.mzidx",
        &sha256_hex(label.as_bytes())[..12],
        mzlab_core::idx_newer::VERSION_MAX,
        env!("CARGO_PKG_VERSION")
    )
}

/// A sound `entry` copied to `idx` (a copy, never a link: whatever writes `idx` must not reach the entry); false when it is damaged.
fn reuse(entry: &Path, idx: &Path, name: &str) -> bool {
    let _ = std::fs::remove_file(idx);
    let ok = sound_as(entry, Path::new(name)) && std::fs::copy(entry, idx).is_ok();
    if ok {
        note(format!("index reused: {name}"));
    }
    ok
}

/// The index the app kept for the mzML `path` (`store::app_entry`) copied to `idx` and written as `entry`, so that the next call is a hit.
fn from_app(dir: &Path, path: &Path, idx: &Path, entry: &Path) -> bool {
    let Some(from) = store::app_entry(dir, path) else {
        return false;
    };
    let _ = std::fs::remove_file(idx);
    // a correction made in the app stays in the app: an entry holds the automatic reading
    std::fs::copy(from, idx).is_ok()
        && crate::functions_opt::write(idx, &[]).is_ok()
        && keep(dir, idx, entry).is_ok()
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
    let status = if !entry.exists() {
        "missing"
    } else if sound_as(&entry, path) {
        "reused"
    } else {
        "stale"
    };
    Ok((status, key, sha))
}

/// Keeps the index just built as `entry` (`in_place`: already in a temp file in `dir`) and writes its completeness record.
fn settle(
    dir: &Path,
    idx: &Path,
    entry: &Path,
    name: &str,
    strict: bool,
    in_place: bool,
    seen: usize,
) -> Result<()> {
    let kept = keep_entry(dir, idx, entry, in_place)
        .map_err(|e| cache_error("cannot keep the index", dir, e));
    match kept {
        Ok(()) => {
            note(format!("index built: {name}"));
            // completeness record goes after the entry so a crash between the two forces a rebuild
            let lost = crate::partial_read::since(seen).pop();
            let side = entry.with_extension("mzidx.partial");
            let _ = std::fs::write(&side, crate::partial_read::to_text(lost.as_ref()));
        }
        // an entry that cannot be replaced (another process has it open) costs only this call's keeping
        Err(e) if strict && !entry.exists() => return Err(e),
        Err(e) => note(format!(
            "warn.cache.unusable: {name}: {}; index built, not kept",
            crate::error_text::human_error(&e)
        )),
    }
    Ok(())
}

/// Checks whether `entry` is a sound cached index for `name` (copying to `out` when requested).
fn check_hit(
    entry: &Path,
    out: Option<&Path>,
    key: &str,
    name: &str,
) -> Option<Option<crate::partial_read::Partial>> {
    if !entry.exists() {
        return None;
    }
    let known = std::fs::read_to_string(entry.with_extension("mzidx.partial"))
        .ok()
        .and_then(|t| crate::partial_read::from_text(&t));
    let Some(known) = known else {
        note(format!(
            "warn.cache.stale: {name}: entry {key} has no record of its completeness; index rebuilt"
        ));
        return None;
    };
    let hit = match out {
        Some(idx) => reuse(entry, idx, name),
        None => sound_as(entry, Path::new(name))
            .then(|| note(format!("index reused: {name}")))
            .is_some(),
    };
    if hit {
        return Some(known.partial);
    }
    note(format!(
        "warn.cache.stale: {name}: entry {key} is damaged or cannot be read; index rebuilt"
    ));
    None
}

/// Puts the index of (`path`, `label`) at `idx` (`make`) or only ensures the cache holds it (`ensure`).
fn make_inner(
    dir: &Path,
    path: &Path,
    label: &str,
    idx: Option<&Path>,
    strict: bool,
    build: impl FnOnce(&Path) -> Result<()>,
) -> Result<Entry> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    // a file that is not there is the caller's input error, whatever the cache folder is, and no folder is made for it
    std::fs::metadata(path).map_err(|e| {
        Error::new("err.flow.io").with("detail", format!("{}: {e}", path.display()))
    })?;
    let sha = match std::fs::create_dir_all(dir)
        .map_err(|e| cache_error("cannot create", dir, e))
        .and_then(|_| sha_of(path))
    {
        Ok(s) => s,
        Err(e) if strict => return Err(e),
        Err(e) => {
            note(format!(
                "warn.cache.unusable: {name}: {}; index built without the cache",
                crate::error_text::human_error(&e)
            ));
            crate::flow_out::limit::guard()?;
            if let Some(target) = idx {
                build(target)?;
            }
            return Ok(Entry::default());
        }
    };
    let key = key_of(&sha, label);
    let entry = dir.join(&key);
    let out = |reused| {
        Ok(Entry {
            reused,
            key: key.clone(),
            sha256: sha.clone(),
        })
    };
    if let Some(partial) = check_hit(&entry, idx, &key, &name) {
        if let Some(p) = partial {
            crate::partial_read::restore(p, &name);
        }
        return out(true);
    }
    let seen = crate::partial_read::count();
    let in_place = idx.is_none();
    let tmp = in_place.then(|| tmp_in(dir));
    let target = idx.or(tmp.as_deref()).unwrap_or(entry.as_path());
    let from_app = label.is_empty() && from_app(dir, path, target, &entry);
    if from_app {
        let _ = tmp.as_deref().map(std::fs::remove_file);
        note(format!("index reused: {name} (kept by the app)"));
        return out(true);
    }
    crate::flow_out::limit::guard()?;
    if let Some(t) = &tmp {
        File::create(t).map_err(|e| cache_error("cannot keep the index", dir, e))?;
    }
    if let Err(e) = build(target) {
        let _ = tmp.as_deref().map(std::fs::remove_file);
        return Err(e);
    }
    settle(dir, target, &entry, &name, strict, in_place, seen)?;
    out(false)
}

/// Puts the index of (`path`, `label`) at `idx`: the entry of `dir` when sound, else `build` kept there.
/// With `strict` an unusable cache is exit 6; without it the index is built and kept nowhere, and stderr says so.
pub(crate) fn make(
    dir: &Path,
    path: &Path,
    label: &str,
    idx: &Path,
    strict: bool,
    build: impl FnOnce() -> Result<()>,
) -> Result<Entry> {
    make_inner(dir, path, label, Some(idx), strict, |_| build())
}

/// Ensures `dir` holds a sound entry for (`path`, `label`) without copying through a throwaway temp file.
pub(crate) fn ensure(
    dir: &Path,
    path: &Path,
    label: &str,
    strict: bool,
    build: impl FnOnce(&Path) -> Result<()>,
) -> Result<Entry> {
    make_inner(dir, path, label, None, strict, build)
}

/// The store the desktop app shares (`--cache app`).
#[path = "idx_store.rs"]
pub mod store;

#[cfg(test)]
#[path = "idx_cache_tests.rs"]
mod tests;
