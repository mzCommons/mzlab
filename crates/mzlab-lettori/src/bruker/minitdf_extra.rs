//! What the miniTDF reader says of a spectrum besides its points: the precursor, and the points of a survey frame before the sum
//! over the mobility scans.
use super::super::minitdf_tables::survey;
use super::MiniTdf;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{CvPar, Frame, Precursore, SpectrumExtra};

impl MiniTdf {
    /// The points of survey frame `k` before the sum, each with its 1/K0. `None` for a product spectrum, without a calibration that
    /// covers the scans and for a block that does not decode.
    pub(super) fn unadded(&mut self, k: usize) -> Option<Frame> {
        let r = self.rows.get(k).filter(|r| !r.ms2)?.clone();
        let bin = self.bins[0].as_mut()?;
        let (p, scans) = survey(&mut *bin.data, bin.dim, r.offset, r.peaks, &self.limits).ok()?;
        let ramp = self.ramp.get(..scans)?;
        let mz = |x: &(u64, u32, u64)| self.axis.get(x.0 as usize).copied();
        Some(Frame {
            mz: p.iter().map(mz).collect::<Option<_>>()?,
            intensity: p.iter().map(|x| x.2 as f32).collect::<Vec<_>>().into(),
            mobility: p
                .iter()
                .map(|x| ramp[x.1 as usize] as f32)
                .collect::<Vec<_>>()
                .into(),
            array: 0,
            curve: None,
        })
    }

    pub(super) fn said(&self, s: &Spectrum) -> SpectrumExtra {
        let mut e = SpectrumExtra::default();
        let Some(r) = self.rows.get(s.index).filter(|r| r.ms2) else {
            return e;
        };
        // the export holds the selected ion, not the isolation window: no window is written
        e.precursors.extend(r.mz.map(|mz| Precursore {
            selected_mz: Some(mz),
            charge: r.charge,
            intensity: r.intensity,
            energy: r.ce.map(|x| ("MS:1000045".to_string(), x)),
            ..Precursore::default()
        }));
        e.scan_params.extend(r.k0.map(|k| {
            CvPar::new("MS:1002815", "inverse reduced ion mobility", k)
                .with_unit("MS:1002814", "volt-second per square centimeter")
        }));
        e
    }
}
