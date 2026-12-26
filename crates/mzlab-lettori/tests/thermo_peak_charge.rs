#![cfg(feature = "thermo")]
//! The charge an FT scan of a Thermo `.raw` gives each centroid comes out as the charge array (`MS:1000516`) of the scan and of the mzML, one value per peak
//! in the order of the peaks; the resolution and the flags of the centroids come out in the header of the scan. Built with `mzlab-rawsynth`, invented numbers.
use mzlab_core::mzml::{Extra, Item};
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::readers_mzml::Conversion;
use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};

const LOW: f64 = 100.0;
const HIGH: f64 = 1000.0;
/// The mark of a lock mass peak: a flag, not a charge.
const LOCK: u32 = 1 << 21;

fn word(position: u32, charge: u32) -> u32 {
    position | charge << 24
}

fn packet(centroids: &[(f32, f32)], descriptors: Vec<u32>) -> FtPacket {
    FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        resolutions: vec![30_000.0; centroids.len()],
        centroids: centroids.to_vec(),
        descriptors,
        ..FtPacket::default()
    }
}

/// One survey scan per packet, opened by the reader.
fn open(packets: &[FtPacket]) -> Box<dyn Reader> {
    let mut f = RawWriter::memory(66, "tag");
    let mut ms = f.ms();
    for (k, p) in packets.iter().enumerate() {
        let (tic, base_intensity, base_mz) = p.stats();
        let row = IndexRow {
            rt: 0.01 * (k + 1) as f64,
            tic,
            base_intensity,
            base_mz,
            low: LOW,
            high: HIGH,
            event_number: k as u16 + 1,
            index_offset: None,
        };
        ms.scan(&p.bytes(), row).expect("memory");
    }
    let tail = MsTail {
        schema: &[(0x8, "Charge State:".into())],
        instrument: Instrument::EXPLORIS,
        mass: (LOW, HIGH),
        times: (0.01, 0.01 * packets.len() as f64),
    };
    let event = |_| Event::ftms_full(false, LOW, HIGH, 4.0e12).v66();
    ms.finish(&tail, event, |_| 0i32.to_le_bytes().to_vec())
        .expect("memory");
    let b = f.bytes_with(None, Checksum::Right);
    let set = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    match mzlab_lettori::open(set, &Limits::sito()) {
        Ok(l) => l,
        Err(e) => panic!("refused: {} {:?}", e.key, e.params),
    }
}

fn arrays(l: &mut dyn Reader, k: usize) -> Vec<Extra> {
    let s = l.scan(0, k).expect("reads");
    l.scan_extra(0, k, &s).arrays
}

const PEAKS: [(f32, f32); 4] = [(200.0, 5.0), (300.0, 9.0), (300.5, 4.0), (400.0, 1.0)];

#[test]
fn each_peak_has_the_charge_the_file_gives_it() {
    // the third peak is stored before the second: the charges follow their peaks
    let falling = [PEAKS[0], PEAKS[2], PEAKS[1], PEAKS[3]];
    let mut l = open(&[
        packet(
            &PEAKS,
            vec![word(0, 0), word(1, 2), word(2, 3), word(3, 0) | LOCK],
        ),
        packet(
            &falling,
            vec![word(0, 0), word(1, 3), word(2, 2), word(3, 1)],
        ),
    ]);
    let first = arrays(&mut *l, 0);
    assert_eq!(first.len(), 1);
    assert_eq!(
        (first[0].cv.as_str(), first[0].name.as_str()),
        ("MS:1000516", "charge array")
    );
    assert_eq!(first[0].values, [0.0, 2.0, 3.0, 0.0]);
    let s = l.scan(0, 1).expect("reads");
    assert_eq!(s.mz, [200.0, 300.0, 300.5, 400.0]);
    assert_eq!(arrays(&mut *l, 1)[0].values, [0.0, 2.0, 3.0, 1.0]);
}

#[test]
fn a_scan_without_charges_has_no_array() {
    let mut l = open(&[
        packet(&PEAKS, Vec::new()),
        // the stream is there, no peak has a charge
        packet(&PEAKS, (0..4).map(|k| word(k, 0)).collect()),
        // words that do not list the peaks in order, or not one for each peak: not a charge stream
        packet(&PEAKS, vec![word(0, 1), word(2, 1), word(1, 1), word(3, 1)]),
        packet(&PEAKS, vec![word(0, 1), word(1, 1)]),
    ]);
    for k in 0..4 {
        assert_eq!(arrays(&mut *l, k), [], "scan {k}");
        assert_eq!(l.scan(0, k).expect("reads").mz.len(), 4, "scan {k}");
    }
}

#[test]
fn the_mzml_carries_the_charges() {
    let mut l = open(&[
        packet(&PEAKS, vec![word(0, 1), word(1, 2), word(2, 2), word(3, 0)]),
        packet(&PEAKS, Vec::new()),
    ]);
    let xml = Conversion::default()
        .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
        .expect("converts");
    let mut found = Vec::new();
    mzlab_core::mzml::parse(&xml[..], |it| {
        if let Item::Extra(e) = it {
            found.push((e.index, e.cv, e.values));
        }
    })
    .expect("a valid mzML");
    assert_eq!(
        found,
        [(0, "MS:1000516".to_string(), vec![1.0, 2.0, 2.0, 0.0])]
    );
}

#[test]
fn the_header_of_a_scan_has_the_resolution_of_each_peak() {
    // stored out of order, as above: each resolution follows its peak; a scan without them says nothing
    let falling = [PEAKS[0], PEAKS[2], PEAKS[1], PEAKS[3]];
    let mut with = packet(&falling, Vec::new());
    with.resolutions = vec![50_000.0, 41_000.4, 42_000.0, 35_000.0];
    let mut without = packet(&PEAKS, Vec::new());
    without.resolutions.clear();
    let mut l = open(&[with, without]);
    let mut given = |k| {
        let all = l.scan_header(0, k).expect("header");
        let own = |f: &&mzlab_core::readers::Field| f.name == "thermo:peak_resolution";
        all.iter().find(own).map(|f| f.valore.clone())
    };
    let want = "200.00000:50000;300.00000:42000;300.50000:41000;400.00000:35000";
    assert_eq!(given(0).as_deref(), Some(want));
    assert_eq!(given(1), None);
    let s = l.scan(0, 0).expect("reads");
    let names = l.scan_extra(0, 0, &s).arrays;
    assert!(names.is_empty(), "the mzML gains no array");
}

#[test]
fn the_conversion_report_counts_only_what_the_mzml_carries() {
    let report = |resolutions: Vec<f32>, noise: Vec<[f32; 3]>, last: u32| {
        let words = vec![word(0, 1), word(1, 1), word(2, 1), last];
        let mut p = packet(&PEAKS, words);
        (p.resolutions, p.noise) = (resolutions, noise);
        let mut l = open(&[p]);
        let head = l.scan_header(0, 0).expect("header");
        let labels = head.iter().filter(|f| f.name.starts_with("thermo:"));
        let labels = labels.count();
        let xml = Conversion::default()
            .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
            .expect("converts");
        let text = String::from_utf8(xml).expect("UTF-8");
        assert!(text.contains("noise and baseline of FT scans"));
        assert!(text.contains("resolution and flags of each peak of FT scans"));
        assert!(!text.contains("thermo:"));
        let at = text.find("user_fields").expect("the report");
        (labels, text[at..].split(',').next().map(str::to_string))
    };
    // the header of the scan has the labels, the mzML does not: the report counts as many fields as without them, and names them as not carried
    let resolutions = vec![50_000.0, 42_000.0, 41_000.0, 35_000.0];
    let noise = vec![[200.0, 3.0, 1.0], [400.0, 2.0, 1.0]];
    let (with, without) = (
        report(resolutions, noise, word(3, 1) | LOCK),
        report(Vec::new(), Vec::new(), word(3, 1)),
    );
    assert_eq!((with.0, without.0), (5, 0));
    assert_eq!(with.1, without.1);
}

#[test]
fn the_header_of_a_scan_names_the_flagged_peaks() {
    // stored out of order: each flag follows its peak; the charge in the top byte is no flag, nor is a bit with no name
    let falling = [PEAKS[0], PEAKS[2], PEAKS[1], PEAKS[3]];
    let words = vec![
        word(0, 2) | 1 << 20,
        word(1, 0) | 1 << 22 | 1 << 23,
        word(2, 0),
        word(3, 1) | LOCK,
    ];
    let plain = (0..4).map(|k| word(k, 1)).collect();
    let mut l = open(&[packet(&falling, words), packet(&PEAKS, plain)]);
    let mut given = |k| {
        let all = l.scan_header(0, k).expect("header");
        let own = |f: &&mzlab_core::readers::Field| f.name == "thermo:peak_flags";
        all.iter().find(own).map(|f| f.valore.clone())
    };
    let want = "200.00000:exception;300.50000:merged+fragmented;400.00000:reference";
    assert_eq!(given(0).as_deref(), Some(want));
    assert_eq!(given(1), None);
    let s = l.scan(0, 0).expect("reads");
    assert_eq!(s.mz, [200.0, 300.0, 300.5, 400.0], "no peak is left out");
}
