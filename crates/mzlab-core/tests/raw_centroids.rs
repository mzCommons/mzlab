//! A `.raw` scan that has a centroid list comes out as centroids (`Spectrum::profile` false, every peak of the list kept), also when the acquisition is
//! profile ("FTMS + p"); a profile scan without a list comes out as its profile. Skipped without `MZLAB_DATI` (private data repository).

#![allow(clippy::disallowed_methods)] // the file names are sorted with the standard sort

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use opentfraw::mzml::extract_spectrum;
use opentfraw::ScanMode;

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

/// The `.raw` files at any depth under `dir` (the corpus keeps them in `<vendor>/<set>/`); a Waters `.raw` is a folder, not one of these.
fn raws_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            raws_under(&path, found);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("raw"))
            && path.metadata().is_ok_and(|m| m.len() < 400_000_000)
        {
            found.push(path);
        }
    }
}

#[test]
fn centroid_lists_are_not_marked_as_profile() {
    let Some(dir) = dati_percorsi::path("dati/formati") else {
        eprintln!("SKIP raw_centroids: no data repository (MZLAB_DATI)");
        return;
    };
    let mut files = Vec::new();
    raws_under(&dir, &mut files);
    files.sort();
    let (mut opened, mut lists) = (0, 0);
    for path in files {
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let mut src = BufReader::new(file);
        // the corpus keeps damaged files: they are passed over
        let Ok(raw) = opentfraw::RawFileReader::open(&mut src) else {
            continue;
        };
        opened += 1;
        let n = raw.num_scans.min(200);
        for idx in 0..n {
            let Some(rec) = extract_spectrum(&raw, &mut src, idx, false) else {
                continue;
            };
            let list = raw
                .read_peaks_only(&mut src, rec.scan_number)
                .map(|p| p.len())
                .unwrap_or(0);
            if list > 0 {
                lists += 1;
                assert_eq!(
                    rec.scan_mode,
                    Some(ScanMode::Centroid),
                    "{path:?} scan {idx}"
                );
                assert_eq!(
                    rec.mz.len(),
                    list,
                    "{path:?} scan {idx}: every centroid kept"
                );
            }
        }
    }
    eprintln!("raw_centroids: {lists} centroid lists checked in {opened} files");
    assert!(opened > 0, "no .raw opened under {dir:?}");
    assert!(lists > 0, "no centroid list in {opened} files");
}
