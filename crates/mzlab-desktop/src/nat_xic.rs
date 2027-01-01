//! `natxic` / `natxicstop` (`docs/agenti/xic-before-index.md`): the XIC of a sample of a maker's file read straight from its scans while its
//! `.mzidx` is still being built, the numbers `idxxicbin` gives once the index is there. The first call of a question starts it on the threads of
//! the build pool's size (`mzlab_core::readerxic_par`, one reader each) and answers at once; the page asks again and gets what is ready, a prefix
//! of the whole trace. Once the index of the file is there the answer is empty: the page asks the index. It does not hold the engine.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};

use mzlab_core::readerxic::Ask;
use mzlab_core::readerxic_par::{Job, Warm};
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::natives;
use crate::rpc::Answer;

/// Questions kept at once, running or answered: the oldest goes (and stops) when one more arrives.
const KEPT: usize = 8;
/// Windows of one question at most (the rows of «Extract ions»).
const WINDOWS: usize = 10;

/// File, windows (bits of centre and half width, in the order asked), level and polarity.
type Key = (String, Vec<u64>, u8, i8);

#[derive(Default)]
struct Jobs {
    by: HashMap<Key, (Arc<Job>, u64)>,
    tick: u64,
}

fn jobs() -> &'static Mutex<Jobs> {
    static JOBS: OnceLock<Mutex<Jobs>> = OnceLock::new();
    JOBS.get_or_init(Default::default)
}

/// `readerxic::Trace::answer` as little-endian doubles: `[state, scans read, scans of the sample]`, then `n, rt(n), y(n)` per window.
fn answer(job: &Job) -> Result<Answer> {
    let s = job.state.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(e) = &s.error {
        return Err(e.clone());
    }
    let v = s.trace.answer(s.done, s.total.unwrap_or(0));
    Ok(Answer::Bytes(
        v.iter().flat_map(|v| v.to_le_bytes()).collect(),
    ))
}

/// The windows of a question: `windows: [[mz, tol], ...]` (one pass over the scans for all of them), else the one `mz`, `tol`. `None` when one
/// is not a pair of finite numbers or there is none (at most [`WINDOWS`]).
fn windows_of(p: &Value) -> Option<Vec<(f64, f64)>> {
    let pair = |m: &Value, t: &Value| {
        Some((m.as_f64()?, t.as_f64()?)).filter(|(m, t)| m.is_finite() && t.is_finite())
    };
    let w: Option<Vec<(f64, f64)>> = match p["windows"].as_array() {
        Some(list) => list.iter().map(|w| pair(&w[0], &w[1])).collect(),
        None => pair(&p["mz"], &p["tol"]).map(|w| vec![w]),
    };
    w.filter(|w| !w.is_empty() && w.len() <= WINDOWS)
}

/// The reader of sample `id` for an XIC. The SHA-1 of the members (the header of an mzML) is not wanted here: left unset, every reader would
/// read the whole file for it.
fn open_plain(
    members: &[(String, std::path::PathBuf)],
    shape: crate::shape::Shape,
    id: u32,
) -> Result<Box<dyn mzlab_core::readers::Reader>> {
    let mut fs = natives::fileset(members)?;
    mzlab_core::upload::without_sha1(&mut fs);
    let l = mzlab_lettori::open_sample(fs, &mzlab_core::readers::Limits::desktop(), Some(id))?;
    Ok(shape.of(l))
}

impl State {
    /// `natxic {name, mz, tol | windows, level[, pol]}`: the traces of a sample of a maker's file as far as it has been read, every window in one pass
    /// over the scans; no bytes for a file that is not one or whose index is built.
    pub(crate) fn nat_xic(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let Some(windows) = windows_of(p) else {
            return Err(Error::new("err.file.raw").with("detail", "natxic: mz, tol"));
        };
        let level = p["level"].as_u64().unwrap_or(1) as u8;
        let pol = p["pol"]
            .as_i64()
            .filter(|v| *v == 1 || *v == -1)
            .map(|v| v as i8);
        let bits = windows
            .iter()
            .flat_map(|(m, t)| [m.to_bits(), t.to_bits()])
            .collect();
        let key: Key = (name.to_string(), bits, level, pol.unwrap_or(0));
        // the index is there: it answers from now on (`idxxicbin`), and what was being read for this file stops
        if self.indexer()?.size(name).is_some() {
            self.nat_xic_stop(p)?;
            return Ok(Answer::Bytes(Vec::new()));
        }
        let mut all = jobs().lock().unwrap_or_else(|e| e.into_inner());
        all.tick += 1;
        let tick = all.tick;
        if let Some(j) = all.by.get_mut(&key) {
            j.1 = tick;
            let job = j.0.clone();
            drop(all);
            return answer(&job);
        }
        let nat = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .and_then(|e| e.nat);
        let Some(nat) = nat else {
            return Ok(Answer::Bytes(Vec::new()));
        };
        // an mzML behind a reader (`.mzML.gz`, numpress): its lock mass is told by the index, not scan by scan (#10751)
        if nat
            .members
            .iter()
            .any(|m| m.0.to_ascii_lowercase().contains(".mzml"))
        {
            return Ok(Answer::Bytes(Vec::new()));
        }
        if all.by.len() >= KEPT {
            let old = all
                .by
                .iter()
                .min_by_key(|(_, v)| v.1)
                .map(|(k, _)| k.clone());
            if let Some((j, _)) = old.and_then(|k| all.by.remove(&k)) {
                j.stop.store(true, Ordering::Relaxed);
            }
        }
        let job = Arc::new(Job::new(Ask {
            windows,
            level,
            pol,
        }));
        all.by.insert(key, (job.clone(), tick));
        drop(all);
        let work = job.clone();
        std::thread::spawn(move || {
            let warm = Warm {
                paths: nat.members.iter().map(|m| m.1.clone()).collect(),
            };
            let open = || open_plain(&nat.members, nat.shape, nat.id);
            work.run(&open, nat.c, crate::idxbuild::pool_size(), Some(&warm));
        });
        answer(&job)
    }

    /// `natxicstop {name}`: the questions of the file stop and are forgotten (its index is ready, or the file left the list).
    pub(crate) fn nat_xic_stop(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let mut all = jobs().lock().unwrap_or_else(|e| e.into_inner());
        all.by.retain(|k, v| {
            if k.0 == name {
                v.0.stop.store(true, Ordering::Relaxed);
            }
            k.0 != name
        });
        crate::rpc::text("{}")
    }
}
