//! Tests of `uv_bands.rs`: the rows of one narrow peak when `detect_peaks` returns nested ranges.
use super::*;

fn peak(lo: usize, apex_i: usize, hi: usize, height: f64) -> Peak {
    Peak {
        lo,
        hi,
        apex_i,
        height,
        area: height,
        n_scans: hi - lo + 1,
        snr: 50.0,
    }
}
fn apexes(p: &[Peak]) -> Vec<(usize, usize, usize)> {
    one_per_apex(p)
        .iter()
        .map(|k| (k.lo, k.apex_i, k.hi))
        .collect()
}

#[test]
fn nested_ranges_of_one_peak_are_one_row() {
    // the peak, the same apex in a narrower range, and two pieces of its flanks with the apex on their edge
    let p = [
        peak(100, 120, 150, 50.0),
        peak(112, 120, 128, 40.0),
        peak(130, 130, 149, 9.0),
        peak(101, 111, 112, 12.0),
    ];
    assert_eq!(apexes(&p), [(100, 120, 150)]);
}

#[test]
fn resolved_peaks_and_a_shoulder_with_its_own_apex_stay() {
    // side by side with a shared edge, a shoulder inside the range of the tall one, and one far away
    let p = [
        peak(100, 120, 140, 50.0),
        peak(140, 150, 165, 30.0),
        peak(128, 133, 139, 10.0),
        peak(300, 301, 302, 5.0),
    ];
    assert_eq!(apexes(&p).len(), 4);
}
