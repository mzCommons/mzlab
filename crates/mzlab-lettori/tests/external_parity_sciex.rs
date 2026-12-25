#![cfg(feature = "sciex")]
//! The site reads every SCIEX pair through the engine's external reader (`mzlab_wasm::external::ExternalReader`) over a session of the `sciex` module, opened
//! for one injection at a time as the index builder asks (`open_bare_part`, `open_part` of the module); the app and the CLI link the reader. Both must write
//! the same mzML and the same rows of the `.mzidx`, byte for byte, for every sample of every pair of `tools/wiff_riferimento.py` (3200 QTRAP and the variants:
//! scheduled MRM, PIS, NL, EPI, MS3, other blocks) and of `tools/wiff_pairs.py` (ER scans, Q1 at low resolution). Synthetic pairs; skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).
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
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
    fn missing(&mut self, c: usize) -> Result<u32> { Ok(u32::try_from(self.s.missing(self.h, c)?).unwrap_or(u32::MAX)) }
    fn cause(&mut self, c: usize) -> Result<String> { self.s.cause(self.h, c) }
    fn dad_map(&mut self, c: usize) -> Result<Option<String>> { self.s.dad_map(self.h, c) }
    fn dad_spectrum(&mut self, c: usize, a: f64, b: f64) -> Result<Option<String>> { self.s.dad_spectrum(self.h, c, a, b) }
    fn dad_wavelength(&mut self, c: usize, a: f64, b: f64) -> Result<Option<String>> { self.s.dad_wavelength(self.h, c, a, b) }
    fn dad_propose(&mut self, c: usize, a: f64, b: f64) -> Result<Option<String>> { self.s.dad_propose(self.h, c, a, b) }
    fn dad_data(&mut self, c: usize) -> Result<Option<Vec<u8>>> { self.s.dad_data(self.h, c) }
}

fn generate() -> Option<PathBuf> {
    let out = std::env::temp_dir().join(format!("mzlab_external_sciex_{}", std::process::id()));
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let ok = ["wiff_riferimento.py", "wiff_pairs.py"]
        .iter()
        .all(|script| {
            Command::new("python3")
                .arg(tools.join(script))
                .arg(&out)
                .output()
                .is_ok_and(|o| o.status.success())
        });
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP external_parity_sciex: python3 not available");
        return None;
    }
    Some(out)
}

fn pair(dir: &Path, stem: &str) -> FileSet {
    let member = |name: String| {
        let b = std::fs::read(dir.join(&name)).unwrap();
        Member {
            name,
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }
    };
    FileSet {
        members: vec![
            member(format!("{stem}.wiff")),
            member(format!("{stem}.wiff.scan")),
        ],
    }
}

fn mzml(l: &mut dyn Reader, c: usize) -> String {
    let mut o = Vec::new();
    readers_mzml::write(l, c, &mut o, &mut |_, _| {}).unwrap();
    String::from_utf8(o).unwrap()
}

fn rows(l: &mut dyn Reader, c: usize) -> String {
    let mut t = mzidx_reader::righe(l, c).unwrap();
    let index = l.index(c).unwrap().to_vec();
    mzidx_reader::rows_json(&mut t, &index)
}

/// The UV map, spectrum, trace, band and the whole matrix of a sample are those of the reader through the session; the number of UV traces compared, `None` without a matrix.
fn optical_parity(e: &mut dyn Reader, r: &mut dyn Reader, c: usize, stem: &str) -> Option<usize> {
    r.dad_map(c).unwrap()?;
    assert!(
        e.dad_map(c).unwrap() == r.dad_map(c).unwrap(),
        "{stem} {c}: dad_map"
    );
    for (a, b) in [(0.0, 1e6), (0.2, 0.4)] {
        assert!(
            e.dad_spectrum(c, a, b).unwrap() == r.dad_spectrum(c, a, b).unwrap(),
            "{stem} {c}: dad_spectrum"
        );
        assert!(
            e.dad_propose(c, a, b).unwrap() == r.dad_propose(c, a, b).unwrap(),
            "{stem} {c}: dad_propose"
        );
        assert!(
            e.dad_wavelength(c, a, b).unwrap() == r.dad_wavelength(c, a, b).unwrap(),
            "{stem} {c}: dad_wavelength"
        );
    }
    assert!(
        e.dad_data(c).unwrap() == r.dad_data(c).unwrap(),
        "{stem} {c}: dad_data"
    );
    let (ce, cr) = (e.chromatograms(c).unwrap(), r.chromatograms(c).unwrap());
    assert!(
        ce.len() == cr.len(),
        "{stem} {c}: the list of chromatograms"
    );
    let uv: Vec<_> = ce
        .iter()
        .filter(|x| x.tipo == mzlab_core::mzml::ChromKind::Pda)
        .collect();
    for x in &uv {
        assert!(
            e.chromatogram(c, &x.id).unwrap().intensity
                == r.chromatogram(c, &x.id).unwrap().intensity,
            "{stem} {c}: {}",
            x.id
        );
    }
    Some(uv.len())
}

#[test]
fn every_sample_of_every_reference_pair_is_the_same_through_the_session() {
    let Some(dir) = generate() else { return };
    let mut stems: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".wiff.scan")
                .map(str::to_string)
        })
        .filter(|s| dir.join(format!("{s}.wiff")).exists())
        .collect();
    stems.sort();
    let (mut checked, mut variants, mut optical) = (0, 0, 0);
    let mut pda = 0;
    for stem in &stems {
        let Ok(mut direct) = mzlab_lettori::open_bare(pair(&dir, stem), &Limits::sito()) else {
            continue;
        };
        let n = direct.samples().len();
        variants += usize::from((0..n).any(|c| direct.variant(c)));
        for c in 0..n {
            if direct.refused(c).is_some() || direct.index(c).map_or(true, |v| v.is_empty()) {
                continue;
            }
            let mut s = Sessions::default();
            let h = s.insert(
                mzlab_lettori::open_bare_part(pair(&dir, stem), &Limits::sito(), false, Some(c))
                    .unwrap(),
            );
            let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
            let (a, d) = (mzml(&mut ext, c), mzml(&mut *direct, c));
            assert!(
                a == d,
                "{stem} sample {c}: the mzML differs ({} and {} bytes)",
                a.len(),
                d.len()
            );
            assert!(
                rows(&mut ext, c) == rows(&mut *direct, c),
                "{stem} sample {c}: the rows of the index differ"
            );
            // the optical matrix crosses the session
            if let Some(n) = optical_parity(&mut ext, &mut *direct, c, stem) {
                optical += 1;
                pda += n;
            }
            checked += 1;
        }
    }
    std::fs::remove_dir_all(&dir).ok();
    eprintln!(
        "{checked} samples of {} pairs compared, {variants} pairs with a variant",
        stems.len()
    );
    assert!(checked >= 15, "only {checked} samples compared");
    assert!(pda >= 1, "no UV trace compared");
    assert!(optical >= 1, "no sample with an optical matrix compared");
    assert!(variants >= 3, "only {variants} variant pairs compared");
}
