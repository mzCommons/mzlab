//! What a download tells the page (`lib-progress`; the page builds the same numbers in `mzlab/web/libreria-scarica.js`).

use std::time::{Duration, Instant};

use serde::Serialize;

use super::Package;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Progress {
    pub id: String,
    pub piece: usize,
    pub pieces: usize,
    pub bytes: u64,
    pub total: u64,
    /// After the last piece of a slim package: `"unpack"` (the pieces become the slim file), then `"index"` (its Flash index is built).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<&'static str>,
    /// Share of the two phases that is done, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frac: Option<f64>,
    /// The line is down and the download waits for its next try.
    pub waiting: bool,
}

/// The progress of the two phases after the download: at a new phase, then at most every 150 ms.
pub(super) struct Prepare<'a> {
    base: Progress,
    last: Instant,
    progress: &'a mut dyn FnMut(Progress),
}

impl<'a> Prepare<'a> {
    pub(super) fn new(pkg: &Package, progress: &'a mut dyn FnMut(Progress)) -> Self {
        let n = pkg.pieces.len();
        Prepare {
            base: Progress {
                id: pkg.id.clone(),
                piece: n,
                pieces: n,
                bytes: pkg.size,
                total: pkg.size,
                ..Default::default()
            },
            last: Instant::now(),
            progress,
        }
    }
    pub(super) fn say(&mut self, phase: &'static str, frac: f64) {
        if self.base.phase == Some(phase) && self.last.elapsed() < Duration::from_millis(150) {
            return;
        }
        self.last = Instant::now();
        self.base.phase = Some(phase);
        self.base.frac = Some(frac.min(1.0));
        (self.progress)(self.base.clone());
    }
}
