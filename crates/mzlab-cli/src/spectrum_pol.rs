//! `--polarity` of the spectrum commands, and the refusal of a mean over scans that must stay apart: positive with negative, or the profile with the
//! centroid events of a Shimadzu run. The page shows each as an item of its own; the command line has the whole file, so the request says which.

use mzlab_core::error::{Error, Result};

use crate::extract::{Parsed, Sample};

/// `--polarity +|-`: 1, -1, or `None` when not given.
pub(crate) fn option(p: &Parsed) -> std::result::Result<Option<i8>, String> {
    Ok(match p.get("--polarity") {
        None => None,
        Some("+") => Some(1),
        Some("-") => Some(-1),
        Some(v) => return Err(format!("--polarity takes + or -, not {v}")),
    })
}

/// Fails when the scans of `level` in the window (of the channel `chan`, if one is asked) would be averaged across polarities or kinds.
pub(crate) fn check(
    s: &mut Sample,
    level: u8,
    window: (f64, f64),
    chan: Option<&str>,
) -> Result<()> {
    let filt = chan.map(|c| format!("channel:{c}"));
    let prec = s.precursor.filter(|_| level > 1);
    match s
        .routes
        .spectrum_mix(level, window, prec, filt.as_deref())?
    {
        Some("polarities") => Err(Error::new("err.spectrum.polarities")),
        Some(_) => Err(Error::new("err.spectrum.kinds")),
        None => Ok(()),
    }
}

/// A scan of polarity `p` is among the ones read (one that states none goes with both).
pub(crate) fn reads(s: &Sample, p: i8) -> bool {
    p == 0 || s.routes.pol.is_none_or(|q| q == p)
}

/// `--scan` names one scan: a `--polarity` that is not its own is a request with no answer.
pub(crate) fn of_scan(s: &Sample, i: usize) -> Result<()> {
    if reads(s, s.routes.idx.scans[i].polarity) {
        return Ok(());
    }
    Err(Error::new("err.spectrum.polarity.scan"))
}

/// The blank of `--minus` is read in the polarity of the spectrum it is taken from: the one asked for, or that of the scan `sid`.
pub(crate) fn for_blank(s: &Sample, sid: Option<usize>, blank: &mut Sample) {
    let of = |i: usize| Some(s.routes.idx.scans[i].polarity).filter(|p| *p != 0);
    blank.routes.pol = s.routes.pol.or_else(|| sid.and_then(of));
}
