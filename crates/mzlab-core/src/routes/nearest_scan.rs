//! `/api/nearest_scan?rt=T[&level=N][&filter=F][&precursor=P][&mz=M&tol=D]`: the scan nearest to a time, and for an ion of a run that switches the FAIMS
//! voltage, or a fragment of a DIA run, the scan of that cycle where it is highest.

use crate::error::Result;
use crate::idxread::ReadAt;
use crate::json::Out;
use crate::routes::{Query, Routes};

impl<R: ReadAt> Routes<R> {
    /// In a trace that joins the scans of each cycle (FAIMS voltages, DIA windows), the scan of the cycle of scan `id` where the ion `(m/z, half window)`
    /// is highest: it may not be in the nearest one. `id` itself in any other trace, or where no scan of the cycle has the ion.
    fn scan_of_ion(&mut self, id: usize, level: u8, (mz, tol): (f64, f64)) -> Result<usize> {
        let Some((of, _)) = self.idx.trace_joins(level, self.pol) else {
            return Ok(id);
        };
        let Some(si) = self.idx.trace_section(level, self.pol) else {
            return Ok(id);
        };
        let (_, y) = self.xic_own(mz, tol, level)?;
        let ids = &self.idx.arrays(si)?.scan_ids;
        let Some(at) = ids.iter().position(|&i| i as usize == id) else {
            return Ok(id);
        };
        let mut best = (0.0, id);
        for ((&g, &v), &i) in of.iter().zip(&y).zip(ids) {
            if g == of[at] && v > best.0 {
                best = (v, i as usize);
            }
        }
        Ok(best.1)
    }

    pub(super) fn nearest_scan(&mut self, q: &Query) -> Result<Option<String>> {
        // an exact lookup by identity never falls back to the nearest scan
        if q.some("exact").is_some() {
            return self.exact_scan(q);
        }
        let Some(rt) = q.num("rt")? else {
            return Ok(None);
        };
        let level = q.level();
        let filter = q.get("filter");
        let precursor = q.num("precursor")?;
        let si = match filter.filter(|f| !f.is_empty()) {
            Some(_) => self.idx.section_of(level, self.pol),
            None => self.idx.trace_section(level, self.pol),
        };
        let Some(si) = si else {
            return Ok(None);
        };
        let fl = self.filtro(filter)?;
        let (ar, scans) = self.idx.arrays_scans(si)?;
        let mut best: Option<(f64, usize)> = None;
        for &id in &ar.scan_ids {
            let s = &scans[id as usize];
            let ok = match (&fl, precursor) {
                (Some(f), _) => f.passes(id as usize, s),
                (None, Some(p)) => (s.prec(-100.0) - p).abs() <= 0.6,
                (None, None) => true,
            };
            if ok {
                let d = (s.rt - rt).abs();
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, id as usize));
                }
            }
        }
        let Some((_, id)) = best else { return Ok(None) };
        let ion = q.num("mz")?.zip(q.num("tol")?);
        let id = match ion.filter(|_| fl.is_none() && precursor.is_none()) {
            Some(ion) => self.scan_of_ion(id, level, ion)?,
            None => id,
        };
        let s = &self.idx.scans[id];
        let mut o = Out::default();
        o.raw("{\"rt\":")
            .num(s.rt)
            .raw(",\"sid\":")
            .int(id as i64)
            .raw(",\"filter\":")
            .str(&s.filter)
            .raw("}");
        Ok(Some(o.0))
    }
}
