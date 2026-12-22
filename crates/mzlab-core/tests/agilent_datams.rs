//! A `data.ms` with a damaged header count or record (synthetic, written by `agilent_synth::datams`, no laboratory data): every whole record is read,
//! a record that does not frame ends the read and the scans after it are counted, a file that ends inside a record is a cut copy.

use mzlab_core::agilent::{AgilentD, Files};

mod agilent_synth;
use agilent_synth::datams::encode_data_ms;

#[test]
fn a_data_ms_count_below_its_records_reads_them_all() {
    let bytes = encode_data_ms(&[(60000, vec![(1019, 10)]), (60300, vec![(1680, 20)])]);
    // a header that declares fewer scans than the whole records the file holds: every whole record is read, and the header count is said
    let mut fewer = bytes.clone();
    fewer[0x116..0x11A].copy_from_slice(&1u32.to_be_bytes());
    let d = AgilentD::open(
        "old.D",
        &Files {
            data_ms: Some(&fewer),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (2, 0, 0));
    assert!(d
        .metadata
        .iter()
        .any(|m| m.name == "scans declared by the header" && m.value == "1"));
}

#[test]
fn a_data_ms_record_that_does_not_frame_ends_the_read() {
    let bytes = encode_data_ms(&[
        (60000, vec![(1019, 10)]),
        (60300, vec![(1680, 20)]),
        (60600, vec![(1700, 30)]),
    ]);
    // the second record's length is broken: the next one cannot be found, the first is read and the other two are counted
    let words = (24 + 4 * 2) / 2;
    let mut broken = bytes.clone();
    let second = 0x140 + 2 * words;
    broken[second..second + 2].copy_from_slice(&999u16.to_be_bytes());
    let d = AgilentD::open(
        "old.D",
        &Files {
            data_ms: Some(&broken),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (1, 0, 2));
    // the file ends inside the third record (the encoder adds 20 bytes after the records): a cut copy
    let d = AgilentD::open(
        "old.D",
        &Files {
            data_ms: Some(&bytes[..bytes.len() - 20 - 3]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (2, 1, 0));
}

/// `bytes` of `encode_data_ms` with every record flagged as a SIM scan (low byte of the flag word 3, as ChemStation writes `dataSim.ms`).
fn as_sim(mut bytes: Vec<u8>, records: usize) -> Vec<u8> {
    let mut at = 0x140;
    for _ in 0..records {
        bytes[at + 9] = 3;
        at += 2 * u16::from_be_bytes([bytes[at], bytes[at + 1]]) as usize;
    }
    bytes
}

#[cfg(feature = "estesi")]
#[test]
fn a_scan_sim_run_reads_both_files_in_time_order() {
    use mzlab_core::agilent::{SCAN_FULL, SCAN_SIM};
    let scan = encode_data_ms(&[
        (60000, vec![(2000, 10), (2020, 11)]),
        (60600, vec![(2040, 12)]),
    ]);
    let sim = as_sim(
        encode_data_ms(&[(60300, vec![(2620, 5)]), (60900, vec![(2620, 6)])]),
        2,
    );
    let d = AgilentD::open(
        "scansim.D",
        &Files {
            data_ms: Some(&scan),
            data_sim: Some(&sim),
            ..Default::default()
        },
    )
    .unwrap();
    let got: Vec<(f64, i32)> = d
        .records
        .iter()
        .map(|r| (r.time_min, r.scan_type))
        .collect();
    assert_eq!(
        got,
        [
            (1.0, SCAN_FULL),
            (1.005, SCAN_SIM),
            (1.01, SCAN_FULL),
            (1.015, SCAN_SIM)
        ]
    );
    assert_eq!((d.missing, d.damaged), (0, 0));
    assert!(d
        .metadata
        .iter()
        .any(|m| m.origin == "dataSim.ms" && m.name == "scans"));
    assert!(d.file_sha1.iter().any(|(n, _)| n == "dataSim.ms"));
    // a dataSim.ms that is not one leaves the scans of data.ms, and is named in the method document
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let member = |name: &str, b: &[u8]| Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    };
    let set = FileSet {
        members: vec![
            member("scansim.D/data.ms", &scan),
            member("scansim.D/dataSim.ms", b"not a ChemStation file"),
        ],
    };
    let mut l = readers::open(set, &Limits::sito()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 2);
    let doc = l.method(0).unwrap();
    assert!(doc.contains("dataSim.ms: could not be read"), "{doc}");
}

#[test]
fn a_record_flagged_sim_is_a_sim_scan_without_a_method() {
    use mzlab_core::agilent::SCAN_SIM;
    let sim = as_sim(encode_data_ms(&[(60000, vec![(2620, 5)])]), 1);
    let d = AgilentD::open(
        "sim.D",
        &Files {
            data_ms: Some(&sim),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(d.records[0].scan_type, SCAN_SIM);
}

#[cfg(feature = "estesi")]
#[test]
fn an_lc_msd_folder_opens_from_its_msd_file() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let msd = encode_data_ms(&[(60000, vec![(3000, 10)]), (60600, vec![(3020, 12)])]);
    let set = |name: &str| FileSet {
        members: vec![Member {
            name: name.into(),
            dim: msd.len() as u64,
            data: Box::new(msd.clone()),
            sha1: None,
        }],
    };
    assert_eq!(
        readers::riconosci(&mut set("lc.D/MSD1.MS")).map(|v| v.id),
        Some("agilent-d")
    );
    let mut l = readers::open(set("lc.D/MSD1.MS"), &Limits::sito()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 2);
    assert_eq!(l.scan(0, 1).unwrap().mz, vec![151.0]);
    assert!(l.method(0).unwrap().contains("MSD1.MS"));
}

/// The engine (without `estesi`) refuses a Scan/SIM run and an LC/MSD run with `err.file.agilent`, the key the site hands to the `agilent` module; a
/// `data.ms` alone still opens on the engine.
#[cfg(not(feature = "estesi"))]
#[test]
fn the_engine_hands_scan_sim_and_lc_msd_runs_to_the_module() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let b = encode_data_ms(&[(60000, vec![(2000, 10)]), (60600, vec![(2040, 12)])]);
    let set = |names: &[&str]| FileSet {
        members: names
            .iter()
            .map(|n| Member {
                name: n.to_string(),
                dim: b.len() as u64,
                data: Box::new(b.clone()),
                sha1: None,
            })
            .collect(),
    };
    for names in [&["g.D/data.ms", "g.D/dataSim.ms"][..], &["l.D/MSD1.MS"]] {
        assert_eq!(
            readers::riconosci(&mut set(names)).map(|v| v.id),
            Some("agilent-d")
        );
        let e = readers::open(set(names), &Limits::sito())
            .err()
            .expect("refused");
        assert_eq!(e.key, "err.file.agilent", "{names:?}");
    }
    let mut l = readers::open(set(&["g.D/data.ms"]), &Limits::sito()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 2);
}

#[cfg(feature = "estesi")]
#[test]
fn a_damaged_data_ms_next_to_a_good_sim_file_counts_the_scans_it_lost() {
    let main = encode_data_ms(&[(60000, vec![(2000, 10)]), (60600, vec![(2040, 12)])]);
    let mut broken = main.clone();
    // the first record no longer frames: the file reads no scan, the two it declares are lost
    broken[0x140..0x142].copy_from_slice(&999u16.to_be_bytes());
    let sim = as_sim(encode_data_ms(&[(60300, vec![(2620, 5)])]), 1);
    let d = AgilentD::open(
        "scansim.D",
        &Files {
            data_ms: Some(&broken),
            data_sim: Some(&sim),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (1, 0, 2));
}

#[cfg(feature = "estesi")]
#[test]
fn a_damaged_sim_file_next_to_a_good_data_ms_counts_the_scans_it_lost() {
    let main = encode_data_ms(&[(60000, vec![(2000, 10)])]);
    let mut sim = as_sim(
        encode_data_ms(&[(60300, vec![(2620, 5)]), (60600, vec![(2640, 6)])]),
        2,
    );
    // the first record no longer frames: the SIM file reads no scan, the two it declares are lost
    sim[0x140..0x142].copy_from_slice(&999u16.to_be_bytes());
    let d = AgilentD::open(
        "scansim.D",
        &Files {
            data_ms: Some(&main),
            data_sim: Some(&sim),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (1, 0, 2));
}

/// A folder with only `data.ms` says what the run is and when it was made: the filter names EI and the mzML has the source and its start time.
#[test]
fn a_data_ms_alone_is_an_ei_run_with_its_date() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let open = |b: &[u8]| {
        let set = FileSet {
            members: vec![Member {
                name: "old.D/data.ms".into(),
                dim: b.len() as u64,
                data: Box::new(b.to_vec()),
                sha1: None,
            }],
        };
        readers::open(set, &Limits::sito()).unwrap()
    };
    let b = encode_data_ms(&[(60000, vec![(2000, 10)]), (60600, vec![(2040, 12)])]);
    let mut l = open(&b);
    assert_eq!(l.index(0).unwrap()[0].filtro, "EI Scan");
    let out = mzlab_core::readers_mzml::write(l.as_mut(), 0, Vec::new(), &mut |_, _| {}).unwrap();
    let mzml = String::from_utf8_lossy(&out);
    assert!(mzml.contains("startTimeStamp=\"2025-01-01T01:00:00\""));
    assert!(mzml.contains("MS:1000389"));
    // a text that is no date is left out
    let mut b = b;
    b[0xB3..0xB6].copy_from_slice(b"xx ");
    let mut l = open(&b);
    let out = mzlab_core::readers_mzml::write(l.as_mut(), 0, Vec::new(), &mut |_, _| {}).unwrap();
    assert!(!String::from_utf8_lossy(&out).contains("startTimeStamp"));
}
