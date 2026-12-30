//! The index of a file read through the registry (`flow_pace::build_index_with`): the scans of a `.raw` decoded on the threads of the machine
//! (`mzidx_par`), the fingerprints taken by a second thread, the members read by it stopping once the job is cancelled or the build has failed.

use super::*;
use mzlab_core::upload;

/// The index of a file read through the registry (maker's files, Numpress, gzip). The peaks that do not fit in `budget` wait in a scratch file, so the
/// scans are decoded once and not once per round (a Numpress file decodes slowly: rounds made it quadratic). The fingerprints are taken by a second
/// thread while the scans are decoded, as the desktop does (`idxbuild_nat.rs`); it stops at its next read once the job is cancelled or the build fails.
pub(super) fn index_reader(
    path: &Path,
    label: &str,
    idx: &Path,
    out: &mut File,
    budget: usize,
    pace: &mut Pace<'_>,
    stop: &Stop,
) -> Result<Losses> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let snapshot = flow_set::Snapshot::open(path)?;
    let (join, off) = (crate::idx_cache::joins(), crate::lock_mass_opt::current()); // `open` also runs on the threads of the decoders
    let shared = Arc::default();
    let open = || opened(&snapshot, label, (join, off.as_ref()), stop, &shared);
    let mut l = open()?;
    let ids: Vec<u32> = l.samples().iter().map(|s| s.id).collect();
    let sample = flow_set::sample_index(label, &ids)?;
    // the scans decoded on the threads of this machine where the format allows it (`mzidx_par`): the same bytes
    let mut par = mzidx_par::parallel_reader(l.format(), false).then(|| mzidx_par::Par {
        open: &open,
        decoders: mzidx_par::decoders(),
    });
    // a WASI build cannot ask the free space
    #[cfg(not(target_arch = "wasm32"))]
    mzlab_lettori::open::index_room(
        &mut *l,
        sample,
        budget,
        idx.parent().unwrap_or(Path::new(".")),
    )?;
    let mut l = Scans::new(l, sample, pace).stopping(stop);
    // as the site and the desktop: an index that would not fit the budget of this machine is refused in order before a scan is decoded
    let cap = mzlab_core::budget::MemBudget::mb(mzlab_core::budget_auto::native_auto_mb());
    mzlab_core::estimate::check_reader(&cap, &mut l, sample, budget, 1)?;
    let _slot =
        mzidx_par::fit_readers(&mut par, &mut l, sample, budget, cap.cap(), stop.as_deref())?;
    let built = with_scratch(idx, |scratch| {
        prints_then(&snapshot, stop, |imp| {
            let p = par.as_ref();
            index_reader_with(
                &mut l,
                sample,
                imp,
                &name,
                out,
                budget,
                Some(scratch),
                p,
                &mut |_| {},
            )
        })
    });
    built?;
    let losses = l.losses(sample)?; // once the scans are decoded, as for `source.lost`
    if let Some(message) = losses.reduced_notice(Path::new(&name)) {
        crate::said::say(&message);
    }
    Ok(losses)
}

/// The reader of `label` for the index, on the thread that calls it: the windows joined (`join`) and the lock mass left as asked (`off`), a run
/// whose profile would fill the disk as centroids, as on the site and in the app. `shared`: what the readers of all the threads know together.
fn opened(
    snapshot: &flow_set::Snapshot,
    label: &str,
    (join, off): (bool, Option<&crate::lock_mass_opt::Off>),
    stop: &Stop,
    shared: &Arc<mzlab_core::readers_centroids::Shared>,
) -> Result<Box<dyn Reader>> {
    if up(stop) {
        return Err(cancelled());
    }
    let mut fs = if stop.is_some() {
        Halting {
            stop: stop.clone(),
            halt: Arc::new(AtomicBool::new(false)),
        }
        .file_set(snapshot)?
    } else {
        snapshot.files()
    };
    without_sha1(&mut fs);
    let reader =
        mzlab_lettori::open_sample(fs, &Limits::desktop(), flow_set::split_sample(label).1);
    // Format probes may translate a cancelled read into a format mismatch.
    if up(stop) {
        return Err(cancelled());
    }
    let mut reader = reader?;
    if join || off.is_some() {
        let ids: Vec<u32> = reader.samples().iter().map(|s| s.id).collect();
        let c = flow_set::sample_index(label, &ids)?;
        if join {
            reader.join_moving_windows(c)?;
        }
        crate::lock_mass_opt::apply(&mut *reader, c, off)?;
    }
    let mut reader = mzlab_core::readers_heavy::fitted(reader);
    reader.share(shared);
    Ok(reader)
}

/// `job` with a scratch file next to `idx` (the peaks that do not fit in the budget), removed after.
fn with_scratch<R>(idx: &Path, job: impl FnOnce(&mut File) -> Result<R>) -> Result<R> {
    let scratch_path = idx.with_extension("mzidx.scratch");
    let mut scratch = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&scratch_path)
        .map_err(io)?;
    let r = job(&mut scratch);
    drop(scratch);
    let _ = std::fs::remove_file(&scratch_path);
    r
}

/// `job` given the fingerprints of the members of `path`: the ones hashed before the index (`flow_set::digest`) are not read again, only their
/// probes; else they are taken by a second thread while `job` runs, which stops at its next read once the job is cancelled or `job` fails.
fn prints_then<R>(
    snapshot: &flow_set::Snapshot,
    stop: &Stop,
    job: impl FnOnce(&mut dyn FnMut() -> Result<Vec<upload::Fingerprint>>) -> Result<R>,
) -> Result<R> {
    if let Some(prints) = snapshot.prints()? {
        let mut prints = Some(prints);
        return job(&mut || {
            prints
                .take()
                .ok_or_else(|| Error::new("error.workStopped").with("detail", "hash"))
        });
    }
    let halt = Arc::new(AtomicBool::new(false));
    let hashing = Halting {
        stop: stop.clone(),
        halt: halt.clone(),
    };
    with_parallel_prints(
        move || {
            snapshot.check_lengths()?;
            hashing.file_set(snapshot)
        },
        |imp| {
            let r = job(&mut || {
                let prints = imp()?;
                snapshot.check_lengths()?;
                Ok(prints)
            });
            if r.is_err() {
                halt.store(true, Ordering::Relaxed);
            }
            r
        },
    )
}

/// The members as the fingerprint thread reads them: each read fails with `err.flow.cancelled` once the job is cancelled (`stop`) or the build has
/// failed (`halt`), so the job does not wait for the whole hash of a big file.
struct Halting {
    stop: Stop,
    halt: Arc<AtomicBool>,
}

impl Halting {
    fn file_set(self, snapshot: &flow_set::Snapshot) -> Result<FileSet> {
        let mut fs = snapshot.files();
        fs.members = fs
            .members
            .into_iter()
            .map(|m| Member {
                data: Box::new(HaltingAt {
                    r: m.data,
                    stop: self.stop.clone(),
                    halt: self.halt.clone(),
                }),
                ..m
            })
            .collect();
        Ok(fs)
    }
}

struct HaltingAt {
    r: Box<dyn ReadAt>,
    stop: Stop,
    halt: Arc<AtomicBool>,
}

impl ReadAt for HaltingAt {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        if up(&self.stop) || self.halt.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        self.r.read_at(off, buf)
    }
}

#[test]
fn fingerprint_rejects_growth_with_or_without_a_cached_hash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.raw");
    std::fs::write(&path, b"old").unwrap();
    let uncached = flow_set::Snapshot::open(&path).unwrap();
    assert!(uncached.prints().unwrap().is_none());
    flow_set::digest_for(&path, true).unwrap();
    let cached = flow_set::Snapshot::open(&path).unwrap();
    assert!(cached.prints().unwrap().is_some());
    File::options()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"new")
        .unwrap();
    for snapshot in [&uncached, &cached] {
        assert!(prints_then(snapshot, &None, |get| get()).is_err());
    }
}
