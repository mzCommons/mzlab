#![cfg(feature = "thermo")]
//! LCQ runs of the first format versions (`mzlab_rawsynth::set`). Version 47: its scan events open with 32 bytes, 40 in version 50 and 80 in version 57.
//! Version 17, the oldest read: no scan events at all, a row of the index says everything of its scan.
//! Every scan opens, with the level, polarity, range and precursor of its event. Invented numbers.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn open(name: &str) -> Box<dyn Reader> {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    open_bytes(files.find(|f| f.name == name).unwrap().bytes)
}

fn open_bytes(bytes: Vec<u8>) -> Box<dyn Reader> {
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito()).unwrap()
}

#[test]
fn a_run_of_version_47_reads_as_one_of_version_62() {
    let (mut first, mut later) = (open("lcq_v47.raw"), open("lcq_v62.raw"));
    for k in 0..6 {
        let (a, b) = (first.scan(0, k).unwrap(), later.scan(0, k).unwrap());
        assert!(!a.mz.is_empty(), "scan {k}");
        assert_eq!((&a.mz, &a.intensity), (&b.mz, &b.intensity), "scan {k}");
        // the short event does not name the analyser ("ITMS")
        let filter = b.filter.replacen("ITMS ", "", 1);
        assert_eq!(
            (&a.filter, a.level, a.polarity),
            (&filter, b.level, b.polarity)
        );
        assert_eq!((a.rt, a.profile), (b.rt, b.profile), "scan {k}");
        assert_eq!(format!("{:?}", a.precursor), format!("{:?}", b.precursor));
    }
}

/// The file of version 17 with the bytes `edit` changes: `edit` gets the file and where its index starts (rows of 288 bytes).
fn first_with(edit: impl Fn(&mut Vec<u8>, usize)) -> Vec<mzlab_core::mzml::Spectrum> {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    let mut bytes = files.find(|f| f.name == "lcq_v17.raw").unwrap().bytes;
    let at = u32::from_le_bytes(bytes[1384..1388].try_into().unwrap()) as usize;
    edit(&mut bytes, at);
    let mut run = open_bytes(bytes);
    (0..6).map(|k| run.scan(0, k).unwrap()).collect()
}

#[test]
fn a_run_of_version_17_has_its_scans_from_the_index_alone() {
    let mut later = open("lcq_v62.raw");
    let scans = first_with(|_, _| ());
    for (k, a) in scans.iter().enumerate() {
        let b = later.scan(0, k).unwrap();
        assert!(!a.mz.is_empty(), "scan {k}");
        assert_eq!((&a.mz, &a.intensity), (&b.mz, &b.intensity), "scan {k}");
        assert_eq!(
            (a.level, a.polarity, a.profile),
            (b.level, b.polarity, b.profile)
        );
        assert!((a.rt - b.rt).abs() < 1e-9, "scan {k}");
    }
    assert_eq!(scans[0].filter, "+ p Z ms [150.00-160.00]");
    assert_eq!(
        scans[1].filter,
        "+ c d Full ms2 152.50@cid35.00 [100.00-400.00]"
    );
    assert_eq!(scans[1].precursor, Some(152.5));
}

#[test]
fn an_empty_checksum_is_no_damage_in_the_first_versions() {
    for name in ["lcq_v17.raw", "lcq_v47.raw"] {
        let mut files = mzlab_rawsynth::set::files().into_iter();
        let bytes = files.find(|f| f.name == name).unwrap().bytes;
        assert_eq!(bytes[148..152], [0; 4], "{name}");
        let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(bytes)).unwrap();
        assert!(raw.warnings.is_empty(), "{name}: {:?}", raw.warnings);
    }
}

#[test]
fn a_run_of_version_17_has_the_parameters_later_files_keep_in_a_trailer() {
    let mut files = mzlab_rawsynth::set::files().into_iter();
    let bytes = files.find(|f| f.name == "lcq_v17.raw").unwrap().bytes;
    let mut source = std::io::Cursor::new(bytes);
    let raw = opentfraw::RawFileReader::open(&mut source).unwrap();
    // the zoom scan before an MS2 found its charge
    for (scan, charge) in [(1, None), (2, Some(2)), (3, None), (6, Some(2))] {
        let p = raw.scan_params(&mut source, scan).unwrap();
        assert_eq!(p.charge_state().filter(|&z| z > 0), charge, "scan {scan}");
        assert_eq!(p.ion_injection_time_ms(), Some(12.5), "scan {scan}");
    }
}

#[test]
fn the_row_of_a_version_17_scan_says_its_kind() {
    let scans = first_with(|b, at| {
        b[at + 53] = 0; // negative
        b[at + 288 + 84] = 3; // MS3: the second precursor counts
        b[at + 2 * 288 + 44] = 2; // a selected ion scan
    });
    assert_eq!(scans[0].filter, "- p Z ms [150.00-160.00]");
    assert_eq!(
        scans[1].filter,
        "+ c d Full ms3 152.50@cid35.00 259.50@cid15.00 [100.00-400.00]"
    );
    assert_eq!(scans[2].filter, "+ p SIM ms [150.00-160.00]");
}

#[test]
fn a_damaged_row_of_version_17_loses_its_own_scan_only() {
    let scans = first_with(|b, at| b[at + 3 * 288 + 280..][..4].fill(0xf0));
    let empty: Vec<bool> = scans.iter().map(|s| s.mz.is_empty()).collect();
    assert_eq!(empty, [false, false, false, true, false, false]);
}
