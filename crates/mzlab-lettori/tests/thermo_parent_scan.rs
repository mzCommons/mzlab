#![cfg(feature = "thermo")]
//! Precursor-ion and neutral-loss scans of a triple quadrupole (negative MS orders in byte 6 of the event): level 2, no precursor, the fixed mass in the
//! filter and a spectrum type of their own, as msconvert writes them. Built files only (invented numbers).
#![allow(clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_rawsynth::{
    Checksum, Event, FlatPeaks, IndexRow, Instrument, MsTail, Precursor, RawWriter, NO_METHOD_EVENT,
};

/// Two scans whose event has `order` in byte 6 and keeps the mass 123.4 fixed.
fn built(order: u8) -> Vec<u8> {
    let mut f = RawWriter::memory(63, "synthetic");
    let mut ms = f.ms();
    for k in 0..2 {
        let row = IndexRow {
            rt: 0.01 * f64::from(k + 1),
            tic: 300.0,
            base_intensity: 200.0,
            base_mz: 250.0,
            low: 150.0,
            high: 400.0,
            event_number: NO_METHOD_EVENT,
            index_offset: None,
        };
        ms.flat_scan(&FlatPeaks(vec![(200.0, 100.0), (250.0, 200.0)]), row)
            .unwrap();
    }
    let schema = [(8, "Micro Scan Count:".to_string())];
    let tail = MsTail {
        schema: &schema,
        instrument: Instrument::Ms(["TSQ", "TSQ Vantage", "SN00004", "2.3", "1.0"]),
        times: (0.01, 0.02),
        mass: (150.0, 400.0),
    };
    let event = Event {
        level: order,
        scan_type: 0,
        precursors: vec![Precursor {
            mz: 123.4,
            ..Event::srm(123.4, 20.0, &[(150.0, 400.0)]).precursors[0]
        }],
        ..Event::srm(123.4, 20.0, &[(150.0, 400.0)])
    };
    ms.finish(
        &tail,
        |_| event.quadrupole(63),
        |_| 1u32.to_le_bytes().to_vec(),
    )
    .unwrap();
    f.bytes_with(None, Checksum::Right)
}

fn open(bytes: Vec<u8>) -> Box<dyn Reader> {
    let set = FileSet {
        members: vec![Member {
            name: "run.raw".into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito()).unwrap()
}

#[test]
fn a_scan_of_a_fixed_mass_is_level_2_with_its_own_type() {
    for (order, word, accession) in [
        (255, "pr", "MS:1000341"),
        (254, "cnl", "MS:1000326"),
        (253, "cng", "MS:1000325"),
    ] {
        let mut run = open(built(order));
        let s = run.scan(0, 0).unwrap();
        assert_eq!((s.level, s.precursor), (2, None), "{word}");
        assert!(
            s.filter.contains(&format!(" Full {word} 123.400 ")),
            "{}",
            s.filter
        );
        let extra = run.scan_extra(0, 0, &s);
        assert!(extra.precursors.is_empty(), "{word}");
        assert!(
            extra.cv_params.iter().any(|p| p.accession == accession),
            "{word}"
        );
    }
}
