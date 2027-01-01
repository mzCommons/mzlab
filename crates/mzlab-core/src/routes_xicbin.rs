//! The XIC of the index as doubles for `api/xicbin`: `[rt(n), y(n)]` with the numbers `Routes::xic` writes in its JSON. Used by the wasm engine and the desktop.

use crate::error::Result;
use crate::idxread::ReadAt;
use crate::routes::Routes;

impl<R: ReadAt> Routes<R> {
    /// Points of a trace of one level: its scans without those of a lock mass, one for each cycle of FAIMS voltages (the length of each half of the buffer
    /// `xic_into` fills).
    pub fn xic_len(&mut self, level: u8) -> usize {
        self.idx.trace_scans(level, self.pol)
    }

    /// `xic_whole` without the scans of a lock mass, which are not the sample's.
    pub(crate) fn xic_own(&mut self, mz: f64, tol: f64, level: u8) -> Result<(Vec<f64>, Vec<f64>)> {
        let si = self.idx.trace_section(level, self.pol);
        self.xic_in(si, mz, tol)
    }

    pub(crate) fn xic_in(
        &mut self,
        si: Option<usize>,
        mz: f64,
        tol: f64,
    ) -> Result<(Vec<f64>, Vec<f64>)> {
        let Some(si) = si else {
            return Ok((Vec::new(), Vec::new()));
        };
        let (lo, hi) = (mz + self.mz_off - tol, mz + self.mz_off + tol);
        let a = self.idx.search(si, lo, false)?;
        let b = self.idx.search(si, hi, true)?;
        let n = self.idx.sections[si].n_scans;
        let y = if b <= a {
            vec![0.0; n]
        } else {
            self.idx.sum_window(si, a, b)?
        };
        let rt = self.idx.arrays(si)?.rt.clone();
        Ok((rt, y))
    }

    /// The XIC of one level into `out` as `[rt(n), y(n)]`, rounded like `xic` (RT to 4 decimals, y to 1) so the numbers
    /// are those `JSON.parse(xic)` gives. Returns n (0 if the section is missing or `out` is shorter than twice
    /// `xic_len`; fewer than `xic_len` when full and SIM scans take turns, `scanturn`).
    pub fn xic_into(&mut self, mz: f64, tol: f64, level: u8, out: &mut [f64]) -> Result<usize> {
        let Some(si) = self.idx.trace_section(level, self.pol) else {
            return Ok(0);
        };
        let n = self.xic_len(level);
        if out.len() < 2 * n {
            return Ok(0);
        }
        if self.turns(level)?.is_some() || n < self.idx.sections[si].n_scans {
            let (rt, y) = self.xic_raw(mz, tol, level)?;
            return Ok(fill(&rt, &y, out));
        }
        let (lo, hi) = (mz + self.mz_off - tol, mz + self.mz_off + tol);
        let a = self.idx.search(si, lo, false)?;
        let b = self.idx.search(si, hi, true)?;
        let y = if b <= a {
            vec![0.0; n]
        } else {
            self.idx.sum_window(si, a, b)?
        };
        Ok(fill(&self.idx.arrays(si)?.rt, &y, out))
    }
}

/// Writes the trace into `out` as `[rt(n), y(n)]`, in time order and rounded as the JSON of `xic` is. Returns n.
fn fill(rt: &[f64], y: &[f64], out: &mut [f64]) -> usize {
    let at = crate::routes::time_order::time_order(rt);
    let d = crate::smallint::decimals(y);
    let rt = crate::routes::time_order::placed(at.as_deref(), rt);
    let y = crate::routes::time_order::placed(at.as_deref(), y);
    let n = rt.len();
    let (t, v) = out.split_at_mut(n);
    for (o, &x) in t.iter_mut().zip(rt.iter()) {
        *o = crate::json::round(x, 4);
    }
    for (o, &x) in v.iter_mut().zip(y.iter()) {
        *o = crate::json::round(x, d);
    }
    n
}
