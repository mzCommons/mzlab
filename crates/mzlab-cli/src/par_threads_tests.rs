//! Byte-for-byte determinism tests comparing 1 vs N threads for feature detection,
//! weak candidates, `features-report/1`, and alignment with gap filling (AG-THREADS-SAME).

use super::{detect_all_with, Series};
use crate::open;
use mzlab_core::budget::MemBudget;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_ops::run::feat::run;
use std::path::PathBuf;

fn synth_hr_mzml(seed: u64, rt_shift: f64, scale: f64) -> Vec<u8> {
    let header = Header {
        run: format!("threads_{seed}"),
        sources: vec![format!("sample_{seed}.mzML")],
        software: ("mzLab".into(), "0".into()),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &header).expect("writer");
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    // Invented synthetic peak centers and RTs.
    let peaks = [
        (200.1234, 1.8 + rt_shift, 80_000.0 * scale),
        (305.2345, 3.4 + rt_shift, 120_000.0 * scale),
        (412.3456, 5.1 + rt_shift, 60_000.0 * scale),
        (520.4567, 6.8 + rt_shift, 95_000.0 * scale),
    ];
    let n_scans = 180;
    w.open_spectra(n_scans).expect("open");
    for j in 0..n_scans {
        let rt = 8.0 * j as f64 / n_scans as f64;
        let mut pts = Vec::with_capacity(24);
        for &(mz, apex, amp) in &peaks {
            let d = (rt - apex) / 0.12;
            if d.abs() < 3.0 {
                let y = amp * (-0.5 * d * d).exp();
                pts.push((mz + 0.0002 * (next() - 0.5), y.max(1.0)));
            }
        }
        for k in 0..10 {
            pts.push((
                150.0 + k as f64 * 45.0 + next() * 10.0,
                200.0 + 150.0 * next(),
            ));
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let sp = Spectrum {
            index: j,
            id: format!("scan={}", j + 1),
            level: 1,
            rt,
            polarity: 1,
            mz: pts.iter().map(|p| p.0).collect(),
            intensity: pts.iter().map(|p| p.1 as f32).collect(),
            ..Default::default()
        };
        w.spectrum(&sp).expect("spectrum");
    }
    w.close_spectra().expect("close");
    w.finish().expect("finish")
}

#[test]
fn detect_and_align_are_byte_identical_for_one_and_four_threads() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut files = Vec::new();
    let mut labels = Vec::new();
    for (k, (shift, scale)) in [(0.0, 1.0), (0.04, 1.15), (-0.03, 0.9), (0.02, 1.05)]
        .into_iter()
        .enumerate()
    {
        let p = dir.path().join(format!("s{k}.mzML"));
        std::fs::write(&p, synth_hr_mzml(100 + k as u64, shift, scale)).expect("write mzML");
        labels.push(format!("s{k}.mzML"));
        files.push(p);
    }
    let idxs_for = |tag: &str| -> Vec<PathBuf> {
        (0..files.len())
            .map(|k| dir.path().join(format!("{tag}_{k}.mzidx")))
            .collect()
    };
    let idxs1 = idxs_for("t1");
    let idxs4 = idxs_for("t4");
    let (r1, p1, w1) = detect_all_with(&files, &labels, &idxs1, "{}", 1).expect("1 thread");
    let (r4, p4, w4) = detect_all_with(&files, &labels, &idxs4, "{}", 4).expect("4 threads");
    assert!(
        p1.iter().all(|b| !b.is_empty()),
        "expected detected features"
    );
    assert_eq!(p1, p4, ".mzfeatf bytes differ between 1 and 4 threads");
    assert_eq!(
        w1, w4,
        "weak candidate bytes differ between 1 and 4 threads"
    );

    let rows: Vec<usize> = run::read_files(&p1)
        .expect("read_files")
        .0
        .iter()
        .map(|f| f.len())
        .collect();
    let rep1 = super::features_report::report_text(&r1, &idxs1, &files, &labels, &rows);
    let rep4 = super::features_report::report_text(&r4, &idxs4, &files, &labels, &rows);
    assert_eq!(
        rep1, rep4,
        "features-report/1 differs between 1 and 4 threads"
    );

    let budget = MemBudget::mb(256.0);
    let (mut t_serial, mut t_par) = (Vec::new(), Vec::new());
    let mut s1 = Series(p1.clone(), w1.clone());
    let mut s4 = Series(p4, w4);
    run::align_to(&mut s1, &budget, &r1, |k| open(&idxs1[k]), &mut t_serial).expect("serial align");
    run::align_to_par(&mut s4, &budget, &r4, &|k| open(&idxs4[k]), &mut t_par)
        .expect("parallel align");
    assert!(!t_serial.is_empty(), "expected non-empty aligned table");
    assert_eq!(
        t_serial, t_par,
        "aligned table bytes differ between serial and parallel fill"
    );
}
