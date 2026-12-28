#![cfg(feature = "thermo")]
//! Guard against `RawReader::scan_profile` silently returning vendor centroids when a Thermo `.raw` scan has no profile data (`#4932`):
//! centroid-only scans return `Ok(None)` natively (`open`) and in the browser reader (`open_bare`), so `Peaks::Profilo` (`err.conv.noProfile`)
//! and `Peaks::Mzlab` (`err.conv.mzlabNoProfile`) refuse instead of mislabelling vendor centroids, while mixed runs keep their centroid MS2 as they are.
#![allow(clippy::indexing_slicing)]

use mzlab_core::mzml::{self, Item};
use mzlab_core::readers::{damages_one, FileSet, Limits, Member, Reader};
use mzlab_core::readers_mzml::{Conversion, Peaks};
use mzlab_core::Result;
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

mod common_thermo_hr;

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
}

fn synth_bytes(tag: &str, args: &[&str]) -> Vec<u8> {
    let d = common_thermo_hr::folder(tag);
    let f = d.join("in.raw");
    common_thermo_hr::generate(&f, args);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    b
}

fn file_set(b: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "in.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    }
}

fn convert(l: &mut dyn Reader, peaks: Peaks) -> Result<Vec<u8>> {
    Conversion {
        peaks,
        ..Conversion::default()
    }
    .write(l, 0, Vec::new(), &mut |_, _| {})
}

#[test]
fn centroid_only_raw_returns_none_from_scan_profile_and_refuses_profile_and_mzlab() {
    let b = synth_bytes(
        "cent_only",
        &[
            "--scans",
            "12",
            "--peaks",
            "20",
            "--ms2-peaks",
            "12",
            "--all-ms2",
            "--seed",
            "13",
        ],
    );
    let mut direct = mzlab_lettori::open(file_set(&b), &Limits::desktop()).expect("open");
    let mut bare = mzlab_lettori::open_bare(file_set(&b), &Limits::sito()).expect("open_bare");
    for k in 0..12 {
        assert!(!direct.scan(0, k).unwrap().profile, "scan {k}");
        assert!(direct.scan_profile(0, k).unwrap().is_none(), "direct {k}");
        assert!(bare.scan_profile(0, k).unwrap().is_none(), "bare {k}");
    }
    assert_eq!(
        convert(&mut *direct, Peaks::Profilo).unwrap_err().key,
        "err.conv.noProfile"
    );
    assert_eq!(
        convert(&mut *bare, Peaks::Profilo).unwrap_err().key,
        "err.conv.noProfile"
    );
    assert_eq!(
        convert(&mut *direct, Peaks::Mzlab).unwrap_err().key,
        "err.conv.mzlabNoProfile"
    );
    // Native and WASM ExternalReader produce identical bytes for Peaks::File
    let mut s = Sessions::default();
    let h = s.insert(mzlab_lettori::open_bare(file_set(&b), &Limits::sito()).unwrap());
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    assert_eq!(
        convert(&mut *bare, Peaks::File).unwrap(),
        convert(&mut ext, Peaks::File).unwrap()
    );
}

#[test]
fn mixed_profile_ms1_and_centroid_ms2_behaves_consistently_for_profile_and_mzlab() {
    let b = synth_bytes(
        "mixed_prof",
        &[
            "--scans",
            "12",
            "--peaks",
            "25",
            "--ms2",
            "2",
            "--ms2-peaks",
            "12",
            "--seed",
            "14",
        ],
    );
    let mut direct = mzlab_lettori::open(file_set(&b), &Limits::desktop()).expect("open");
    let mut bare = mzlab_lettori::open_bare(file_set(&b), &Limits::sito()).expect("open_bare");
    for k in 0..12 {
        if k % 3 == 0 {
            let cent = direct.scan(0, k).unwrap();
            let prof = direct.scan_profile(0, k).unwrap().expect("MS1 profile");
            assert!(prof.profile && prof.mz.len() > cent.mz.len(), "MS1 {k}");
            let bprof = bare.scan_profile(0, k).unwrap().expect("bare MS1 profile");
            assert_eq!((prof.profile, &prof.mz), (bprof.profile, &bprof.mz));
        } else {
            assert!(direct.scan_profile(0, k).unwrap().is_none(), "MS2 {k}");
            assert!(bare.scan_profile(0, k).unwrap().is_none(), "bare MS2 {k}");
        }
    }
    let out = convert(&mut *direct, Peaks::Profilo).unwrap();
    assert_eq!(out, convert(&mut *bare, Peaks::Profilo).unwrap());
    let mut kinds = Vec::new();
    mzml::parse(out.as_slice(), |i| {
        if let Item::Spectrum(s) = i {
            kinds.push(s.profile);
        }
    })
    .unwrap();
    let want: Vec<bool> = (0..12).map(|k| k % 3 == 0).collect();
    assert_eq!(
        kinds, want,
        "the profile of the surveys, the MS2 as they are"
    );

    let out = convert(&mut *direct, Peaks::Mzlab).unwrap();
    let text = String::from_utf8(out.clone()).unwrap();
    assert!(text.contains("MS:1000035") && text.contains("mzLab centroids"));
    let mut spectra = Vec::new();
    mzml::parse(out.as_slice(), |i| {
        if let Item::Spectrum(s) = i {
            spectra.push(s);
        }
    })
    .unwrap();
    assert_eq!(spectra.len(), 12);
    for (k, sp) in spectra.iter().enumerate() {
        assert!(!sp.profile, "spectrum {k}");
        if k % 3 != 0 {
            assert_eq!(sp.mz, direct.scan(0, k).unwrap().mz, "MS2 {k} untouched");
        }
    }

    let mut s = Sessions::default();
    let h = s.insert(mzlab_lettori::open_bare(file_set(&b), &Limits::sito()).unwrap());
    let mut ext = ExternalReader::new(ViaSession { s, h }).unwrap();
    assert_eq!(
        convert(&mut *bare, Peaks::File).unwrap(),
        convert(&mut ext, Peaks::File).unwrap()
    );
}

fn corrupt_scan_entry(raw: &[u8], scan_idx: usize) -> Vec<u8> {
    let mut out = raw.to_vec();
    let idx_addr = opentfraw::RawFileReader::open(std::io::Cursor::new(raw))
        .unwrap()
        .run_header
        .scan_index_addr as usize;
    let base = idx_addr + scan_idx * 88;
    let past_eof = (out.len() as u64).saturating_add(0x10_0000);
    out[base..base + 4].copy_from_slice(&0x7fff_0000u32.to_le_bytes());
    out[base + 72..base + 80].copy_from_slice(&past_eof.to_le_bytes());
    out
}

fn parse_mzml(xml: &[u8]) -> Vec<mzlab_core::mzml::Spectrum> {
    let mut spectra = Vec::new();
    mzml::parse(xml, |it| {
        if let Item::Spectrum(s) = it {
            spectra.push(s);
        }
    })
    .unwrap();
    spectra
}

#[test]
fn damaged_profile_scan_is_recovered_and_counted_once() {
    let b = synth_bytes(
        "dmg_prof",
        &["--scans", "8", "--peaks", "20", "--seed", "15"],
    );
    let damaged = corrupt_scan_entry(&b, 1);

    let mut direct = mzlab_lettori::open(file_set(&damaged), &Limits::desktop()).unwrap();
    let e = direct.scan_profile(0, 1).unwrap_err();
    assert!(damages_one(&e), "expected err.file.*: {}", e.key);
    let _ = direct.scan_data(0, 1).unwrap();
    let sp_prof = parse_mzml(&convert(&mut *direct, Peaks::Profilo).unwrap());
    assert_eq!(sp_prof.len(), 8);
    assert!(sp_prof[1].mz.is_empty());
    assert!(sp_prof[0].profile && !sp_prof[0].mz.is_empty());
    assert_eq!(direct.losses(0).unwrap().read, 7);

    let mut bare = mzlab_lettori::open_bare(file_set(&damaged), &Limits::sito()).unwrap();
    assert_eq!(
        parse_mzml(&convert(&mut *bare, Peaks::Profilo).unwrap()).len(),
        8
    );
    assert_eq!(bare.losses(0).unwrap().read, 7);

    let mut mzlab_r = mzlab_lettori::open(file_set(&damaged), &Limits::desktop()).unwrap();
    assert_eq!(
        parse_mzml(&convert(&mut *mzlab_r, Peaks::Mzlab).unwrap()).len(),
        8
    );
    assert_eq!(mzlab_r.losses(0).unwrap().read, 7);
}

#[test]
fn centroid_raw_with_damaged_scan_still_refuses_profile_and_mzlab() {
    let b = synth_bytes(
        "dmg_cent",
        &[
            "--scans",
            "8",
            "--peaks",
            "15",
            "--ms2-peaks",
            "10",
            "--all-ms2",
            "--seed",
            "16",
        ],
    );
    let damaged = corrupt_scan_entry(&b, 0);
    let mut r1 = mzlab_lettori::open(file_set(&damaged), &Limits::desktop()).unwrap();
    assert_eq!(
        convert(&mut *r1, Peaks::Profilo).unwrap_err().key,
        "err.conv.noProfile"
    );
    let mut r2 = mzlab_lettori::open(file_set(&damaged), &Limits::desktop()).unwrap();
    assert_eq!(
        convert(&mut *r2, Peaks::Mzlab).unwrap_err().key,
        "err.conv.mzlabNoProfile"
    );
}
