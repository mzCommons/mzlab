//! `quant.targets` on a peak cut by the limit of the detector: the flag `saturated` and its warning, never on a whole peak or on few equal counts.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{run, Outcome};

mod common_quant;
use common_quant::mzml_of;

fn index_of(mzml: &[u8]) -> Index<Vec<u8>> {
    let mut src = mzml.to_vec();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn table(files: &[(&str, Vec<u8>)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let targets = b"id,mz,rt_min,rt_max\na,150,4,6\n";
    run(&mut |k| Ok(index_of(&files[k].1)), &names, targets, &[]).unwrap()
}

/// One peak in scans at 0, 0.05, ... min over a small background, cut at `limit`, each value a multiple of `quantum`.
fn cut_peak(height: f64, limit: f64, quantum: f64) -> Vec<u8> {
    let scans: Vec<(Vec<f64>, Vec<f64>)> = (0..200)
        .map(|k| {
            let d = (k as f64 - 100.3) / 4.0;
            let y = height * (-d * d / 2.0).exp() + quantum * (1 + k % 3) as f64;
            (vec![150.0], vec![(y / quantum).round() * quantum])
        })
        .map(|(m, y)| (m, vec![y[0].min(limit)]))
        .collect();
    mzml_of(&scans)
}

#[test]
fn a_top_cut_by_the_detector_is_flagged_and_few_equal_counts_are_not() {
    let files = [
        ("cut.mzML", cut_peak(5e6, 4e6, 1.0)),
        ("whole.mzML", cut_peak(3e6, 4e6, 1.0)),
        ("counts.mzML", cut_peak(60.0, 40.0, 10.0)),
    ];
    let o = table(&files);
    let r: Vec<Vec<&str>> = (o.csv.lines().skip(1))
        .map(|l| l.split(',').collect())
        .collect();
    let cut = &r[0];
    assert_eq!(cut[6], "saturated", "{cut:?}");
    assert_eq!(cut[7], "detected", "the numbers and the state stay");
    assert_eq!(r[1][6], "ok");
    assert!(!r[2][6].contains("saturated"));
    let told = "warn.quant.targets.saturated".to_string();
    assert!(o.warnings.contains(&told));
    let clean = table(&files[1..]);
    assert!(!clean.warnings.contains(&told));
}
