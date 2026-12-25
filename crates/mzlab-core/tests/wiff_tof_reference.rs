//! TOF `.wiff` blocks against the mzML that ProteoWizard wrote for the same public runs (TripleTOF 5600 SWATH, ZenoTOF 7600 TOF-MS): the decoded
//! bins, the bin step of the method and the per-scan calibration give the same points, counts and m/z as msconvert. Skipped without the data repository.

#![allow(clippy::disallowed_methods)]

use std::path::PathBuf;

use mzlab_core::wiff::dad::{decode_tof_block, tof_bin_step, TofSampleData};
use mzlab_core::wiff::{container, idx, scan};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

/// The first scans of each run are compared; the 5600 run has MS1 (4 ticks) and MS2 (8 ticks) experiments, the Zeno run one experiment of 80 ticks.
const RUNS: [(&str, &str, &str); 2] = [
    (
        "tripletof5600_swath37_PXD014141",
        "IV_CG_170208_FAZ_4",
        "TripleTOF 5600",
    ),
    (
        "zenotof7600_tofms_PXD054948",
        "20230110_Enbrel-desialylated_25ng",
        "ZenoTOF 7600",
    ),
];

fn pair(dir: &str, stem: &str) -> Option<(PathBuf, PathBuf)> {
    let wiff = dati_percorsi::path(&format!("dati/formati/sciex/wiff/{dir}/{stem}.wiff"))?;
    let mzml = dati_percorsi::path(&format!(
        "dati/riferimenti_msconvert/formati/sciex/wiff/{dir}/{stem}.mzML"
    ))?;
    Some((wiff, mzml))
}

#[test]
fn tdc_blocks_give_the_points_and_mz_of_msconvert() {
    let mut compared = 0usize;
    for (dir, stem, label) in RUNS {
        let Some((wiff_path, mzml_path)) = pair(dir, stem) else {
            eprintln!("SKIP wiff_tof_reference {label}: no data repository (MZLAB_DATI)");
            continue;
        };
        let name = wiff_path.file_name().unwrap().to_string_lossy().to_string();
        let ole = container(std::fs::read(&wiff_path).unwrap(), &name).unwrap();
        let scan_bytes = std::fs::read(wiff_path.with_extension("wiff.scan")).unwrap();
        let tof = TofSampleData::read(&ole, 1).expect("TOF calibration");
        let table = ole.read("SampleSubtree/SampleIdxTable").unwrap();
        let section = idx::sections(&table)
            .into_iter()
            .find(|x| x.0 == 1)
            .and_then(|x| x.1)
            .unwrap_or(20);
        let rows = ole.read("SampleSubtree/Sample1/Idx").unwrap();
        let n_scans = (rows.len() - 32) / 54;
        // the experiments of a cycle: the ids of the mzML name them, the index lists every experiment of every cycle in turn
        let n_exp = (0..)
            .take_while(|&e| tof_bin_step(&ole, 1, e).is_some())
            .count();
        assert!(n_exp > 0, "{label}: no experiment with a bin step");
        let want = mzlab_core::mzml::read(std::io::BufReader::new(
            std::fs::File::open(&mzml_path).unwrap(),
        ))
        .unwrap();
        let non_empty: Vec<usize> = (0..n_scans)
            .filter(|&i| {
                u32::from_le_bytes(rows[32 + 54 * i + 4..32 + 54 * i + 8].try_into().unwrap()) > 0
            })
            .collect();
        for (k, sp) in want.spectra.iter().take(40).enumerate() {
            let i = non_empty[k];
            let rec = &rows[32 + 54 * i..32 + 54 * (i + 1)];
            let off = u32::from_le_bytes(rec[0..4].try_into().unwrap()) as usize;
            let sz = u32::from_le_bytes(rec[4..8].try_into().unwrap()) as usize;
            let at = section as usize + off + scan::PAYLOAD_SKIP as usize;
            let step = tof_bin_step(&ole, 1, i % n_exp).expect("bin step");
            let pts = decode_tof_block(&scan_bytes[at..at + sz], step).unwrap();
            // msconvert writes a zero-count neighbour next to some points: only the non-zero ones are compared
            let got: Vec<(f64, f64)> = pts
                .iter()
                .map(|&(b, c)| (tof.bin_to_mz(i, b), f64::from(c)))
                .collect();
            let exp: Vec<(f64, f64)> = (0..sp.mz.len())
                .map(|j| (sp.mz[j], sp.intensity_f64(j)))
                .filter(|&(_, y)| y > 0.0)
                .collect();
            assert_eq!(got.len(), exp.len(), "{label} scan {i}: number of points");
            for (g, e) in got.iter().zip(&exp) {
                assert_eq!(g.1, e.1, "{label} scan {i}: count");
                assert!(
                    (g.0 - e.0).abs() <= 1e-9 * e.0.max(1.0),
                    "{label} scan {i}: m/z {} against {}",
                    g.0,
                    e.0
                );
            }
            compared += 1;
        }
    }
    eprintln!("{compared} scans compared with msconvert");
}

/// The reader (`Wiff::open` and `run`) gives every spectrum of the same runs as msconvert: id, level, retention time, polarity, and the non-zero points.
/// Only with `estesi`, as every program that reads a `.wiff` has it: without it the reader does not set the level of the TOF MS/MS experiments.
#[cfg(feature = "estesi")]
#[test]
fn the_reader_gives_the_spectra_of_msconvert() {
    use mzlab_core::wiff::Wiff;
    let mut compared = 0usize;
    for (dir, stem, label) in RUNS {
        let Some((wiff_path, mzml_path)) = pair(dir, stem) else {
            eprintln!("SKIP wiff_tof_reference {label}: no data repository (MZLAB_DATI)");
            continue;
        };
        let name = wiff_path.file_name().unwrap().to_string_lossy().to_string();
        let ole = container(std::fs::read(&wiff_path).unwrap(), &name).unwrap();
        let mut scan_bytes = std::fs::read(wiff_path.with_extension("wiff.scan")).unwrap();
        let w = Wiff::open(&ole, &name, Some(scan_bytes.len() as u64), 1).unwrap();
        let got = w.run(&mut scan_bytes).unwrap();
        let want = mzlab_core::mzml::read(std::io::BufReader::new(
            std::fs::File::open(&mzml_path).unwrap(),
        ))
        .unwrap();
        // msconvert leaves out the unfinished last cycle of the run (the vendor library counts whole cycles); the scans it holds are real, so they are kept
        let last = |s: &mzlab_core::mzml::Spectrum| {
            s.id.rsplit("cycle=")
                .next()
                .and_then(|v| v.split(' ').next()?.parse::<usize>().ok())
        };
        let top = got.spectra.iter().filter_map(last).max();
        assert!(got.spectra.len() >= want.spectra.len(), "{label}: spectra");
        let by_id: std::collections::HashMap<&str, &mzlab_core::mzml::Spectrum> =
            got.spectra.iter().map(|s| (s.id.as_str(), s)).collect();
        for e in &want.spectra {
            let g = by_id
                .get(e.id.as_str())
                .unwrap_or_else(|| panic!("{label}: {} missing", e.id));
            assert_eq!(
                (g.level, g.polarity),
                (e.level, e.polarity),
                "{} level",
                e.id
            );
            assert!((g.rt - e.rt).abs() < 1e-9, "{}: rt {} {}", e.id, g.rt, e.rt);
            // the SWATH window centre of a TOF MS/MS scan is the selected ion msconvert writes
            if e.level == 2 {
                assert_eq!(g.precursor, e.precursor, "{}: precursor", e.id);
            }
            let exp: Vec<(f64, f64)> = (0..e.mz.len())
                .map(|j| (e.mz[j], e.intensity_f64(j)))
                .filter(|&(_, y)| y > 0.0)
                .collect();
            assert_eq!(g.mz.len(), exp.len(), "{}: points", e.id);
            for (k, p) in exp.iter().enumerate() {
                assert!(
                    (g.mz[k] - p.0).abs() <= 1e-9 * p.0 && g.intensity_f64(k) == p.1,
                    "{} point {k}",
                    e.id
                );
            }
            compared += 1;
        }
        let known: std::collections::HashSet<&str> =
            want.spectra.iter().map(|s| s.id.as_str()).collect();
        let extra = got
            .spectra
            .iter()
            .filter(|g| !known.contains(g.id.as_str()));
        assert!(
            extra.clone().all(|g| last(g) == top),
            "{label}: a scan msconvert has not is not of the last cycle"
        );
        eprintln!(
            "{label}: {} scans of the unfinished last cycle only ours",
            extra.count()
        );
    }
    eprintln!("{compared} spectra compared with msconvert");
}

/// One TIC and one BPC for all the TOF experiments, a point for each index row (the cycles that hold no ion give a zero), as msconvert writes them.
#[test]
fn the_reader_gives_the_chromatograms_of_msconvert() {
    use mzlab_core::wiff::Wiff;
    for (dir, stem, label) in RUNS {
        let Some((wiff_path, mzml_path)) = pair(dir, stem) else {
            eprintln!("SKIP wiff_tof_reference {label}: no data repository (MZLAB_DATI)");
            continue;
        };
        let name = wiff_path.file_name().unwrap().to_string_lossy().to_string();
        let ole = container(std::fs::read(&wiff_path).unwrap(), &name).unwrap();
        let mut scan_bytes = std::fs::read(wiff_path.with_extension("wiff.scan")).unwrap();
        let w = Wiff::open(&ole, &name, Some(scan_bytes.len() as u64), 1).unwrap();
        let got = w.run(&mut scan_bytes).unwrap();
        let want = mzlab_core::mzml::read(std::io::BufReader::new(
            std::fs::File::open(&mzml_path).unwrap(),
        ))
        .unwrap();
        for id in ["TIC", "BPC"] {
            let g = got.chromatograms.iter().find(|c| c.id == id);
            let e = want.chromatograms.iter().find(|c| c.id == id);
            let (Some(g), Some(e)) = (g, e) else {
                panic!("{label}: {id} missing ({} {})", g.is_some(), e.is_some());
            };
            eprintln!(
                "{label} {id}: ours {} points, msconvert {} points",
                g.time.len(),
                e.time.len()
            );
            assert!(g.time.len() >= e.time.len(), "{label} {id}: points");
            for (k, (t, y)) in e.time.iter().zip(&e.intensity).enumerate() {
                assert!((g.time[k] - t).abs() < 1e-9, "{label} {id} {k}: time");
                assert!(
                    (g.intensity[k] - y).abs() <= 1e-6 * y.abs().max(1.0),
                    "{label} {id} {k}: {} against {y}",
                    g.intensity[k]
                );
            }
        }
    }
}

/// The device traces (pressure, flow) of the 5600 run end with the acquisition and have the times of msconvert: the rate in the channel header is in Hz.
#[test]
fn the_device_traces_have_the_times_of_msconvert() {
    use mzlab_core::wiff::Wiff;
    let (dir, stem, label) = RUNS[0];
    let Some((wiff_path, mzml_path)) = pair(dir, stem) else {
        eprintln!("SKIP wiff_tof_reference {label}: no data repository (MZLAB_DATI)");
        return;
    };
    let name = wiff_path.file_name().unwrap().to_string_lossy().to_string();
    let ole = container(std::fs::read(&wiff_path).unwrap(), &name).unwrap();
    let mut scan_bytes = std::fs::read(wiff_path.with_extension("wiff.scan")).unwrap();
    let w = Wiff::open(&ole, &name, Some(scan_bytes.len() as u64), 1).unwrap();
    let got = w.run(&mut scan_bytes).unwrap();
    let want = mzlab_core::mzml::read(std::io::BufReader::new(
        std::fs::File::open(&mzml_path).unwrap(),
    ))
    .unwrap();
    let pressure = |it: &mut dyn Iterator<Item = (&str, &Vec<f64>)>| {
        it.filter(|(id, _)| id.contains("Pressure"))
            .map(|(_, t)| t.clone())
            .collect::<Vec<_>>()
    };
    let g = pressure(&mut got.chromatograms.iter().map(|c| (c.id.as_str(), &c.time)));
    let e = pressure(&mut want.chromatograms.iter().map(|c| (c.id.as_str(), &c.time)));
    assert_eq!(g.len(), e.len(), "{label}: pressure traces");
    assert!(!e.is_empty(), "{label}: the run has pressure traces");
    for (k, (a, b)) in g.iter().zip(&e).enumerate() {
        assert_eq!(a.len(), b.len(), "{label} trace {k}: points");
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-9, "{label} trace {k}: {x} against {y}");
        }
    }
}
