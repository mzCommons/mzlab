//! An Agilent QqQ run of MRM visits and scans keeps the visits in `MSPeak.bin` and the profiles of the scans in `MSProfile.bin`: every record is read from its
//! own file. An MRM visit whose points do not decode is counted in the losses, never only noted. Invented numbers.

#[path = "agilent_synth/lc.rs"]
mod lc;

use mzlab_core::readers::{
    self, FileSet, Limits, Losses, Member, Reader, AGILENT_DAMAGED, AGILENT_NO_PEAKS,
    AGILENT_NO_PROFILE,
};

fn put_i32(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_le_bytes());
}
fn put_f64(b: &mut Vec<u8>, v: f64) {
    b.extend_from_slice(&v.to_le_bytes());
}

const POINTS: i32 = 5;
const MRM: i32 = 256;

/// `n` cycles of an MRM visit of two transitions (`f32` m/z, then `i32` counts) and a profile scan; the bytes of the two data files.
fn run(n: i32) -> (Vec<Vec<u8>>, Vec<u8>, Vec<u8>) {
    let (mut records, mut peak, mut profile) = (Vec::new(), vec![0u8; 68], vec![0u8; 68]);
    for k in 0..n {
        let at = peak.len() as i64;
        for mz in [120.5f32, 180.25] {
            peak.extend(mz.to_le_bytes());
        }
        for y in [1000 + k, 40 + k] {
            peak.extend(y.to_le_bytes());
        }
        records.push(lc::record(2 * k + 1, MRM, 3, at, 16, 2, 16));
        // the profile lies past the end of the small MSPeak.bin
        profile.resize(profile.len() + 500, 0);
        let at = profile.len() as i64;
        profile.extend(200.0f32.to_le_bytes());
        profile.extend(0.5f32.to_le_bytes());
        for y in [1, 5, 100 + k, 5, 1] {
            profile.extend(y.to_le_bytes());
        }
        let bytes = 8 + 4 * POINTS;
        records.push(lc::record(2 * k + 2, 1, 2, at, bytes, POINTS, bytes));
    }
    (records, peak, profile)
}

type Opened = mzlab_core::error::Result<Box<dyn Reader>>;

/// The folder with these files (name in `AcqData`, bytes).
fn folder(files: Vec<(&str, Vec<u8>)>) -> Opened {
    let members = files.into_iter().map(|(n, b)| Member {
        name: format!("run.d/AcqData/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    });
    let members = members.collect();
    readers::open(FileSet { members }, &Limits::desktop())
}

/// The index and its layout, before the data files.
fn index(records: &[Vec<u8>]) -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("MSScan.bin", lc::index(records)),
        ("MSScan.xsd", lc::xsd("DataDependentScanParamType")),
    ]
}

fn open(records: &[Vec<u8>], peak: Vec<u8>, profile: Vec<u8>) -> Box<dyn Reader> {
    let mut files = index(records);
    files.extend([("MSPeak.bin", peak), ("MSProfile.bin", profile)]);
    folder(files).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn each_record_is_read_from_its_own_file() {
    let (records, peak, profile) = run(4);
    let mut l = open(&records, peak, profile);
    assert_eq!(l.losses(0).unwrap(), Losses::complete(4));
    let ix = l.index(0).unwrap().to_vec();
    for (k, v) in ix.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        assert!(s.profile);
        assert_eq!(s.mz, [200.0, 200.5, 201.0, 201.5, 202.0]);
        assert_eq!(s.intensity, [1.0, 5.0, 100.0 + k as f32, 5.0, 1.0]);
        // the bytes a caller reads by itself are in MSProfile.bin
        assert_eq!(v.position.unwrap().membro, 3);
    }
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .filter(|i| i.starts_with("SRM"))
        .collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    let c = l.chromatogram(0, &ids[0]).unwrap();
    assert_eq!((c.q1, c.q3), (Some(300.0), Some(120.5)));
    assert_eq!(c.intensity, [1000.0, 1001.0, 1002.0, 1003.0]);
    let h = l.mzml_header(0).unwrap().unwrap();
    for n in ["AcqData/MSPeak.bin", "AcqData/MSProfile.bin"] {
        let i = h.sources.iter().position(|s| s == n).expect(n);
        assert_eq!(h.source_sha1[i].len(), 40, "{n}");
    }
}

#[test]
fn a_cut_profile_file_loses_only_its_scans() {
    let (records, peak, mut profile) = run(4);
    profile.truncate(profile.len() - 10);
    let mut l = open(&records, peak, profile);
    let x = l.losses(0).unwrap();
    assert_eq!((x.declared, x.read), (4, 3));
}

#[test]
fn an_mrm_visit_that_does_not_decode_is_a_loss() {
    let (records, mut peak, profile) = run(3);
    // the m/z of the first transition of the second visit is not a number
    peak[68 + 16..68 + 20].copy_from_slice(&f32::NAN.to_le_bytes());
    let mut l = open(&records, peak.clone(), profile);
    assert_eq!(l.losses(0).unwrap(), Losses::of(4, 3, AGILENT_DAMAGED));
    // a run of visits alone counts them, not spectra
    let visits: Vec<Vec<u8>> = records.into_iter().step_by(2).collect();
    let mut l = open(&visits, peak, Vec::new());
    assert_eq!(
        l.losses(0).unwrap(),
        Losses::of(3, 2, AGILENT_DAMAGED).in_cycles()
    );
}

fn transitions(l: &mut dyn Reader) -> usize {
    let all = l.chromatograms(0).unwrap();
    all.iter().filter(|c| c.id.starts_with("SRM")).count()
}

#[test]
fn without_the_peak_file_the_visits_are_lost_and_told_never_read_from_the_profiles() {
    let (records, _, profile) = run(5);
    // missing, and there but empty
    for empty in [false, true] {
        let mut files = index(&records);
        files.push(("MSProfile.bin", profile.clone()));
        files.extend(empty.then(|| ("MSPeak.bin", Vec::new())));
        let mut l = folder(files).unwrap();
        assert_eq!(transitions(&mut *l), 0);
        let loss = l.losses(0).unwrap();
        assert_eq!(loss, Losses::of(10, 5, AGILENT_NO_PEAKS));
        let told = loss.report(std::path::Path::new("run.d")).unwrap();
        assert!(told.contains("AcqData/MSPeak.bin is missing"), "{told}");
        let method = l.method(0).unwrap();
        assert!(method.contains("AcqData/MSPeak.bin is missing"), "{method}");
        assert_eq!(l.index(0).unwrap().len(), 5);
        assert_eq!(l.scan(0, 4).unwrap().intensity[2], 104.0);
    }
}

#[test]
fn without_the_profile_file_its_scans_are_lost_and_told() {
    let (records, mut peak, _) = run(5);
    // long enough to hold the bytes the profile records point to
    peak.resize(9000, 0);
    let mut files = index(&records);
    files.push(("MSPeak.bin", peak));
    let mut l = folder(files).unwrap();
    assert_eq!(transitions(&mut *l), 2);
    let loss = l.losses(0).unwrap();
    assert_eq!((loss.declared, loss.cause), (10, AGILENT_NO_PROFILE));
}

#[test]
fn a_run_of_profiles_alone_never_had_a_peak_file() {
    let (records, _, profile) = run(5);
    let mut rows: Vec<_> = records.into_iter().skip(1).step_by(2).collect();
    // a scan with no points and one of a single point: nothing is missing
    rows.push(lc::record(11, 1, 2, 68, 0, 0, 0));
    rows.push(lc::record(12, 1, 2, profile.len() as i64, 12, 1, 12));
    let mut one = profile;
    one.extend(250.0f64.to_le_bytes());
    one.extend(7.0f32.to_le_bytes());
    let mut files = index(&rows);
    files.push(("MSProfile.bin", one));
    let mut l = folder(files).unwrap();
    assert_eq!(l.losses(0).unwrap(), Losses::complete(7));
}

#[test]
fn a_folder_with_no_index_or_no_points_names_the_missing_file() {
    let (records, peak, profile) = run(5);
    let key = |files| folder(files).err().unwrap().key;
    let no_index = vec![("MSPeak.bin", peak), ("MSProfile.bin", profile)];
    assert_eq!(key(no_index), "err.file.agilentNoScan");
    let visits: Vec<_> = records.into_iter().step_by(2).collect();
    assert_eq!(key(index(&visits)), "err.file.agilentNoPeaks");
    // a profile file never answers for the visits
    let mut files = index(&visits);
    files.push(("MSProfile.bin", vec![0; 9000]));
    assert_eq!(key(files), "err.file.agilentNoPeaks");
}
