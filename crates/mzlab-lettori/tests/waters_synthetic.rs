#![cfg(feature = "waters")]
//! A MassLynx folder built in the test (`comune_waters`): the scans, the MRM channels, the TIC and the method are read back to the values that were encoded.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Reader};

fn open() -> Box<dyn Reader> {
    mzlab_lettori::open_bare(synthetic_set(), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
}

#[test]
fn the_scans_read_back_to_the_encoded_peaks() {
    let mut l = open();
    assert_eq!(l.format().id(), "waters-raw");
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 3, "only the scanning function has spectra");
    for (k, v) in ix.iter().enumerate() {
        assert_eq!(v.livello, 1);
        assert!((v.rt - f64::from(RT[k])).abs() < 1e-6);
        assert_eq!(v.id, format!("function=1 process=0 scan={}", k + 1));
        let s = l.scan(0, k).unwrap();
        let want = peaks(k as u32);
        assert_eq!(s.mz.len(), want.len());
        for (i, (mz, int)) in want.iter().enumerate() {
            assert!((s.mz[i] - mz).abs() < 1e-6, "m/z {} vs {mz}", s.mz[i]);
            assert!((f64::from(s.intensity[i]) - f64::from(*int)).abs() <= f64::from(*int) * 1e-6);
        }
        let tic: f64 = want.iter().map(|p| f64::from(p.1)).sum();
        assert!((v.tic - tic).abs() < 1e-3);
    }
}

#[test]
fn the_mrm_function_is_chromatograms_not_spectra() {
    let mut l = open();
    let ch = l.chromatograms(0).unwrap();
    let ids: Vec<&str> = ch.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids[0], "TIC");
    assert_eq!(ids.len(), 3, "{ids:?}");
    for (j, (q1, q3)) in [("200.1", "100.2"), ("300.3", "150.4")].iter().enumerate() {
        assert_eq!(
            ids[1 + j],
            format!("SRM SIC Q1={q1} Q3={q3} polarity=negative function=2 offset={j}")
        );
        let c = l.chromatogram(0, ids[1 + j]).unwrap();
        assert_eq!(c.time.len(), 3);
        for (k, rt) in RT.iter().enumerate() {
            assert_eq!(c.intensity[k] as u32, mrm_channels(k as u32)[j]);
            assert!((c.time[k] - f64::from(*rt)).abs() < 1e-6);
        }
    }
}

#[test]
fn a_channel_with_q3_equal_to_q1_is_a_transition_only_beside_other_products() {
    let ids = |channels: &[(f32, f32, f32)]| -> Vec<String> {
        let mut f = folder_file();
        let mut table = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
        table.extend(function_record(0x29, 0x01, 1.0, channels));
        f[0].1 = table;
        let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
            .unwrap_or_else(|e| panic!("{}", e.key));
        let ch = l.chromatograms(0).unwrap();
        ch.iter().skip(1).map(|c| c.id.clone()).collect()
    };
    assert_eq!(
        ids(&[(200.1, 100.2, 0.05), (300.3, 300.3, 0.05)]),
        [
            "SRM SIC Q1=200.1 Q3=100.2 polarity=negative function=2 offset=0",
            "SRM SIC Q1=300.3 Q3=300.3 polarity=negative function=2 offset=1"
        ]
    );
    assert_eq!(
        ids(&[(200.1, 200.1, 0.05), (300.3, 300.3, 0.05)]),
        [
            "SIM SIC Q1=200.1 polarity=negative function=2 offset=0",
            "SIM SIC Q1=300.3 polarity=negative function=2 offset=1"
        ]
    );
}

#[test]
fn the_method_and_the_header_carry_the_header_txt_and_hide_the_operator() {
    let mut l = open();
    let m = l.method(0).unwrap();
    let doc = check_schema(&m, "synthetic");
    assert_eq!(doc["origin"]["format"], "waters-raw");
    assert_eq!(doc["sample"]["name"], "synthetic sample");
    assert_eq!(doc["sample"]["vial"], "1:34");
    assert!(m.contains("XEVO-TQXS"), "instrument");
    let h = l.mzml_header(0).unwrap().unwrap();
    let doc = &h
        .run_params
        .iter()
        .find(|(k, _)| k == "mzLab method/1")
        .unwrap()
        .1;
    assert!(doc.contains("identity"), "operator marked as identity");
    assert!(
        h.sources.iter().any(|s| s.contains("_FUNC001.DAT")),
        "sources: {:?}",
        h.sources
    );
}
