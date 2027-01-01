//! A timsTOF index decodes each frame once: the callers that only count take the rows with no MS2 TIC, the scans give it, and the threaded build
//! writes the bytes of the serial one (synthetic DDA-PASEF folder, no lab data).
#![cfg(feature = "bruker")]

use mzlab_core::mzidx_par::{parallel_reader, Par};
use mzlab_core::readers::{early_tic, tic_ms1, FileSet, Limits, Member, Reader};
use mzlab_core::{upload, Result};

mod common_sqlite;

fn files(tdf: &[u8], bin: &[u8]) -> FileSet {
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.d/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: Some(String::new()),
    };
    FileSet {
        members: vec![
            m("analysis.tdf", tdf.to_vec()),
            m("analysis.tdf_bin", bin.to_vec()),
        ],
    }
}

fn open(run: &(Vec<u8>, Vec<u8>)) -> Result<Box<dyn Reader>> {
    mzlab_lettori::open(files(&run.0, &run.1), &Limits::desktop())
}

fn run() -> (Vec<u8>, Vec<u8>) {
    common_sqlite::pasef::folder(3, 3000, 800)
}

/// The `.mzidx` of the run, its scans decoded by `decoders` threads (0: by the caller alone).
fn index(run: &(Vec<u8>, Vec<u8>), decoders: usize) -> Vec<u8> {
    let mut l = open(run).unwrap();
    assert!(parallel_reader(l.format(), false));
    let opener = || open(run);
    let par = Par {
        open: &opener,
        decoders,
    };
    let mut out = std::io::Cursor::new(Vec::new());
    upload::index_reader_with(
        &mut *l,
        0,
        &mut || Ok(Vec::new()),
        "x.d",
        &mut out,
        256 << 20,
        None,
        Some(&par),
        &mut |_| {},
    )
    .unwrap();
    out.into_inner()
}

#[test]
fn rows_have_no_ms2_tic_until_the_index_is_asked() {
    let run = run();
    let full = open(&run).unwrap().index(0).unwrap().to_vec();
    assert!(full.iter().any(|v| v.livello > 1 && v.tic > 0.0));

    let mut l = open(&run).unwrap();
    let rows = l.index_rows(0).unwrap();
    assert_eq!(rows.len(), full.len());
    for (a, b) in rows.iter().zip(&full) {
        assert_eq!((&a.id, a.rt, a.livello), (&b.id, b.rt, b.livello));
        assert_eq!(a.tic, if a.livello == 1 { b.tic } else { 0.0 });
    }
    // the provisional TIC of a run with survey scans is the same without the sums
    assert_eq!(early_tic(&mut *l, 0).unwrap(), tic_ms1(&full));

    // scans out of order: the TIC they give is the one `index` sums, and the rest is summed by it
    for k in (0..full.len()).rev().step_by(3) {
        l.scan(0, k).unwrap();
    }
    for (a, b) in l.index(0).unwrap().iter().zip(&full) {
        assert_eq!(a.tic.to_bits(), b.tic.to_bits(), "{}", a.id);
    }
}

#[test]
fn the_threaded_build_writes_the_index_of_the_serial_one() {
    let run = run();
    let serial = index(&run, 0);
    assert!(serial.len() > 100_000);
    for decoders in [1, 3] {
        assert!(index(&run, decoders) == serial, "{decoders} decoders");
    }
}
