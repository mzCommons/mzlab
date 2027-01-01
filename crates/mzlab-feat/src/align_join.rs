//! Joins the rows of one m/z that the drift of the RT between files cut in two (`join_gap` of the alignment).

use crate::align::Item;
use crate::sortc;
use crate::table::FileFeatures;

/// Smallest ratio of the median areas of two groups that may be one compound: a far weaker group is noise, not the rest of a drifting peak.
const JOIN_AREA_RATIO: f64 = 0.05;

/// Joins neighbouring groups (`groups[first..]` of `sorted`, in RT order) less than `gap` apart that no file holds both: the closest first.
/// A compound whose RT drifts by more than `rt_gap` between two files is cut there, and each half would be a row with the other files empty.
pub(crate) fn join_drifted(
    files: &[&FileFeatures],
    sorted: &[(f64, Item)],
    groups: &mut Vec<(usize, usize)>,
    start: usize,
    gap: f64,
) {
    let first = groups.partition_point(|g| g.0 < start);
    if groups.len() - first < 2 {
        return;
    }
    let mut run = groups.split_off(first);
    let mut cuts: Vec<(f64, usize)> = (1..run.len())
        .map(|i| (sorted[run[i].0].0 - sorted[run[i].0 - 1].0, run[i].0))
        .filter(|c| c.0 <= gap)
        .collect();
    sortc::by(&mut cuts, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let median_area = |a: usize, b: usize| {
        let mut v: Vec<f64> = sorted[a..b]
            .iter()
            .map(|x| files[x.1 .0 as usize].area[x.1 .1 as usize])
            .collect();
        sortc::by(&mut v, |x, y| x.total_cmp(y));
        (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
    };
    for (_, at) in cuts {
        let i = run.partition_point(|g| g.0 < at);
        let ((a, b), (c, d)) = (run[i - 1], run[i]);
        // one compound has one peak per file, so a joined group never holds more features than there are files
        if d - a > files.len() {
            continue;
        }
        let mut seen: Vec<u32> = sorted[a..d].iter().map(|x| x.1 .0).collect();
        sortc::ord(&mut seen);
        if seen.windows(2).any(|w| w[0] == w[1]) {
            continue;
        }
        let (x, y) = (median_area(a, b), median_area(c, d));
        if x.min(y) < JOIN_AREA_RATIO * x.max(y) {
            continue;
        }
        run[i - 1] = (a, d);
        run.remove(i);
    }
    groups.append(&mut run);
}
