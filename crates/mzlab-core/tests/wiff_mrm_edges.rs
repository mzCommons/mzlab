//! The edge rows of a dense MRM run (`tools/wiff_mrm_edges.py`): an empty row (size 0) is a zero point of the TIC and BPC (as msconvert writes it) and none of
//! the transitions, and a dense block whose first cps is negative noise is read as dense, never as a sparse head; the BPC follows the TIC; an MRM or full scan method of two periods is
//! `err.file.wiffPeriods` when the sample does not count the rows of each, never folded into Period0 (`wiff_periods.rs` has those that do). Engine and readers module (`--features sciex`).
//! Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::Path;
use std::process::Command;

use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::wiff::{container, samples, Wiff};

/// A folder of its own per call: the tests run in parallel threads of one process, and a shared folder was rewritten by one test while the other read it
/// (`err.file.notWiff` on a half-written file).
fn generate() -> Option<std::path::PathBuf> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("mzlab_wiff_mrmedges_{}_{n}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_mrm_edges.py");
    let ok = Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_mrm_edges: python3 not available");
        return None;
    }
    Some(out)
}

fn open() -> Option<(Wiff, Vec<u8>)> {
    let out = generate()?;
    let ole = container(
        std::fs::read(out.join("mrmedges.wiff")).unwrap(),
        "mrmedges",
    )
    .unwrap();
    let scan = std::fs::read(out.join("mrmedges.wiff.scan")).unwrap();
    let w = Wiff::open(&ole, "mrmedges", Some(scan.len() as u64), samples(&ole)[0]).unwrap();
    Some((w, scan))
}

fn check(c: &[Chromatogram]) {
    let tic = c.iter().find(|c| c.kind == ChromKind::Tic).expect("TIC");
    // a point for every index row, a zero for the empty one; the transitions only have the rows that acquired them
    assert_eq!(tic.time, vec![0.0, 1.0 / 60.0, 2.0 / 60.0, 3.0 / 60.0]);
    assert_eq!(tic.intensity[1], 0.0);
    let times = vec![0.0, 2.0 / 60.0, 3.0 / 60.0];
    let srm: Vec<&Chromatogram> = c.iter().filter(|c| c.kind == ChromKind::Srm).collect();
    assert_eq!(srm.len(), 3);
    for s in &srm {
        assert_eq!(s.time, times, "{}", s.id);
    }
    assert_eq!(srm[0].intensity, vec![10.0, -2.5, 60.0]);
    assert_eq!(srm[2].intensity, vec![30.0, 50.0, 80.0]);
    // the BPC comes right after the TIC: the largest transition of each cycle, as ProteoWizard gives it
    let ids: Vec<&str> = c.iter().map(|c| c.id.as_str()).take(2).collect();
    assert_eq!(ids, ["TIC", "BPC"]);
    assert_eq!(
        (&c[1].time, &c[1].intensity),
        (&tic.time, &vec![30.0, 0.0, 50.0, 80.0])
    );
}

#[test]
fn an_empty_row_is_a_zero_point_and_negative_noise_stays_dense() {
    let Some((w, mut scan)) = open() else {
        return;
    };
    check(&w.run(&mut scan).unwrap().chromatograms);
    let (c, cycles, _) = w.chromatograms(&mut scan, None).unwrap();
    check(&c);
    assert_eq!((cycles.read, cycles.damaged), (3, 0));
}

// without the `Rsrc` counts nothing says where the first period ends, whatever the scan type
#[test]
fn two_periods_without_counts_are_refused_never_folded() {
    let Some(out) = generate() else {
        return;
    };
    for name in ["mrmperiods", "fullperiods"] {
        let ole = container(
            std::fs::read(out.join(format!("{name}.wiff"))).unwrap(),
            name,
        )
        .unwrap();
        let len = std::fs::metadata(out.join(format!("{name}.wiff.scan")))
            .unwrap()
            .len();
        let err = Wiff::open(&ole, name, Some(len), samples(&ole)[0])
            .err()
            .expect(name);
        assert_eq!(err.key, "err.file.wiffPeriods", "{name}");
        assert!(
            err.params.iter().any(|(k, v)| *k == "periods" && v == "2"),
            "{name}"
        );
    }
}
