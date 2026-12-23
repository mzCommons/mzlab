//! The mzML of a synthetic Agilent `.D` has the same SHA-256 with the features of this crate alone and with those of the readers modules (`mzlab-lettori`,
//! which includes this file): the reader is one, the mzML writer has parts behind features (#5528). No laboratory data.

#![allow(clippy::disallowed_methods)]

use mzlab_core::budget::sha256_hex;
use mzlab_core::readers::FileSet;

mod agilent_synth;
mod conv_help;
use agilent_synth::*;

/// Hash of the mzML of `agilent_synth::sample()` written with `keep_flags`; both builds must give exactly this.
const SAME: &str = "9864aa52550124f6593a409473e35bf6382ad386bb70acf652140b4b8fb92531";

#[test]
fn synthetic_d_gives_the_same_mzml_in_both_builds() {
    let (idx, peak) = encode(&sample());
    let out = conv_help::mzml(FileSet {
        members: vec![
            conv_help::member("x.D/AcqData/MSScan.bin", &idx),
            conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
        ],
    });
    // the version of mzLab is written twice (software and conversion report): it changes at every release, the rest must not
    let v = env!("CARGO_PKG_VERSION");
    let text = String::from_utf8_lossy(&out)
        .replace(
            &format!("<software id=\"mzlab\" version=\"{v}\">"),
            "<software id=\"mzlab\" version=\"V\">",
        )
        .replace(
            &format!("&quot;version&quot;:&quot;{v}&quot;"),
            "&quot;version&quot;:&quot;V&quot;",
        );
    let hash = sha256_hex(text.as_bytes());
    // the text is in the message so that a different machine can be compared line by line
    assert!(
        hash == SAME,
        "mzML changed ({hash}):\n{}",
        text.replace('>', ">\n")
    );
}
