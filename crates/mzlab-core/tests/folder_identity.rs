//! One Agilent folder (synthetic) listed in two orders, with and without the files no reader uses: its index names it with one SHA-256, and a work that
//! was saved with the identity of 1.2 (the members as they came) still finds its file.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use mzlab_core::idxread::Index;
use mzlab_core::json::{self, Value};
use mzlab_core::lr::{open_items, Sample};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::{self, FileSet, Limits};
use mzlab_core::{mzidx, readers_mzml, upload};
use sha2::{Digest, Sha256};

mod agilent_synth;
mod conv_help;
use agilent_synth::{encode, sample};

fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

/// The SHA-256 the session gives the file whose folder is listed as `files`, for a work that knows it as `known`.
fn shown(files: &[(&str, Vec<u8>)], known: Option<String>) -> String {
    let members = files.iter().map(|(n, b)| conv_help::member(n, b)).collect();
    let mut fs = FileSet { members };
    let prints = upload::impronte(&mut fs).unwrap();
    let mut l = readers::open(fs, &Limits::desktop()).unwrap();
    let p = upload::prepare_reader(&mut *l, 0, &prints, "x.mzML").unwrap();
    let mut out = std::io::Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, &mut *l, 0, &mut out, 1 << 24).unwrap();
    let bytes = out.into_inner();
    let size = bytes.len() as u64;
    let mut idx = Index::open(bytes, size).unwrap();
    let head = readers_mzml::guscio(&mut *l, 0).unwrap();
    let size = head.len() as u64;
    let s = Sample {
        sha256: known,
        ..Sample::default()
    };
    let items = open_items(&mut idx, &mut Mzml::new(head, size), "x.mzML", &s).unwrap();
    let v = json::parse(items[0].info.as_bytes()).unwrap();
    v.get("sha256").and_then(Value::str).unwrap().to_string()
}

#[test]
fn one_folder_is_one_file_however_it_is_listed() {
    let (scan, peak) = encode(&sample());
    let app = [
        ("x.D/AcqData/MSPeak.bin", peak.clone()),
        ("x.D/AcqData/MSScan.bin", scan.clone()),
    ];
    let site = [app[1].clone(), app[0].clone()];
    let whole = [
        site[0].clone(),
        ("x.D/AcqData/made.m/note.txt", b"invented".to_vec()),
        site[1].clone(),
    ];
    let one = shown(&app, None);
    assert_eq!(shown(&site, None), one);
    assert_eq!(shown(&whole, None), one);

    let mut before = Sha256::new();
    for (_, b) in &site {
        before.update(format!("{}\n", hex(&Sha256::digest(b))));
    }
    before.update("1");
    let before = hex(&before.finalize());
    assert_ne!(before, one);
    // the work keeps the name it has for the file, so what it says of it still counts
    assert_eq!(shown(&site, Some(before.clone())), before);
    assert_eq!(shown(&site, Some(one.clone())), one);
    // the work is of another file
    let other = [
        site[0].clone(),
        ("x.D/AcqData/MSPeak.bin", [&peak[..], b"0"].concat()),
    ];
    assert_ne!(shown(&other, Some(before.clone())), before);
}
