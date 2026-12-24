#![cfg(feature = "agilent")]
//! The site reads an Agilent LC/MS `.D` through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the `agilent` module;
//! the app and the CLI link the reader. Both must write the same mzML, the same rows of the `.mzidx` and the same chromatograms, byte for byte.
//! Synthetic runs of `tools/agilent_sintetico.py write_lcms` and `write_lcmsd_uv` (invented numbers, an MRM run, a Q-TOF profile run with MS2 and an LC/MSD run with its diode array), so it runs in CI. Needs python3.
#![allow(clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{mzidx_reader, readers_mzml, Result};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

/// The session of the module as the `Module` the engine sees (what `JsModule` does through the JS functions).
struct ViaSession {
    s: Sessions,
    h: u32,
}

#[rustfmt::skip]
impl Module for ViaSession {
    fn samples(&mut self) -> Result<String> { self.s.samples(self.h) }
    fn protocol(&mut self) -> Result<u32> { Ok(mzlab_core::transport::PROTOCOLLO) }
    fn index(&mut self, c: usize) -> Result<Vec<u8>> { self.s.index(self.h, c) }
    fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.scan(self.h, c, k) }
    fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.scan_extra(self.h, c, k) }
    fn row_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.row_extra(self.h, c, k) }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> { self.s.chromatogram(self.h, c, id) }
    fn dad_data(&mut self, c: usize) -> Result<Option<Vec<u8>>> { self.s.dad_data(self.h, c) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// The members of the folder `root/name`, named `name/AcqData/...` as the page names them.
fn set_of(root: &Path, name: &str) -> FileSet {
    let mut files = Vec::new();
    walk(&root.join(name), &mut files);
    files.sort();
    FileSet {
        members: files
            .into_iter()
            .map(|f| {
                let rel = f
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let b = std::fs::read(&f).unwrap();
                Member {
                    name: rel,
                    dim: b.len() as u64,
                    data: Box::new(b),
                    sha1: None,
                }
            })
            .collect(),
    }
}

/// Writes the synthetic run with the script of `tools/`; false when python3 cannot (a failure in CI).
fn write(root: &Path, name: &str, kind: &str) -> bool {
    let code = "import sys; sys.path.insert(0, 'tools'); import agilent_sintetico as a; from pathlib import Path; r = Path(sys.argv[1]); a.write_lcmsd_uv(r, sys.argv[2]) if sys.argv[3] == 'uv' else a.write(r, sys.argv[2]) if sys.argv[3] == 'sim' else a.write_lcms(r, sys.argv[2], sys.argv[3])";
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new("python3")
        .current_dir(top)
        .args(["-c", code, &root.to_string_lossy(), name, kind])
        .status()
        .is_ok_and(|s| s.success())
        && (kind != "sim" || as_sim(&root.join(name).join("AcqData/MSScan.bin"), 120))
}

/// Turns the `n` full scans of a synthetic GC/MS run into SIM scans (`ScanType` 2, agilent.md).
fn as_sim(path: &Path, n: usize) -> bool {
    let mut b = std::fs::read(path).unwrap();
    let size = (b.len() - 160) / n;
    for r in b[160..].chunks_exact_mut(size) {
        r[24] = 2;
    }
    std::fs::write(path, b).is_ok()
}

fn mzml(l: &mut dyn Reader) -> String {
    let mut o = Vec::new();
    readers_mzml::write(l, 0, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

fn rows(l: &mut dyn Reader) -> String {
    let mut t = mzidx_reader::righe(l, 0).unwrap();
    let index = l.index(0).unwrap().to_vec();
    mzidx_reader::rows_json(&mut t, &index)
}

/// Every chromatogram (id, times and intensities) as text.
fn traces(l: &mut dyn Reader) -> String {
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .iter()
        .map(|c| c.id.clone())
        .collect();
    ids.iter()
        .map(|id| {
            let c = l.chromatogram(0, id).unwrap();
            format!("{id} {:?} {:?}", c.time, c.intensity)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The mzML, the rows and the traces of the run, through the session and from the linked reader: equal; returns the traces text and the mzML.
fn both(kind: &str) -> Option<(String, String)> {
    let dir = std::env::temp_dir().join(format!("mzlab_ext_agilent_{kind}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let name = format!("{kind}.D");
    if !write(&dir, &name, kind) {
        eprintln!("SKIP external_parity_agilent: python3 not available");
        return None;
    }
    let open = || {
        mzlab_lettori::open_bare(set_of(&dir, &name), &Limits::sito())
            .unwrap_or_else(|e| panic!("{}", e.key))
    };
    let mut direct = open();
    let mut s = Sessions::default();
    let h = s.insert(open());
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    let (a, d) = (mzml(&mut ext), mzml(&mut *direct));
    assert!(
        a == d,
        "the mzML differs: {} and {} bytes",
        a.len(),
        d.len()
    );
    assert!(
        rows(&mut ext) == rows(&mut *direct),
        "the rows of the index differ"
    );
    let (ta, td) = (traces(&mut ext), traces(&mut *direct));
    assert_eq!(ta, td, "the chromatograms differ");
    let dad = |l: &mut dyn Reader| {
        (l.dad_data(0).unwrap()).map(|d| (d.wavelengths_nm, d.time_min, d.matrix_mau))
    };
    let (ua, ud) = (dad(&mut ext), dad(&mut *direct));
    assert_eq!(
        (ua.is_some(), ua == ud),
        (kind == "uv", true),
        "the UV matrix differs"
    );
    let _ = std::fs::remove_dir_all(&dir);
    Some((ta, a))
}

#[test]
fn an_mrm_run_is_the_same_through_the_session() {
    if let Some((t, m)) = both("mrm") {
        assert!(t.contains("SRM"), "the transitions are traces: {t}");
        assert!(m.contains("<indexedmzML") || m.contains("<mzML"), "an mzML");
    }
}

/// The rows name the ions of each SIM scan, from which the channels of the run are made.
#[test]
fn a_gcms_sim_run_names_its_ions_through_the_session() {
    if let Some((_, m)) = both("sim") {
        assert!(m.contains("value=\"EI SIM 5"), "the ions in the filter");
    }
}

#[test]
fn a_qtof_profile_run_with_ms2_is_the_same_through_the_session() {
    if let Some((_, m)) = both("profile") {
        assert!(
            m.contains("MS:1000127") || m.contains("MS:1000128"),
            "profile or centroid spectra"
        );
    }
}

#[test]
fn the_uv_spectra_of_a_chemstation_run_are_the_same_through_the_session() {
    if let Some((t, m)) = both("uv") {
        for id in ["DAD TWC", "DAD1A: Sig=260,4 Ref=off"] {
            assert!(
                t.contains(id) && m.contains(&format!("id=\"{id}\"")),
                "{id}"
            );
        }
    }
}
