//! Whether a file measured the window of a target. A row with no peak says `no_peak` (absent) only when the scans were there; otherwise it says
//! `no_scans` (not measured). A target with no RT of its own is searched in the whole run, and is judged on the longest run of the series.

use super::run::Row;
use super::targets::Target;

pub(super) const NO_SCANS: &str = "warn.quant.targets.noScans";

/// Whether the file measured the window `[a, b]`: a scan inside it, and its centre (where the peak is expected, as in `gapfill`) between the first
/// and the last scan. A run cut or stopped before the target did not measure it.
pub(super) fn measured(rt: &[f64], (a, b): (f64, f64)) -> bool {
    let mid = (a + b) / 2.0;
    rt.iter().any(|x| (a..=b).contains(x))
        && rt.first().is_some_and(|x| *x <= mid)
        && rt.last().is_some_and(|x| *x >= mid)
}

/// The last scan of the longest run, in min.
pub(super) fn longest_run<'a>(rows: impl Iterator<Item = &'a Row>) -> f64 {
    rows.filter_map(|r| Some(r.span?.1)).fold(0.0, f64::max)
}

/// A window that holds the longest run of the series has no time of its own (a suspect searched at any RT), so its centre says nothing: the target
/// is absent, unless the run of the file stopped before half of the longest one.
pub(super) fn whole_run(rows: &mut [Row], targets: &[Target], longest: f64) {
    for r in rows.iter_mut().filter(|r| r.flags == ["no_scans"]) {
        let (Some((first, last)), t) = (r.span, &targets[r.target]) else {
            continue;
        };
        let holds = t.rt_min + r.rt_shift <= first && t.rt_max + r.rt_shift >= longest;
        if holds && last >= longest / 2.0 {
            r.flags = vec!["no_peak"];
        }
    }
}
