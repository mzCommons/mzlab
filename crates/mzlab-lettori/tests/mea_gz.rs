//! `.mea.gz` (invented values): the registry opens it as its `.mea`, byte for byte; a cut one says what is missing; another gzip is refused.
#![cfg(feature = "tutte")]

#[path = "shared/reader_text.rs"]
mod reader_text;

mod common_exchange;
mod common_sqlite;

use std::io::Write;

use common_exchange::mea;
use flate2::write::GzEncoder;
use flate2::Compression;
use mzlab_core::readers::{Fiducia, FileSet, Limits, Member, Reader};
use reader_text::mzml;

fn fileset(name: &str, bytes: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: name.into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    }
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(bytes).unwrap();
    enc.finish().unwrap()
}

fn open_plain(bytes: Vec<u8>) -> Box<dyn Reader> {
    (mzlab_lettori::mea::ENTRY.open)(fileset("run.mea", bytes), &Limits::desktop()).unwrap()
}

fn open_gz(bytes: Vec<u8>) -> Result<Box<dyn Reader>, mzlab_core::error::Error> {
    (mzlab_lettori::mea::gz::ENTRY.open)(fileset("run.mea.gz", bytes), &Limits::desktop())
}

#[test]
fn mea_gz_produces_same_mzml_bytes_as_plain_mea() {
    let raw = mea();
    let packed = gzip(&raw);
    let mut fs = fileset("run.mea.gz", packed.clone());
    assert_eq!(
        (mzlab_lettori::mea::gz::ENTRY.riconosci)(&mut fs),
        Fiducia::Si
    );
    let mut plain = open_plain(raw);
    let mut gz = open_gz(packed).unwrap();
    assert_eq!(mzml(&mut *gz), mzml(&mut *plain));
    let loss = gz.losses(0).unwrap();
    assert_eq!((loss.lost(), loss.traces, loss.cause), (0, 0, ""));
}

#[test]
fn the_registry_opens_it() {
    let read = |name: &str, bytes| mzlab_lettori::open(fileset(name, bytes), &Limits::desktop());
    let mut gz = read("lab/Run.MEA.GZ", gzip(&mea())).unwrap();
    let mut plain = read("lab/Run.MEA", mea()).unwrap();
    assert_eq!(mzml(&mut *gz), mzml(&mut *plain));
    let e = read("run.mea.gz", gzip(b"other text")).err().unwrap();
    assert_eq!(e.key, "err.file.notAccepted");
}

#[test]
fn non_mea_gzip_and_plain_bytes_are_refused() {
    for (name, bytes) in [
        (
            "run.mea.gz",
            gzip(b"<mzML xmlns=\"http://psi.hupo.org/ms/mzml\"></mzML>"),
        ),
        ("run.mea.gz", gzip(b"not a mea header\n\0")),
        ("run.mea.gz", b"not gzip at all".to_vec()),
        ("run.mea", gzip(&mea())),
    ] {
        let mut fs = fileset(name, bytes);
        assert_eq!(
            (mzlab_lettori::mea::gz::ENTRY.riconosci)(&mut fs),
            Fiducia::No,
            "{name}"
        );
    }
}

#[test]
fn cut_mea_gz_reports_missing_spectra_or_zlib_error() {
    let raw = mea();
    // Cut raw payload before gzipping so the drift table stops 2 rows early (6 * 2 * 2 = 24 bytes).
    let short_packed = gzip(&raw[..raw.len() - 24]);
    let mut short = open_gz(short_packed).unwrap();
    let loss = short.losses(0).unwrap();
    assert_eq!(
        (loss.lost(), loss.traces, loss.cause),
        (0, 1, mzlab_core::readers::TRUNCATED)
    );

    // Cut inside the gzip header / magic bytes: recognized as damaged and rejected with err.file.zlib.
    let packed = gzip(&raw);
    for len in [0usize, 1, 8] {
        let mut fs = fileset("run.mea.gz", packed[..len].to_vec());
        assert_eq!(
            (mzlab_lettori::mea::gz::ENTRY.riconosci)(&mut fs),
            Fiducia::Forse,
            "len={len}"
        );
        let err = open_gz(packed[..len].to_vec()).err().unwrap();
        assert_eq!(err.key, "err.file.zlib", "len={len}");
    }
}
