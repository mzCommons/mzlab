//! Methods of two periods (`tools/wiff_periods.py`): the index rows of each period go to its own experiments, numbered through the periods, and the cycles
//! start again in each, as ProteoWizard gives them; the method document groups the experiments by period. A sample that does not count the rows of its
//! periods, an IDA one or a TOF one with a calibration for each scan is `err.file.wiffPeriods`, never laid out by guess. Engine and readers module (`mzlab-lettori`, which includes this file), with the same mzML.
//! Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::budget::sha256_hex;
use mzlab_core::methodinfo::{method_of_sample, Kind};
use mzlab_core::mzml::{ChromKind, Run};
use mzlab_core::wiff::{container, Wiff};

mod conv_help;

/// A folder of its own per test: they run in parallel.
fn generate(test: &str) -> Option<PathBuf> {
    let out =
        std::env::temp_dir().join(format!("mzlab_wiff_periods_{test}_{}", std::process::id()));
    let ok = Command::new("python3")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_periods.py"))
        .arg(&out)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_periods: python3 not available");
    }
    ok.then_some(out)
}

fn open(dir: &Path, name: &str) -> mzlab_core::Result<(Wiff, Run)> {
    let ole = container(
        std::fs::read(dir.join(format!("{name}.wiff"))).unwrap(),
        name,
    )?;
    let mut scan = std::fs::read(dir.join(format!("{name}.wiff.scan"))).unwrap();
    let w = Wiff::open(&ole, name, Some(scan.len() as u64), 1)?;
    let run = w.run(&mut scan)?;
    Ok((w, run))
}

/// `period experiment transition` of each SRM trace, its times in ms and its counts.
fn traces(run: &Run) -> Vec<(String, Vec<i64>, Vec<f64>)> {
    let place = |id: &str| {
        let from = id.find("period=").unwrap();
        id[from..].split(' ').take(3).collect::<Vec<_>>().join(" ")
    };
    let srm = run
        .chromatograms
        .iter()
        .filter(|c| c.kind == ChromKind::Srm);
    srm.map(|c| {
        let ms = c.time.iter().map(|t| (t * 60000.0).round() as i64);
        (place(&c.id), ms.collect(), c.intensity.clone())
    })
    .collect()
}

#[test]
fn each_period_has_its_own_transitions_and_cycles() {
    let Some(dir) = generate("mrm") else {
        return;
    };
    let (a, b) = (vec![0, 1000, 2000], vec![3500, 4000, 4500, 5000]);
    let trace = |e, j, t: &Vec<i64>, y: &[f64]| {
        (
            format!("period=1 experiment={e} transition={j}"),
            t.clone(),
            y.to_vec(),
        )
    };
    // sparse blocks are read by the readers module only
    let sparse = cfg!(feature = "sciex").then_some("sparse");
    for name in ["mrm"].into_iter().chain(sparse) {
        let (_, run) = open(&dir, name).unwrap();
        assert_eq!(
            traces(&run),
            [
                trace(1, 0, &a, &[10.0, 11.0, 12.0]),
                trace(1, 1, &a, &[20.0, 21.0, 22.0]),
                trace(2, 0, &b, &[5.0, 6.0, 7.0, 8.0]),
                trace(2, 1, &b, &[0.0; 4]),
                trace(2, 2, &b, &[7.0, 8.0, 9.0, 10.0]),
            ]
        );
        // one TIC with the rows of both periods
        let tic: Vec<_> = run
            .chromatograms
            .iter()
            .filter(|c| c.kind == ChromKind::Tic)
            .map(|c| c.time.len())
            .collect();
        assert_eq!(tic, [7]);
    }
    let (w, _) = open(&dir, "mrm").unwrap();
    let method: Vec<_> = w.method.as_ref().unwrap().experiments.iter().collect();
    let shape: Vec<_> = method
        .iter()
        .map(|e| match &e.kind {
            Kind::Mrm(t) => (e.index, e.period, t.len()),
            Kind::Scan { .. } => (e.index, e.period, 0),
        })
        .collect();
    assert_eq!(shape, [(0, 0, 2), (1, 1, 3)]);

    // stopped in the first period: the second experiment is in the method and has no point
    let (_, run) = open(&dir, "stopped").unwrap();
    let first = traces(&run);
    assert_eq!(first[0], trace(1, 0, &vec![0, 1000], &[10.0, 11.0]));
    assert!(first
        .iter()
        .all(|(id, t, _)| id.contains("experiment=1 ") || t.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_scans_of_a_period_count_their_own_cycles() {
    let Some(dir) = generate("scans") else {
        return;
    };
    let (_, run) = open(&dir, "scans").unwrap();
    let got: Vec<_> = run
        .spectra
        .iter()
        .map(|s| (s.id.as_str(), s.level, s.precursor))
        .collect();
    let id = |c, e| format!("sample=1 period=1 cycle={c} experiment={e}");
    let want = [
        (id(1, 1), 1, None),
        (id(2, 1), 1, None),
        (id(3, 1), 1, None),
        (id(1, 2), 1, None),
        (id(1, 3), 2, Some(210.5)),
        (id(2, 2), 1, None),
        (id(2, 3), 2, Some(210.5)),
        (id(3, 2), 1, None),
    ];
    let want: Vec<_> = want.iter().map(|w| (w.0.as_str(), w.1, w.2)).collect();
    assert_eq!(got, want);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A TOF run with one calibration (a QSTAR) has nothing else to tell apart by period: each period has its bins, its precursor and its cycles.
#[test]
fn the_periods_of_a_tof_run_with_one_calibration_are_read() {
    let Some(dir) = generate("tofrun") else {
        return;
    };
    let (_, run) = open(&dir, "tof_run").unwrap();
    let mz = |tick: f64| ((tick * 0.5 - 10.0) * 0.05).powi(2);
    let got: Vec<_> = run
        .spectra
        .iter()
        .map(|s| (s.id.as_str(), s.level, s.precursor, s.mz.clone()))
        .collect();
    let want = [
        ("cycle=1 experiment=1", 300.5, 400.0, 4.0),
        ("cycle=2 experiment=1", 300.5, 408.0, 4.0),
        ("cycle=3 experiment=1", 300.5, 416.0, 4.0),
        ("cycle=1 experiment=2", 410.25, 424.0, 8.0),
        ("cycle=2 experiment=2", 410.25, 432.0, 8.0),
    ]
    .map(|(id, precursor, first, step)| {
        let mz = vec![mz(first), mz(first + 3.0 * step)];
        (format!("sample=1 period=1 {id}"), 2, Some(precursor), mz)
    });
    let want: Vec<_> = want
        .iter()
        .map(|w| (w.0.as_str(), w.1, w.2, w.3.clone()))
        .collect();
    assert_eq!(got, want);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A method whose first device is the pump: the spectrometer is found where it is, and the gradient of the pump is read.
#[test]
fn a_spectrometer_that_is_the_second_device_is_found() {
    let Some(dir) = generate("second") else {
        return;
    };
    let (_, want) = open(&dir, "scans").unwrap();
    let (_, got) = open(&dir, "second").unwrap();
    let facts = |r: &Run| {
        r.spectra
            .iter()
            .map(|s| (s.id.clone(), s.level, s.precursor, s.mz.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(facts(&got), facts(&want));
    let ole = container(std::fs::read(dir.join("second.wiff")).unwrap(), "second").unwrap();
    let lc = method_of_sample(&ole, 1).unwrap().lc.unwrap();
    let steps: Vec<_> = lc.gradient.iter().map(|g| (g.t, g.b, g.flow)).collect();
    assert_eq!(
        steps,
        [(0.0, Some(5.0), Some(0.25)), (12.0, Some(95.0), Some(0.25))]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn periods_that_cannot_be_told_apart_are_refused() {
    let Some(dir) = generate("refused") else {
        return;
    };
    for name in ["uncounted", "tof", "ida"] {
        let err = open(&dir, name).err().expect(name);
        assert_eq!(err.key, "err.file.wiffPeriods", "{name}");
        assert!(
            err.params.iter().any(|(k, v)| *k == "periods" && v == "2"),
            "{name}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// This file runs against the engine and, included, against the readers module of the site and the app: the bytes of the mzML are the same in both.
#[test]
fn both_builds_write_the_same_mzml() {
    let Some(dir) = generate("mzml") else {
        return;
    };
    let version = env!("CARGO_PKG_VERSION");
    let got = ["mrm", "scans"].map(|name| {
        let out = conv_help::mzml_wiff(&dir, name, 0, false);
        let text = String::from_utf8(out).unwrap();
        // the experiments of the method that travels in the mzML, by period
        let method = text.replace("&quot;", "\"");
        assert_eq!(method.matches("\"experiments\":[").count(), 2, "{name}");
        // the version changes at every release, the rest must not
        let mut text = text;
        for (a, b) in [("version=\"", "\""), ("version&quot;:&quot;", "&quot;")] {
            text = text.replace(&format!("{a}{version}{b}"), &format!("{a}V{b}"));
        }
        sha256_hex(text.as_bytes())
    });
    let _ = std::fs::remove_dir_all(&dir);
    let want = [
        "83aca298b7b885750916dd9c5e874239ea59a59c92273ef1c5c36daa880c4061",
        "b05936e1167e0792bde09648b535c8e6abdfbf40bc937b666c3e6a6f63671498",
    ];
    assert_eq!(got, want, "mzML hashes changed");
}
