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

/// The end of the file is blank inside the last record: without its `5 4 0`, or with a total below its base peak, the scan is left out and counted.
#[test]
fn a_last_data_ms_record_that_ends_blank_is_counted() {
    let scans = [
        (60000, vec![(1019, 10)]),
        (60300, vec![(1680, 20)]),
        (60600, vec![(1700, 30)]),
    ];
    let bytes = encode_data_ms(&scans);
    let read = |b: &[u8]| {
        let files = Files {
            data_ms: Some(b),
            ..Default::default()
        };
        let d = AgilentD::open("old.D", &files).unwrap();
        (d.records.len(), d.missing, d.damaged)
    };
    // the encoder adds 20 bytes after the records: blank, they take no scan away
    let end = bytes.len() - 20;
    for at in end - 14..bytes.len() {
        let mut b = bytes.clone();
        b[at..].fill(0);
        let want = if at < end { (2, 0, 1) } else { (3, 0, 0) };
        assert_eq!(read(&b), want, "blank from {at} of {end}");
    }
    // a scan without ions has no total
    let mut empty = scans;
    empty[2].1.clear();
    assert_eq!(read(&encode_data_ms(&empty)), (3, 0, 0));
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

/// A `data.ms` copied out of its folder under any name is the same run; a text with that extension is no run.
#[test]
fn a_ms_file_with_another_name_opens_alone() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let set = |name: &str, b: &[u8]| FileSet {
        members: vec![Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    };
    let b = encode_data_ms(&[(60000, vec![(2000, 10)]), (60600, vec![(2040, 12)])]);
    for name in ["data.ms", "BLANK7.MS", "run 3.D_data.ms"] {
        let mut l = readers::open(set(name, &b), &Limits::sito()).unwrap();
        assert_eq!(l.index(0).unwrap().len(), 2, "{name}");
    }
    let text = set("caffeine.ms", b">compound caffeine\n>parentmass 195.1\n");
    let refused = readers::open(text, &Limits::sito()).err().unwrap();
    assert_eq!(refused.key, "err.file.notAccepted");
}

/// A file given alone has its own name in the sample and in the mzML; one in its folder has the name of the folder.
#[test]
fn a_ms_file_alone_keeps_its_name() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let b = encode_data_ms(&[(60000, vec![(2000, 10)]), (60600, vec![(2040, 12)])]);
    for (name, sample, run, source) in [
        ("S1_data.ms", "S1_data", "S1_data", "S1_data.ms"),
        ("BLANK7.MS", "BLANK7", "BLANK7", "BLANK7.MS"),
        ("data.ms", "data", "data", "data.ms"),
        ("S1.D/DATA.MS", "S1.D", "S1", "data.ms"),
        ("S2/DATA.MS", "S2", "S2", "data.ms"),
    ] {
        let fs = FileSet {
            members: vec![Member {
                name: name.into(),
                dim: b.len() as u64,
                data: Box::new(b.clone()),
                sha1: None,
            }],
        };
        let mut l = readers::open(fs, &Limits::sito()).unwrap();
        assert_eq!(l.samples()[0].name, sample);
        let out =
            mzlab_core::readers_mzml::write(l.as_mut(), 0, Vec::new(), &mut |_, _| {}).unwrap();
        let out = String::from_utf8_lossy(&out);
        for x in [format!("<run id=\"{run}\""), format!("name=\"{source}\"")] {
            assert!(out.contains(&x), "{name}: {x}");
        }
    }
}

/// An LC/MSD folder: two signals in turn, and the method that says the first is APCI+ and the second ESI-.
fn two_signals(second: Vec<u8>) -> mzlab_core::readers::FileSet {
    beside(second, vec![("dad1.uv", vec![3, 0x31])])
}

/// The same with these files beside the signals.
fn beside(second: Vec<u8>, files: Vec<(&str, Vec<u8>)>) -> mzlab_core::readers::FileSet {
    use mzlab_core::readers::{FileSet, Member};
    let first = encode_data_ms(&[(60000, vec![(3000, 10)]), (60600, vec![(3020, 12)])]);
    let acq = b"[General]\r\nSignal Summary=APos\r\nSignal Summary 2=ENeg\r\nPolarity=0\r\nPolarity 2=1\r\n";
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("lc.D/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let mut members = vec![
        m("MSD2.MS", second),
        m("MSD1.MS", first),
        m("ACQ.M/ACQ.MS", acq.to_vec()),
    ];
    members.extend(files.into_iter().map(|(n, b)| m(n, b)));
    FileSet { members }
}

#[test]
fn each_signal_of_an_lc_msd_run_is_a_sample_with_its_polarity() {
    use mzlab_core::readers::{self, Limits};
    let second = as_sim(
        encode_data_ms(&[
            (60300, vec![(4000, 7)]),
            (60900, vec![(4000, 9)]),
            (61500, vec![(4000, 8)]),
        ]),
        3,
    );
    let mut l = readers::open(two_signals(second), &Limits::sito()).unwrap();
    let samples: Vec<(u32, &str, usize)> = l
        .samples()
        .iter()
        .map(|s| (s.id, s.name.as_str(), s.scansioni))
        .collect();
    assert_eq!(
        samples,
        [(1, "lc signal 1 APCI+", 2), (2, "lc signal 2 ESI-", 3)]
    );
    let first = l.scan(0, 1).unwrap();
    assert_eq!((first.mz, first.polarity), (vec![151.0], 1));
    let second = l.scan(1, 2).unwrap();
    assert_eq!((second.mz, second.polarity), (vec![200.0], -1));
    // the scans of one signal only, each with its own type, and its own source file in the mzML
    assert_eq!(l.index(0).unwrap()[0].filtro, "Scan");
    assert!(l.index(1).unwrap()[0].filtro.starts_with("SIM"));
    let mut out = Vec::new();
    for c in 0..2 {
        let b = mzlab_core::readers_mzml::write(l.as_mut(), c, Vec::new(), &mut |_, _| {}).unwrap();
        out.push(String::from_utf8(b).unwrap());
    }
    assert!(out[0].contains("name=\"MSD1.MS\"") && !out[0].contains("name=\"MSD2.MS\""));
    assert!(out[1].contains("name=\"MSD2.MS\"") && out[1].contains("MS:1000129"));
    assert!(l.scan(2, 0).is_err());
    // UV spectra that do not read are named in the method document
    let doc = l.method(1).unwrap();
    assert!(doc.contains("meta.notDecoded") && doc.contains("dad1.uv"));
}

#[test]
fn a_damaged_signal_leaves_the_other_and_is_named() {
    use mzlab_core::readers::{self, Limits};
    let mut second = encode_data_ms(&[(60300, vec![(4000, 7)]), (60900, vec![(4000, 9)])]);
    second[0x140..0x142].copy_from_slice(&999u16.to_be_bytes());
    let mut l = readers::open(two_signals(second), &Limits::sito()).unwrap();
    assert_eq!(l.samples().len(), 1);
    assert_eq!(l.missing(0), 2);
    let doc = l.method(0).unwrap();
    assert!(doc.contains("MSD2.MS: could not be read"), "{doc}");
}

/// Two UV spectra of two wavelengths (210 and 212 nm), in counts of 1 mAU.
fn uv_file() -> Vec<u8> {
    let mut b = vec![0u8; 0x1000];
    b[..4].copy_from_slice(b"\x03131");
    b[0x116..0x11A].copy_from_slice(&2u32.to_be_bytes());
    b[0xC0D..0xC15].copy_from_slice(&1.0f64.to_be_bytes());
    for (ms, y) in [(30_000u32, [7i16, -2]), (90_000, [9, 1])] {
        b.extend([67, 0, 26, 0]);
        b.extend(ms.to_le_bytes());
        b.extend([4200u16, 4240, 40].iter().flat_map(|w| w.to_le_bytes()));
        b.extend([0; 8]);
        b.extend(y.iter().flat_map(|v| v.to_le_bytes()));
    }
    b
}

#[test]
fn the_uv_spectra_and_the_traces_of_the_detectors_go_with_each_signal() {
    use mzlab_core::mzml::ChromKind;
    use mzlab_core::readers::{self, Limits};
    let mut ch = vec![0u8; 0x1800];
    ch[..4].copy_from_slice(b"\x03179");
    ch[0x116..0x11A].copy_from_slice(&2u32.to_be_bytes());
    ch[0x11E..0x122].copy_from_slice(&60_000f32.to_be_bytes());
    ch[0x104C..0x1051].copy_from_slice(b"\x02p\0A\0");
    ch[0x127C..0x1284].copy_from_slice(&1.0f64.to_be_bytes());
    ch.extend([3.0f64, 4.0].iter().flat_map(|v| v.to_le_bytes()));
    let second = encode_data_ms(&[(60300, vec![(4000, 7)])]);
    // a file of the same kind in a folder of the run is not one of its detectors
    let files = vec![
        ("FID1A.ch", ch.clone()),
        ("dad1.uv", uv_file()),
        ("old/FID2A.ch", ch),
    ];
    let mut l = readers::open(beside(second, files), &Limits::sito()).unwrap();
    for c in 0..2 {
        let m = l.dad_data(c).unwrap().unwrap();
        assert_eq!(m.wavelengths_nm, [210.0, 212.0]);
        assert_eq!(m.matrix_mau, [7.0, 5.0, 9.0, 10.0]);
        let list = l.chromatograms(c).unwrap();
        let of: Vec<(&str, ChromKind)> = list.iter().map(|e| (e.id.as_str(), e.tipo)).collect();
        assert_eq!(
            of[2..],
            [("DAD TWC", ChromKind::Pda), ("FID1A", ChromKind::Analog)]
        );
        let t = l.chromatogram(c, "DAD TWC").unwrap();
        assert_eq!((t.time, t.intensity), (vec![0.5, 1.5], vec![12.0, 19.0]));
        let t = l.chromatogram(c, "FID1A").unwrap();
        assert_eq!((t.index, t.intensity), (3, vec![3.0, 4.0]));
        let b = mzlab_core::readers_mzml::write(l.as_mut(), c, Vec::new(), &mut |_, _| {}).unwrap();
        let s = String::from_utf8(b).unwrap();
        assert!(s.contains("id=\"DAD TWC\"") && s.contains("name=\"dad1.uv\""));
        assert!(!l.method(c).unwrap().contains("dad1.uv: "));
        assert!(l.losses(c).unwrap().cause.is_empty());
    }
}

#[test]
fn a_cut_uv_file_leaves_the_scans_whole_and_is_said() {
    use mzlab_core::readers::{self, Limits};
    for cut in [4usize, 60] {
        let mut b = uv_file();
        b.truncate(b.len() - cut);
        let second = encode_data_ms(&[(60300, vec![(4000, 7)])]);
        let mut l = readers::open(beside(second, vec![("dad1.uv", b)]), &Limits::sito()).unwrap();
        assert_eq!(l.index(0).unwrap().len(), 2);
        let t = l.losses(0).unwrap();
        assert_eq!((t.detectors, t.cause), (1, "warn.raw.detectorLost"));
        assert!(l.method(0).unwrap().contains("dad1.uv: "));
        let m = l.dad_data(0).unwrap();
        assert_eq!(m.map(|m| m.time_min), (cut == 4).then(|| vec![0.5]));
    }
}
