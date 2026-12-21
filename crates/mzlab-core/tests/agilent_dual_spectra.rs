//! A dual-mode TOF writes two spectra per scan record (a profile in `MSProfile.bin`, the peak list in `MSPeak.bin`) while its `MSScan.xsd` lists
//! `SpectrumParamValues` once: the records are 256 bytes where the xsd says 192. The layout is widened to the file's record size and the spectrum
//! that lies in the data file is read, in whatever order the two come. Invented numbers; the shape follows a public ProteoWizard test run.
#![cfg(feature = "estesi")]

use mzlab_core::readers::{self, FileSet, Limits, Member};

const HEAD: [(&str, &str); 22] = [
    ("ScanID", "int"),
    ("ScanMethodID", "int"),
    ("TimeSegmentID", "int"),
    ("ScanTime", "double"),
    ("MSLevel", "int"),
    ("ScanType", "int"),
    ("TIC", "double"),
    ("BasePeakMZ", "double"),
    ("BasePeakValue", "double"),
    ("CalibrationID", "int"),
    ("CycleNumber", "int"),
    ("IonMode", "int"),
    ("IonPolarity", "int"),
    ("Fragmentor", "double"),
    ("CollisionEnergy", "double"),
    ("AbundanceLimit", "double"),
    ("SamplingPeriod", "double"),
    ("Threshold", "double"),
    ("MassCalOffset", "long"),
    ("ActualsOffset", "long"),
    ("NumOfActualsPerScan", "int"),
    ("SpectrumParamValues", "SpectrumParamsType"),
];

fn xsd() -> Vec<u8> {
    let mut t = String::from("<xs:schema><xs:complexType name=\"ScanRecordType\"><xs:sequence>");
    for (n, ty) in HEAD {
        let ty = if ty.contains("Type") {
            ty.to_string()
        } else {
            format!("xs:{ty}")
        };
        t += &format!("<xs:element name=\"{n}\" type=\"{ty}\"/>");
    }
    t += "</xs:sequence></xs:complexType><xs:complexType name=\"SpectrumParamsType\"><xs:sequence>";
    for (n, ty) in [
        ("SpectrumFormatID", "int"),
        ("SpectrumOffset", "long"),
        ("ByteCount", "int"),
        ("PointCount", "int"),
        ("UncompressedByteCount", "int"),
        ("MinX", "double"),
        ("MaxX", "double"),
        ("MinY", "double"),
        ("MaxY", "double"),
        ("MeasuredNoise", "double"),
    ] {
        t += &format!("<xs:element name=\"{n}\" type=\"xs:{ty}\"/>");
    }
    t += "</xs:sequence></xs:complexType></xs:schema>";
    t.into_bytes()
}

/// The 64 bytes of one `SpectrumParamValues`.
fn block(format: i32, offset: i64, bytes: i32, points: i32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(format.to_le_bytes());
    b.extend(offset.to_le_bytes());
    for v in [bytes, points, 604_000] {
        b.extend(v.to_le_bytes());
    }
    for _ in 0..5 {
        b.extend(0.0f64.to_le_bytes());
    }
    assert_eq!(b.len(), 64);
    b
}

/// The 128 bytes before the spectra.
fn head(id: i32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [id, 1, 1] {
        b.extend(v.to_le_bytes());
    }
    b.extend((f64::from(id) * 0.01).to_le_bytes());
    for v in [1i32, 1] {
        b.extend(v.to_le_bytes());
    }
    for v in [1.0f64, 100.0, 10.0] {
        b.extend(v.to_le_bytes());
    }
    for v in [1, id, 1, 0] {
        b.extend(v.to_le_bytes());
    }
    for _ in 0..5 {
        b.extend(0.0f64.to_le_bytes());
    }
    for _ in 0..2 {
        b.extend(0i64.to_le_bytes());
    }
    b.extend(0i32.to_le_bytes());
    assert_eq!(b.len(), 128);
    b
}

const TS: &str = "<TimeSegments><TimeSegment TimeSegmentID=\"1\"><StartTime>0.01</StartTime><EndTime>0.03</EndTime><NumOfScans>3</NumOfScans></TimeSegment></TimeSegments>";

/// Three scans of two centroids each: (`MSScan.bin`, `MSPeak.bin`). The profile block comes first (`profile_first`) or second, and points far past the end
/// of `MSPeak.bin`; `pad` bytes are added to the index.
fn parts(profile_first: bool, pad: usize) -> (Vec<u8>, Vec<u8>) {
    let (mut peak, mut index) = (Vec::new(), vec![0u8; 228]);
    index[88..92].copy_from_slice(&228i32.to_le_bytes());
    for id in 1..=3i32 {
        let mz = [100.0 + f64::from(id), 200.5 + f64::from(id)];
        let own = block(3, peak.len() as i64, 24, 2);
        let profile = block(1, 5_000_000 + 4096 * i64::from(id), 4096, 1000);
        index.extend(head(id));
        let (a, b) = if profile_first {
            (&profile, &own)
        } else {
            (&own, &profile)
        };
        index.extend(a);
        index.extend(b);
        for x in mz {
            peak.extend(x.to_le_bytes());
        }
        for y in [50.0f32, 80.0] {
            peak.extend(y.to_le_bytes());
        }
    }
    index.extend(vec![0u8; pad]);
    (index, peak)
}

fn folder(profile_first: bool, pad: usize) -> FileSet {
    let (index, peak) = parts(profile_first, pad);
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.D/AcqData/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    FileSet {
        members: vec![
            m("MSScan.bin", index),
            m("MSPeak.bin", peak),
            m("MSScan.xsd", xsd()),
            m("MSTS.xml", TS.as_bytes().to_vec()),
        ],
    }
}

#[test]
fn the_spectrum_in_the_data_file_is_read_whichever_comes_first() {
    for profile_first in [true, false] {
        let mut l = readers::open(folder(profile_first, 0), &Limits::desktop()).unwrap();
        assert_eq!(l.index(0).unwrap().len(), 3, "{profile_first}");
        let s = l.scan(0, 1).unwrap();
        assert_eq!(s.mz, vec![102.0, 202.5], "{profile_first}");
        assert_eq!(s.intensity, vec![50.0, 80.0], "{profile_first}");
    }
}

#[test]
fn the_run_writes_every_scan_as_mzml() {
    let mut l = readers::open(folder(true, 0), &Limits::desktop()).unwrap();
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    let x = String::from_utf8(out).unwrap();
    assert_eq!(x.matches("<spectrum ").count(), 3);
}

#[test]
fn the_engine_hands_the_run_to_the_extended_reader() {
    let mut fs = folder(true, 0);
    assert!(mzlab_core::agilent::reader::variant(&mut fs));
}

#[test]
fn a_record_size_the_blocks_do_not_explain_is_still_an_error() {
    let e = readers::open(folder(true, 10), &Limits::desktop())
        .err()
        .expect("an error");
    assert_eq!(e.key, "err.file.agilent");
}

#[test]
fn the_engine_reader_finds_the_same_records() {
    for profile_first in [true, false] {
        let (index, peak) = parts(profile_first, 0);
        let x = xsd();
        let f = mzlab_core::agilent::Files {
            ms_scan: &index,
            ms_scan_xsd: Some(&x),
            ms_peak_len: peak.len() as u64,
            ms_ts: Some(TS.as_bytes()),
            ..Default::default()
        };
        let d = mzlab_core::agilent::AgilentD::open("x.D", &f).unwrap();
        let (formats, points): (Vec<_>, Vec<_>) =
            d.records.iter().map(|r| (r.format, r.points)).unzip();
        assert_eq!(
            (formats, points),
            (vec![3; 3], vec![2; 3]),
            "{profile_first}"
        );
    }
}
