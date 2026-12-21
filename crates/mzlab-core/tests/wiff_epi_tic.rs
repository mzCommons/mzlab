//! The TIC and the BPC of a 3200 QTRAP enhanced product ion (EPI) sample against ProteoWizard's: one point for every index row (a zero for the rows that
//! hold no scan), the same values and times. Reads the EPI files of the private data repository and their msconvert mzML (skipped without it); the
//! synthetic EPI sample is checked in `wiff_parity.rs` (`one`) and `wiff_modes.rs` (`EPI`).

#![cfg(feature = "sciex")]

use mzlab_core::mzml::{self, ChromKind};
use mzlab_core::wiff::{container, samples, Wiff};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

#[test]
fn the_epi_tic_and_bpc_equal_the_ones_of_proteowizard() {
    let Some(folder) = dati_percorsi::path("dati/3200 qtrap/enhanced") else {
        eprintln!("SKIP wiff_epi_tic: no data repository (MZLAB_DATI)");
        return;
    };
    let mut done = 0;
    for name in ["EPI_neg", "EPI_pos"] {
        let Ok(bytes) = std::fs::read(folder.join(format!("{name}.wiff"))) else {
            continue;
        };
        let refs: Vec<_> = std::fs::read_dir(folder.join("riferimenti_msconvert"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|f| f.to_string_lossy().starts_with(name))
            })
            .collect();
        let ole = container(bytes, name).unwrap();
        let mut scan = std::fs::read(folder.join(format!("{name}.wiff.scan"))).unwrap();
        let w = Wiff::open(&ole, name, Some(scan.len() as u64), samples(&ole)[0]).unwrap();
        let got = w.run(&mut scan).unwrap();
        for f in refs {
            let want =
                mzml::read(std::io::BufReader::new(std::fs::File::open(&f).unwrap())).unwrap();
            for kind in [ChromKind::Tic, ChromKind::Bpc] {
                let e = want.chromatograms.iter().find(|c| c.kind == kind).unwrap();
                let g = got
                    .chromatograms
                    .iter()
                    .find(|c| c.kind == kind)
                    .unwrap_or_else(|| panic!("{name}: {kind:?} missing"));
                assert_eq!(g.time.len(), e.time.len(), "{name}: {kind:?} points");
                assert_eq!(
                    g.time.len(),
                    w.records.len(),
                    "{name}: a point for every index row"
                );
                for k in 0..e.time.len() {
                    assert!(
                        (g.time[k] - e.time[k]).abs() < 1e-9,
                        "{name}: {kind:?} time {k}"
                    );
                    assert!(
                        (g.intensity[k] - e.intensity[k]).abs()
                            <= 1e-6 * e.intensity[k].abs().max(1.0),
                        "{name}: {kind:?} value {k}"
                    );
                }
            }
            done += 1;
        }
    }
    assert!(
        done > 0 || dati_percorsi::path("dati/3200 qtrap/enhanced/EPI_neg.wiff").is_none(),
        "no EPI reference compared"
    );
}
