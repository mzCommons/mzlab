//! The TIC and the BPC of every `.wiff` sample against ProteoWizard's: one `TIC` and one `BPC` for the whole sample with a point for every index row of all
//! its experiments (EMS, EPI, MRM, precursor-ion, neutral-loss, MS3...), a zero for the rows that hold no scan, the same times and values. Reads the files of
//! the private data repository and their msconvert mzML (skipped without it); the synthetic samples are checked in `wiff_parity.rs` and `wiff_modes.rs`.

#![cfg(feature = "sciex")]

use mzlab_core::mzml::{self, ChromKind, Chromatogram};
use mzlab_core::wiff::{container, samples, Wiff};
use std::path::{Path, PathBuf};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

fn mzml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            mzml_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "mzML") {
            out.push(p);
        }
    }
}

/// The `.wiff` the msconvert file `mzml` was made from: the longest prefix of its stem, cut at a `-`, that names a `.wiff` in the mirrored folder.
fn wiff_of(data: &Path, refs: &Path, mzml: &Path) -> Option<PathBuf> {
    let rel = mzml.parent()?.strip_prefix(refs).ok()?;
    let stem = mzml.file_stem()?.to_string_lossy().to_string();
    stem.match_indices('-')
        .map(|(i, _)| i)
        .chain([stem.len()])
        .rev()
        .map(|i| data.join(rel).join(format!("{}.wiff", &stem[..i])))
        .find(|p| p.exists())
}

fn same(g: &Chromatogram, e: &Chromatogram) -> bool {
    // ProteoWizard leaves out the last cycle when the acquisition did not finish it (at most one point for each experiment)
    let n = e.time.len();
    (g.time.len() >= n && g.time.len() - n < 64)
        && (0..n).all(|k| {
            (g.time[k] - e.time[k]).abs() < 1e-9
                && (g.intensity[k] - e.intensity[k]).abs() <= 1e-6 * e.intensity[k].abs().max(1.0)
        })
}

#[test]
fn the_tic_and_bpc_equal_the_ones_of_proteowizard() {
    let (Some(data), Some(refs)) = (
        dati_percorsi::path("dati"),
        dati_percorsi::path("dati/riferimenti_msconvert/formati"),
    ) else {
        eprintln!("SKIP wiff_tic_rows: no data repository (MZLAB_DATI)");
        return;
    };
    let refs_root = data.join("riferimenti_msconvert");
    let mut files = Vec::new();
    mzml_files(&refs, &mut files);
    let (mut done, mut bad) = (0, Vec::new());
    for f in files {
        let Some(wiff) = wiff_of(&data, &refs_root, &f) else {
            continue;
        };
        let (Ok(bytes), Ok(mut scan)) = (
            std::fs::read(&wiff),
            std::fs::read(format!("{}.scan", wiff.display())),
        ) else {
            continue;
        };
        let Ok(want) = mzml::read(std::io::BufReader::new(std::fs::File::open(&f).unwrap())) else {
            continue;
        };
        let pick = |k| want.chromatograms.iter().find(|c| c.kind == k);
        let (Some(tic), Some(bpc)) = (pick(ChromKind::Tic), pick(ChromKind::Bpc)) else {
            continue;
        };
        let Ok(ole) = container(bytes, "x") else {
            continue;
        };
        let ok = samples(&ole).into_iter().any(|s| {
            let Ok(w) = Wiff::open(&ole, "x", Some(scan.len() as u64), s) else {
                return false;
            };
            let Ok(got) = w.run(&mut scan) else {
                return false;
            };
            let find = |k| got.chromatograms.iter().find(|c| c.kind == k);
            matches!((find(ChromKind::Tic), find(ChromKind::Bpc)),
                (Some(t), Some(b)) if same(t, tic) && same(b, bpc))
        });
        if ok {
            done += 1;
        } else {
            bad.push(f.display().to_string());
        }
    }
    eprintln!("wiff_tic_rows: {done} samples equal");
    assert!(bad.is_empty(), "differs from msconvert: {bad:#?}");
}
