//! Counts of the `audit_losses` example (#6251), on invented spectra.
#[allow(dead_code)]
#[path = "../examples/audit_losses.rs"]
mod example;

use example::{audit, Audit};
use mzlab_lib::clean::{CleanOpts, MAX_MZ, MAX_PEAKS};
use mzlab_lib::spec::Spectrum;
use std::io::Cursor;

#[test]
fn cumulative_counts_and_parser_rejections() {
    let data = b"BEGIN IONS\nPEPMASS=200\n50 100\n50.01 20\n60 0.5\n70 10\n199 50000\nEND IONS\nBEGIN IONS\nPEPMASS=200\n199 1\nEND IONS\nBEGIN IONS\n70 1\nEND IONS\n";
    let r = audit(Cursor::new(data), "private.mgf", 1).unwrap();
    assert!(!r.to_string().contains("private"));
    assert_eq!(r["parser"]["no_precursor"], 1);
    let stages = r["stages"].as_array().unwrap();
    for (row, expected) in stages.iter().zip([6, 6, 4, 3, 2, 1, 1, 1]) {
        assert_eq!(row["peaks"], expected);
    }
    assert_eq!(stages[1]["spectra"], 2);
    assert_eq!(stages[2]["spectra"], 1);
    assert_eq!(r["spectra_with_fewer_peaks"], 2);
    assert!(audit(Cursor::new(data), "a.mgf", 0).is_err());
    assert!(audit(Cursor::new(data), "a.mgf", MAX_PEAKS + 1).is_err());
}

#[test]
fn grid_collisions_and_an_invalid_precursor_have_separate_counts() {
    let mut a = Audit::default();
    let opts = CleanOpts {
        centroid_da: 0.0,
        ..Default::default()
    };
    let mut s = Spectrum {
        ei: true,
        mz: vec![80.000001, 80.000002],
        it: vec![1.0, 1.0],
        ..Default::default()
    };
    a.add(&s, opts);
    assert_eq!(a.counts[5], (1, 2));
    assert_eq!(a.counts[7], (1, 1));
    assert_eq!(a.moved, 2);
    s.prec = MAX_MZ;
    a.add(&s, opts);
    assert_eq!(a.counts[6], (2, 2));
    assert_eq!(a.counts[7], (1, 1));
}
