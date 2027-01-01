//! RV-01: the memory work on the `.raw` reader (trailers and events kept compact) changes no result. Proof on the real files: the three reads of a trailer
//! agree field by field, and `opentfraw` tests that the compact event table gives back every event. Regression pins: the SHA-256 of the `.mzidx`, the mzML,
//! the `method/1` document and the headers of a sample of scans; a change meant to change the output re-pins them (`RAW_EQ_PRINT=1`) and says which change.
//! Needs the private data repository (`MZLAB_DATI`; LAB-A by `dati/formati/raw_veloce_alias.tsv`; the big public DDA as `$MZLAB_RAW_BAF` or by the name its download row in `dati/formati/_grandi_thermo_aperti.tsv` gives); a missing file skips its case.
use std::io::Cursor;
use std::path::{Path, PathBuf};

use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};
use mzlab_core::{mzidx, readers_mzml, upload};
use sha2::{Digest, Sha256};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;

fn hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// `text` without the version of mzLab, as a software of the mzML and in the method document (its quotes escaped inside the mzML): a new version alone
/// changes no pin.
fn unversioned(text: &str, version: &str) -> String {
    ["version=\"", "\"version\":\"", "&quot;version&quot;:&quot;"]
        .iter()
        .fold(text.to_string(), |t, key| {
            let end = if key.starts_with('&') { "&quot;" } else { "\"" };
            t.replace(&format!("{key}{version}{end}"), &format!("{key}{end}"))
        })
}

/// `(mzidx, mzml, metodo, intestazioni)` hashes of the file, the mzML and the method `unversioned`.
fn hashes(path: &Path) -> (String, String, String, String) {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let dim = std::fs::metadata(path).unwrap().len();
    let set = || FileSet {
        members: vec![Member {
            name: name.clone(),
            dim,
            data: Box::new(std::fs::File::open(path).unwrap()),
            sha1: None,
        }],
    };
    let mut fs = set();
    let imp = upload::impronte(&mut fs).expect("fingerprint");
    let mut l: Box<dyn Reader> = readers::open(set(), &Limits::sito()).expect("open");
    let p = upload::prepare_reader(&mut *l, 0, &imp, &format!("{name}.mzML")).expect("table");
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, &mut *l, 0, &mut out, 192 << 20).expect("mzidx");
    let mzidx = hex(&out.into_inner());
    let version = env!("CARGO_PKG_VERSION");
    let mut mz = Vec::new();
    readers_mzml::write(&mut *l, 0, &mut mz, &mut |_, _| {}).expect("mzML");
    let mzml = hex(unversioned(&String::from_utf8(mz).expect("UTF-8"), version).as_bytes());
    let metodo = hex(unversioned(&l.method(0).expect("metodo"), version).as_bytes());
    let n = l.index(0).unwrap().len();
    let mut h = Sha256::new();
    for k in (0..n).step_by((n / 200).max(1)) {
        for c in l.scan_header(0, k).expect("header") {
            h.update(format!(
                "{}={}|{:?}|{:?}\n",
                c.name, c.valore, c.unita, c.cv
            ));
        }
    }
    (mzidx, mzml, metodo, hex(&h.finalize()))
}

/// (case, pinned hashes: mzidx, mzml, metodo, intestazioni); LAB-A and PXD077492 re-pinned on main after #6107 (Thermo mzML as msconvert writes it: per-scan terms,
/// filter and MSn precursor text, collision energy, ion-trap widths); mzidx and mzML of PXD077492 again with #6705 (a precursor intensity of -0 is left out, nothing else); mzidx and mzML of both again
/// with #6785 (precursor intensity around the isolation target), #6811 (what the report says of a PDA) and the SRM isolation widths added to the same report; mzML and method of both
/// with the tune data in the method and the peak charge as an integer (#4774); mzML and method of all once more without the version of mzLab (#8234: the old pins
/// of the first two still held with the version set back). BAF, not checked since #3129, pinned on main with #8234.
/// mzML and headers of all again with #8387 and #8639 (the resolution and the flags of the peaks are new fields of the header, nothing else);
/// mzML of all with the report that counts no label of an FT scan and declares them not carried (#8655), the spectra the same.
/// mzidx of LAB-A and PXD077492 again with version 7 (#9455: MS2 arrays that are exact 32-bit numbers are stored in 32 bits and read back bit for bit); BAF not available then.
/// mzML of all with the texts outside ASCII written as character references (#10467), nothing else; mzidx of BAF with version 7 (#9455).
const PINNED: &[(&str, [&str; 4])] = &[
    (
        "LAB-A",
        [
            "1a00417ef85aa42af8ba47f1575000312b2ee0d1d3a558c9f58f139c6368c1c7",
            "5250eaf19572037377b6c47a9aae5b047d8c4a05bd109212a68b560512362f3f",
            "a49fc4b8acdb168a154c885feb3113300090edbf6d68dc580391fd74e28be639",
            "8ee6f4fc310ffa3894f5dede4c6123b5767896bc7246cd5bb7e4e136de8753e6",
        ],
    ),
    (
        "PXD077492",
        [
            "9c6fb6dbeb1079c2823252a372545c28b13eea3172c5f130ffb8060dce016bf1",
            "d3180c51dcc15f168b361f9e0c9e53d81964793e157cd58de3280802e7a0dc1b",
            "5bb4b21b5916ad6129114c8b4f0619bea886317d0dde356f03d1d8708a6e6aac",
            "3530899824fcd682657eb3a1ebc15b5adf93b94baa7cdf2bb95d90c03ffb7202",
        ],
    ),
    (
        "BAF",
        [
            "76c5f0f11a2f69fc10c9e8c7f5d82e325aa87857840c317390258a684f482fa5",
            "0718a7b70b3acc3fb7f626d2bf5185acf4053c8e1783b24b75e9ad4806e88cdb",
            "b378d9597ca6890297093697bf8cbcac9cd4465d8d5caf5e738503c591df23ef",
            "cae5bcf0b0d9584f5654c7b4f6e45899c9087d78e69d0bfa1d5ed25ed32ad8fe",
        ],
    ),
];

fn file(case: &str) -> Option<PathBuf> {
    let p = match case {
        "LAB-A" => {
            let t =
                std::fs::read_to_string(dati_percorsi::path("dati/formati/raw_veloce_alias.tsv")?)
                    .ok()?;
            let r = t
                .lines()
                .find(|l| l.starts_with("LAB-A\t"))?
                .split('\t')
                .nth(1)?
                .to_string();
            dati_percorsi::path(&format!("dati/{r}"))?
        }
        "PXD077492" => std::fs::read_dir(dati_percorsi::path("dati/formati/thermo/raw")?)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name().is_some_and(|n| {
                    n.to_string_lossy().starts_with("PXD077492_")
                        && n.to_string_lossy().ends_with(".raw")
                })
            })?,
        _ => match std::env::var_os("MZLAB_RAW_BAF") {
            Some(v) => PathBuf::from(v),
            // the name of the file is the one its download row (accession PXD070375) gives, in the list of big files of the data repository
            None => {
                let list = std::fs::read_to_string(dati_percorsi::path(
                    "dati/formati/_grandi_thermo_aperti.tsv",
                )?)
                .ok()?;
                let url = list
                    .lines()
                    .find(|l| l.contains("PXD070375") && l.contains(".raw"))?
                    .split('\t')
                    .find(|c| c.starts_with("http"))?;
                let name = url.rsplit('/').next()?;
                dati_percorsi::path(&format!("dati/formati/thermo/raw/{name}"))?
            }
        },
    };
    p.is_file().then_some(p)
}

#[test]
fn a_new_version_of_mzlab_changes_no_pin() {
    let text = |v: &str| {
        format!(
            r#"<software id="mzlab" version="{v}"/><software id="Tune" version="2.7"/>{{"reader":"thermo-raw","version":"{v}","ms":1}}&quot;version&quot;:&quot;{v}&quot;"#
        )
    };
    let old = unversioned(&text("1.9.0"), "1.9.0");
    assert_eq!(old, unversioned(&text("1.10.0"), "1.10.0"));
    // the version of the instrument's software and every other value stay in the hash
    assert!(old.contains(r#"version="2.7""#) && old.contains(r#""ms":1"#));
}

#[test]
fn the_outputs_keep_their_pinned_hashes() {
    let Some(_) = dati_percorsi::radice() else {
        eprintln!("SKIP raw_equivalence: no data repository (MZLAB_DATI)");
        return;
    };
    let print = std::env::var_os("RAW_EQ_PRINT").is_some();
    for (case, pinned) in PINNED {
        let Some(p) = file(case) else {
            eprintln!("SKIP raw_equivalence {case}: file not found");
            continue;
        };
        let (a, b, c, e) = hashes(&p);
        if print {
            println!("    (\"{case}\", [\"{a}\", \"{b}\", \"{c}\", \"{e}\"]),");
            continue;
        }
        assert_eq!(
            [a.as_str(), b.as_str(), c.as_str(), e.as_str()],
            *pinned,
            "{case}"
        );
    }
}

/// RV-05: `scansione_dati` (what the module sends: points, level, polarity, profile, RT and precursor from the index row) gives the same scan as `scansione`, and the transport
/// (`trasporto`) returns it as it is, for a sample of the scans of each file.
#[test]
fn scan_data_and_transport_give_the_same_scan() {
    let Some(_) = dati_percorsi::radice() else {
        eprintln!("SKIP raw_equivalence: no data repository (MZLAB_DATI)");
        return;
    };
    for case in ["LAB-A", "PXD077492", "BAF"] {
        let Some(p) = file(case) else {
            eprintln!("SKIP raw_equivalence {case}: file not found");
            continue;
        };
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let dim = std::fs::metadata(&p).unwrap().len();
        let fs = FileSet {
            members: vec![Member {
                name,
                dim,
                data: Box::new(std::fs::File::open(&p).unwrap()),
                sha1: None,
            }],
        };
        let mut l = readers::open(fs, &Limits::sito()).unwrap();
        let index = l.index(0).unwrap().to_vec();
        let riletto =
            mzlab_core::transport::decode_index(&mzlab_core::transport::encode_index(&index))
                .unwrap();
        assert_eq!(riletto, index, "{case}: index through the transport");
        let step = (index.len() / 300).max(1);
        for k in (0..index.len()).step_by(step) {
            let a = l.scan(0, k).unwrap();
            let after_scan = format!("{:?}", l.row_extra(0, k, &a));
            let b = l.scan_data(0, k).unwrap();
            // the site asks for the text of a row after the points alone: a shorter way to the same answer
            assert_eq!(
                format!("{:?}", l.row_extra(0, k, &b)),
                after_scan,
                "{case}: row extra {k}"
            );
            assert_eq!(
                (
                    a.index,
                    a.level,
                    a.rt,
                    a.polarity,
                    a.profile,
                    a.precursor,
                    &a.mz,
                    &a.intensity,
                    &a.wide
                ),
                (
                    b.index,
                    b.level,
                    b.rt,
                    b.polarity,
                    b.profile,
                    b.precursor,
                    &b.mz,
                    &b.intensity,
                    &b.wide
                ),
                "{case}: scan {k}"
            );
            assert_eq!(
                (&a.id, &a.filter),
                (&index[k].id, &index[k].filtro),
                "{case}: row {k}"
            );
            let t =
                mzlab_core::transport::decode_scansione(k, &mzlab_core::transport::encode_scan(&b))
                    .unwrap();
            assert_eq!(
                (&t.mz, &t.intensity, t.rt, t.profile),
                (&b.mz, &b.intensity, b.rt, b.profile),
                "{case}: transport {k}"
            );
        }
    }
}

/// The light header of the scan table (`testata_tabella`) has the fields `Head::da_testata` reads exactly as the full header of the mzML (`testata_mzml`), so the
/// table is the same, for every `.raw` of the data repository.
#[test]
fn the_table_header_has_the_fields_of_the_full_header() {
    let Some(dir) = dati_percorsi::path("dati/formati/thermo/raw") else {
        eprintln!("SKIP raw_equivalence: no data repository (MZLAB_DATI)");
        return;
    };
    let mut seen = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "raw") {
            continue;
        }
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let fs = FileSet {
            members: vec![Member {
                name: name.clone(),
                dim: std::fs::metadata(&p).unwrap().len(),
                data: Box::new(std::fs::File::open(&p).unwrap()),
                sha1: None,
            }],
        };
        let Ok(mut l) = readers::open(fs, &Limits::sito()) else {
            continue;
        };
        // a `.raw` that lost its index is read by its points alone: no level, and no header to compare
        if l.index(0).unwrap().iter().all(|e| e.livello == 0) {
            continue;
        }
        let full = l.mzml_header(0).unwrap().expect("full header");
        let leggera = l.table_header(0).unwrap().expect("light header");
        let fields = |h: &mzlab_core::mzmlwrite::Header| {
            format!(
                "{:?}",
                (
                    &h.components,
                    &h.source_cv,
                    &h.sources,
                    &h.instrument,
                    &h.content,
                    &h.extra_software
                )
            )
        };
        assert_eq!(fields(&leggera), fields(&full), "{name}");
        seen += 1;
    }
    assert!(seen > 0, "no .raw opened");
}

/// The trailer records stay in the file and are decoded when asked: a whole record (`get`), a few fields (`get_fields`) and the walk over all of them
/// (`for_each`) give the same value for every field of every record, so the three ways the reader reads a trailer agree on the real files.
#[test]
fn the_trailer_reads_agree_on_every_field() {
    let Some(_) = dati_percorsi::radice() else {
        eprintln!("SKIP raw_equivalence: no data repository (MZLAB_DATI)");
        return;
    };
    for (case, _) in PINNED {
        let Some(p) = file(case) else {
            eprintln!("SKIP raw_equivalence {case}: file not found");
            continue;
        };
        let mut src = std::io::BufReader::new(std::fs::File::open(&p).unwrap());
        let raw = opentfraw::RawFileReader::open(&mut src).unwrap();
        let t = &raw.scan_parameters;
        assert!(!t.is_empty(), "{case}: no trailer");
        let step = (t.len() / 300).max(1);
        let mut walked = vec![None; t.len()];
        let n_fields = t.get(&mut src, 0).unwrap().values.len();
        assert!(t.for_each(&mut src, &mut |i, view| {
            if i % step == 0 {
                walked[i] = Some(
                    (0..n_fields)
                        .map(|f| format!("{:?}", view.value(f)))
                        .collect::<Vec<_>>(),
                );
            }
        }));
        for i in (0..t.len()).step_by(step) {
            let whole = t.get(&mut src, i).unwrap();
            let fields: Vec<usize> = (0..n_fields).collect();
            let some = t.get_fields(&mut src, i, &fields).unwrap();
            let from_walk = walked[i].as_ref().unwrap();
            assert_eq!(whole.values.len(), n_fields, "{case}: record {i}");
            assert_eq!(some.values.len(), n_fields, "{case}: record {i}");
            for (f, ((w, s), walk)) in whole
                .values
                .iter()
                .zip(&some.values)
                .zip(from_walk)
                .enumerate()
            {
                let a = format!("{:?}", Some(&w.1));
                assert_eq!(
                    a,
                    format!("{:?}", Some(&s.1)),
                    "{case}: record {i} field {f} (get_fields)"
                );
                assert_eq!(&a, walk, "{case}: record {i} field {f} (for_each)");
            }
        }
    }
}
