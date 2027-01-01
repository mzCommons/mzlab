//! The first window on a maker's file, before its index exists (`mzlab_core::early_scan`): `natscan {name, k | rt}` answers one scan of the sample
//! `name` straight from its reader, the scan the page shows under the provisional TIC and at a click on it while `lr_index` still runs. The reader is
//! a second opening of the file (the index build keeps its own), read by positioned reads (`in_order`: the map faults slowly on a cold external
//! disk), and it lives on one thread of its own, since a reader does not cross threads: the requests reach it through a channel.
//! It is closed once nothing was asked for `IDLE`: when the index exists nobody asks, and it held the head of a large run for the whole session.
//! An mzML answers the same requests from the scan table its index build has read (`Unindexed`), as long as that build runs.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use mzlab_core::early_scan::{self, mzml};
use mzlab_core::rawreader::{Warm, Which as RawWhich};
use mzlab_core::readers::{Limits, Reader};
use mzlab_core::{Error, Result};

use crate::shape::Shape;
use serde_json::Value;

use crate::engine::State;
use crate::rpc::Answer;
use crate::store::Nat;

/// Test aid (`examples/serve`, `tests/e2e_shim.py`): the index build of a file waits this long once its provisional TIC is out, so that a
/// test can ask scans while the index does not exist yet. 0 in the app.
static PAUSE_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[doc(hidden)]
pub fn test_index_pause(ms: u64) {
    PAUSE_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn pause() {
    let ms = PAUSE_MS.load(std::sync::atomic::Ordering::Relaxed);
    if ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// The early reader is closed after this long with nothing asked; the next ask opens it again.
const IDLE: Duration = Duration::from_secs(30);

/// Serves what comes on `rx` with what `held` keeps, and drops that after `idle` with no request; ends when the sender is gone.
fn serve<A, H>(rx: &Receiver<A>, idle: Duration, mut answer: impl FnMut(A, &mut Option<H>)) {
    let mut held = None;
    loop {
        let next = match held {
            Some(_) => rx.recv_timeout(idle),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Ok(a) => answer(a, &mut held),
            Err(RecvTimeoutError::Timeout) => held = None,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Which scan: its number in the index, or the one nearest to a time (minutes) among those of the provisional TIC.
#[derive(Clone, Copy)]
enum Which {
    K(usize),
    Rt(f64),
    Child(usize, Option<usize>),
}

/// An mzML that is being indexed: a copy of its scan table, read at the first scan asked.
pub(crate) struct Unindexed {
    path: PathBuf,
    size: u64,
    rows: Vec<u8>,
    table: OnceLock<Option<mzml::Table>>,
}

impl Unindexed {
    pub(crate) fn new(path: &Path, size: u64, rows: &[u8]) -> Self {
        Self {
            path: path.to_path_buf(),
            size,
            rows: rows.to_vec(),
            table: OnceLock::new(),
        }
    }

    /// The bytes of `early_scan/1`; none when only the index can say that scan.
    fn read(&self, which: Which) -> Option<Vec<u8>> {
        let t = self
            .table
            .get_or_init(|| mzml::Table::new(self.size, &self.rows));
        let t = t.as_ref()?;
        let mut file = crate::in_order::FileAt::open(&self.path).ok()?.0;
        match which {
            Which::K(k) => t.scan(&mut file, k),
            Which::Rt(rt) => t.scan(&mut file, t.nearest(rt)?),
            Which::Child(parent, k) => t.child(&mut file, parent, k),
        }
    }
}

struct Ask {
    nat: Nat,
    which: Which,
    answer: Sender<Result<Vec<u8>>>,
}

/// The members as they are now on the disk: a file written again under the same path is opened again.
type Stamp = Vec<(PathBuf, u64, Option<SystemTime>)>;
/// The reader kept open, with what it was opened for: dataset, sample, id, centroiding and the stamp of its files.
type Kept = ((String, usize, u32, Shape, Stamp), Source);

enum Source {
    Raw(Box<Warm>),
    Full(Box<dyn Reader>),
}

impl Source {
    fn new(nat: &Nat) -> Result<Self> {
        if nat.c == 0
            && nat.id == 1
            && !nat.shape.centroid
            && nat
                .members
                .iter()
                .any(|(n, _)| n.to_ascii_lowercase().ends_with(".raw"))
        {
            let fs = crate::in_order::fileset(&nat.members)?;
            if let Some(w) = Warm::open(fs, &mut |_, _| {}) {
                return Ok(Self::Raw(Box::new(w)));
            }
        }
        open(nat).map(Self::Full)
    }

    fn read(&mut self, nat: &Nat, which: Which) -> Result<Vec<u8>> {
        if let Self::Raw(w) = self {
            let pick = match which {
                Which::K(k) => RawWhich::K(k),
                Which::Rt(t) => RawWhich::Rt(t),
                Which::Child(p, None) => return Ok(w.child(p).unwrap_or_default()),
                Which::Child(p, Some(k)) => return Ok(w.child_at(p, k).unwrap_or_default()),
            };
            if let Some(b) = w.scan(pick) {
                return Ok(b);
            }
            // A damaged packet keeps the reader's normal diagnostics and empty-row semantics.
            *self = Self::Full(open(nat)?);
        }
        let Self::Full(l) = self else {
            return Ok(Vec::new());
        };
        let k = match which {
            Which::K(k) => k,
            Which::Rt(rt) => early_scan::nearest(l.index(nat.c)?, rt)
                .ok_or_else(|| Error::new("err.scan.outside"))?,
            Which::Child(..) => return Ok(Vec::new()),
        };
        early_scan::bytes(&mut **l, nat.c, k)
    }
}

fn stamp(nat: &Nat) -> Stamp {
    nat.members
        .iter()
        .map(|(_, p)| {
            let m = std::fs::metadata(p).ok();
            (
                p.clone(),
                m.as_ref().map_or(0, |m| m.len()),
                m.and_then(|m| m.modified().ok()),
            )
        })
        .collect()
}

fn open(nat: &Nat) -> Result<Box<dyn Reader>> {
    let fs = crate::in_order::fileset(&nat.members)?;
    let l = mzlab_lettori::open_sample(fs, &Limits::desktop(), Some(nat.id))?;
    Ok(nat.shape.of(l))
}

/// The thread of the early reader: one reader at a time, the one of the last sample asked; it ends when the `State` drops its sender.
#[derive(Default)]
pub(crate) struct Early(std::sync::Mutex<Option<Sender<Ask>>>);

impl Early {
    fn sender(&self) -> Sender<Ask> {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = g.as_ref() {
            return s.clone();
        }
        let (tx, rx) = channel::<Ask>();
        std::thread::spawn(move || {
            serve(&rx, IDLE, |a: Ask, held: &mut Option<Kept>| {
                let key = (
                    a.nat.ds.clone(),
                    a.nat.c,
                    a.nat.id,
                    a.nat.shape,
                    stamp(&a.nat),
                );
                if held.as_ref().is_none_or(|(k, _)| *k != key) {
                    *held = None; // the old reader closes before the new one opens
                    match Source::new(&a.nat) {
                        Ok(l) => *held = Some((key, l)),
                        Err(e) => {
                            let _ = a.answer.send(Err(e));
                            return;
                        }
                    }
                }
                let Some((_, l)) = held.as_mut() else {
                    return;
                };
                let out = l.read(&a.nat, a.which);
                let _ = a.answer.send(out);
            })
        });
        *g = Some(tx.clone());
        tx
    }

    /// Closes the reader (its file is about to be replaced or removed).
    pub(crate) fn close(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl State {
    /// `{name, parent}` (its first MS2) and `{name, parent, k}` return no bytes when no child is verified, nor does a scan of an mzML that only its index can say. `natscan {name, k}` or `{name, rt}` (neither: the first scan of the provisional TIC): the bytes of `early_scan::bytes`.
    pub(crate) fn nat_scan(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let which = if let Some(parent) = p.get("parent") {
            match parent.as_u64().and_then(|v| usize::try_from(v).ok()) {
                Some(v) => Which::Child(v, p["k"].as_u64().map(|k| k as usize)),
                None => return Ok(Answer::Bytes(Vec::new())),
            }
        } else {
            match (p["k"].as_u64(), p["rt"].as_f64()) {
                (Some(k), _) => Which::K(k as usize),
                (None, Some(rt)) => Which::Rt(rt),
                (None, None) => Which::Rt(f64::NEG_INFINITY),
            }
        };
        let nat = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .and_then(|e| e.nat);
        let Some(nat) = nat else {
            let build = self.indexer()?.board.of(name);
            let scans = build.as_ref().and_then(|b| b.scans.get());
            let scans =
                scans.ok_or_else(|| Error::new("err.session.fileNotFound").with("name", name))?;
            return Ok(Answer::Bytes(scans.read(which).unwrap_or_default()));
        };
        let (answer, got) = channel();
        let gone = || Error::new("err.file.raw").with("detail", "early reader");
        self.early
            .sender()
            .send(Ask { nat, which, answer })
            .map_err(|_| gone())?;
        Ok(Answer::Bytes(got.recv().map_err(|_| gone())??))
    }
}

#[cfg(test)]
#[path = "early_tests.rs"]
mod tests;
