//! The record of an mzML that says its run was read in part. Invented files and numbers.
use super::{Losses, RECORDED};
use crate::readers::{CYCLES, RAW_DAMAGED};

/// An mzML of two spectra with no points whose run holds the record `record` (JSON with `'` for `"`).
fn file(record: &str) -> Vec<u8> {
    let record = record.replace('\'', "&quot;");
    let spectrum = |k: usize| {
        format!(
            r#"<spectrum index="{k}" id="scan={}" defaultArrayLength="0"><cvParam accession="MS:1000511" name="ms level" value="1"/><scanList count="1"><scan><cvParam accession="MS:1000016" name="scan start time" value="{k}" unitName="minute"/></scan></scanList></spectrum>"#,
            k + 1
        )
    };
    format!(
        r#"<?xml version="1.0"?><mzML><run id="r"><userParam name="mzLab conversion/1" value="{record}"/><spectrumList count="2">{}{}</spectrumList></run></mzML>"#,
        spectrum(0),
        spectrum(1)
    )
    .into_bytes()
}

/// The losses of both readers of an mzML, which must agree.
fn read(record: &str) -> Losses {
    let bytes = file(record);
    let parsed = crate::mzml::read(bytes.as_slice()).unwrap().losses;
    let size = bytes.len() as u64;
    let (_, table) = crate::scantable::read_written(&mut bytes.clone(), size).unwrap();
    assert_eq!(
        (table.declared, table.read, table.cause, table.partial()),
        (parsed.declared, parsed.read, parsed.cause, parsed.partial())
    );
    parsed
}

#[test]
fn a_record_of_missing_scans_is_said_again() {
    let l = read("{'partial':true,'declared':9,'read':7,'loss':'warn.raw.damaged'}");
    assert_eq!((l.declared, l.read, l.cause), (9, 7, RAW_DAMAGED));
    let line = l.report(std::path::Path::new("run.mzML")).unwrap();
    assert!(
        line.starts_with("warn.raw.damaged: run.mzML: 7 of 9 "),
        "{line}"
    );
}

#[test]
fn a_record_with_every_scan_read_is_still_partial() {
    let l = read("{'partial':true,'declared':2,'read':2,'loss':'warn.raw.headerDamaged'}");
    assert!(l.partial());
    assert_eq!(
        (l.declared, l.read, l.cause, l.shown()),
        (2, 2, RECORDED, 0)
    );
    // the record beside a cache entry is read back through `of`
    assert_eq!(Losses::of(2, 2, RECORDED).cause, RECORDED);
    assert!(Losses::of(2, 2, RECORDED).partial());
}

#[test]
fn a_record_keeps_a_cause_told_with_every_scan_read() {
    let l = read("{'partial':true,'declared':2,'read':2,'loss':'warn.raw.zeroedBlock'}");
    assert_eq!(
        (l.partial(), l.cause, l.shown()),
        (true, Losses::RAW_ZEROED, 0)
    );
}

#[test]
fn a_record_counts_in_its_own_unit() {
    let l =
        read("{'partial':true,'declared':9,'read':4,'loss':'warn.file.truncated','unit':'cycles'}");
    assert_eq!((l.declared, l.read, l.unit), (9, 4, CYCLES));
}

#[test]
fn a_sound_record_and_no_record_say_nothing() {
    for record in [
        "{'partial':false,'declared':2,'read':2}",
        "not a record",
        "",
    ] {
        assert_eq!(read(record), Losses::complete(2), "{record}");
    }
}

#[test]
fn a_record_far_into_a_run_of_chromatograms_only_is_said() {
    // no `spectrumList`, and a long run parameter (a method document) before the record
    let record =
        "{'partial':true,'declared':9,'read':4,'loss':'warn.file.truncated','unit':'cycles'}"
            .replace('\'', "&quot;");
    let long = "x".repeat(60_000);
    let bytes = format!(
        r#"<?xml version="1.0"?><mzML><run id="r"><userParam name="method" value="{long}"/><userParam name="mzLab conversion/1" value="{record}"/><chromatogramList count="0"></chromatogramList></run></mzML>"#
    )
    .into_bytes();
    let parsed = crate::mzml::read(bytes.as_slice()).unwrap().losses;
    let size = bytes.len() as u64;
    let (_, table) = crate::scantable::read_written(&mut bytes.clone(), size).unwrap();
    assert_eq!(
        (table.declared, table.read, table.cause),
        (9, 4, "warn.file.truncated")
    );
    assert_eq!((parsed.declared, parsed.read), (9, 4));
}
