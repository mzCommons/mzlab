#![cfg(feature = "thermo")]
//! A zoom scan between the survey and its MS2 measures the charge of the ion: the MS2 takes it (an ion trap leaves 0 in its own trailer) and
//! still names the survey as its parent, as msconvert does. Built with `mzlab-rawsynth`, invented numbers.
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_core::readers_mzml::Conversion;
use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};

const TARGET: f64 = 500.0;
const LOW: f64 = 100.0;
const HIGH: f64 = 1000.0;
const ZOOM: (f64, f64) = (495.0, 505.0);

fn packet(low: f64, high: f64, mz: f32) -> FtPacket {
    FtPacket {
        low: low as f32,
        high: high as f32,
        resolutions: vec![30_000.0],
        centroids: vec![(mz, 100.0)],
        ..FtPacket::default()
    }
}

/// A survey scan, the zoom scan of the ion picked from it and the MS2 of that ion; only the zoom's trailer has a charge.
fn file() -> Vec<u8> {
    let zoom = Event {
        dependent: true,
        scan_type: 1,
        analyzer: 0,
        ..Event::ftms_full(false, ZOOM.0, ZOOM.1, 4.0e12)
    };
    let scans = [
        (
            (LOW, HIGH),
            500.0,
            Event::ftms_full(false, LOW, HIGH, 4.0e12),
        ),
        (ZOOM, 500.0, zoom),
        ((LOW, HIGH), 200.0, Event::itms_msn(&[TARGET], LOW, HIGH)),
    ];
    let mut f = RawWriter::memory(66, "tag");
    let mut ms = f.ms();
    for (k, ((low, high), mz, _)) in scans.iter().enumerate() {
        let p = packet(*low, *high, *mz as f32);
        let (tic, base_intensity, base_mz) = p.stats();
        let row = IndexRow {
            rt: 0.01 * (k + 1) as f64,
            tic,
            base_intensity,
            base_mz,
            low: *low,
            high: *high,
            event_number: k as u16 + 1,
            index_offset: None,
        };
        ms.scan(&p.bytes(), row).expect("memory");
    }
    let tail = MsTail {
        schema: &[
            (0x8, "Charge State:".into()),
            (0xB, "Monoisotopic M/Z:".into()),
        ],
        instrument: Instrument::EXPLORIS,
        mass: (LOW, HIGH),
        times: (0.01, 0.03),
    };
    let record = |k: usize| {
        let mut b = (if k == 1 { 3i32 } else { 0 }).to_le_bytes().to_vec();
        b.extend(0f64.to_le_bytes());
        b
    };
    ms.finish(&tail, |k| scans[k].2.v66_counted(), record)
        .expect("memory");
    f.bytes_with(None, Checksum::Right)
}

#[test]
fn the_ms2_takes_the_charge_of_the_zoom_scan_and_the_survey_as_parent() {
    let b = file();
    let set = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = match mzlab_lettori::open(set, &Limits::sito()) {
        Ok(l) => l,
        Err(e) => panic!("refused: {} {:?}", e.key, e.params),
    };
    let xml = Conversion::default()
        .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
        .expect("converts");
    let xml = String::from_utf8_lossy(&xml);
    let ms2 = xml.split("<spectrum ").nth(3).expect("three spectra");
    assert!(!ms2.contains(" Z "), "{ms2}");
    assert!(
        ms2.contains("spectrumRef=\"controllerType=0 controllerNumber=1 scan=1\""),
        "{ms2}"
    );
    let charge = ms2
        .lines()
        .find(|r| r.contains("MS:1000041"))
        .expect("a charge state");
    assert!(charge.contains("value=\"3\""), "{charge}");
}
