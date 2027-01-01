//! What the spectra of a timsTOF run give the index (TIC off the survey scans, base peak), and what a decoding thread of the index build needs:
//! each frame is decoded once, whether this reader or a thread does it.
use super::*;

impl BrukerReader {
    /// What the points `y` of spectrum `k`, just decoded, give the index and the BPC: its base peak and, off the survey scans (whose TIC is in `Frames`),
    /// its TIC. The same sums as `sum_points`, also for no points. So `maxima[k]` known means the TIC is there too.
    pub(super) fn noted(&mut self, k: usize, y: &[f64]) {
        self.maxima[k] = Some(maximum(y));
        if self.desc[k].livello != 1 {
            self.indice[k].tic = match self.tsf {
                true => y.iter().sum(),
                false => y.iter().fold(0.0, |t, &x| t + x),
            };
        }
    }

    /// The TIC of the spectra cut from a frame and not decoded yet, summed from their points (a frame's own sum is in `Frames`).
    pub(super) fn complete(&mut self) -> Result<()> {
        if self.known_tic {
            return Ok(());
        }
        for k in 0..self.desc.len() {
            if self.desc[k].livello != 1 && self.maxima[k].is_none() {
                // a frame that cannot be read leaves a 0: the error comes when the spectrum itself is asked for
                let d = self.desc[k].clone();
                if let Some(t) = self.sum_points(&d) {
                    self.indice[k].tic = t;
                }
            }
        }
        self.known_tic = true;
        Ok(())
    }

    /// The sum of the intensities of spectrum `d`; for a TDF frame straight from the points of its scan ranges (the counts are whole numbers, so the order of the sum does not matter).
    fn sum_points(&mut self, d: &Desc) -> Option<f64> {
        if self.tsf {
            return self.points(d).ok().map(|(_, y, _)| y.iter().sum());
        }
        let p = self.peaks(d.frame).ok()?;
        Some(sum_scan(p, &d.scan))
    }

    /// What a decoding thread holds besides the rows: a frame's peaks and the database.
    pub(super) fn decoder_bytes(&self) -> usize {
        let most = self.data.frames.iter().map(|f| f.peaks).max().unwrap_or(0);
        usize::try_from(most.saturating_mul(16).saturating_add(self.dim_db)).unwrap_or(usize::MAX)
    }

    /// Spectrum `k` for a decoding thread: a frame too large for its queue is left to the caller's reader before it is decoded.
    pub(super) fn bounded_scan(&mut self, c: usize, k: usize, limit: usize) -> Option<Spectrum> {
        let frame = self.desc.get(k)?.frame;
        if self.data.frames[frame].peaks > (limit as u64).saturating_mul(4) {
            return None;
        }
        self.scan(c, k).ok()
    }

    /// Spectrum `k` was decoded by a thread: it counts as decoded here.
    pub(super) fn take_decoded(&mut self, c: usize, k: usize, s: &Spectrum) -> Result<()> {
        self.one(c)?;
        if k >= self.desc.len() {
            return Err(bad_index(k));
        }
        match &s.wide {
            Some(y) => self.noted(k, y),
            None => {
                let y: Vec<f64> = s.intensity.iter().map(|&x| f64::from(x)).collect();
                self.noted(k, &y);
            }
        }
        Ok(())
    }
}
