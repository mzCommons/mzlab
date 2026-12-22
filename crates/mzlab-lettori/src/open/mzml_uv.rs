//! The optical (DAD / PDA) spectra of the files the mzML reader of this module takes: numpress and zstd mzML, mzMLb, mzPeak, as the matrix the engine's `mzml_dad` makes
//! of a plain mzML. Each spectrum goes the way of a scan (`NumpressReader::element`), its wavelengths in the place of the m/z: the parser is in the module already.

#[cfg(not(target_family = "wasm"))]
use std::sync::Arc;

use mzlab_core::error::Result;
use mzlab_core::mzml::{self, Item};
use mzlab_core::wiff::dad::DadData;

use super::mzml_numpress::NumpressReader;

/// The matrix kept between two views (`Some(None)`: the file has none). A conversion asks for it once and keeps nothing.
#[cfg(not(target_family = "wasm"))]
pub(super) type Held = Option<Option<Arc<DadData>>>;
#[cfg(target_family = "wasm")]
pub(super) type Held = ();

/// The terms that keep an optical spectrum out of the parser, and what they are for this read.
const AS_SCAN: [(&str, &str); 4] = [
    ("\"MS:1000804\"", "\"MS:1000294\""),
    ("\"MS:1000805\"", "\"MS:1000294\""),
    ("\"MS:1000806\"", "\"MS:1000294\""),
    ("\"MS:1000617\"", "\"MS:1000514\""),
];

impl NumpressReader {
    /// (time in minutes, wavelengths, absorbance) of the optical spectrum at `a..b`; `None` for one without a time or whose arrays cannot be read.
    fn uv_row(&mut self, a: u64, b: u64) -> Result<Option<(f64, Vec<f64>, Vec<f32>)>> {
        let byte = self.element(a, b)?;
        let mut text = String::from_utf8_lossy(&byte).into_owned();
        if !text.contains("\"MS:1000016\"") {
            return Ok(None);
        }
        for (from, to) in AS_SCAN {
            text = text.replace(from, to);
        }
        let mut row = None;
        mzml::parse_one(&self.whole(text.as_bytes())?, |it| {
            if let Item::Spectrum(s) = it {
                row = Some((s.rt, s.mz, s.intensity));
            }
        })?;
        Ok(row.filter(|(_, nm, y)| !nm.is_empty() && nm.len() == y.len()))
    }

    /// The optical matrix of the file, on the wavelengths of its first spectrum: one on another grid cannot join it.
    pub(super) fn uv_matrix(&mut self) -> Result<Option<DadData>> {
        let (mut time_min, mut matrix_mau) = (Vec::new(), Vec::new());
        let mut nm: Vec<f64> = Vec::new();
        for i in 0..self.optical.len() {
            let (a, b) = self.optical[i];
            let Some((t, wl, y)) = self.uv_row(a, b)? else {
                continue;
            };
            if nm.is_empty() {
                nm = wl;
            } else if wl != nm {
                continue;
            }
            time_min.push(t);
            matrix_mau.extend(y);
        }
        let (Some(&start), Some(&stop), Some(&end)) = (nm.first(), nm.last(), time_min.last())
        else {
            return Ok(None);
        };
        Ok(Some(DadData {
            twc_mau: self.total_trace(time_min.len()),
            duration_min: end,
            time_min,
            wl_step_nm: if nm.len() > 1 {
                (stop - start) / (nm.len() - 1) as f64
            } else {
                1.0
            },
            wavelengths_nm: nm,
            wl_start_nm: start,
            wl_stop_nm: stop,
            matrix_mau,
        }))
    }

    /// The total wavelength trace of the file when it has one point per row, else none.
    fn total_trace(&mut self, rows: usize) -> Vec<f64> {
        self.trace("TWC")
            .ok()
            .filter(|c| c.intensity.len() == rows)
            .map_or_else(Vec::new, |c| c.intensity)
    }

    /// What `view` says of the matrix, read at the first view.
    #[cfg(not(target_family = "wasm"))]
    pub(super) fn uv_view(
        &mut self,
        view: impl FnOnce(&DadData) -> Option<String>,
    ) -> Result<Option<String>> {
        if self.uv.is_none() {
            self.uv = Some(self.uv_matrix()?.map(Arc::new));
        }
        Ok(self.uv.as_ref().and_then(Option::as_deref).and_then(view))
    }
}
