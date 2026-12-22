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

#[test]
fn acetate_joins_only_the_negative_family_and_leaves_a_near_miss_separate() {
    use mzlab_core::elements::{mass, parse_formula};
    let neutral = |s| mass(&parse_formula(s).unwrap());
    let base = neutral("C12H17ClN2O3S") - mzlab_feat::iimn::proton();
    let acetate = base + neutral("C2H4O2");
    let peaks = [
        (base, 100.0, 3e7),
        (acetate, 100.0, 8e6),
        (acetate + neutral("H") / 10.0, 100.0, 5e6),
    ];
    for polarity in [None, Some(-1), Some(1)] {
        let positive = polarity == Some(1);
        let mut ix = synth::open(synth::peaks_index(&peaks, positive));
        let p = Params {
            polarity,
            ..Params::default()
        };
        let (mut f, links) = analyse(&mut ix, &p, &Steps::default()).unwrap();
        assert_eq!(f.len(), peaks.len());
        analyse_families(&mut ix, &mut f, &links, &p, &FamParams::default()).unwrap();
        let id = &f.family_id;
        assert_eq!(id[0] == id[1], !positive);
        assert_ne!(id[0], id[2]);
        assert_ne!(id[1], id[2]);
    }
}
