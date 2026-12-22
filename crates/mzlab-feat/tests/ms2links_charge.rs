//! `features.ms2_link` names the ion with its charge: that of the isotopes of the row, else the one the scan declares, else 1. Invented values.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Precursore, SpectrumExtra};
use mzlab_core::upload::prepare;
use mzlab_feat::ms2links::link_text;
use mzlab_feat::store::{write_table_like, Origin};
use mzlab_feat::table::{Aligned, RowQ, CELL_DETECTED};

const MZ: f64 = 500.25;

/// A survey scan and an MS2 of the ion that declares `charge`.
fn index(charge: Option<i32>, polarity: i8) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(2).unwrap();
    for level in [1u8, 2] {
        let precursors = vec![Precursore {
            selected_mz: Some(MZ),
            charge,
            ..Default::default()
        }];
        let s = Spectrum {
            index: usize::from(level) - 1,
            id: format!("scan={level}"),
            level,
            rt: 1.0 + 0.01 * f64::from(level),
            polarity,
            precursor: (level == 2).then_some(MZ),
            mz: vec![150.0, MZ],
            intensity: vec![1e5, 1e6],
            ..Default::default()
        };
        let extra = SpectrumExtra {
            precursors: if level == 2 { precursors } else { Vec::new() },
            ..Default::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let p = prepare(&mut bytes.clone(), bytes.len() as u64, "dda").unwrap();
    build_mzml_to_vec(&p.table, &bytes, 64 << 20).unwrap().0
}

fn table(charge: i8) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, 1);
    t.mz.push(MZ);
    t.rt.push(1.02);
    t.area.push(1e5);
    t.height.push(1e4);
    t.apex_rt.push(1.02);
    t.width.push(0.1);
    t.state.push(CELL_DETECTED);
    t.meta.push(&RowQ {
        charge,
        ..RowQ::NONE
    });
    let o = Origin {
        inputs: vec![("dda.mzML".into(), "00".repeat(32))],
        ..Origin::default()
    };
    write_table_like(&t, "detect: polarity: None", &o)
}

/// (ion, nominal mass, parity) of the one link.
fn link(row: i8, scan: Option<i32>, polarity: i8) -> (String, i64, String) {
    let bytes = index(scan, polarity);
    let size = bytes.len() as u64;
    let mut open =
        |_: usize| -> Result<(Box<dyn ReadAt>, u64)> { Ok((Box::new(bytes.clone()), size)) };
    let names = ["dda.mzML".to_string()];
    let text = link_text(&names, &mut open, &table(row), None, &parse(b"{}").unwrap()).unwrap();
    let v = parse(text.as_bytes()).unwrap();
    let l = v.get("links").unwrap().at(0).unwrap();
    let text = |k: &str| l.get(k).and_then(Value::str).unwrap().to_string();
    let mass = l.get("nominal_mass").unwrap().f64().unwrap() as i64;
    (text("ion"), mass, text("n_parity"))
}

#[test]
fn the_ion_and_its_mass_follow_the_charge() {
    let of = |ion: &str, mass: i64, parity: &str| (ion.to_string(), mass, parity.to_string());
    // 500.25 as 1+: 499.24; as 2+: 998.49; as 3+: 1497.73; as 2-: 1002.51
    assert_eq!(link(0, None, 1), of("[M+H]+", 499, "odd"));
    assert_eq!(link(0, Some(2), 1), of("[M+2H]2+", 998, "even"));
    assert_eq!(link(3, Some(2), 1), of("[M+3H]3+", 1498, "even"));
    assert_eq!(link(1, Some(2), 1), of("[M+H]+", 499, "odd"));
    assert_eq!(link(0, Some(2), -1), of("[M-2H]2-", 1003, "odd"));
}
