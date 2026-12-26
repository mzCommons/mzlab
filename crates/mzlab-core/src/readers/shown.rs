//! What the page shows of the account of a read (`Losses`): one number and one cause, and the damaged chromatograms, which take no spectrum away.

use super::{Losses, DETECTOR_LOST, SPECTRUM_DAMAGED, TRUNCATED, WIFF_NO_MASSES};

/// What `Losses::shown_cause` says when only chromatograms were damaged: a text of the page, never a `cause` (that is `SPECTRUM_DAMAGED`).
pub const TRACES_ONLY: &str = "warn.file.damagedTrace";

/// What `Losses::shown_cause` says of a file that ends early with every spectrum listed (`Losses::with_cut_end`): no spectrum is missing, so the count is 0
/// and `TRUNCATED` alone would say nothing. A text of the page, never a `cause`.
pub const CUT_END: &str = "warn.file.cutEnd";

/// Cause of a binary file that was copied in text mode and is read whole, as its original (`Losses::with_text_copy`): a notice, nothing is missing.
pub const TEXT_COPY: &str = "warn.file.textCopy";

impl Losses {
    /// The same read of a file `copied` in text mode: it stays complete, and `TEXT_COPY` is its cause when it has no other.
    pub fn with_text_copy(self, copied: bool) -> Losses {
        Losses {
            cause: if copied && self.cause.is_empty() {
                TEXT_COPY
            } else {
                self.cause
            },
            ..self
        }
    }
    /// The same read with `n` more damaged chromatograms, left out or cut: the spectra stay as counted, and the cause is `SPECTRUM_DAMAGED` when nothing
    /// else is missing.
    pub fn with_traces(self, n: usize) -> Losses {
        Losses {
            traces: self.traces + n,
            cause: if n > 0 && self.cause.is_empty() {
                SPECTRUM_DAMAGED
            } else {
                self.cause
            },
            ..self
        }
    }
    /// Only chromatograms were damaged: every spectrum is read.
    fn only_traces(&self) -> bool {
        self.cause == SPECTRUM_DAMAGED && self.lost() == 0 && self.traces > 0
    }
    /// The cause as the page shows it beside `shown`: `cause`, `TRACES_ONLY` when the count is of chromatograms, or `CUT_END`.
    pub fn shown_cause(&self) -> &'static str {
        if self.only_traces() {
            TRACES_ONLY
        } else if self.cause == TRUNCATED && self.lost() == 0 {
            CUT_END
        } else {
            self.cause
        }
    }
    /// The number the page shows with the cause: the items missing, or the detectors, the damaged chromatograms or the MRM traces with no masses when
    /// only they are.
    pub fn shown(&self) -> usize {
        if self.cause == DETECTOR_LOST {
            self.detectors
        } else if self.cause == WIFF_NO_MASSES {
            self.headers
        } else if self.only_traces() {
            self.traces
        } else {
            self.lost()
        }
    }
}
