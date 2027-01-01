//! The scans a reference run already fragmented (`raw ms2 parent --reference`): `op=seen` gives the `(precursor, rt)` of every product-ion scan of one run, and
//! `seen=P:T,P:T` hands that list to `op=parent` of another, so the page asks the same question as the command. The numbers are written in full, never rounded.

use crate::error::Result;
use crate::idxread::Scan;
use crate::json::Out;
use crate::rawms2::{bad, Ask};
use crate::rawscan::ScanOut;
use crate::routes::Routes;

impl<R: crate::idxread::ReadAt> Routes<R> {
    /// `op=seen`: the rows are `[precursor, rt]`, in the order of the scans.
    pub(crate) fn ms2_seen_op(&mut self, _ask: &Ask) -> Result<ScanOut> {
        let seen = self.ms2_seen()?;
        let mut m = Out::default();
        m.raw("\"op\":\"seen\",\"ms_level\":2");
        let rows: Vec<String> = seen
            .iter()
            .map(|&(p, t)| {
                let mut o = Out::default();
                o.floats(&[p, t]);
                o.0
            })
            .collect();
        Ok(ScanOut {
            members: m.0,
            summary: format!("{{\"n_seen\":{}}}", rows.len()),
            n_bins: rows.len(),
            rows,
        })
    }
}

/// The collision energy of a product-ion scan: the last stage of its filter, else the file's value.
pub(crate) fn ce_of(s: &Scan) -> Option<f64> {
    s.path
        .as_ref()
        .and_then(|p| p.last())
        .map(|l| l.2)
        .filter(|c| c.is_finite())
        .or(s.collision_energy)
        .filter(|c| c.is_finite() && *c > 0.0)
}

/// `P:T,P:T`: the scans of a reference run, as `op=seen` gives them.
pub(crate) fn parse_seen(text: &str) -> Result<Vec<(f64, f64)>> {
    let num = |s: &str| s.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    text.split(',')
        .filter(|t| !t.trim().is_empty())
        .map(|t| {
            let (p, r) = t.split_once(':').ok_or_else(|| bad("seen", t))?;
            Ok((
                num(p).filter(|p| *p > 0.0).ok_or_else(|| bad("seen", t))?,
                num(r).ok_or_else(|| bad("seen", t))?,
            ))
        })
        .collect()
}
