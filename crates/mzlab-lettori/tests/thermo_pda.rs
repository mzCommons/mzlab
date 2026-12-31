#![cfg(feature = "thermo")]
//! The optical detectors of a Thermo `.raw` on a synthetic file (version 66, invented numbers): the diode-array field (one UV spectrum per instant), the detector that
//! writes several channels per sample, and what each route gives of them: the linked reader (app, CLI), the session of the `thermo` module (site) and the mzML.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::io::Cursor;

use mzlab_core::mzml::ChromKind;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::mzmlwrite::Options;
use mzlab_core::readers::{FileSet, Limits, Losses, Member, Reader, DETECTOR_LOST, NO_INDEX};
use mzlab_core::readers_mzml::Conversion;
use mzlab_core::Result;
use mzlab_lettori_wasm::session::Sessions;
use mzlab_rawsynth::{Checksum, Pda, RawWriter};
use mzlab_wasm::external::{ExternalReader, Module};
use opentfraw::{ControllerType, RawFileReader};

mod common_thermo_multi_uv;

const N: usize = 12;
const NM: (f64, f64, f64) = (210.0, 230.0, 4.0);
const WAVELENGTHS: usize = 6;

fn time(k: usize) -> f64 {
    0.05 * k as f64
}

/// The time the index of the multi-channel detector gives to sample `k`: the detector hands its samples over in blocks of four, all at about the time of the first.
fn handed_over(k: usize) -> f64 {
    if k + 1 == N {
        time(k)
    } else {
        time(k - k % 4) + 0.0003 * (k % 4) as f64
    }
}

/// The counts at instant `k`, wavelength `j` (negative at the start, as an auto-zeroed detector gives).
fn counts(k: usize, j: usize) -> i32 {
    1500 * (k as i32 - 2) * (j as i32 + 1)
}

fn channel(k: usize, c: usize) -> f64 {
    2000.0 * (c + 1) as f64 * k as f64
}

/// The file: `scans` MS scans, then the detectors.
fn raw(scans: u32, pda: bool, uv: bool) -> Vec<u8> {
    let mut f = RawWriter::memory(66, "synthetic");
    if scans > 0 {
        common_thermo_multi_uv::ms_run(&mut f, scans);
    }
    if pda {
        let times: Vec<f64> = (0..N).map(time).collect();
        let rows: Vec<Vec<i32>> = (0..N)
            .map(|k| (0..WAVELENGTHS).map(|j| counts(k, j)).collect())
            .collect();
        f.pda(&Pda {
            times: &times,
            nm: NM,
            rows: &rows,
        })
        .unwrap();
    }
    if uv {
        let points: Vec<_> = (0..N)
            .map(|k| (handed_over(k), (0..3).map(|c| channel(k, c)).collect()))
            .collect();
        f.uv_channels(&points).unwrap();
    }
    f.bytes_with(None, Checksum::Right)
}

fn set(b: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "uv.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    }
}

fn open(b: &[u8]) -> Box<dyn Reader> {
    mzlab_lettori::open(set(b), &Limits::desktop()).unwrap()
}

/// The session of the module as the engine sees it in the site.
struct ViaSession {
    s: Sessions,
    h: u32,
}

#[rustfmt::skip]
impl Module for ViaSession {
    fn samples(&mut self) -> Result<String> { self.s.samples(self.h) }
    fn protocol(&mut self) -> Result<u32> { Ok(mzlab_core::transport::PROTOCOLLO) }
    fn index(&mut self, c: usize) -> Result<Vec<u8>> { self.s.index(self.h, c) }
    fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.scan(self.h, c, k) }
    fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.scan_extra(self.h, c, k) }
    fn row_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> { self.s.row_extra(self.h, c, k) }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> Result<String> { self.s.file_header(self.h, c) }
    fn missing(&mut self, c: usize) -> Result<u32> { self.s.missing(self.h, c).map(|n| n as u32) }
    fn cause(&mut self, c: usize) -> Result<String> { self.s.cause(self.h, c) }
    fn dad_map(&mut self, c: usize) -> Result<Option<String>> { self.s.dad_map(self.h, c) }
    fn dad_spectrum(&mut self, c: usize, a: f64, b: f64) -> Result<Option<String>> { self.s.dad_spectrum(self.h, c, a, b) }
    fn dad_wavelength(&mut self, c: usize, a: f64, b: f64) -> Result<Option<String>> { self.s.dad_wavelength(self.h, c, a, b) }
    fn dad_propose(&mut self, c: usize, a: f64, b: f64) -> Result<Option<String>> { self.s.dad_propose(self.h, c, a, b) }
    fn dad_data(&mut self, c: usize) -> Result<Option<Vec<u8>>> { self.s.dad_data(self.h, c) }
}

fn site(b: &[u8]) -> Box<dyn Reader> {
    let mut s = Sessions::default();
    let h = s.insert(mzlab_lettori::open_bare(set(b), &Limits::sito()).unwrap());
    Box::new(ExternalReader::new(ViaSession { s, h }).unwrap())
}

#[test]
fn the_matrix_has_the_wavelengths_and_the_absorbances_in_mau() {
    let mut l = open(&raw(3, true, false));
    let d = l.dad_data(0).unwrap().unwrap();
    assert_eq!((d.points(), d.channels()), (N, WAVELENGTHS));
    assert_eq!(d.wavelengths_nm, [210.0, 214.0, 218.0, 222.0, 226.0, 230.0]);
    for k in 0..N {
        assert_eq!(d.time_min[k], time(k));
        for (j, y) in d.spectrum_at(k).unwrap().iter().enumerate() {
            assert_eq!(*y, counts(k, j) as f32 / 1000.0);
        }
        let sum: i32 = (0..WAVELENGTHS).map(|j| counts(k, j)).sum();
        assert!((d.twc_mau[k] - f64::from(sum) / 1000.0).abs() < 1e-9);
    }
    // the detector is no mass spectrum
    assert_eq!(l.index(0).unwrap().len(), 3);
}

#[test]
fn the_total_is_the_first_uv_trace_and_the_channels_follow() {
    let mut l = open(&raw(3, true, true));
    let list = l.chromatograms(0).unwrap();
    let ids: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
    let channels = ["UV channel A", "UV channel B", "UV channel C"];
    assert_eq!(ids[..2], ["TIC", "DAD TWC"]);
    assert_eq!(ids[2..], channels);
    assert!(list[1..]
        .iter()
        .all(|c| c.tipo == ChromKind::Pda && c.unita == "mAU"));
    for (c, id) in channels.iter().enumerate() {
        let t = l.chromatogram(0, id).unwrap();
        assert_eq!(t.index, 2 + c);
        // at the sampling rate, the first after one interval, as msconvert gives them: not in the blocks of the index
        let even = t.time.iter().enumerate();
        assert!(
            t.time.len() == N
                && even.fold(true, |ok, (k, x)| ok && (x - time(k + 1)).abs() < 1e-12)
        );
        for (k, y) in t.intensity.iter().enumerate() {
            assert_eq!(*y, channel(k, c) / 1000.0);
        }
    }
    let twc = l.chromatogram(0, "DAD TWC").unwrap();
    assert_eq!((twc.index, twc.intensity.len()), (1, N));
}

#[test]
fn the_site_gives_what_the_app_gives() {
    let b = raw(3, true, true);
    let (mut a, mut s) = (open(&b), site(&b));
    assert_eq!(a.chromatograms(0).unwrap(), s.chromatograms(0).unwrap());
    let t = |l: &mut dyn Reader| l.chromatogram(0, "DAD TWC").map(|c| (c.time, c.intensity));
    assert_eq!(t(&mut *a).unwrap(), t(&mut *s).unwrap());
    let views = |l: &mut dyn Reader| {
        [
            l.dad_map(0).unwrap().unwrap(),
            l.dad_spectrum(0, 0.2, 0.3).unwrap().unwrap(),
            l.dad_wavelength(0, 214.0, 222.0).unwrap().unwrap(),
            l.dad_propose(0, 0.1, 0.5).unwrap().unwrap_or_default(),
        ]
    };
    assert_eq!(views(&mut *a), views(&mut *s));
    assert_eq!(a.dad_data(0).unwrap(), s.dad_data(0).unwrap());
    assert!(a.dad_data(0).unwrap().is_some());
}

#[test]
fn the_mzml_carries_the_spectra_and_reads_back_the_same() {
    let b = raw(3, true, true);
    let xml = Conversion {
        steps: Some(&[]),
        opz: Options {
            thread: 1,
            dad: true,
            ..Options::default()
        },
        ..Conversion::default()
    }
    .write(&mut *open(&b), 0, Vec::new(), &mut |_, _| {})
    .unwrap();
    mzlab_core::mzml_validate::check_written(&xml[..]).unwrap();
    let len = xml.len() as u64;
    let back = Mzml::new(xml, len).dad().unwrap().unwrap();
    let d = open(&b).dad_data(0).unwrap().unwrap();
    assert_eq!(back.matrix_mau, d.matrix_mau);
    assert_eq!(back.wavelengths_nm, d.wavelengths_nm);
}

#[test]
fn a_file_with_only_the_optical_detectors_opens() {
    for (pda, uv, first) in [(true, false, "DAD TWC"), (false, true, "UV channel A")] {
        let b = raw(0, pda, uv);
        let mut l = open(&b);
        assert!(l.index(0).unwrap().is_empty());
        assert_eq!(l.chromatograms(0).unwrap()[0].id, first);
        assert_eq!(l.dad_data(0).unwrap().is_some(), pda);
    }
}

#[test]
fn the_controllers_say_which_detector_they_are() {
    let b = raw(3, true, true);
    let r = RawFileReader::open(Cursor::new(&b)).unwrap();
    let kinds: Vec<_> = r
        .controllers(&mut Cursor::new(&b))
        .unwrap()
        .iter()
        .map(|c| c.controller_type)
        .collect();
    assert_eq!(
        kinds,
        [ControllerType::Ms, ControllerType::Pda, ControllerType::Uv]
    );
}

/// The place of the closing record of the first UV spectrum: its scale is the only `1e6` followed by the number of wavelengths.
fn closing_record(b: &[u8]) -> usize {
    let mut key = mzlab_rawsynth::COUNTS_PER_AU.to_le_bytes().to_vec();
    key.extend((WAVELENGTHS as u32).to_le_bytes());
    b.windows(key.len()).position(|w| w == key).unwrap() - 56
}

#[test]
fn a_damaged_field_is_said_and_the_rest_is_read() {
    let good = raw(3, true, false);
    assert!(!open(&good).method(0).unwrap().contains("UV 3D field"));
    let at = closing_record(&good);
    // more wavelengths than the file holds, a step of zero, a scale that is no number
    let cases: [(usize, Vec<u8>); 3] = [
        (64, u32::MAX.to_le_bytes().to_vec()),
        (32, 0f64.to_le_bytes().to_vec()),
        (56, f64::NAN.to_le_bytes().to_vec()),
    ];
    for (offset, value) in cases {
        let mut b = good.clone();
        b[at + offset..at + offset + value.len()].copy_from_slice(&value);
        let mut l = open(&b);
        assert!(l.dad_data(0).unwrap().is_none(), "{offset}");
        assert!(l.method(0).unwrap().contains("UV 3D field"), "{offset}");
        let lost = l.losses(0).unwrap();
        assert_eq!((lost.detectors, lost.cause), (1, DETECTOR_LOST), "{offset}");
        assert_eq!(l.index(0).unwrap().len(), 3);
        assert_eq!(l.chromatograms(0).unwrap().len(), 1);
    }
}

/// Every cut that takes a detector says so, in the app and in the site alike, and the scans stay (#7074).
#[test]
fn a_detector_cut_off_with_the_end_of_the_file_is_never_silent() {
    for (pda, uv) in [(true, false), (false, true), (true, true)] {
        let good = raw(3, pda, uv);
        let whole = open(&good).losses(0).unwrap();
        assert_eq!(whole, Losses::complete(3), "whole {pda} {uv}");
        let channels = open(&good).chromatograms(0).unwrap().len();
        let (mut cuts, mut lost) = (0, 0);
        for end in (good.len() / 3..good.len()).step_by(97) {
            let b = &good[..end];
            let Ok(mut a) = mzlab_lettori::open(set(b), &Limits::desktop()) else {
                continue;
            };
            let l = a.losses(0).unwrap();
            assert_eq!(l, a.losses(0).unwrap(), "asked twice: {end}");
            cuts += 1;
            // a run whose index is lost has no trace of any detector, and says so as a whole
            if a.chromatograms(0).unwrap().len() < channels && l.cause != NO_INDEX {
                assert!(l.detectors > 0 && l.partial(), "silent cut at {end}: {l:?}");
                lost += 1;
            }
            if l.cause == DETECTOR_LOST {
                assert_eq!((l.read, l.declared), (3, 3), "{end}");
                assert_eq!(a.index(0).unwrap().len(), 3);
                assert_eq!(site(b).losses(0).unwrap(), l, "site at {end}");
            }
        }
        assert!(cuts > 20 && lost > 20, "{cuts} cuts, {lost} with a loss");
    }
}

#[test]
fn a_changed_byte_of_the_field_never_panics() {
    let good = raw(1, true, true);
    let from = closing_record(&good) - 4 * WAVELENGTHS;
    for at in (from..good.len()).step_by(11) {
        let mut b = good.clone();
        b[at] = !b[at];
        if let Ok(mut l) = mzlab_lettori::open(set(&b), &Limits::desktop()) {
            let _ = l.chromatograms(0);
            let _ = l.dad_data(0);
        }
    }
}

/// The file of the browser test (`tests_e2e/e2e_mappa_pda_raw.py`): 20 MS scans and a band of absorbance at 1 min and 260 nm, 40 times by 21 wavelengths.
fn browser_file() -> Vec<u8> {
    let mut f = RawWriter::memory(66, "synthetic");
    common_thermo_multi_uv::ms_run(&mut f, 20);
    let times: Vec<f64> = (0..40).map(time).collect();
    // a triangle in time and in wavelength: whole numbers, so the bytes are the same on every computer
    let rows: Vec<Vec<i32>> = (0..40i32)
        .map(|k| {
            (0..21i32)
                .map(|j| 1000 * (10 - (k - 20).abs()).max(0) * (10 - (j - 12).abs()).max(0))
                .collect()
        })
        .collect();
    f.pda(&Pda {
        times: &times,
        nm: (200.0, 300.0, 5.0),
        rows: &rows,
    })
    .unwrap();
    f.bytes_with(None, Checksum::Right)
}

/// `MZLAB_WRITE_FIXTURE=1` writes the file again.
#[test]
fn the_file_of_the_browser_test_is_the_one_written_here() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/thermo_uv/uv_field.raw"
    );
    if std::env::var_os("MZLAB_WRITE_FIXTURE").is_some() {
        std::fs::write(path, browser_file()).unwrap();
    }
    assert!(std::fs::read(path).unwrap() == browser_file());
}
