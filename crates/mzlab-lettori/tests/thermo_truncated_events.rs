#![cfg(feature = "thermo")]
//! A truncated Thermo `.raw` whose `scan_index` was shortened by `kept_prefix` while its 1:1 `ScanEvents` table stays whole
//! must compare `scan_events.len()` against `declared_scans`, not the truncated `scan_index.len()` (`#4932`).
//! Otherwise `event_slot` misclassifies the file as using a compact class table and scrambles level, polarity, filter, and precursor.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_lettori_wasm::session::Sessions;
use mzlab_rawsynth::{
    Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, Precursor, RawWriter, PAST_THE_END,
    PREAMBLE_V64,
};
use mzlab_wasm::external::{ExternalReader, Module};
use opentfraw::RawFileReader;

mod common_thermo_hr;

struct ViaSession {
    s: Sessions,
    h: u32,
}

#[rustfmt::skip]
impl Module for ViaSession {
    fn samples(&mut self) -> mzlab_core::Result<String> { self.s.samples(self.h) }
    fn protocol(&mut self) -> mzlab_core::Result<u32> { Ok(mzlab_core::transport::PROTOCOLLO) }
    fn index(&mut self, c: usize) -> mzlab_core::Result<Vec<u8>> { self.s.index(self.h, c) }
    fn scan(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.scan(self.h, c, k) }
    fn scan_extra(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.scan_extra(self.h, c, k) }
    fn row_extra(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.row_extra(self.h, c, k) }
    fn scan_header(&mut self, c: usize, k: usize) -> mzlab_core::Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> mzlab_core::Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.file_header(self.h, c) }
}

fn set(b: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "trunc.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    }
}

fn generate_intact_hr(tag: &str) -> Vec<u8> {
    let d = common_thermo_hr::folder(tag);
    let f = d.join("hr.raw");
    common_thermo_hr::generate(
        &f,
        &[
            "--scans",
            "12",
            "--peaks",
            "20",
            "--ms2",
            "2",
            "--ms2-peaks",
            "8",
            "--trailer",
            "30",
            "--dda",
            "--seed",
            "19",
        ],
    );
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    b
}

fn truncate_scan_tail(
    intact: &[u8],
    idx_addr: usize,
    entry_size: usize,
    range: std::ops::Range<usize>,
) -> Vec<u8> {
    let mut trunc = intact.to_vec();
    let past_eof = (trunc.len() as u64).saturating_add(0x10_0000);
    for k in range {
        let base = idx_addr + k * entry_size;
        trunc[base..base + 4].copy_from_slice(&0x7fff_0000u32.to_le_bytes());
        let off64 = if entry_size >= 80 { base + 72 } else { base };
        trunc[off64..off64 + 8]
            .copy_from_slice(&past_eof.to_le_bytes()[..if entry_size >= 80 { 8 } else { 4 }]);
    }
    trunc
}

fn assert_reader_matches_prefix(
    label: &str,
    r: &mut dyn Reader,
    orig: &[mzlab_core::readers::ScanEntry],
    keep: usize,
) {
    let ix = r.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), keep, "{label}: kept scan count");
    for k in 0..keep {
        assert_eq!(ix[k].livello, orig[k].livello, "{label} idx {k} level");
        assert_eq!(ix[k].polarita, orig[k].polarita, "{label} idx {k} pol");
        assert_eq!(ix[k].filtro, orig[k].filtro, "{label} idx {k} filter");
        assert!(
            ix[k].filtro.starts_with("FTMS"),
            "{label} {k}: {}",
            ix[k].filtro
        );
        assert_eq!(ix[k].precursore, orig[k].precursore, "{label} idx {k} prec");
        let s = r.scan(0, k).unwrap();
        assert_eq!(s.level, orig[k].livello, "{label} scan {k} level");
        assert_eq!(s.filter, orig[k].filtro, "{label} scan {k} filter");
        assert_eq!(s.precursor, orig[k].precursore, "{label} scan {k} prec");
        assert_eq!(s.polarity, orig[k].polarita, "{label} scan {k} pol");
    }
}

#[test]
fn truncated_one_to_one_events_keep_exact_level_polarity_filter_and_precursor() {
    let intact = generate_intact_hr("trunc_events");
    let intact_raw = RawFileReader::open(std::io::Cursor::new(&intact)).unwrap();
    assert_eq!(
        (
            intact_raw.num_scans,
            intact_raw.declared_scans,
            intact_raw.declared_events,
            intact_raw.scan_events.len()
        ),
        (12, 12, 12, 12)
    );

    let trunc = truncate_scan_tail(
        &intact,
        intact_raw.run_header.scan_index_addr as usize,
        88,
        6..12,
    );
    let raw = RawFileReader::open(std::io::Cursor::new(&trunc)).unwrap();
    assert_eq!(
        (
            raw.declared_scans,
            raw.declared_events,
            raw.num_scans,
            raw.scan_index.len(),
            raw.scan_events.len()
        ),
        (12, 12, 5, 5, 12)
    );
    assert!(!raw.events_by_class());
    assert!(raw.warnings.iter().any(|w| matches!(
        w,
        opentfraw::Warning::Truncated {
            scans_declared: 12,
            scans_readable: 5,
            ..
        }
    )));

    let orig_idx = mzlab_lettori::open(set(intact), &Limits::sito())
        .unwrap()
        .index(0)
        .unwrap()
        .to_vec();
    let mut native = mzlab_lettori::open(set(trunc.clone()), &Limits::sito()).unwrap();
    let mut bare = mzlab_lettori::open_bare(set(trunc.clone()), &Limits::sito()).unwrap();
    let mut sess = Sessions::default();
    let h = sess.insert(mzlab_lettori::open_bare(set(trunc), &Limits::sito()).unwrap());
    let mut ext = ExternalReader::new(ViaSession { s: sess, h }).unwrap();

    assert_reader_matches_prefix("native", native.as_mut(), &orig_idx, 5);
    assert_reader_matches_prefix("bare", bare.as_mut(), &orig_idx, 5);
    assert_reader_matches_prefix("external", &mut ext, &orig_idx, 5);
}

/// A v64 Orbitrap `.raw` of 6 scans (MS1, MS2, MS2, MS1, MS2, MS2): the event of scan 4 is cut (its precursor count is `u32::MAX`) and the index entry
/// of scan 5 points past the end of the file.
fn v64_cut_events_raw() -> Vec<u8> {
    let scans = [
        (false, 0.0, false),
        (true, 310.25, false),
        (true, 420.50, false),
        (false, 0.0, false),
        (true, 530.75, true),
        (true, 640.0, false),
    ];
    let packet = FtPacket {
        low: 100.0,
        high: 1500.0,
        centroids: vec![(300.0, 1000.0)],
        resolutions: vec![60_000.0],
        noise: (0..4)
            .map(|k| [200.0 + 100.0 * k as f32, 50.0, 5.0])
            .collect(),
        ..FtPacket::default()
    }
    .bytes();
    let mut f = RawWriter::memory(64, "synthetic");
    let mut ms = f.ms();
    for i in 0..6u32 {
        let row = IndexRow {
            rt: 0.05 * f64::from(i + 1),
            tic: 1000.0,
            base_intensity: 1000.0,
            base_mz: 300.0,
            low: 100.0,
            high: 1500.0,
            // row_event = 1 on scan 0, so a by-class reading would select MS2 event 1
            event_number: u16::from(i == 0),
            index_offset: (i >= 5).then_some(PAST_THE_END),
        };
        ms.scan(&packet, row).unwrap();
    }
    let event = |k: usize| {
        let (ms2, mz, cut) = scans[k];
        let e = Event {
            positive: !ms2, // MS1 positive (+1), MS2 negative (-1)
            profile: false,
            level: if ms2 { 2 } else { 1 },
            scan_type: 0,
            dependent: ms2,
            ionization: 3,
            activation: if ms2 { 4 } else { 0 },
            analyzer: 4,
            precursors: ms2
                .then_some(Precursor {
                    mz,
                    width: 0.0,
                    energy: 30.0,
                    flag: 0,
                })
                .into_iter()
                .collect(),
            low: 100.0,
            high: 1500.0,
            more_windows: Vec::new(),
            coefficients: Vec::new(),
            voltages: Vec::new(),
            source_fragmentation: false,
            turbo: false,
            compensation: false,
        };
        let mut b = e.v64();
        if cut {
            b.truncate(PREAMBLE_V64);
            b.extend(u32::MAX.to_le_bytes());
        }
        b
    };
    let tail = MsTail {
        schema: &[],
        instrument: Instrument::Ms(["Orbitrap Fusion", "Orbitrap Fusion", "SN64", "3.0", "1.0"]),
        times: (0.0, 0.3),
        mass: (100.0, 1500.0),
    };
    // one zero word after the events, where the trailer records start
    let trailer = |k: usize| if k == 0 { vec![0u8; 4] } else { Vec::new() };
    ms.finish(&tail, event, trailer).unwrap();
    f.bytes_with(None, Checksum::Right)
}

#[test]
fn v64_truncated_index_and_cut_events_preserve_one_to_one_slots() {
    let raw_bytes = v64_cut_events_raw();
    let head = RawFileReader::scan_head(std::io::Cursor::new(&raw_bytes)).unwrap();
    assert_eq!(
        (head.level(0, false), head.level(1, false)),
        (Some(1), Some(2))
    );

    let raw = RawFileReader::open(std::io::Cursor::new(&raw_bytes)).unwrap();
    assert_eq!(
        (
            raw.declared_scans,
            raw.declared_events,
            raw.num_scans,
            raw.scan_events.len()
        ),
        (6, 6, 4, 4)
    );
    assert!(!raw.events_by_class());
    assert!(raw.warnings.iter().any(|w| matches!(
        w,
        opentfraw::Warning::Truncated {
            scans_declared: 6,
            scans_readable: 4,
            ..
        }
    )));
    assert!(raw.warnings.iter().any(|w| matches!(
        w,
        opentfraw::Warning::Skipped {
            stage: "ScanEvents",
            ..
        }
    )));

    let mut native = mzlab_lettori::open(set(raw_bytes.clone()), &Limits::sito()).unwrap();
    let mut bare = mzlab_lettori::open_bare(set(raw_bytes), &Limits::sito()).unwrap();
    for r in [native.as_mut(), bare.as_mut()] {
        let ix = r.index(0).unwrap().to_vec();
        assert_eq!(ix.len(), 4);
        assert_eq!(
            (ix[0].livello, ix[0].polarita, ix[0].precursore),
            (1, 1, None)
        );
        assert_eq!(
            (ix[1].livello, ix[1].polarita, ix[1].precursore),
            (2, -1, Some(310.25))
        );
        let s0 = r.scan(0, 0).unwrap();
        assert_eq!((s0.level, s0.polarity, s0.precursor), (1, 1, None));
    }
}
