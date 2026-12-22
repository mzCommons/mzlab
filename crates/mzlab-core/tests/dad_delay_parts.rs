//! `/api/delay` of a part of a mixed file (`name#tag`): the delay between two detectors belongs to the file, so every part has the answer of `dad delay FILE`,
//! right also when positive and negative scans alternate. Synthetic mzML, invented numbers.
#![allow(clippy::indexing_slicing)]

use mzlab_core::idxread::Index;
use mzlab_core::iteminfo::file_parts;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::Routes;
use mzlab_core::upload::prepare;
use serde_json::Value;

/// Minutes between the UV cell and the ion source.
const LAG: f64 = 0.12;

/// Three peaks at the time `t` of the UV clock.
fn shape(t: f64) -> f64 {
    [(2.0, 1.0), (4.5, 0.6), (7.0, 0.8)]
        .iter()
        .map(|&(c, a): &(f64, f64)| a * (-0.5 * ((t - c) / 0.05).powi(2)).exp())
        .sum()
}

fn mixed() -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let n = 900;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.2 + 0.01 * i as f64;
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: if i % 2 == 0 { 1 } else { -1 },
            mz: vec![150.0, 300.0],
            // the two polarities answer with a different height
            intensity: vec![
                500.0,
                ((1e6 * shape(rt - LAG) + 1e3) * if i % 2 == 0 { 1.0 } else { 0.5 }) as f32,
            ],
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.open_chromatograms(1).unwrap();
    let time: Vec<f64> = (0..940).map(|i| 0.01 * i as f64).collect();
    w.chromatogram(&Chromatogram {
        index: 0,
        id: "TWC".into(),
        kind: ChromKind::Pda,
        q1: None,
        q3: None,
        unit: "absorbance unit".into(),
        intensity: time.iter().map(|&t| 100.0 * shape(t) + 1.0).collect(),
        time,
    })
    .unwrap();
    w.close_chromatograms().unwrap();
    w.finish().unwrap()
}

#[test]
fn a_part_of_a_mixed_file_has_the_delay_of_its_file() {
    let b = mixed();
    let p = prepare(&mut b.clone(), b.len() as u64, "s.mzML").unwrap();
    let idx = build_mzml_to_vec(&p.table, &b, 64 << 20).unwrap().0;
    let size = idx.len() as u64;
    let mut r = Routes::new(Index::open(idx, size).unwrap());
    let end = r.idx.scans.last().unwrap().end;
    let mut m = Mzml::new(b.clone(), b.len() as u64);
    let chroms = m.chromatograms(end).unwrap();
    assert!(chroms.iter().any(|c| c.kind == "pda"));

    let whole = r.delay(&mut m, &chroms).unwrap();
    let v: Value = serde_json::from_str(&whole).unwrap();
    let d = &v["delay"];
    assert!((d["delay"].as_f64().unwrap() - LAG).abs() < 0.01, "{whole}");
    assert_eq!(d["peaks"], 3, "{whole}");

    let tags: Vec<String> = file_parts(&r.idx.scans, false)
        .into_iter()
        .map(|p| p.tag)
        .collect();
    assert_eq!(tags, ["MS1 pos", "MS1 neg"]);
    for tag in tags {
        let got = r
            .delay_item(&mut m, &chroms, &format!("s.mzML#{tag}"))
            .unwrap();
        assert_eq!(got, whole, "{tag}");
    }
}
