#![cfg(feature = "thermo")]
//! The peak intensity of a precursor (`MS:1000042`) is the parent survey scan summed around the isolation target, as msconvert does, also when the trailer
//! gives a monoisotopic peak below it. Built with `mzlab-rawsynth`, invented numbers.
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_core::readers_mzml::Conversion;
use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};

const TARGET: f64 = 500.0;
const MONOISOTOPIC: f64 = 499.0;
const LOW: f64 = 100.0;
const HIGH: f64 = 1000.0;

fn packet(centroids: Vec<(f32, f32)>) -> FtPacket {
    FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        resolutions: vec![30_000.0; centroids.len()],
        centroids,
        ..FtPacket::default()
    }
}

/// A survey scan and its MS2, whose trailer gives the charge, the monoisotopic m/z and the isolation width.
fn file() -> Vec<u8> {
    // 498.2 lies within 1.5 of the monoisotopic m/z only, 501.2 of the target only
    let survey = packet(vec![(498.2, 100.0), (500.0, 10.0), (501.2, 1000.0)]);
    let scans = [
        (survey, Event::ftms_full(false, LOW, HIGH, 4.0e12)),
        (
            packet(vec![(200.0, 5.0)]),
            Event::ftms_ms2(TARGET, LOW, HIGH, 4.0e12),
        ),
    ];
    let mut f = RawWriter::memory(66, "tag");
    let mut ms = f.ms();
    for (k, (p, _)) in scans.iter().enumerate() {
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
        schema: &[
            (0x8, "Charge State:".into()),
            (0xB, "Monoisotopic M/Z:".into()),
            (0xB, "MS2 Isolation Width:".into()),
        ],
        instrument: Instrument::EXPLORIS,
        mass: (LOW, HIGH),
        times: (0.01, 0.02),
    };
    let record = |k: usize| {
        let (z, mz, width) = if k == 1 {
            (2i32, MONOISOTOPIC, 2.0)
        } else {
            (0, 0.0, 0.0)
        };
        let mut b = z.to_le_bytes().to_vec();
        b.extend(f64::to_le_bytes(mz));
        b.extend(f64::to_le_bytes(width));
        b
    };
    ms.finish(&tail, |k| scans[k].1.v66(), record)
        .expect("memory");
    f.bytes_with(None, Checksum::Right)
}

#[test]
fn the_precursor_intensity_is_summed_around_the_isolation_target() {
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
    let value = |term: &str| {
        let line = xml
            .lines()
            .find(|r| r.contains(term))
            .unwrap_or_else(|| panic!("no {term}"));
        let v = line
            .split(term)
            .nth(1)
            .and_then(|r| r.split("value=\"").nth(1));
        v.and_then(|r| r.split('"').next())
            .and_then(|r| r.parse::<f64>().ok())
            .expect("a number")
    };
    assert_eq!(value("MS:1000827"), TARGET);
    assert_eq!(value("MS:1000744"), MONOISOTOPIC);
    assert_eq!(value("MS:1000042"), 1010.0);
}
