//! A file of an open format cut after its last scan opens with every scan and says that it ends too early: mzXML and mzData without their closing tag,
//! mzMLb and mz5 shorter than their superblock says. The whole files say nothing.
#![cfg(all(feature = "mzxml", feature = "hdf5"))]

mod common;

use common::file_set;
use mzlab_core::readers::{Limits, TRUNCATED};

/// The scans read and the warning of the file, `None` when its reading lost nothing.
fn read(name: &str, b: &[u8]) -> (usize, Option<String>) {
    let mut r = mzlab_lettori::open(file_set(name, b.to_vec()), &Limits::sito()).unwrap();
    let n = r.index(0).unwrap().len();
    let l = r.losses(0).unwrap();
    assert_eq!(l.read, n, "{name}");
    (n, l.partial().then(|| l.cause.to_string()))
}

/// The whole file is silent, and each of `cuts` (bytes taken off its end) reads the same scans with the warning.
fn told(name: &str, b: &[u8], cuts: &[usize]) {
    let (n, warning) = read(name, b);
    assert!(n > 0 && warning.is_none(), "{name}: {n} {warning:?}");
    for cut in cuts {
        assert_eq!(
            read(name, &b[..b.len() - cut]),
            (n, Some(TRUNCATED.to_string())),
            "{name} without {cut} bytes"
        );
    }
}

#[test]
fn an_mzxml_without_its_closing_tag_is_told() {
    let scan = |k: u32| {
        format!(
            r#"<scan num="{k}" msLevel="1" peaksCount="1" polarity="+" retentionTime="PT{k}S"><peaks precision="32" byteOrder="network" pairOrder="m/z-int">QsgAAEEgAAA=</peaks></scan>"#
        )
    };
    let b = format!(
        r#"<?xml version="1.0"?><mzXML xmlns="http://sashimi.sourceforge.net/schema_revision/mzXML_3.2"><msRun scanCount="2">{}{}</msRun></mzXML>"#,
        scan(1),
        scan(2)
    );
    // inside `</mzXML>`, all of it, and with a part of `</msRun>`
    told("a.mzXML", b.as_bytes(), &[1, 5, 8, 12]);
}

#[test]
fn an_mzdata_without_its_closing_tag_is_told() {
    let spectrum = |k: u32| {
        format!(
            r#"<spectrum id="{k}"><spectrumDesc><spectrumSettings><spectrumInstrument msLevel="1"><cvParam cvLabel="psi" accession="PSI:1000038" name="TimeInMinutes" value="{k}"/></spectrumInstrument></spectrumSettings></spectrumDesc><mzArrayBinary><data precision="32" endian="big" length="1">QsgAAA==</data></mzArrayBinary><intenArrayBinary><data precision="32" endian="big" length="1">QSAAAA==</data></intenArrayBinary></spectrum>"#
        )
    };
    let b = format!(
        r#"<?xml version="1.0"?><mzData version="1.05"><description/><spectrumList count="2">{}{}</spectrumList></mzData>"#,
        spectrum(1),
        spectrum(2)
    );
    told("a.mzData", b.as_bytes(), &[2, 9, 15]);
}

#[test]
fn an_hdf5_file_shorter_than_its_superblock_says_is_told() {
    let mzmlb = include_bytes!("data/hdf5/synth.mzMLb");
    told("a.mzMLb", mzmlb, &[1, mzmlb.len() / 100, mzmlb.len() / 10]);
    let mz5 = include_bytes!("data/hdf5/synth.mz5");
    told("a.mz5", mz5, &[1, mz5.len() / 100]);
}
