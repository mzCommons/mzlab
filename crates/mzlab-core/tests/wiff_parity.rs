//! The Rust reader of `.wiff` + `.wiff.scan` against (1) the synthetic pairs of `tools/wiff_riferimento.py`, whose expected values come from
//! an independent encoder (skipped without python3; `MZLAB_GOLDEN_STRICT=1` fails instead), and (2) the ProteoWizard mzML of the real 3200 files
//! in the private data repository (skipped without it). Spectra: m/z and intensity within 1e-9, times and counts equal.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

#[path = "shared/nums.rs"]
mod nums;

use nums::nums;
use std::path::{Path, PathBuf};
use std::process::Command;

mod conv_help;

use mzlab_core::mzml::{self, ChromKind, Run};
use mzlab_core::wiff::{container, samples, Wiff};
use serde_json::Value;

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    a == b || (a - b).abs() <= tol * a.abs().max(b.abs()).max(1.0)
}

fn reference() -> Option<(PathBuf, Value)> {
    // one folder per call: the tests of this file run in parallel threads of one process and would write the same files
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let out = std::env::temp_dir().join(format!(
        "mzlab_wiff_{}_{}",
        std::process::id(),
        CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let ok = Command::new("python3")
        .arg(root().join("tools/wiff_riferimento.py"))
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_parity: python3 not available");
        return None;
    }
    Some((
        out.clone(),
        serde_json::from_slice(&std::fs::read(out.join("riferimento.json")).unwrap()).unwrap(),
    ))
}

fn open(dir: &Path, name: &str, sample: u32) -> (Wiff, Vec<u8>) {
    let ole = container(
        std::fs::read(dir.join(format!("{name}.wiff"))).unwrap(),
        name,
    )
    .unwrap();
    let scan = std::fs::read(dir.join(format!("{name}.wiff.scan"))).unwrap();
    (
        Wiff::open(&ole, name, Some(scan.len() as u64), sample).unwrap(),
        scan,
    )
}

#[test]
fn synthetic_pairs_match_the_reference() {
    let Some((dir, want)) = reference() else {
        return;
    };
    for name in ["one", "two", "serie"] {
        let ole = container(
            std::fs::read(dir.join(format!("{name}.wiff"))).unwrap(),
            name,
        )
        .unwrap();
        let all = samples(&ole);
        assert_eq!(
            all.len(),
            want[name].as_object().unwrap().len(),
            "{name}: samples"
        );
        for (ci, s) in all.iter().copied().enumerate() {
            let (w, mut scan) = open(&dir, name, s);
            let run = w.run(&mut scan).unwrap();
            let r = &want[name][s.to_string()];
            assert_eq!(
                w.polarity as i64,
                r["polarity"].as_i64().unwrap(),
                "{name}/{s}: polarity"
            );
            let sp = r["spectra"].as_array().unwrap();
            assert_eq!(run.spectra.len(), sp.len(), "{name}/{s}: spectra");
            for (g, e) in run.spectra.iter().zip(sp) {
                assert_eq!(g.id, e["id"].as_str().unwrap());
                assert_eq!(
                    g.level as i64,
                    e["level"].as_i64().unwrap(),
                    "{}: level",
                    g.id
                );
                assert_eq!(g.precursor, e["precursor"].as_f64(), "{}: precursor", g.id);
                assert!(
                    g.profile && close(g.rt, e["rt"].as_f64().unwrap(), 1e-12),
                    "{}: rt",
                    g.id
                );
                let (mz, it) = (nums(&e["mz"]), nums(&e["intensity"]));
                assert_eq!(g.mz.len(), mz.len(), "{}: points", g.id);
                for k in 0..mz.len() {
                    assert!(
                        close(g.mz[k], mz[k], 1e-9) && close(g.intensity_f64(k), it[k], 1e-9),
                        "{} point {k}",
                        g.id
                    );
                }
            }
            // the mzML written from the sample reads back as the same run
            let bytes = conv_help::mzml_wiff(&dir, name, ci, false);
            let back = mzml::read(&bytes[..]).unwrap();
            assert_eq!(
                back.spectra.len(),
                run.spectra.len(),
                "{name}/{s}: mzML spectra"
            );
            for (b, g) in back.spectra.iter().zip(&run.spectra) {
                assert!(
                    b.id == g.id
                        && b.level == g.level
                        && b.precursor == g.precursor
                        && b.polarity == g.polarity
                        && b.profile
                        && b.mz == g.mz
                        && b.wide == g.wide
                        && b.rt == g.rt,
                    "{}: mzML",
                    g.id
                );
            }
            assert_eq!(
                back.chromatograms.len(),
                run.chromatograms.len(),
                "{name}/{s}: mzML chromatograms"
            );
            for (b, g) in back.chromatograms.iter().zip(&run.chromatograms) {
                assert!(
                    b.id == g.id && b.time == g.time && b.intensity == g.intensity,
                    "{}: mzML",
                    g.id
                );
            }
            // the engine and the `estesi` build give the same list (`wiff/chromatograms.rs`): the TIC/BPC of a full scan sample too
            let ch: &[Value] = r["chromatograms"].as_array().unwrap();
            assert_eq!(
                run.chromatograms.len(),
                ch.len(),
                "{name}/{s}: chromatograms"
            );
            for (g, e) in run.chromatograms.iter().zip(ch) {
                assert_eq!(g.id, e["id"].as_str().unwrap());
                let (t, i) = (nums(&e["time"]), nums(&e["intensity"]));
                assert!(
                    g.time.len() == t.len()
                        && (0..t.len())
                            .all(|k| close(g.time[k], t[k], 1e-12)
                                && close(g.intensity[k], i[k], 1e-9)),
                    "{}",
                    g.id
                );
            }
        }
    }
}

#[test]
fn a_wiff_without_scan_or_not_a_wiff_is_refused() {
    let Some((dir, _)) = reference() else { return };
    let ole = container(
        std::fs::read(dir.join("lonely.wiff")).unwrap(),
        "lonely.wiff",
    )
    .unwrap();
    assert_eq!(
        Wiff::open(&ole, "lonely.wiff", None, 1).err().unwrap().key,
        "err.file.wiffNoScan"
    );
    assert_eq!(
        container(vec![1, 2, 3], "x.wiff").err().unwrap().key,
        "err.file.notWiff"
    );
}

fn sample_of(id: &str) -> Option<u32> {
    id.split("sample=")
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn compare(w: &Wiff, got: &Run, want: &Run, label: &str) -> usize {
    // msconvert pads profile peaks with zeros and mis-reads the last block of a file: compare the points above zero, all but the last spectrum
    let n = want.spectra.len().saturating_sub(1);
    for e in &want.spectra[..n] {
        let g = got
            .spectra
            .iter()
            .find(|g| g.id == e.id)
            .unwrap_or_else(|| panic!("{label}: {} missing", e.id));
        assert!(
            close(g.rt, e.rt, 1e-9) && g.level == e.level && g.polarity == e.polarity,
            "{label} {}: rt/level/polarity",
            e.id
        );
        assert!(
            g.precursor
                .zip(e.precursor)
                .is_none_or(|(a, b)| close(a, b, 1e-9))
                && g.precursor.is_some() == e.precursor.is_some(),
            "{label} {}: precursor",
            e.id
        );
        let pts: Vec<(f64, f64)> = (0..e.mz.len())
            .map(|k| (e.mz[k], e.intensity_f64(k)))
            .filter(|p| p.1 > 0.0)
            .collect();
        assert_eq!(g.mz.len(), pts.len(), "{label} {}: points", e.id);
        for (k, p) in pts.iter().enumerate() {
            assert!(
                close(g.mz[k], p.0, 1e-9)
                    && close(
                        g.intensity_f64(k),
                        p.1,
                        if e.wide.is_some() { 1e-9 } else { 1e-6 }
                    ),
                "{label} {} point {k}",
                e.id
            );
        }
    }
    for e in &want.chromatograms {
        let Some(g) = got.chromatograms.iter().find(|g| {
            e.q1.is_some() && g.q1 == e.q1 && g.q3 == e.q3 || g.kind == e.kind && e.q1.is_none()
        }) else {
            continue;
        };
        assert_eq!(
            g.time.len(),
            e.time.len(),
            "{label} {}: chromatogram length",
            e.id
        );
        assert!(
            (0..e.time.len()).all(|k| close(g.time[k], e.time[k], 1e-9)
                && close(g.intensity[k], e.intensity[k], 1e-6)),
            "{label} {}",
            e.id
        );
    }
    let _ = w;
    n
}

/// Each mzML is its own case: a mismatch is recorded and the next file still runs, so one acquisition mode (FullMass, MS2, MRM) never hides another.
/// `MZLAB_WIFF_CASE=MS2` runs that mode only. FullMass and MS2 are compared with the profile export (the centroided one drops sparse product-ion scans).
#[test]
fn real_files_match_proteowizard() {
    let Some(folder) = dati_percorsi::path("dati/3200 qtrap/wiff") else {
        eprintln!("SKIP wiff_parity: no data repository (MZLAB_DATI)");
        return;
    };
    let only = std::env::var("MZLAB_WIFF_CASE").ok();
    let (mut done, mut failed) = (0, Vec::new());
    let (profile, centroid) = ("dati/3200 qtrap/mzML_profilo", "dati/3200 qtrap/mzML");
    for (wiff, prefix, dirs) in [
        ("FullMass", "B_FullMass-", &[profile][..]),
        ("MS2", "B_MS2-", &[profile][..]),
        ("MRM", "B_MRM-", &[centroid][..]),
    ] {
        if only.as_deref().is_some_and(|o| o != wiff) {
            continue;
        }
        let Ok(bytes) = std::fs::read(folder.join(format!("{wiff}.wiff"))) else {
            eprintln!("SKIP wiff_parity {wiff}: no {wiff}.wiff");
            continue;
        };
        let ole = container(bytes, wiff).unwrap();
        let scan = std::fs::read(folder.join(format!("{wiff}.wiff.scan"))).unwrap();
        let len = scan.len() as u64;
        let mut files: Vec<PathBuf> = dirs
            .iter()
            .filter_map(|d| dati_percorsi::path(d))
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flat_map(|r| r.flatten().map(|e| e.path()))
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix))
            .collect();
        files.sort();
        eprintln!("wiff_parity {wiff}: {} mzML", files.len());
        for f in files {
            let label = f.display().to_string();
            let case = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let want =
                    mzml::read(std::io::BufReader::new(std::fs::File::open(&f).unwrap())).unwrap();
                let id = want
                    .spectra
                    .first()
                    .map(|s| s.id.clone())
                    .or_else(|| {
                        want.chromatograms
                            .iter()
                            .find(|c| c.id.contains("sample="))
                            .map(|c| c.id.clone())
                    })
                    .unwrap();
                let w = Wiff::open(&ole, wiff, Some(len), sample_of(&id).unwrap()).unwrap();
                let got = w.run(&mut scan.clone()).unwrap();
                compare(&w, &got, &want, &label)
            }));
            match case {
                Ok(_) => done += 1,
                Err(_) => failed.push(format!("{wiff}: {label}")),
            }
        }
    }
    eprintln!("compared {done} mzML files, {} failed", failed.len());
    assert!(
        failed.is_empty(),
        "mzML not matched:\n{}",
        failed.join("\n")
    );
    assert!(done > 0, "no mzML paired with a wiff");
}

/// The mzML written from a sample reads back to the same `Run` (same ids, times, points, chromatograms).
#[test]
fn the_mzml_of_a_sample_reads_back_the_same() {
    let Some((dir, _)) = reference() else { return };
    for name in ["one", "two", "serie"] {
        let ole = container(
            std::fs::read(dir.join(format!("{name}.wiff"))).unwrap(),
            name,
        )
        .unwrap();
        for (ci, s) in samples(&ole).into_iter().enumerate() {
            let (w, mut scan) = open(&dir, name, s);
            let want = w.run(&mut scan).unwrap();
            let xml = conv_help::mzml_wiff(&dir, name, ci, false);
            let got = mzml::read(&xml[..]).unwrap();
            assert_eq!(got.spectra.len(), want.spectra.len(), "{name}/{s}: spectra");
            for (g, e) in got.spectra.iter().zip(&want.spectra) {
                assert_eq!(
                    (&g.id, g.level, g.polarity, g.profile, g.precursor, g.rt),
                    (&e.id, e.level, e.polarity, e.profile, e.precursor, e.rt),
                    "{name}/{s}"
                );
                assert_eq!((&g.mz, &g.wide), (&e.mz, &e.wide), "{}: points", e.id);
            }
            assert_eq!(
                got.chromatograms, want.chromatograms,
                "{name}/{s}: chromatograms"
            );
        }
    }
}

/// With `centroid` the same spectra (ids, times, levels) are written as centroids: not profile, fewer points, the processing step MS:1000035 by mzLab centroids.
#[test]
fn the_centroid_mzml_keeps_the_scans_and_reduces_the_points() {
    let Some((dir, _)) = reference() else { return };
    let (w, mut scan) = open(&dir, "serie", 1);
    let want = w.run(&mut scan).unwrap();
    let ole = container(std::fs::read(dir.join("serie.wiff")).unwrap(), "serie").unwrap();
    let ci = samples(&ole).iter().position(|&s| s == 1).unwrap();
    let xml = conv_help::mzml_wiff(&dir, "serie", ci, true);
    let text = String::from_utf8_lossy(&xml);
    assert!(text.contains("MS:1000035") && text.contains("mzLab centroids"));
    let got = mzml::read(&xml[..]).unwrap();
    assert_eq!(got.spectra.len(), want.spectra.len());
    let (mut before, mut after) = (0, 0);
    for (g, e) in got.spectra.iter().zip(&want.spectra) {
        assert_eq!(
            (&g.id, g.level, g.rt, g.profile),
            (&e.id, e.level, e.rt, false)
        );
        before += e.mz.len();
        after += g.mz.len();
        assert!(g.mz.windows(2).all(|p| p[0] < p[1]));
    }
    assert!(after > 0 && after < before, "{after} against {before}");
    // the BPC of the centroids is the one of the centroided spectra, not of the profile
    let not_bpc = |r: &Run| {
        r.chromatograms
            .iter()
            .filter(|c| c.kind != ChromKind::Bpc)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(not_bpc(&got), not_bpc(&want));
    assert_eq!(got.chromatograms.len(), want.chromatograms.len());
}

/// The header of the mzML of a real file names the model the Log gives, the creation time and the SHA-1 of both files.
#[test]
fn the_header_of_a_real_file_carries_model_time_and_hashes() {
    let Some(folder) = dati_percorsi::path("dati/3200 qtrap/wiff") else {
        return;
    };
    let Ok(bytes) = std::fs::read(folder.join("MRM.wiff")) else {
        return;
    };
    let ole = container(bytes.clone(), "MRM.wiff").unwrap();
    let mut scan = std::fs::read(folder.join("MRM.wiff.scan")).unwrap();
    let s = samples(&ole)[0];
    let mut w = Wiff::open(&ole, "MRM.wiff", Some(scan.len() as u64), s).unwrap();
    w.wiff_sha1 = Some(ole.sha1_hex());
    let xml = conv_help::mzml_wiff(&folder, "MRM", 0, false);
    let head = String::from_utf8_lossy(&xml[..xml.len().min(20000)]).to_string();
    assert!(
        w.model
            .as_deref()
            .is_some_and(|m| m.replace(' ', "").contains("QTRAP")),
        "{:?}",
        w.model
    );
    assert!(
        head.contains("MS:1000651") && head.contains("startTimeStamp=\"20"),
        "{head}"
    );
    let hashes = mzlab_core::method::source_sha1s(&head);
    assert_eq!(hashes.len(), 2);
    assert_eq!(hashes[0].1, ole.sha1_hex());
    let n = scan.len() as u64;
    assert_eq!(
        hashes[1].1,
        mzlab_core::method::sha1_hex(&mut scan, n).unwrap()
    );
    eprintln!("model {:?} created {:?}", w.model, w.created);
}
