//! The BPC of a `.wiff` sample: the mzML writer reads every scan once and `WiffReader::watch`
//! notes its base peak on the way, so the chromatograms are listed with the BPC only after that pass and no scan is ever decoded twice.

use super::chromatograms::total;
use super::reader::WiffReader;
use crate::error::Result;
use crate::mzml::{ChromKind, Chromatogram, Spectrum};
use crate::readers::ChromatogramEntry;

impl WiffReader {
    /// Notes the base peak of scan `k` of injection `c` (the mzML writer reads every scan once, in order; the BPC comes from these).
    pub(super) fn watch(&mut self, c: usize, k: usize, s: &Spectrum) {
        let Some(p) = self.parts.get_mut(c) else {
            return;
        };
        if p.bpc.len() != p.scans.len() {
            (p.bpc, p.bpc_seen) = (vec![f64::NAN; p.scans.len()], 0);
        }
        let Some(slot) = p.bpc.get_mut(k) else { return };
        p.bpc_seen += slot.is_nan() as usize;
        *slot = (0..s.mz.len())
            .map(|i| s.intensity_f64(i))
            .fold(0.0, f64::max);
    }

    /// The BPC of injection `c` when the chromatogram list leaves it out (`RowBase::later`): a point for each point of the TIC, the base peak the list knew
    /// (an MRM block, an empty row) or the one `watch` noted; none until every scan went through `watch`.
    pub(super) fn bpc_chroms(&mut self, c: usize) -> Result<Vec<Chromatogram>> {
        self.ready(c)?;
        let time = self
            .chromatograms(c)?
            .iter()
            .find(|h| h.kind == ChromKind::Tic)
            .map(|h| h.time.clone())
            .unwrap_or_default();
        let p = self.part(c)?;
        if !p.rows.later || p.bpc.is_empty() || p.bpc_seen != p.scans.len() {
            return Ok(Vec::new());
        }
        let mut seen = vec![None; p.w.records.len()];
        for (&i, &base) in p.scans.iter().zip(&p.bpc) {
            if let Some(x) = seen.get_mut(i) {
                *x = Some(base);
            }
        }
        let rows = p.rows.rec.iter().zip(&p.rows.bpc);
        let bpc: Option<Vec<f64>> = rows
            .map(|(&i, known)| known.or(seen.get(i).copied().flatten()))
            .collect();
        Ok(match bpc {
            Some(v) if v.len() == time.len() => {
                vec![total(1, "BPC".into(), ChromKind::Bpc, time, v)]
            }
            _ => Vec::new(),
        })
    }

    /// Adds the BPC chromatograms of injection `c` to the list `v` (right after the TIC, as `Wiff::visit` orders them).
    pub(super) fn list_bpc(&mut self, c: usize, v: &mut Vec<ChromatogramEntry>) -> Result<()> {
        let bpc = self.bpc_chroms(c)?;
        let at = v
            .iter()
            .position(|x| x.tipo == ChromKind::Tic)
            .map_or(0, |i| i + 1);
        v.splice(
            at..at,
            bpc.iter().map(|h| ChromatogramEntry {
                id: h.id.clone(),
                tipo: h.kind,
                unita: h.unit.clone(),
            }),
        );
        Ok(())
    }
}
