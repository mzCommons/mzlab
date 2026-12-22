//! The families of a file with negative scans only, with no polarity chosen: the chloride and the formate adducts join their `[M-H]-`, as with -1.

#[path = "untargeted_common/synth.rs"]
mod synth;

use mzlab_feat::family::{analyse_families, FamParams};
use mzlab_feat::pipeline::{analyse, Steps};
use mzlab_feat::trace::Params;

/// The number of families of an invented molecule of 287.1234 Da read as `polarity`.
fn families(polarity: Option<i8>) -> usize {
    let peaks = [
        (286.1161, 100.0, 3e7),
        (322.0928, 100.0, 5e6),
        (332.1216, 100.0, 8e6),
    ];
    let mut ix = synth::open(synth::peaks_index(&peaks, false));
    let p = Params {
        polarity,
        ..Params::default()
    };
    let (mut f, links) = analyse(&mut ix, &p, &Steps::default()).unwrap();
    assert_eq!(f.len(), 3);
    analyse_families(&mut ix, &mut f, &links, &p, &FamParams::default()).unwrap();
    let mut ids = f.family_id.clone();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

#[test]
fn a_negative_file_is_read_as_negative() {
    assert_eq!(families(Some(-1)), 1);
    assert_eq!(families(None), 1);
}
