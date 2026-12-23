//! The Agilent `.D` read through the `Lettore` contract: the same scans, the same index and chromatograms as `AgilentD::run`, read by position from the files of the
//! folder (real runs, skipped without the data repository), and the refusals of a damaged or oversized set (synthetic).

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

mod agilent_folder;
mod agilent_synth;

use agilent_folder::*;
use agilent_synth::*;
use mzlab_core::mzml::{ChromKind, Run};
use mzlab_core::readers::{self, FileSet, Format, Limits, Member, Reader};

/// The files of a real folder as a `FileSet`: the members are read from disk by offset, never loaded.
fn set_of(dir: &std::path::Path) -> FileSet {
    let mut members = Vec::new();
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    for entry in walk(dir) {
        let rel = entry
            .strip_prefix(dir)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let file = std::fs::File::open(&entry).unwrap();
        members.push(Member {
            name: format!("{name}/{rel}"),
            dim: file.metadata().unwrap().len(),
            data: Box::new(file),
            sha1: None,
        });
    }
    FileSet { members }
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out.sort();
    out
}

#[test]
fn the_reader_gives_the_scans_the_chromatograms_and_the_method_of_the_run() {
    let Some(all) = folders() else { return };
    for f in all {
        let mut fo = Folder::load(&f);
        let d = fo.open();
        let label = d.name.clone();
        let run = d.run(&mut fo.peak).unwrap();
        let mut fs = set_of(&f);
        assert_eq!(
            readers::riconosci(&mut fs).map(|v| v.id),
            Some("agilent-d"),
            "{label}"
        );
        let mut l = readers::open(set_of(&f), &Limits::sito()).unwrap();
        assert_eq!(l.format(), Format::AgilentD);
        assert_eq!(l.samples().len(), 1);
        assert_eq!(l.samples()[0].scansioni, run.spectra.len(), "{label}");
        let index = l.index(0).unwrap().to_vec();
        assert_eq!(index.len(), run.spectra.len(), "{label}");
        for (k, (e, s)) in index.iter().zip(&run.spectra).enumerate() {
            assert_eq!(
                (e.id.as_str(), e.rt, e.livello, e.polarita),
                (s.id.as_str(), s.rt, s.level, s.polarity),
                "{label} {k}"
            );
            let p = e.position.unwrap();
            let r = d
                .records
                .iter()
                .find(|r| format!("scan={}", r.id) == e.id)
                .unwrap();
            assert_eq!(
                (p.offset, p.length, e.tic),
                (r.offset, r.bytes, r.tic),
                "{label} {k}"
            );
            assert!(
                s.filter.starts_with(&e.filtro),
                "{label}: {} / {}",
                s.filter,
                e.filtro
            );
        }
        // by position, in any order: the last scan first, then the first
        for k in [index.len() - 1, 0, index.len() / 2] {
            assert_eq!(l.scan(0, k).unwrap(), run.spectra[k], "{label}: scan {k}");
        }
        assert!(l.scan(0, index.len()).is_err() && l.scan(1, 0).is_err());
        let h = l.scan_header(0, 0).unwrap();
        let r0 = d.records.iter().find(|r| r.points > 0).unwrap();
        assert!(
            h.len() >= 19 + r0.extra.len(),
            "{label}: every field of the record"
        );
        assert!(
            h.iter()
                .any(|c| c.name == "TIC" && c.valore == r0.tic.to_string()),
            "{label}"
        );
        chromatograms_and_method(l.as_mut(), &run, &label);
    }
}

/// The TIC and the BPC from the records, one SIC per ion of a SIM method, and the `method/1` document.
fn chromatograms_and_method(l: &mut dyn Reader, run: &Run, label: &str) {
    let listed = l.chromatograms(0).unwrap();
    for c in &run.chromatograms {
        if matches!(c.kind, ChromKind::Tic | ChromKind::Bpc | ChromKind::Sic) {
            assert!(
                listed.iter().any(|v| v.id == c.id && v.tipo == c.kind),
                "{label}: {} is not listed",
                c.id
            );
            assert_eq!(&l.chromatogram(0, &c.id).unwrap(), c, "{label}: {}", c.id);
        }
    }
    assert!(l.chromatogram(0, "nothing").is_err());
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("\"format\":\"agilent-d\"") && doc.contains("MSPeak.bin"),
        "{label}"
    );
}

#[test]
fn a_damaged_or_oversized_set_is_refused_with_a_key() {
    let (idx, peak) = encode(&sample());
    let member = |name: &str, b: &[u8]| Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    };
    let set = |scan: &[u8], with_peak: bool| FileSet {
        members: [
            Some(member("x.D/AcqData/MSScan.bin", scan)),
            with_peak.then(|| member("x.D/AcqData/MSPeak.bin", &peak)),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    // the good set opens and reads
    let mut l = readers::open(set(&idx, true), &Limits::sito()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 4);
    assert_eq!(l.scan(0, 1).unwrap().mz.len(), 3);
    // without MSPeak.bin the folder is only possible, not sure
    assert_eq!(
        readers::riconosci(&mut set(&idx, false)).map(|v| v.id),
        Some("agilent-d")
    );
    // a header that is not one, a file of another kind
    let mut bad = idx.clone();
    bad[88..92].copy_from_slice(&i32::MAX.to_le_bytes());
    assert!(readers::riconosci(&mut set(&bad, true)).is_none());
    assert!(readers::riconosci(&mut set(b"not an index", true)).is_none());
    assert_eq!(
        readers::open(set(b"not an index", true), &Limits::sito())
            .err()
            .unwrap()
            .key,
        "err.file.notAccepted"
    );
    // a set larger than the bytes allowed is never read
    let tiny = Limits {
        profondita: 8,
        entries: 5_000_000,
        byte: 100,
    };
    let e = readers::open(set(&idx, true), &tiny).err().unwrap();
    assert_eq!(e.key, "error.memoryBudget");
    assert!(
        e.params.iter().any(|(k, v)| *k == "fase" && v == "whole"),
        "{e:?}"
    );
    // a table of more entries than allowed
    let few = Limits {
        profondita: 8,
        entries: 2,
        byte: 1 << 20,
    };
    assert!(readers::open(set(&idx, true), &few).is_err());
}

/// The GC/MS runs are not a variant: they have the plain GC/MS layout.
#[test]
fn a_gc_run_is_not_a_variant() {
    let Some(all) = folders() else { return };
    for f in all {
        assert!(
            !mzlab_core::agilent::reader::variant(&mut set_of(&f)),
            "{f:?}"
        );
    }
}
