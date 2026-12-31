//! The Agilent `.D` reader on synthetic folders written here with an encoder that shares no code with the reader (layout of `MSScan.xsd`); no laboratory
//! data. The real runs are in `agilent_real.rs` and `agilent_msconvert.rs`.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use mzlab_core::agilent::scan::Layout;
use mzlab_core::agilent::{AgilentD, Files};
use mzlab_core::mzml;
use mzlab_core::readers::FileSet;

mod agilent_synth;
mod conv_help;
use agilent_synth::datams::encode_data_ms;
use agilent_synth::*;

#[test]
fn synthetic_folder_reads_back() {
    let (idx, peak) = encode(&sample());
    let d = AgilentD::open(
        "x.D",
        &Files {
            ms_scan: &idx,
            ms_peak_len: peak.len() as u64,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(d.records.len(), 4);
    let mut p = peak.clone();
    let run = d.run(&mut p).unwrap();
    assert_eq!(run.spectra.len(), 4, "the empty scan is written empty");
    assert_eq!(run.spectra[1].mz, vec![50.5, 84.0, 86.25]);
    assert_eq!(run.spectra[1].intensity_f64(1), 1000.0);
    assert_eq!(
        (
            run.spectra[0].id.as_str(),
            run.spectra[0].level,
            run.spectra[0].polarity,
            run.spectra[0].profile
        ),
        ("scan=1", 1, 1, false)
    );
    let tic = &run.chromatograms[0];
    assert_eq!(tic.time, vec![3.0, 3.01, 3.02, 3.03]);
    assert_eq!(tic.intensity[1], 1661.0);
    // mzML written and read back
    let out = conv_help::mzml(FileSet {
        members: vec![
            conv_help::member("x.D/AcqData/MSScan.bin", &idx),
            conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
        ],
    });
    let back = mzml::read(&out[..]).unwrap();
    assert_eq!(back.spectra.len(), 4);
    for (a, b) in back.spectra.iter().zip(&run.spectra) {
        assert_eq!(
            (a.mz.clone(), a.level, a.polarity, a.id.clone()),
            (b.mz.clone(), b.level, b.polarity, b.id.clone())
        );
        assert!((0..a.mz.len()).all(|i| a.intensity_f64(i) == b.intensity_f64(i)));
        assert!((a.rt - b.rt).abs() < 1e-12);
    }
    assert_eq!(back.chromatograms.len(), 2, "TIC and BPC");
    assert_eq!(back.chromatograms[1].intensity[0], 500.0);
}

#[test]
fn product_scans_keep_level_and_precursor() {
    let mut s = sample();
    s[1].level = 2;
    s[1].precursor = 84.0;
    s[1].pol = 1;
    let (idx, peak) = encode(&s);
    let d = AgilentD::open(
        "x.D",
        &Files {
            ms_scan: &idx,
            ms_peak_len: peak.len() as u64,
            ..Default::default()
        },
    )
    .unwrap();
    let run = d.run(&mut peak.clone()).unwrap();
    assert_eq!(
        (
            run.spectra[1].level,
            run.spectra[1].precursor,
            run.spectra[1].polarity
        ),
        (2, Some(84.0), -1)
    );
    assert_eq!(run.spectra[0].precursor, None);
    assert_eq!(
        run.chromatograms[0].time.len(),
        3,
        "the TIC is made of the survey scans"
    );
}

#[test]
fn what_it_cannot_read_is_an_error_with_the_numbers() {
    let (idx, peak) = encode(&sample());
    let open = |i: &[u8], n: u64| {
        AgilentD::open(
            "x.D",
            &Files {
                ms_scan: i,
                ms_peak_len: n,
                ..Default::default()
            },
        )
    };
    assert_eq!(open(&[], 0).err().unwrap().key, "err.file.notAgilentD");
    assert_eq!(
        open(&idx[..idx.len() - 7], peak.len() as u64)
            .err()
            .unwrap()
            .key,
        "err.file.agilent"
    );
    // the last spectrum past the end of MSPeak.bin is a copy cut short: the whole scans are kept and the last is counted
    let cut = open(&idx, peak.len() as u64 - 1).unwrap();
    assert_eq!((cut.records.len(), cut.missing, cut.damaged), (3, 1, 0));
    // a spectrum past the end with whole ones after it is not a cut: that record is damaged, left out and counted, the others are read
    let mut swapped = idx.clone();
    let (a, b) = (160..160 + 184, 160 + 3 * 184..160 + 4 * 184);
    let first = swapped[a.clone()].to_vec();
    swapped.copy_within(b.clone(), a.start);
    swapped[b].copy_from_slice(&first);
    let d = open(&swapped, peak.len() as u64 - 1).unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (3, 0, 1));
    assert_eq!(
        d.losses(0, 3),
        mzlab_core::readers::Losses::of(4, 3, mzlab_core::readers::AGILENT_DAMAGED)
    );
    // a record with no time among good ones: the same
    let mut no_time = idx.clone();
    no_time[160 + 184 + 12..160 + 184 + 20].copy_from_slice(&f64::NAN.to_le_bytes());
    let d = open(&no_time, peak.len() as u64).unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (3, 0, 1));
    assert_eq!(
        d.records.iter().map(|r| r.id).collect::<Vec<_>>(),
        [1, 3, 4]
    );
    // the last record with no time is damaged too, not a cut copy
    let mut last = idx.clone();
    last[160 + 3 * 184 + 12..160 + 3 * 184 + 20].copy_from_slice(&f64::NAN.to_le_bytes());
    let d = open(&last, peak.len() as u64).unwrap();
    assert_eq!((d.records.len(), d.missing, d.damaged), (3, 0, 1));
    // a header and no record: the run is empty, not damaged
    assert_eq!(
        open(&idx[..160], 0).err().unwrap().key,
        "err.file.agilentEmpty"
    );
}

const XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
<xs:complexType name="ScanRecordType"><xs:sequence>
<xs:element name="ScanID" type="xs:int"/><xs:element name="ScanTime" type="xs:double"/>
<!-- <xs:element name="Hidden" type="xs:double"/> -->
<xs:element name="MSLevel" type="xs:int"/><xs:element name="TIC" type="xs:double"/><xs:element name="Extra" type="xs:short" minOccurs="0"/>
<xs:element name="SpectrumParamValues" type="SpectrumParamsType" maxOccurs="unbounded"/>
</xs:sequence></xs:complexType>
<xs:complexType name="SpectrumParamsType"><xs:sequence>
<xs:element name="SpectrumFormatID" type="xs:int"/><xs:element name="SpectrumOffset" type="xs:long"/><xs:element name="ByteCount" type="xs:int"/>
<xs:element name="PointCount" type="xs:int"/><xs:element name="UncompressedByteCount" type="xs:int" minOccurs="0"/>
</xs:sequence></xs:complexType></xs:schema>"#;

/// (MSScan.bin, MSPeak.bin) written for `XSD` (2 bytes more than the GC/MS runs, the uncompressed size, no commented-out field).
fn encode_for_xsd() -> (Vec<u8>, Vec<u8>) {
    let mut peak = vec![0u8; 68];
    let mut idx = vec![0u8; 160];
    idx[88..92].copy_from_slice(&160i32.to_le_bytes());
    for (k, s) in sample().iter().enumerate() {
        let off = peak.len() as i64;
        s.pts.iter().for_each(|p| put_f64(&mut peak, p.0));
        s.pts.iter().for_each(|p| put_f64(&mut peak, p.1));
        let n = s.pts.len() as i32 * 16;
        put_i32(&mut idx, k as i32 + 1);
        put_f64(&mut idx, s.time);
        put_i32(&mut idx, s.level);
        put_f64(&mut idx, s.pts.iter().map(|p| p.1).sum());
        idx.extend(7i16.to_le_bytes());
        put_i32(&mut idx, 1);
        idx.extend(off.to_le_bytes());
        put_i32(&mut idx, n);
        put_i32(&mut idx, s.pts.len() as i32);
        put_i32(&mut idx, n);
    }
    (idx, peak)
}

fn open_with(idx: &[u8], peak_len: usize, xsd: Option<&[u8]>) -> mzlab_core::Result<AgilentD> {
    let files = Files {
        ms_scan: idx,
        ms_scan_xsd: xsd,
        ms_peak_len: peak_len as u64,
        ..Default::default()
    };
    AgilentD::open("x.D", &files)
}

/// A folder whose xsd has other fields than the GC/MS runs: the records are read by that layout.
#[test]
fn the_layout_comes_from_the_xsd_of_the_folder() {
    let (idx, peak) = encode_for_xsd();
    assert_eq!(
        Layout::from_xsd(XSD).unwrap().record_len,
        4 + 8 + 4 + 8 + 2 + 4 + 8 + 4 + 4 + 4
    );
    let d = open_with(&idx, peak.len(), Some(XSD.as_bytes())).unwrap();
    let run = d.run(&mut peak.clone()).unwrap();
    assert_eq!(
        (
            d.records.len(),
            run.spectra.len(),
            run.spectra[1].mz.clone()
        ),
        (4, 4, vec![50.5, 84.0, 86.25])
    );
    assert_eq!(d.records[1].time_min, 3.01);
    assert!(
        open_with(&idx, peak.len(), None).is_err(),
        "the built-in layout does not fit this file"
    );
}

/// One field of a type the program does not know is skipped by the bytes the record leaves, when the folder announces its scan count (`MSTS.xml`):
/// the spectra open and the note says what was skipped. Two unknown fields, or no announced count, keep the error that names the field.
#[test]
fn one_unknown_field_is_skipped_by_the_record_length_of_the_file() {
    let (idx, peak) = encode_for_xsd();
    let xsd = XSD.replace("xs:short", "xs:dateTime");
    let n = sample().len();
    let ts = format!(
        "<TimeSegments><TimeSegment><StartTime>0</StartTime><EndTime>1</EndTime><NumOfScans>{n}</NumOfScans></TimeSegment></TimeSegments>"
    );
    let files = |xsd: &'static str, ts: Option<&'static [u8]>| Files {
        ms_scan: Box::leak(idx.clone().into_boxed_slice()),
        ms_scan_xsd: Some(xsd.as_bytes()),
        ms_peak_len: peak.len() as u64,
        ms_ts: ts,
        ..Default::default()
    };
    let xsd: &'static str = Box::leak(xsd.into_boxed_str());
    let ts: &'static [u8] = Box::leak(ts.into_bytes().into_boxed_slice());
    let d = AgilentD::open("x.D", &files(xsd, Some(ts))).unwrap();
    let run = d.run(&mut peak.clone()).unwrap();
    assert_eq!(d.records.len(), n);
    assert_eq!(run.spectra.len(), n);
    assert!(d.records.iter().all(|r| r.extra.is_empty()));
    let method = d.method(&mzlab_core::method::Source::default());
    assert!(
        method.contains("meta.notDecoded") && method.contains("dateTime"),
        "{method}"
    );
    // no announced count: the error of today
    let e = AgilentD::open("x.D", &files(xsd, None)).err().unwrap();
    assert!(e.to_string().contains("dateTime"));
    // two unknown fields: the error names the first one
    let two = xsd.replace(
        "name=\"TIC\" type=\"xs:double\"",
        "name=\"TIC\" type=\"xs:duration\"",
    );
    let e = Layout::from_xsd_sized(&two, Some(60)).err().unwrap();
    assert!(e.to_string().contains("TIC"));
}

/// An unknown type and a missing field are errors that say which.
#[test]
fn what_the_xsd_cannot_describe_is_an_error() {
    assert!(Layout::from_xsd(&XSD.replace("xs:short", "xs:dateTime"))
        .err()
        .unwrap()
        .to_string()
        .contains("dateTime"));
    assert!(
        Layout::from_xsd(&XSD.replace("name=\"PointCount\"", "name=\"Points\""))
            .err()
            .unwrap()
            .to_string()
            .contains("PointCount")
    );
}

fn utf16(t: &str) -> Vec<u8> {
    let mut b = vec![0xff, 0xfe];
    t.encode_utf16().for_each(|u| b.extend(u.to_le_bytes()));
    b
}

#[test]
fn method_sim_groups_and_scan_range() {
    let sim = "oven\nHold Time 1 min\nMS Information\nAcquisition Mode         : SIM\nSolvent Delay (minutes)  : 4\nTune file                : D:\\x\\bfb.u\n\
[SIM Parameters]\nGroup 1               Group ID                  : A\nResolution                : 1\nGroup Start Time          : 4\nNumber of Ions            : 3\n\
Dwell In Group            :(  Mass,  Dwell) (  Mass,  Dwell)\n                           (  95.10,70  )  (  108.10,70  )\n                           (  135.10,50  )\n\n\
Group 2               Group ID                  : B\nResolution                : 1\nGroup Start Time          : 8.5\n                           (  111.00,70  )\n\n[MSZones]\nMS Source : 230 C\n";
    let m = mzlab_core::agilent::method::parse(&utf16(sim));
    assert_eq!(
        (m.mode.as_str(), m.solvent_delay_min, m.tune_file.as_str()),
        ("SIM", Some(4.0), "D:\\x\\bfb.u")
    );
    assert_eq!(m.groups.len(), 2);
    assert_eq!(
        (
            m.groups[0].id.as_str(),
            m.groups[0].start_min,
            m.groups[0].resolution
        ),
        ("A", 4.0, Some(1.0))
    );
    assert_eq!(
        m.groups[0].ions,
        vec![(95.1, 70.0), (108.1, 70.0), (135.1, 50.0)]
    );
    assert_eq!(
        (m.groups[1].start_min, m.groups[1].ions.clone()),
        (8.5, vec![(111.0, 70.0)])
    );
    let scan = "MS Information\nAcquisition Mode         : Scan\nSolvent Delay (minutes)  : 3\n[Scan Parameters]\nStart Time               : 3\nLow Mass                 : 50\nHigh Mass                : 500\nThreshold                : 100\n";
    let m = mzlab_core::agilent::method::parse(scan.as_bytes());
    assert_eq!(
        (
            m.mode.as_str(),
            m.start_min,
            m.low_mass,
            m.high_mass,
            m.threshold,
            m.groups.len()
        ),
        ("Scan", Some(3.0), Some(50.0), Some(500.0), Some(100.0), 0)
    );
}

#[test]
fn a_run_with_only_data_ms_opens() {
    let scans = vec![
        (
            60000u32,
            vec![(1019u16, 10u16), (1680, 500), (4138, 0x4000 | 40)],
        ),
        (60300, vec![(1680, 20)]),
    ];
    let bytes = encode_data_ms(&scans);
    let d = AgilentD::open(
        "old.D",
        &Files {
            data_ms: Some(&bytes),
            ..Default::default()
        },
    )
    .unwrap();
    let run = d.run(&mut Vec::new()).unwrap();
    assert_eq!(
        (run.spectra.len(), run.spectra[0].mz.clone()),
        (2, vec![50.95, 84.0, 206.9])
    );
    assert_eq!(
        run.spectra[0].intensity_f64(2),
        320.0,
        "exponent 1 multiplies by 8"
    );
    assert_eq!(
        (
            d.records[0].time_min,
            d.records[0].tic,
            d.records[1].time_min
        ),
        (1.0, 830.0, 1.005)
    );
    assert!(d
        .metadata
        .iter()
        .any(|i| i.origin == "data.ms" && i.name == "sample name" && i.value == "run one"));
    assert!(
        d.metadata
            .iter()
            .any(|i| i.origin == "data.ms#after-records" && i.name == "undecoded sha1"),
        "the bytes after the records are declared"
    );
    let mzml = conv_help::mzml(FileSet {
        members: vec![conv_help::member("old.D/data.ms", &bytes)],
    });
    assert_eq!(mzlab_core::mzml::read(&mzml[..]).unwrap().spectra.len(), 2);
    // another length of the first record (nothing can be read) is an error that names the numbers
    let mut odd = bytes.clone();
    odd[0x140 + 13] = 5;
    assert!(AgilentD::open(
        "old.D",
        &Files {
            data_ms: Some(&odd),
            ..Default::default()
        }
    )
    .err()
    .unwrap()
    .to_string()
    .contains("record 1 has"));
    let mut wrong = bytes;
    wrong[1] = 0x33;
    assert!(AgilentD::open(
        "old.D",
        &Files {
            data_ms: Some(&wrong),
            ..Default::default()
        }
    )
    .is_err());
}

#[test]
fn single_precision_centroids_read_like_the_double_ones() {
    // values exact in f32, so both layouts must give the same run
    let s = sample();
    let read = |(idx, peak): (Vec<u8>, Vec<u8>)| {
        let d = AgilentD::open(
            "x.D",
            &Files {
                ms_scan: &idx,
                ms_peak_len: peak.len() as u64,
                ..Default::default()
            },
        )
        .unwrap();
        let mut p = peak.clone();
        let run = d.run(&mut p).unwrap();
        let out = conv_help::mzml(FileSet {
            members: vec![
                conv_help::member("x.D/AcqData/MSScan.bin", &idx),
                conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
            ],
        });
        (run, mzml::read(&out[..]).unwrap())
    };
    let (wide, _) = read(encode(&s));
    let (narrow, back) = read(encode_f32(&s));
    assert_eq!(narrow.spectra.len(), 4, "the empty scan is written empty");
    assert_eq!(narrow.spectra[1].mz, vec![50.5, 84.0, 86.25]);
    assert_eq!(narrow.spectra[1].intensity_f64(1), 1000.0);
    for (a, b) in narrow.spectra.iter().zip(&wide.spectra) {
        assert_eq!(a.mz, b.mz);
        assert!((0..a.mz.len()).all(|i| a.intensity_f64(i) == b.intensity_f64(i)));
    }
    assert_eq!(
        narrow.chromatograms[0].intensity[1], 1661.0,
        "TIC = sum of the points"
    );
    assert_eq!(back.spectra.len(), 4);
}

#[test]
fn a_block_of_neither_width_is_an_error() {
    let (mut idx, peak) = encode_f32(&sample());
    // ByteCount of the first record: 12 bytes for 3 points
    let at = 160 + 144;
    idx[at..at + 4].copy_from_slice(&12i32.to_le_bytes());
    let d = AgilentD::open(
        "x.D",
        &Files {
            ms_scan: &idx,
            ms_peak_len: peak.len() as u64,
            ..Default::default()
        },
    )
    .unwrap();
    let e = d.run(&mut peak.clone()).err().unwrap();
    // the LC/MS variant reports the same block as a profile one
    assert_eq!(e.key, "err.file.agilent");
    assert!(e.to_string().contains("12 bytes"), "{e}");
}

#[test]
fn the_lc_source_is_written_only_when_every_scan_names_it() {
    // IonMode is at byte 60 of the 220-byte record, after a 160-byte header
    let source = |modes: [i32; 4]| {
        let [mut idx, peak, profile] = lc::two_cycles();
        for (k, m) in modes.iter().enumerate() {
            idx[160 + k * 220 + 60..][..4].copy_from_slice(&m.to_le_bytes());
        }
        let xsd = lc::xsd("DataDependentScanParamType");
        let out = conv_help::mzml(FileSet {
            members: vec![
                conv_help::member("x.D/AcqData/MSScan.bin", &idx),
                conv_help::member("x.D/AcqData/MSScan.xsd", &xsd),
                conv_help::member("x.D/AcqData/MSPeak.bin", &peak),
                conv_help::member("x.D/AcqData/MSProfile.bin", &profile),
            ],
        });
        let text = String::from_utf8_lossy(&out).into_owned();
        ["MS:1000073", "MS:1000070"].map(|a| text.contains(a))
    };
    assert_eq!(source([64; 4]), [true, false]);
    assert_eq!(source([32; 4]), [false, true]);
    assert_eq!(source([1; 4]), [false, false]);
    assert_eq!(source([64, 64, 32, 32]), [false, false]);
}
