//! The index of a SCIEX pair with its scans decoded on other threads (`mzidx_par`, WIFF-DECODE-THREADS) against the serial one, on every synthetic pair of
//! `tools/wiff_riferimento.py` (invented numbers; damaged pairs and copies cut short included): the same bytes, the same losses, the same BPC after it.
//! Needs python3 (`MZLAB_GOLDEN_STRICT=1` fails instead of skipping).
#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};

use mzlab_core::mzidx_par::Par;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::upload;

fn member(name: String, data: &[u8]) -> Member {
    Member {
        name,
        dim: data.len() as u64,
        data: Box::new(data.to_vec()),
        sha1: None,
    }
}

/// A pair in memory; `scan` may be a cut copy.
struct Pair {
    name: String,
    wiff: Vec<u8>,
    scan: Vec<u8>,
}

impl Pair {
    fn open(&self) -> mzlab_core::Result<Box<dyn Reader>> {
        let members = vec![
            member(self.name.clone(), &self.wiff),
            member(format!("{}.scan", self.name), &self.scan),
        ];
        mzlab_lettori::open_sample(FileSet { members }, &Limits::desktop(), None)
    }

    /// The index of sample `c`, its losses and the base peaks its reader gives after the build; the error key of a sample that has none.
    fn index(&self, c: usize, decoders: usize) -> Result<(Vec<u8>, String), &'static str> {
        let mut l = self.open().map_err(|e| e.key)?;
        let open = || self.open();
        let par = Par {
            open: &open,
            decoders,
        };
        let mut out = std::io::Cursor::new(Vec::new());
        upload::index_reader_with(
            &mut *l,
            c,
            &mut || Ok(vec![]),
            "x.mzML",
            &mut out,
            1 << 20,
            None,
            Some(&par),
            &mut |_| {},
        )
        .map_err(|e| e.key)?;
        let bpc = l.chromatogram(c, "BPC").map(|b| b.intensity);
        let after = format!("{:?} {:?}", l.losses(c), bpc.map_err(|e| e.key));
        Ok((out.into_inner(), after))
    }
}

fn wiffs(dir: &Path, found: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            wiffs(&p, found);
        } else if p.extension().is_some_and(|x| x == "wiff") {
            found.push(p);
        }
    }
}

#[test]
fn a_pair_decoded_on_several_threads_has_the_serial_index() {
    let dir = std::env::temp_dir().join(format!("mzlab_wiff_threads_{}", std::process::id()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let made = std::process::Command::new("python3")
        .arg(root.join("tools/wiff_riferimento.py"))
        .arg(&dir)
        .output();
    if !made.is_ok_and(|o| o.status.success()) {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_index_threads: python3 not available");
        return;
    }
    let mut paths = Vec::new();
    wiffs(&dir, &mut paths);
    paths.sort();
    let (mut scans, mut lost) = (0, 0);
    for p in &paths {
        let wiff = std::fs::read(p).unwrap();
        let scan = std::fs::read(p.with_extension("wiff.scan")).unwrap_or_default();
        for keep in [scan.len(), scan.len() * 2 / 3] {
            let pair = Pair {
                name: p.file_name().unwrap().to_string_lossy().into_owned(),
                wiff: wiff.clone(),
                scan: scan[..keep].to_vec(),
            };
            let Ok(mut l) = pair.open() else { continue };
            for c in 0..l.samples().len() {
                let serial = pair.index(c, 0);
                if serial.is_ok() {
                    scans += l.index(c).unwrap().len();
                    lost += l.losses(c).unwrap().lost();
                }
                for decoders in [2, 3] {
                    let par = pair.index(c, decoders);
                    assert!(par == serial, "{} {c}: {decoders} decoders", pair.name);
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(scans > 100 && lost > 0, "{scans} scans, {lost} lost");
}
