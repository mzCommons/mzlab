//! The optical (DAD / PDA) spectra of the files the mzML reader of this module takes: numpress and zstd mzML, mzMLb, mzPeak, as the matrix the engine's `mzml_dad` makes
//! of a plain mzML. Each spectrum goes the way of a scan (`NumpressReader::element`), its wavelengths in the place of the m/z: the parser is in the module already.

use mzlab_core::error::Result;
use mzlab_core::wiff::dad::DadData;

use super::mzml_numpress::NumpressReader;

/// The terms that keep an optical spectrum out of the parser, and what they are for this read (the same length: they change in place).
const AS_SCAN: [(&[u8; 10], &[u8; 10]); 4] = [
    (b"MS:1000804", b"MS:1000294"),
    (b"MS:1000805", b"MS:1000294"),
    (b"MS:1000806", b"MS:1000294"),
    (b"MS:1000617", b"MS:1000514"),
];
const START_TIME: &[u8; 10] = b"MS:1000016";

/// Gives the optical spectrum `xml` the terms of a scan; whether it says its time.
fn as_scan(xml: &mut [u8]) -> bool {
    let mut timed = false;
    for i in 10..xml.len() {
        let term = &mut xml[i - 10..i];
        timed |= term == START_TIME;
        if let Some((_, to)) = AS_SCAN.iter().find(|(from, _)| term == *from) {
            term.copy_from_slice(*to);
        }
    }
    timed
}

impl NumpressReader {
    /// The optical matrix of the file, on the wavelengths of its first spectrum: one on another grid cannot join it. A spectrum without a time or whose arrays
    /// cannot be read is left out, as `mzml_dad` leaves it.
    pub(super) fn uv_matrix(&mut self) -> Result<Option<DadData>> {
        let (mut time_min, mut matrix_mau) = (Vec::new(), Vec::new());
        let mut nm: Vec<f64> = Vec::new();
        for i in 0..self.optical.len() {
            let (a, b) = self.optical[i];
            let mut xml = self.element(a, b)?;
            let timed = as_scan(&mut xml);
            let Some(s) = self.parsed(&xml)?.0.filter(|s| timed && !s.mz.is_empty()) else {
                continue;
            };
            if nm.is_empty() {
                nm = s.mz;
            } else if s.mz != nm {
                continue;
            }
            time_min.push(s.rt);
            matrix_mau.extend_from_slice(&s.intensity);
        }
        let (Some(&start), Some(&stop), Some(&end)) = (nm.first(), nm.last(), time_min.last())
        else {
            return Ok(None);
        };
        Ok(Some(DadData {
            // the writer of an mzML does not ask for the trace: a module of the page leaves it out
            #[cfg(not(target_family = "wasm"))]
            twc_mau: self.total_trace(time_min.len()),
            #[cfg(target_family = "wasm")]
            twc_mau: Vec::new(),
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
    #[cfg(not(target_family = "wasm"))]
    fn total_trace(&mut self, rows: usize) -> Vec<f64> {
        self.trace("TWC")
            .ok()
            .filter(|c| c.intensity.len() == rows)
            .map_or_else(Vec::new, |c| c.intensity)
    }
}
