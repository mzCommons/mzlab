//! A file whose scans state no polarity (a GC-MS run) is one series, not a file of two polarities: the untargeted detection reads it with no choice and
//! gives the features of the positive choice. A few scans without polarity in a positive file change nothing either (#7564).
#![cfg(feature = "untargeted")]

#[path = "untargeted_common/synth.rs"]
mod synth;

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::nature::{one_polarity, stated_polarities};
use mzlab_feat::untargeted::pipeline::{run_file, UntParams};

const SCANS: usize = 200;

/// The synthetic positive run in which the scans of `silent` lose the term of their polarity.
fn index(silent: impl Fn(usize) -> bool) -> Vec<u8> {
    let text = String::from_utf8(synth::mzml(SCANS, 40)).unwrap();
    let mut out = String::new();
    for (k, part) in text.split("<spectrum ").enumerate() {
        out += if k == 0 { "" } else { "<spectrum " };
        if k > 0 && silent(k - 1) {
            assert!(part.contains("MS:1000130"));
            // the term of the centroid spectrum, which says nothing of the polarity
            out += &part
                .replace("MS:1000130", "MS:1000127")
                .replace("positive scan", "centroid spectrum");
        } else {
            out += part;
        }
    }
    let text = out.into_bytes();
    let mut src = text.clone();
    let p = prepare(&mut src, text.len() as u64, "x.mzML").unwrap();
    build_mzml_to_vec(&p.table, &text, 64 << 20).unwrap().0
}

fn features(bytes: Vec<u8>, polarity: Option<i8>) -> String {
    let p = UntParams {
        polarity,
        ..UntParams::default()
    };
    format!("{:?}", run_file(&mut synth::open(bytes), &p).unwrap())
}

#[test]
fn a_file_that_states_no_polarity_is_one_series() {
    let bytes = index(|_| true);
    let ix = synth::open(bytes.clone());
    assert_eq!(stated_polarities(&ix), (0, 0));
    assert!(one_polarity(&ix, None).is_ok());
    let open = features(bytes.clone(), None);
    assert!(open.contains("height"), "no feature: {open}");
    assert_eq!(open, features(bytes, Some(1)));
}

#[test]
fn some_scans_without_polarity_do_not_make_a_second_polarity() {
    let bytes = index(|k| k % 50 == 0);
    let ix = synth::open(bytes.clone());
    assert_eq!(stated_polarities(&ix), (SCANS - SCANS / 50, 0));
    assert!(one_polarity(&ix, None).is_ok());
    assert_eq!(features(bytes.clone(), None), features(bytes, Some(1)));
}
