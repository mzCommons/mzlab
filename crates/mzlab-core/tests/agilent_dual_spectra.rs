//! A dual-mode TOF writes two spectra per scan record (a profile in `MSProfile.bin`, the peak list in `MSPeak.bin`) while its `MSScan.xsd` lists
//! `SpectrumParamValues` once: the records are 256 bytes where the xsd says 192. The layout is widened to the file's record size and the spectrum
//! that lies in the data file is read, in whatever order the two come. Invented numbers; the shape follows a public ProteoWizard test run.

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

/// The files of a recent MassHunter: the types of the xsd carry the prefix of its namespace, `UncompressedByteCount` is 0, every profile is a run-length
/// stream (ten points here) and the first scan has an empty peak list. Both spectra of each record lie inside their file.
fn recent(peak_list: bool, energies: [f64; 3]) -> FileSet {
    let (mut peak, mut profile, mut index) = (vec![0u8; 0], vec![0u8; 68], vec![0u8; 228]);
    index[88..92].copy_from_slice(&228i32.to_le_bytes());
    let stated = |format: i32, at: usize, bytes: usize, points: i32| {
        let mut b = block(format, at as i64, bytes as i32, points);
        b[20..24].copy_from_slice(&0i32.to_le_bytes());
        b[24..32].copy_from_slice(&(50.2 + f64::from(points)).to_le_bytes());
        b[32..40].copy_from_slice(&900.5f64.to_le_bytes());
        b
    };
    for id in 1..=3i32 {
        let at = profile.len();
        profile.extend(100.0f64.to_le_bytes());
        profile.extend(0.5f64.to_le_bytes());
        profile.extend(((10u32) | 0x9000_0000).to_le_bytes());
        // two empty points first, then one byte per point: 5, 9, 5, one point left out, 7
        profile.extend((-2i32).to_le_bytes());
        profile.extend((-1i32).to_le_bytes());
        profile.extend([5u8, 9, 5, !(1 << 2), 7]);
        let own = stated(1, at, profile.len() - at, 10);
        let at = peak.len();
        let points = i32::from(id > 1);
        if points > 0 {
            peak.extend((100.0 + f64::from(id)).to_le_bytes());
            peak.extend(50.0f32.to_le_bytes());
        }
        let mut first = head(id);
        first[76..84].copy_from_slice(&energies[id as usize - 1].to_le_bytes());
        index.extend(first);
        index.extend(own);
        index.extend(stated(3, at, peak.len() - at, points));
    }
    let x = String::from_utf8(xsd()).unwrap();
    let x = x.replace(
        "type=\"SpectrumParamsType\"",
        "type=\"mstns:SpectrumParamsType\"",
    );
    let cal = "<DefaultMassCal><DefaultCalibration DefaultCalibrationID=\"1\"><Step StepNumber=\"1\"><CalibrationFormula>Traditional</CalibrationFormula>\
        <Value Number=\"1\">0.1</Value><Value Number=\"2\">0</Value></Step></DefaultCalibration></DefaultMassCal>";
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.D/AcqData/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    let mut members = vec![
        m("MSScan.bin", index),
        m("MSProfile.bin", profile),
        m("MSScan.xsd", x.into_bytes()),
        m("MSTS.xml", TS.as_bytes().to_vec()),
        m("DefaultMassCal.xml", cal.as_bytes().to_vec()),
    ];
    if peak_list {
        members.push(m("MSPeak.bin", peak));
    }
    FileSet { members }
}

#[test]
fn a_recent_run_with_both_files_gives_its_peak_list() {
    let mut l = readers::open(recent(true, [0.0; 3]), &Limits::desktop()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 3);
    assert_eq!(l.scan(0, 0).unwrap().mz, Vec::<f64>::new());
    let s = l.scan(0, 2).unwrap();
    assert_eq!((s.mz, s.intensity), (vec![103.0], vec![50.0]));
}

/// The scan is the peak list; its profile, in the other file, is there for who asks: the same points as in a run of profiles alone, and no note on a healthy file.
#[test]
fn a_recent_run_with_both_files_gives_its_profile_on_request() {
    let mut l = readers::open(recent(true, [0.0; 3]), &Limits::desktop()).unwrap();
    let mut alone = readers::open(recent(false, [0.0; 3]), &Limits::desktop()).unwrap();
    for k in 0..3 {
        let p = l.scan_profile(0, k).unwrap().expect("a profile");
        let q = alone.scan(0, k).unwrap();
        assert!(p.profile && !l.scan(0, k).unwrap().profile, "{k}");
        assert_eq!((&p.mz, &p.intensity), (&q.mz, &q.intensity), "{k}");
        assert_eq!((p.id, p.rt, p.level), (q.id, q.rt, q.level), "{k}");
        assert!(alone.scan_profile(0, k).unwrap().is_none(), "{k}");
    }
    let doc = l.method(0).unwrap();
    for note in ["each record holds", "meta.damaged"] {
        assert!(!doc.contains(note), "{note}: {doc}");
    }
    let mut out = Vec::new();
    let conv = mzlab_core::readers_mzml::Conversion {
        peaks: mzlab_core::readers_mzml::Peaks::Profilo,
        ..Default::default()
    };
    conv.write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    let x = String::from_utf8(out).unwrap();
    assert_eq!(
        x.matches("MS:1000128").count(),
        4,
        "three scans and fileContent"
    );
}

/// Without `MSProfile.bin` the run opens as before and says that the profiles are not decoded, not that the file is damaged; a cut one loses the last profile only.
#[test]
fn a_profile_file_that_is_missing_or_cut_costs_no_scan() {
    let mut fs = recent(true, [0.0; 3]);
    fs.members.retain(|m| !m.name.ends_with("MSProfile.bin"));
    let mut l = readers::open(fs, &Limits::desktop()).unwrap();
    assert_eq!(l.scan(0, 2).unwrap().mz, [103.0]);
    assert!(l.scan_profile(0, 2).unwrap().is_none());
    let doc = l.method(0).unwrap();
    assert!(doc.contains("meta.notDecoded") && !doc.contains("meta.damaged"));

    let mut fs = recent(true, [0.0; 3]);
    let i = fs
        .members
        .iter()
        .position(|m| m.name.ends_with("MSProfile.bin"))
        .unwrap();
    let n = fs.members[i].dim as usize - 1;
    let mut b = vec![0; n];
    fs.members[i].data.read_at(0, &mut b).unwrap();
    fs.members[i].dim = n as u64;
    fs.members[i].data = Box::new(b);
    let mut l = readers::open(fs, &Limits::desktop()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 3);
    let there = [0, 1, 2].map(|k| l.scan_profile(0, k).unwrap().is_some());
    assert_eq!(there, [true, true, false]);
    let doc = l.method(0).unwrap();
    assert!(doc.contains("MSProfile.bin: the profile of 1 scans"));
}

#[test]
fn a_run_length_profile_that_states_no_unpacked_size_is_read() {
    let mut l = readers::open(recent(false, [0.0; 3]), &Limits::desktop()).unwrap();
    let s = l.scan(0, 1).unwrap();
    // of the two zeros before the signal and the three after it, only the ones beside it stay
    assert_eq!(s.intensity, [0.0, 5.0, 9.0, 5.0, 0.0, 7.0, 0.0]);
    // (0.1 t)^2 with t = 100 + 0.5 i, i = 1 to 7
    for (k, mz) in s.mz.iter().enumerate() {
        let t = 100.5 + 0.5 * k as f64;
        assert!((mz - (0.1 * t).powi(2)).abs() < 1e-9, "{k}: {mz}");
    }
}

/// All Ions: every record says level 1, the scans at a collision energy are MS2 of the whole range, the same window for all, and stay out of the TIC.
#[test]
fn the_fragmented_scans_of_an_all_ions_run_are_ms2() {
    let levels = |energies| {
        let mut l = readers::open(recent(true, energies), &Limits::desktop()).unwrap();
        let ix = l.index(0).unwrap();
        ix.iter()
            .map(|s| (s.livello, s.precursore))
            .collect::<Vec<_>>()
    };
    let all = (2, Some(476.0));
    assert_eq!(levels([0.0, 20.0, -40.0]), [(1, None), all, all]);
    // one kind of scan only: the levels of the records stay
    assert_eq!(levels([20.0; 3]), [(1, None); 3]);
    let mut l = readers::open(recent(true, [0.0, 20.0, -40.0]), &Limits::desktop()).unwrap();
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    let x = String::from_utf8(out).unwrap();
    assert_eq!(
        x.matches("isolation window target m/z\" value=\"476\"")
            .count(),
        2
    );
    assert_eq!(
        x.matches("isolation window lower offset\" value=\"425\"")
            .count(),
        2
    );
    assert!(!x.contains("selected ion m/z"));
    for e in ["20", "40"] {
        assert_eq!(
            x.matches(&format!("\"collision energy\" value=\"{e}\""))
                .count(),
            1
        );
    }
    assert!(x.contains("<chromatogram index=\"0\" id=\"TIC\" defaultArrayLength=\"1\""));
}
