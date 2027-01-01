//! The n-alkane series of an open GC-MS run (`api/riladder`, `mzlab-cli peak alkanes`): the peaks of the alkyl ions, the spectrum at each apex and
//! `ri_find`. The same bytes on the site, in the app and from the command line.

use crate::error::Result;
use crate::idxread::ReadAt;
use crate::json::{round, Out};
use crate::peakq_lrauto::{lr_auto_integrate, LrAutoParams};
use crate::ri::Method;
use crate::ri_find::{find, Candidate};
use crate::routes::{Query, Routes};

/// The alkyl ions whose summed trace gives the peaks.
const ALKYL: [f64; 3] = [57.0, 71.0, 85.0];

impl<R: ReadAt> Routes<R> {
    /// The peaks of the run with the spectrum of each apex scan.
    pub fn alkane_candidates(&mut self) -> Result<Vec<Candidate>> {
        let mut rt: Vec<f64> = Vec::new();
        let mut sum: Vec<f64> = Vec::new();
        for mz in ALKYL {
            let (t, y) = self.xic_raw(mz + 0.1, 0.5, 1)?;
            if sum.is_empty() {
                (rt, sum) = (t, y);
            } else {
                for (s, v) in sum.iter_mut().zip(y) {
                    *s += v;
                }
            }
        }
        let auto = lr_auto_integrate(&rt, &sum, f64::MIN, f64::MAX, LrAutoParams::default());
        let mut out = Vec::with_capacity(auto.peaks.len());
        for p in &auto.peaks {
            let t = rt[p.apex];
            let Some(b) = self.binned(1, t - 1e-6, t + 1e-6, None, 0.1, None)? else {
                continue;
            };
            out.push(Candidate {
                rt: t,
                height: p.height,
                ions: b.mz.into_iter().zip(b.y).collect(),
            });
        }
        Ok(out)
    }

    /// `first` (carbon number of the first alkane), `method` (linear or log) and `t0` (min) are optional; the answer is the `ri-ladder/1`
    /// document with the retention times of the alkane-like peaks left out of the series.
    pub fn ri_ladder(&mut self, q: &Query) -> Result<String> {
        let method = Method::parse(q.some("method").unwrap_or("linear"))?;
        let first = q.num("first")?.map(|v| v as u32).filter(|&v| v > 0);
        let t0 = q.num("t0")?;
        let candidates = self.alkane_candidates()?;
        let found = find(&candidates, first, method, t0)?;
        let mut o = Out::default();
        o.raw("{\"schema\":\"ri-ladder/1\",");
        found.ladder.write_members(&mut o);
        o.raw(",\"left_out\":[");
        for (i, t) in found.left_out.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).num(round(*t, 4));
        }
        o.raw("]}");
        Ok(o.0)
    }
}
