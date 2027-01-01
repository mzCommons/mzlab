//! The routes that do not read the TIC of the index rows (probe, mzML, conversion/1) skip the decoding of every PASEF frame: same mzML byte for byte,
//! and the full index asked afterwards still carries the TIC summed from the points (synthetic DDA-PASEF folder, no lab data).
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};

mod common_sqlite;

fn open() -> Box<dyn Reader> {
    let (tdf, bin) = common_sqlite::pasef::folder(3, 3000, 800);
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let fs = FileSet {
        members: vec![m("analysis.tdf", tdf), m("analysis.tdf_bin", bin)],
    };
    mzlab_lettori::open(fs, &Limits::desktop()).unwrap()
}

fn mzml(l: &mut dyn Reader) -> Vec<u8> {
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(l, 0, &mut out, &mut |_, _| {}).unwrap();
    out
}

#[test]
fn mzml_equal_with_and_without_the_ms2_tic() {
    let without = mzml(&mut *open());
    let mut l = open();
    assert!(l
        .index(0)
        .unwrap()
        .iter()
        .any(|v| v.livello > 1 && v.tic > 0.0));
    let con = mzml(&mut *l);
    assert!(without.len() > 10_000);
    assert!(
        without == con,
        "mzML differs: {} vs {} bytes",
        without.len(),
        con.len()
    );
}

#[test]
fn index_after_the_light_rows_has_the_ms2_tic() {
    let full = open().index(0).unwrap().to_vec();
    let mut l = open();
    assert!(!mzlab_lettori::srm::has_srm_scans(&mut *l, 0));
    let to_read = l.index_without_tic(0).unwrap().to_vec();
    assert_eq!(to_read.len(), full.len());
    assert!(to_read
        .iter()
        .zip(&full)
        .all(|(a, b)| a.id == b.id && a.rt == b.rt && a.livello == b.livello));
    let after = l.index(0).unwrap().to_vec();
    for (k, (a, b)) in after.iter().zip(&full).enumerate() {
        assert_eq!(a.tic, b.tic, "#{k}");
        let s = l.scan(0, k).unwrap();
        let summed: f64 = (0..s.mz.len()).map(|i| s.intensity_f64(i)).sum();
        if s.level > 1 {
            assert_eq!(summed, b.tic, "#{k}");
        }
    }
}

/// A TSF frame is one spectrum and `Frames.SummedIntensities` is its TIC at every level: the index decodes nothing, so the second
/// frame keeps its TIC although its block is not a zstd frame.
#[test]
fn a_tsf_takes_its_tic_from_the_table() {
    use common_sqlite::{db_rows, tdf_rows, V};
    let mut bin = Vec::new();
    let mut at = Vec::new();
    for z in [vec![0u8; 16], vec![0xff; 16]] {
        at.push(bin.len() as i64);
        bin.extend((8 + z.len() as u32).to_le_bytes());
        bin.extend((z.len() as u32).to_le_bytes());
        bin.extend(z);
    }
    let mut tables = tdf_rows(&at, 3, &[1, 1]);
    // the fifth column of `Frames` is `MsMsType`: the second frame is an MS2
    tables[0].2[1][4] = V::I(2);
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let fs = FileSet {
        members: vec![
            m("analysis.tsf", db_rows(&tables)),
            m("analysis.tsf_bin", bin),
        ],
    };
    let mut l = mzlab_lettori::open(fs, &Limits::desktop()).unwrap();
    let rows: Vec<_> = l
        .index(0)
        .unwrap()
        .iter()
        .map(|v| (v.livello, v.tic))
        .collect();
    assert_eq!(rows, [(1, 100.0), (2, 100.0)]);
    assert!(l.scan(0, 1).is_err());
}

/// The `total ion current` of a TSF spectrum is the sum `Frames` holds, not the sum of the points written.
#[test]
fn a_tsf_spectrum_writes_the_total_of_the_table() {
    use common_sqlite::{db_rows, raw_zstd, tdf_rows};
    let mut lines = Vec::new();
    for t in [20_000.0f64, 30_000.0] {
        lines.extend(t.to_le_bytes());
    }
    for y in [500.0f32, 50.0] {
        lines.extend(y.to_le_bytes());
    }
    let z = raw_zstd(&lines);
    let mut bin = Vec::new();
    bin.extend((8 + z.len() as u32).to_le_bytes());
    bin.extend((z.len() as u32).to_le_bytes());
    bin.extend(z);
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let fs = FileSet {
        members: vec![
            m("analysis.tsf", db_rows(&tdf_rows(&[0], 2, &[1]))),
            m("analysis.tsf_bin", bin),
        ],
    };
    let mut l = mzlab_lettori::open(fs, &Limits::desktop()).unwrap();
    assert_eq!(l.scan(0, 0).unwrap().intensity.iter().sum::<f32>(), 550.0);
    let out = String::from_utf8(mzml(&mut *l)).unwrap();
    assert!(
        out.contains("name=\"total ion current\" value=\"100\""),
        "{out}"
    );
}
