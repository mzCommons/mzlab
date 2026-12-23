//! The points of a spectrum before they were added over the ion mobility (`SpectrumExtra::frame`): what the mzML holds in place of the added points.

use super::SpectrumExtra;
use crate::mzml::Spectrum;

/// One point per m/z and mobility, sorted by m/z (equal m/z in the order of the mobility ramp). The three arrays have one length.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    pub mz: Vec<f64>,
    pub intensity: Vec<f32>,
    /// Inverse reduced ion mobility, 1/K0 in V·s/cm², or the drift time in ms (`drift`).
    pub mobility: Vec<f32>,
    /// The mobility is a drift time.
    pub drift: bool,
}

/// The frame of `extra` when it is the one of `sp`: what the writer puts in place of its points.
pub(super) fn of<'a>(sp: &Spectrum, extra: &'a SpectrumExtra) -> Option<&'a Frame> {
    extra.frame.as_ref().filter(|f| f.belongs(sp))
}

impl Frame {
    /// Whether these are the points of `sp`: added by equal m/z they give its m/z and intensities. A step that changed the points of the spectrum
    /// (a filter, a centroid pass) leaves a frame that no longer belongs to it, and the spectrum is written as it is.
    pub(super) fn belongs(&self, sp: &Spectrum) -> bool {
        let n = self.mz.len();
        if self.intensity.len() != n || self.mobility.len() != n {
            return false;
        }
        let mut points = self.mz.iter().zip(&self.intensity).peekable();
        for (i, mz) in sp.mz.iter().enumerate() {
            let mut sum = 0.0;
            let mut any = false;
            while let Some((_, y)) = points.next_if(|p| p.0 == mz) {
                sum += f64::from(*y);
                any = true;
            }
            let shown = match &sp.wide {
                Some(w) => w.get(i).copied(),
                None => sp.intensity.get(i).copied().map(f64::from),
            };
            if !any || shown != Some(sum) {
                return false;
            }
        }
        points.next().is_none()
    }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
