//! An Agilent ICP-MS run: a short list of masses measured sweep after sweep, read as one trace per element in counts per second. Invented numbers.

use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};

/// A mass of the method: m/z, element, seconds, and the pair of a triple quadrupole.
type Mass = (f64, &'static str, f64, Option<(f64, f64)>);

const THREE: [Mass; 3] = [
    (44.0, "Ca", 0.1, None),
    (75.0, "As", 0.2, None),
    (202.0, "Hg", 0.5, None),
];

/// The counts of mass `m` in sweep `k`.
fn counts(k: usize, m: usize) -> f64 {
    (100 * (m + 1) + 10 * k) as f64
}

struct Icp {
    files: Vec<(String, Vec<u8>)>,
}

impl Icp {
    /// `sweeps` sweeps over each list of masses, a time segment each; `mode` is the `ScanType` of a triple quadrupole.
    fn new(segments: &[&[Mass]], sweeps: usize, mode: Option<&str>) -> Icp {
        let (mut scan, mut profile) = (vec![0u8; 208], vec![0u8; 68]);
        scan[88..92].copy_from_slice(&208i32.to_le_bytes());
        let (mut ts, mut times, mut pairs) = (String::new(), String::new(), String::new());
        let mut done = 0;
        for (g, masses) in segments.iter().enumerate() {
            let id = g + 1;
            for k in 0..sweeps {
                let (at, n) = (profile.len() as i64, masses.len());
                for (m, mass) in masses.iter().enumerate() {
                    // a triple quadrupole stores the place of the mass, not its m/z
                    let stored = if mode.is_some() {
                        m as f64 + 1.0
                    } else {
                        mass.0
                    };
                    profile.extend((stored as f32).to_le_bytes());
                }
                for column in 0..3 {
                    for m in 0..n {
                        let analogue = 5000.0;
                        let v = if column < 2 { counts(k, m) } else { analogue };
                        profile.extend(v.to_le_bytes());
                    }
                }
                done += 1;
                let total: f64 = (0..n).map(|m| counts(k, m)).sum();
                let r = &mut scan;
                for v in [done, 1, id as i32] {
                    r.extend(v.to_le_bytes());
                }
                r.extend((0.01 * f64::from(done)).to_le_bytes());
                for v in [if mode.is_some() { 2i32 } else { 1 }, 1] {
                    r.extend(v.to_le_bytes());
                }
                for v in [total, masses[n - 1].0, counts(k, n - 1)] {
                    r.extend(v.to_le_bytes());
                }
                for v in [2i32, 1024, 0] {
                    r.extend(v.to_le_bytes());
                }
                r.extend(0.05f64.to_le_bytes());
                r.extend(1i32.to_le_bytes());
                r.extend(at.to_le_bytes());
                for v in [28 * n as i32, n as i32] {
                    r.extend(v.to_le_bytes());
                }
                r.extend([0u8; 44]);
            }
            let one = |(k, m): (usize, &Mass)| {
                let mz = if mode.is_some() { k as f64 + 1.0 } else { m.0 };
                format!("<Masses><Mass>{mz}</Mass><Name>{}</Name><AccumulationTime>{}</AccumulationTime></Masses>", m.1, m.2)
            };
            let list: String = masses.iter().enumerate().map(one).collect();
            times += &format!("<IonRecord TimeSegmentID=\"{id}\">{list}</IonRecord>");
            ts += &format!("<TimeSegment TimeSegmentID=\"{id}\"><StartTime>0</StartTime><EndTime>1</EndTime><NumOfScans>{sweeps}</NumOfScans></TimeSegment>");
            let pair = |(k, m): (usize, &Mass)| {
                let (q1, q3) = m.3.unwrap_or((m.0, m.0));
                format!("<MSTS_XAddition_IndexedMasses><Index>{}</Index><PrecursorIonMZ>{q1}</PrecursorIonMZ><ProductIonMZ>{q3}</ProductIonMZ></MSTS_XAddition_IndexedMasses>", k + 1)
            };
            let list: String = masses.iter().enumerate().map(pair).collect();
            let kind = mode.unwrap_or_default();
            pairs += &format!("<MSTS_XAddition TimeSegmentID=\"{id}\"><ScanType>{kind}</ScanType><IndexedMasses>{list}</IndexedMasses></MSTS_XAddition>");
        }
        let device = if mode.is_some() { "ICPQQQ" } else { "ICPMS" };
        let text = |n: &str, t: String| (n.to_string(), t.into_bytes());
        let mut files = vec![
            ("AcqData/MSScan.bin".to_string(), scan),
            ("AcqData/MSProfile.bin".to_string(), profile),
            text("AcqData/MSTS.xml", format!("<TimeSegments>{ts}</TimeSegments>")),
            text("AcqData/MSTS_XSpecific.xml", format!("<IonRecords>{times}</IonRecords>")),
            text("AcqData/Devices.xml", format!("<Devices><Device DeviceID=\"1\"><Name>{device}</Name><ModelNumber>G0000A</ModelNumber><SerialNumber>S1</SerialNumber><Type>2</Type></Device></Devices>")),
        ];
        if mode.is_some() {
            files.push(text(
                "MSTS_XAddition.xml",
                format!("<ArrayOfMSTS_XAddition>{pairs}</ArrayOfMSTS_XAddition>"),
            ));
        }
        Icp { files }
    }

    fn file(&mut self, name: &str) -> &mut Vec<u8> {
        let own = self.files.iter_mut().find(|(n, _)| n.ends_with(name));
        &mut own.unwrap().1
    }

    fn without(mut self, name: &str) -> Icp {
        self.files.retain(|(n, _)| !n.ends_with(name));
        self
    }

    fn set(&self) -> FileSet {
        let member = |(n, b): &(String, Vec<u8>)| Member {
            name: format!("run.d/{n}"),
            dim: b.len() as u64,
            data: Box::new(b.clone()),
            sha1: None,
        };
        FileSet {
            members: self.files.iter().map(member).collect(),
        }
    }

    fn open(&self) -> Box<dyn Reader> {
        readers::open(self.set(), &Limits::desktop()).unwrap_or_else(|e| panic!("{e:?}"))
    }
}

fn ids(l: &mut Box<dyn Reader>) -> Vec<String> {
    let all = l.chromatograms(0).unwrap();
    all.into_iter().map(|c| c.id).collect()
}

fn notes(l: &mut Box<dyn Reader>) -> String {
    l.method(0).unwrap()
}

#[test]
fn a_run_is_a_trace_per_element_in_counts_per_second() {
    let mut l = Icp::new(&[&THREE], 5, None).open();
    assert_eq!(l.index(0).unwrap().len(), 0);
    let want = [
        "TIC",
        "BPC",
        "SIM SIC Q1=44 dwell=100 polarity=positive name=Ca",
        "SIM SIC Q1=75 dwell=200 polarity=positive name=As",
        "SIM SIC Q1=202 dwell=500 polarity=positive name=Hg",
    ];
    assert_eq!(ids(&mut l), want);
    let c = l.chromatogram(0, want[3]).unwrap();
    assert_eq!((c.kind, c.q1, c.q3), (ChromKind::Sic, Some(75.0), None));
    assert_eq!(c.unit, "counts per second");
    assert_eq!(c.time, [0.01, 0.02, 0.03, 0.04, 0.05]);
    assert_eq!(c.intensity, [1000.0, 1050.0, 1100.0, 1150.0, 1200.0]);
    let tic = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(tic.unit, "counts per second");
    assert_eq!(tic.intensity[0], 100.0 / 0.1 + 200.0 / 0.2 + 300.0 / 0.5);
    let h = l.mzml_header(0).unwrap().unwrap();
    let has = |a: &str| h.components.iter().filter(|c| c.1 == a).count();
    assert_eq!((has("MS:1000059"), has("MS:1000081")), (1, 1));
    let at = h.sources.iter().position(|s| s == "AcqData/MSProfile.bin");
    assert_eq!(h.source_sha1[at.unwrap()].len(), 40);
}

#[test]
fn a_triple_quadrupole_has_its_pairs() {
    let mut masses = THREE;
    masses[1].3 = Some((75.0, 91.0));
    let mut l = Icp::new(&[&masses], 4, Some("MS_MS")).open();
    let id = "SRM SIC Q1=75 Q3=91 dwell=200 polarity=positive name=As";
    assert_eq!(ids(&mut l)[3], id);
    let c = l.chromatogram(0, id).unwrap();
    assert_eq!(
        (c.kind, c.q1, c.q3),
        (ChromKind::Srm, Some(75.0), Some(91.0))
    );
    let h = l.mzml_header(0).unwrap().unwrap();
    let quads = h.components.iter().filter(|c| c.1 == "MS:1000081");
    assert_eq!(quads.count(), 2);
}

#[test]
fn a_missing_product_keeps_the_signal_without_claiming_its_position_is_a_mass() {
    let mut run = Icp::new(&[&THREE], 4, Some("MS_MS"));
    let file = run.file("MSTS_XAddition.xml");
    *file = String::from_utf8_lossy(file)
        .replace("<ProductIonMZ>75</ProductIonMZ>", "")
        .into_bytes();
    let mut l = run.open();
    let names = ids(&mut l);
    assert!(names[2].starts_with("SRM SIC Q1=44 Q3=44 "));
    assert!(names[3].starts_with("ICP channel 2 "));
    assert!(names[4].starts_with("SRM SIC Q1=202 Q3=202 "));
    let c = l.chromatogram(0, &names[3]).unwrap();
    assert_eq!((c.kind, c.q1, c.q3), (ChromKind::Other, None, None));
    assert_eq!(c.intensity, [1000.0, 1050.0, 1100.0, 1150.0]);
    assert!(notes(&mut l).contains("MSTS_XAddition.xml is incomplete"));
}

#[test]
fn the_first_quadrupole_that_lets_all_through_is_no_pair() {
    let mut l = Icp::new(&[&THREE], 4, Some("SingleQuad")).open();
    // the block says 1, 2, 3: the masses are in the method
    assert_eq!(
        ids(&mut l)[4],
        "SIM SIC Q1=202 dwell=500 polarity=positive name=Hg"
    );
    assert!(!notes(&mut l).contains("is missing"));
}

#[test]
fn a_triple_quadrupole_without_its_pairs_says_so() {
    let run = Icp::new(&[&THREE], 4, Some("MS_MS")).without("MSTS_XAddition.xml");
    let mut l = run.open();
    assert_eq!(
        ids(&mut l)[4],
        "SIM SIC Q1=3 dwell=500 polarity=positive name=Hg"
    );
    assert!(notes(&mut l).contains("MSTS_XAddition.xml is missing"));
}

#[test]
fn the_same_mass_in_two_steps_of_the_tune_is_two_traces() {
    let step: [Mass; 2] = [(75.0, "As", 0.1, None), (75.0, "As", 0.1, None)];
    let mut l = Icp::new(&[&step, &step], 3, None).open();
    let want = [
        "SIM SIC Q1=75 segment=1 dwell=100 polarity=positive name=As",
        "SIM SIC Q1=75 segment=1 transition=2 dwell=100 polarity=positive name=As",
        "SIM SIC Q1=75 segment=2 dwell=100 polarity=positive name=As",
        "SIM SIC Q1=75 segment=2 transition=2 dwell=100 polarity=positive name=As",
    ];
    assert_eq!(ids(&mut l)[2..], want);
    assert_eq!(l.chromatogram(0, want[2]).unwrap().time, [0.04, 0.05, 0.06]);
}

#[test]
fn a_few_sweeps_over_a_long_list_are_spectra() {
    let mut l = Icp::new(&[&THREE], 2, None).open();
    assert_eq!(ids(&mut l), ["TIC", "BPC"]);
    assert_eq!(l.index(0).unwrap().len(), 2);
    let s = l.scan(0, 1).unwrap();
    assert_eq!((s.level, s.profile), (1, false));
    assert_eq!(s.mz, [44.0, 75.0, 202.0]);
    assert_eq!(s.intensity, [1100.0, 1050.0, 620.0]);
}

#[test]
fn without_the_times_the_values_are_counts_and_the_masses_those_of_the_block() {
    let mut l = Icp::new(&[&THREE], 4, None)
        .without("MSTS_XSpecific.xml")
        .open();
    let id = "SIM SIC Q1=75 polarity=positive";
    let c = l.chromatogram(0, id).unwrap();
    assert_eq!(c.intensity, [200.0, 210.0, 220.0, 230.0]);
    assert_eq!(c.unit, "number of detector counts");
    assert!(notes(&mut l).contains("counts of a sweep"));
}

#[test]
fn a_damaged_sweep_or_a_cut_file_keeps_the_others() {
    let whole = |l: &mut Box<dyn Reader>| {
        let id = ids(l)[3].clone();
        l.chromatogram(0, &id).unwrap().time.len()
    };
    let mut run = Icp::new(&[&THREE], 6, None);
    let block = 68 + 84 + 12;
    run.file("MSProfile.bin")[block..block + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    let mut l = run.open();
    assert_eq!(whole(&mut l), 5);
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.read, lost.declared), (5, 6));

    // zeros over the last two sweeps, which a stopped download can leave
    let mut run = Icp::new(&[&THREE], 6, None);
    run.file("MSProfile.bin")[68 + 84 * 4..].fill(0);
    let mut l = run.open();
    assert_eq!(whole(&mut l), 4);
    assert_eq!(l.losses(0).unwrap().lost(), 2);

    let mut run = Icp::new(&[&THREE], 6, None);
    let cut = run.file("MSProfile.bin").len() - 100;
    run.file("MSProfile.bin").truncate(cut);
    let mut l = run.open();
    assert_eq!(whole(&mut l), 4);

    let mut run = Icp::new(&[&THREE], 6, None);
    let cut = run.file("MSScan.bin").len() - 200;
    run.file("MSScan.bin").truncate(cut);
    let mut l = run.open();
    assert_eq!(whole(&mut l), 4);
}

#[test]
fn no_byte_of_the_small_files_stops_the_reader() {
    for name in ["MSScan.bin", "MSTS_XSpecific.xml", "MSTS_XAddition.xml"] {
        let mut masses = THREE;
        masses[0].3 = Some((44.0, 60.0));
        let mut clean = Icp::new(&[&masses], 2, Some("MS_MS"));
        let n = clean.file(name).len();
        for at in 0..n {
            for value in [0u8, 0xff, b'9'] {
                let old = std::mem::replace(&mut clean.file(name)[at], value);
                if let Ok(mut l) = readers::open(clean.set(), &Limits::desktop()) {
                    for id in ids(&mut l) {
                        let c = l.chromatogram(0, &id).unwrap();
                        assert!(c.intensity.iter().all(|v| v.is_finite()), "{name} {at}");
                    }
                }
                clean.file(name)[at] = old;
            }
        }
    }
}

#[test]
fn the_site_gives_the_folder_to_the_agilent_module() {
    let run = Icp::new(&[&THREE], 4, None);
    assert!(mzlab_core::agilent::reader::variant(&mut run.set()));
}

#[test]
fn a_second_segment_never_borrows_the_first_segments_pairs_or_times() {
    for keep_times in [true, false] {
        let second = [(123.0, "X", 0.25, None); 3];
        let mut run = Icp::new(&[&THREE, &second], 4, Some("MS_MS"));
        for file in ["MSTS_XAddition.xml", "MSTS_XSpecific.xml"] {
            if keep_times && file == "MSTS_XSpecific.xml" {
                continue;
            }
            let bytes = run.file(file);
            let mut xml = String::from_utf8_lossy(bytes).into_owned();
            let start = xml.find("TimeSegmentID=\"2\"").unwrap();
            let end = xml.rfind("</").unwrap();
            xml.replace_range(xml[..start].rfind('<').unwrap()..end, "");
            *bytes = xml.into_bytes();
        }
        let mut l = run.open();
        let names = ids(&mut l);
        assert!(names[2].starts_with("SRM SIC Q1=44 Q3=44 segment=1 "));
        assert!(names[5].starts_with("ICP channel 1 segment=2 "));
        assert_eq!(names[5].contains("dwell=250"), keep_times);
        assert_eq!(names[5].contains("name=X"), keep_times);
        assert!(!names[5].contains("dwell=100"));
        assert!(notes(&mut l).contains("incomplete in segment 2"));
    }
}

#[test]
fn sparse_reordered_pairs_survive_without_times() {
    let mut run = Icp::new(&[&THREE], 4, Some("MS_MS")).without("MSTS_XSpecific.xml");
    let file = run.file("MSTS_XAddition.xml");
    *file = String::from_utf8_lossy(file)
        .replace("<Index>3", "<Index>1")
        .replacen("<Index>1", "<Index>3", 1)
        .replace("<ProductIonMZ>75</ProductIonMZ>", "")
        .into_bytes();
    assert!(mzlab_core::agilent::reader::variant(&mut run.set()));
    let mut l = run.open();
    let names = ids(&mut l);
    assert!(names[2].starts_with("SRM SIC Q1=202 Q3=202 "));
    assert!(names[3].starts_with("ICP channel 2 "));
    assert!(names[4].starts_with("SRM SIC Q1=44 Q3=44 "));
    assert!(notes(&mut l).contains("incomplete in segment 1"));
}
