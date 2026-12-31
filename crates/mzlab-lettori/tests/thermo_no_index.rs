#![cfg(feature = "thermo")]
//! A `.raw` cut before its run header: every scan packet left is read with the points of the whole file, and nothing the index held is stated.
//! Built with `mzlab-rawsynth`, invented numbers.
use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, NO_INDEX};
use mzlab_core::readers_mzml::Conversion;
use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};

const LOW: f64 = 100.0;
const HIGH: f64 = 1000.0;
const SCANS: usize = 5;

/// The file and where its last scan packet ends.
fn file() -> Vec<u8> {
    let mut f = RawWriter::memory(66, "tag");
    let mut ms = f.ms();
    for k in 0..SCANS {
        let p = FtPacket {
            low: LOW as f32,
            high: HIGH as f32,
            resolutions: vec![30_000.0; 2],
            centroids: vec![(200.0 + k as f32, 10.0), (500.0, 100.0 * (k + 1) as f32)],
            ..FtPacket::default()
        };
        let (tic, base_intensity, base_mz) = p.stats();
        let row = IndexRow {
            rt: 0.5 * (k + 1) as f64,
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
        ],
        instrument: Instrument::EXPLORIS,
        mass: (LOW, HIGH),
        times: (0.5, 2.5),
    };
    let event = Event::ftms_full(false, LOW, HIGH, 4.0e12);
    ms.finish(&tail, |_| event.v66(), |_| vec![0; 12])
        .expect("memory");
    f.bytes_with(None, Checksum::Right)
}

fn open(b: Vec<u8>) -> mzlab_core::error::Result<Box<dyn Reader>> {
    let set = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open(set, &Limits::sito())
}

fn spectra(l: &mut dyn Reader) -> Vec<Spectrum> {
    let n = l.index(0).expect("index").len();
    (0..n).map(|k| l.scan(0, k).expect("scan")).collect()
}

#[test]
fn a_cut_run_keeps_the_points_of_every_whole_packet_and_states_no_time() {
    let whole = file();
    let want = spectra(&mut *open(whole.clone()).expect("whole"));
    assert_eq!(want.len(), SCANS);
    let mut seen = 0;
    // every length, from the head alone up to the first one that opens with its index again
    for cut in (1000..whole.len()).step_by(97) {
        let Ok(mut l) = open(whole[..cut].to_vec()) else {
            continue;
        };
        let losses = l.losses(0).expect("losses");
        if losses.cause != NO_INDEX {
            continue;
        }
        assert!(losses.no_times);
        let got = spectra(&mut *l);
        seen = seen.max(got.len());
        for (g, w) in got.iter().zip(&want) {
            assert_eq!(
                (&g.mz, &g.intensity, g.id.as_str()),
                (&w.mz, &w.intensity, w.id.as_str())
            );
            assert_eq!((g.level, g.rt, g.polarity, g.precursor), (0, 0.0, 0, None));
        }
        let xml = Conversion::default()
            .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
            .expect("converts");
        let xml = String::from_utf8_lossy(&xml);
        assert!(!xml.contains("MS:1000016"), "a scan start time");
        assert!(!xml.contains("MS:1000511"), "an MS level");
    }
    assert_eq!(seen, SCANS);
}
