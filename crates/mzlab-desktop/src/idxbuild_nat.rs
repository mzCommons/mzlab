//! The index of a native sample (a maker's file read as it is): built straight from its reader, version 2 (see `natives.rs`).
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use mzlab_core::idxread::ReadAt;
use mzlab_core::mzidx::Stats;
use mzlab_core::readers::{Limits, Reader};
use mzlab_core::{mzidx_par, upload, Error};

use crate::idx_progress::SCANS;
use crate::idxbuild::{cancelled, IdxBuilder};
use crate::natives;
use crate::store::Nat;

impl IdxBuilder {
    /// Builds the index of sample `nat.c` of a maker's file straight from its reader (version 2: the rows say where each scan lies in the members) as `<name>.mzidx`;
    /// with the key of why scans are `missing` (`Losses::cause`, empty when none).
    pub fn build_nat(&self, nat: &Nat, name: &str) -> Result<(Stats, &'static str), Error> {
        let mut cause = "";
        let entry = self.board.begin(name);
        let p = &*entry.p;
        // outside `write`: a build that fails or is cancelled drops it, and the source opened for the entry is closed
        let warm = Mutex::new(None);
        let st = self.write(name, |out, spill, stop| {
            let files = snapshot(nat, stop)?;
            let shared = Default::default();
            let opener = || open_with(nat, files(), &shared);
            let cap = mzlab_core::budget::MemBudget::mb(crate::ram::native_budget_mb());
            let mut turn = None;
            let mut l = early_then_open(p, nat.c, files(), || {
                turn = crate::read_ahead::ahead(&nat.members, cap.cap() as u64, stop)?;
                opener()
            })?;
            let mut par = mzidx_par::parallel_reader(l.format(), nat.shape.centroid).then(|| {
                mzidx_par::Par {
                    open: &opener,
                    decoders: mzidx_par::decoders(),
                }
            });
            let peaks = mzlab_core::budget_auto::native_index_budget();
            mzlab_lettori::open::index_room(&mut *l, nat.c, peaks, &self.dir)?;
            // test aid: a wait at the first step of the scans (`early::test_index_pause`, none in the app)
            let mut waited = false;
            let mut step = |d: usize, t: usize| {
                p.set(SCANS, d as u64, t as u64);
                if !std::mem::replace(&mut waited, true) {
                    crate::early::pause();
                }
            };
            let mut pace = mzlab_core::pace::Pace::new(&mut step);
            let mut l = mzlab_cli::flow_pace::Scans::new(l, nat.c, &mut pace);
            // an index that would not fit the budget of this machine is refused in order before a scan is decoded (`error.memoryBudget`)
            mzlab_core::estimate::check_reader(&cap, &mut l, nat.c, peaks, 1)?;
            let _slot =
                mzidx_par::fit_readers(&mut par, &mut l, nat.c, peaks, cap.cap(), Some(stop))?;
            drop(turn);
            // the fingerprints taken, the source of the sample is opened beside the scans still decoded, ready for `lr_entry`
            let taken = |v: &[upload::Fingerprint]| {
                let sha1: Vec<_> = v.iter().map(|f| (f.dim, f.sha1.clone())).collect();
                natives::remember_sha1(&nat.members, &sha1);
                let w = natives::warm::WARM.start(nat.members.clone(), nat.shape, nat.c);
                *warm.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
            };
            upload::with_parallel_prints_then(
                || Ok(files()),
                taken,
                |impronte| {
                    // the SHA-1 of the members, taken with the other fingerprints, is kept for the readers opened after the build
                    let mut sha1 = Vec::new();
                    let mut prints = || {
                        let v = impronte()?;
                        sha1 = v.iter().map(|f| (f.dim, f.sha1.clone())).collect();
                        Ok(v)
                    };
                    let (mut st, _) = upload::index_reader_with(
                        &mut l,
                        nat.c,
                        &mut prints,
                        name,
                        out,
                        peaks,
                        Some(spill),
                        par.as_ref(),
                        &mut |_| {},
                    )?;
                    // the spectra the file declares beyond the ones read, and why (`Reader::losses`)
                    let lost = l.losses(nat.c)?;
                    (st.missing, cause) = (lost.shown(), lost.shown_cause());
                    st.short = lost.short(st.scans);
                    natives::remember_sha1(&nat.members, &sha1);
                    Ok(st)
                },
            )
        })?;
        if let Some(w) = warm.into_inner().unwrap_or_else(|e| e.into_inner()) {
            w.built();
        }
        Ok((st, cause))
    }
}

/// `open_nat` for one of the threads of a build, which share one estimate of the centroids of a too heavy run.
fn open_with(
    nat: &Nat,
    files: mzlab_core::readers::FileSet,
    shared: &std::sync::Arc<mzlab_core::readers_centroids::Shared>,
) -> Result<Box<dyn Reader>, Error> {
    let mut l = open_nat(nat, files)?;
    l.share(shared);
    Ok(l)
}

/// The chart of the page while the scans are decoded, as early as it can be: the TIC of a `.raw` from its scan head (`rawreader::early_tic`, the
/// same bits as the index), before `open` reads the file whole and before the fingerprints start; any other file, or a head that cannot say it, gets
/// the TIC of the opened reader's index (RAW-OPEN-PREVIEW-APP). Returns the reader `open` gives.
pub(crate) fn early_then_open(
    p: &crate::idx_progress::Progress,
    c: usize,
    mut fs: mzlab_core::readers::FileSet,
    open: impl FnOnce() -> Result<Box<dyn Reader>, Error>,
) -> Result<Box<dyn Reader>, Error> {
    let early = if c == 0 {
        mzlab_core::rawreader::early_tic(&mut fs)
    } else {
        None
    };
    drop(fs);
    if let Some((rt, tic)) = &early {
        p.early(rt, tic);
    }
    let mut l = open()?;
    if early.is_none() {
        let (rt, tic) = mzlab_core::readers::tic_ms1(l.index(c)?);
        p.early(&rt, &tic);
    }
    Ok(l)
}

/// The reader of sample `nat`, as the build reads it: the members with no SHA-1 read, the centroids where the entry asks for them.
fn open_nat(nat: &Nat, mut fs: mzlab_core::readers::FileSet) -> Result<Box<dyn Reader>, Error> {
    upload::without_sha1(&mut fs);
    let l = mzlab_lettori::open_sample(fs, &Limits::desktop(), Some(nat.id))?;
    Ok(nat.shape.of(l))
}

/// Bytes copied between two looks at the stop flag.
const PIECE: usize = 8 << 20;

/// A member of the dataset that fails with `err.load.cancelled` once the build is stopped: a reader that opens stops at its next read, and one that
/// asks for a whole file at once stops within `PIECE` bytes.
struct StopAt<T> {
    inner: T,
    stop: Arc<AtomicBool>,
}

impl<T: ReadAt> ReadAt for StopAt<T> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), Error> {
        let go = |stop: &AtomicBool| {
            if stop.load(Ordering::Relaxed) {
                return Err(cancelled());
            }
            Ok(())
        };
        if buf.len() <= PIECE {
            go(&self.stop)?;
            return self.inner.read_at(off, buf);
        }
        let mut at = off;
        for part in buf.chunks_mut(PIECE) {
            go(&self.stop)?;
            self.inner.read_at(at, part)?;
            at += part.len() as u64;
        }
        Ok(())
    }
}

fn snapshot(
    nat: &Nat,
    stop: &Arc<AtomicBool>,
) -> Result<impl Fn() -> mzlab_core::readers::FileSet + Send + Sync, Error> {
    // All readers and the fingerprint pass share one mapping per member.
    let stop = stop.clone();
    let mut maps = Vec::new();
    for (member, path) in &nat.members {
        let map = crate::mapped::Mapped::open_reads(path)
            .map_err(|e| Error::new("err.file.raw").with("detail", e))?;
        maps.push((member.clone(), Arc::new(map)));
    }
    Ok(move || mzlab_core::readers::FileSet {
        members: maps
            .iter()
            .map(|(name, map)| mzlab_core::readers::Member {
                name: name.clone(),
                dim: map.len(),
                data: Box::new(StopAt {
                    inner: crate::rpc::MapAt(map.clone()),
                    stop: stop.clone(),
                }),
                sha1: None,
            })
            .collect(),
    })
}

#[cfg(test)]
#[path = "idxbuild_nat_tests.rs"]
pub(crate) mod tests;
