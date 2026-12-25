//! The ion has no row in the table: look for it where the run kept the signal, one step back at a time. A peak of the detection that alignment did not
//! keep (`not_aligned`); else the trace in the index: nothing there (`no_signal`), a trace under the floor or the minimum height of the detection
//! (`below_floor`), or a trace the detection did not take for a peak (`not_a_peak`).

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Value;

use super::{Docs, Kept, Peak, Query, Signal, Used, Verdict};
use crate::aligned::Aligned;
use crate::rowlook::section_pol;
use crate::samples::Sample;
use crate::store_base::Want;
use crate::store_read::{read_file_from, read_meta_rows_from};
use crate::table::FLAG_FT_LOBE;

/// Half window in RT when the user gives one, minutes (the one of the mass search of the table).
pub(super) const RT_HALF: f64 = 0.1;
/// How far a row can be from a peak that is in no row and still be named as the nearest one: tolerances in m/z, and minutes.
const NEAR_TOL: f64 = 3.0;
const NEAR_RT: f64 = 0.3;

/// The strongest point of the MS1 trace of `mz` within `tol` Da in one index (`pol` 0: the first polarity the file has).
pub fn signal_in<R: ReadAt>(
    index: &mut Index<R>,
    mz: f64,
    tol: f64,
    rt: Option<(f64, f64)>,
    pol: i8,
) -> Result<Option<Signal>> {
    let Some((si, _)) = section_pol(index, 1, (pol != 0).then_some(pol)) else {
        return Ok(None);
    };
    let (from, to) = rt.unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
    let (_, x, y) = crate::row::xic_of(index, si, mz, tol, (from, to))?;
    let best = x.iter().zip(&y).filter(|(_, h)| h.is_finite()).fold(
        Signal {
            height: 0.0,
            rt: f64::NAN,
        },
        |b, (&rt, &h)| {
            if h > b.height {
                Signal { height: h, rt }
            } else {
                b
            }
        },
    );
    Ok(Some(best))
}

/// The peaks of a stored detection (`.mzfeatf`) with m/z in `[lo, hi]`.
pub fn peaks_in<R: ReadAt>(r: &mut R, size: u64, lo: f64, hi: f64) -> Result<Vec<Peak>> {
    let want = Want {
        lean: true,
        mz: Some((lo, hi)),
        snr: false,
    };
    let (f, _) = read_file_from(r, size, want)?;
    Ok((0..f.mz.len())
        .map(|i| Peak {
            mz: f.mz[i],
            rt: f64::from(f.rt[i]),
            height: f64::from(f.height[i]),
            lobe: f.flags[i] & FLAG_FT_LOBE != 0,
        })
        .collect())
}

/// What the detection of a `.mzfeatf` ran with, from the recipe in its header (`detect=Params { .. }`): a value of the user or of a preset is there, while
/// the estimates only hold what was measured.
pub fn used_in<R: ReadAt>(r: &mut R, size: u64) -> Result<Option<Used>> {
    let (meta, _) = read_meta_rows_from(r, size)?;
    let recipe = meta.get("recipe").and_then(Value::str).unwrap_or("");
    let Some(line) = recipe.lines().find_map(|l| l.strip_prefix("detect=")) else {
        return Ok(None);
    };
    let after = |k: &str| {
        let (_, rest) = line.split_once(k)?;
        rest.split([',', ' ', '}']).next()
    };
    let num = |k: &str| after(k)?.parse::<f64>().ok();
    Ok(num(" floor: ")
        .zip(num(" min_height: "))
        .map(|(floor, min_height)| Used {
            floor,
            min_height,
            unit: after(" axis: ") == Some("Da"),
        }))
}

fn number(e: &Option<Value>, path: [&str; 2]) -> Option<f64> {
    e.as_ref()?.get(path[0])?.get(path[1])?.f64()
}

/// The floor and the minimum height estimated in file `k`, and the polarity of its trace.
fn limits(docs: &Docs, k: usize) -> (Option<f64>, Option<f64>, i8) {
    let e = docs.estimates.get(k).unwrap_or(&None);
    let pol = e
        .as_ref()
        .and_then(|e| e.get("polarity"))
        .and_then(Value::f64)
        .map_or(0, |p| p.signum() as i8);
    (
        number(e, ["noise", "floor"]),
        number(e, ["min_height", "value"]),
        pol,
    )
}

fn in_window(p: &Peak, q: &Query) -> bool {
    q.rt.is_none_or(|r| (p.rt - r).abs() <= RT_HALF)
}

/// (any file kept, best peak with its file, files with a peak)
type Found = (bool, Option<(usize, Peak)>, usize);

/// The best peak of the detection over the files, and in how many files there is one.
fn detected(samples: &[Sample], q: &Query, kept: &mut dyn Kept) -> Result<Found> {
    let (lo, hi) = (q.mz - q.tol(), q.mz + q.tol());
    let (mut any, mut best, mut files) = (false, None::<(usize, Peak)>, 0);
    for k in 0..samples.len() {
        let Some(list) = kept.peaks(k, lo, hi)? else {
            continue;
        };
        any = true;
        let top = list
            .iter()
            .filter(|p| in_window(p, q))
            .max_by(|a, b| a.height.total_cmp(&b.height));
        if let Some(&p) = top {
            files += 1;
            if best.is_none_or(|(_, b)| p.height > b.height) {
                best = Some((k, p));
            }
        }
    }
    Ok((any, best, files))
}

/// The strongest trace over the files.
fn strongest(
    samples: &[Sample],
    q: &Query,
    docs: &Docs,
    kept: &mut dyn Kept,
) -> Result<Option<(usize, Signal)>> {
    let win = q.rt.map(|r| (r - RT_HALF, r + RT_HALF));
    let (mut any, mut best) = (false, None::<(usize, Signal)>);
    for k in 0..samples.len() {
        let pol = limits(docs, k).2;
        let Some(s) = kept.signal(k, q.mz, q.tol(), win, pol)? else {
            continue;
        };
        any = true;
        if best.is_none_or(|(_, b)| s.height > b.height) {
            best = Some((k, s));
        }
    }
    Ok(any.then_some(best).flatten())
}

/// The row nearest to a peak that is in no row: its index.
fn nearest(t: &Aligned, q: &Query, p: &Peak) -> Option<usize> {
    (0..t.len())
        .filter(|&r| {
            (t.mz[r] - p.mz).abs() <= NEAR_TOL * q.tol() && (t.rt[r] - p.rt).abs() <= NEAR_RT
        })
        .min_by(|&a, &b| (t.mz[a] - p.mz).abs().total_cmp(&(t.mz[b] - p.mz).abs()))
}

/// No row in the table: the first step back where the signal is.
pub(super) fn judge(
    t: &Aligned,
    samples: &[Sample],
    q: &Query,
    docs: &Docs,
    kept: &mut dyn Kept,
) -> Result<Verdict> {
    let (have_peaks, peak, files) = detected(samples, q, kept)?;
    if let Some((k, p)) = peak {
        let row = nearest(t, q, &p).map(|r| (t.id(r), t.mz[r], t.rt[r]));
        return Ok(super::say::not_aligned(q, &samples[k].file, p, files, row));
    }
    let Some((k, s)) = strongest(samples, q, docs, kept)? else {
        let missing = if have_peaks {
            vec!["index"]
        } else {
            vec!["index", "detections"]
        };
        return Ok(super::say::undecided(q, missing, !t.q3.is_empty()));
    };
    let file = &samples[k].file;
    if s.height <= 0.0 {
        return Ok(super::say::no_signal(q, samples.len()));
    }
    let (floor, min_height) = match kept.used(k)? {
        Some(u) => (Some(u.floor), Some(u.min_height)),
        None => {
            let (floor, min_height, _) = limits(docs, k);
            (floor, min_height)
        }
    };
    match (floor, min_height) {
        (Some(f), _) if s.height < f => Ok(super::say::below(
            q,
            file,
            s,
            f,
            ("det", "floor"),
            "noise floor",
        )),
        (_, Some(m)) if s.height < m => Ok(super::say::below(
            q,
            file,
            s,
            m,
            ("det", "min_height"),
            "minimum height",
        )),
        _ if have_peaks => Ok(super::say::not_a_peak(q, file, s)),
        _ => Ok(super::say::undecided(q, vec!["detections"], false)),
    }
}
