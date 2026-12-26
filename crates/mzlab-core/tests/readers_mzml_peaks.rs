//! `Picchi` of the mzML conversion on a fake reader with a gaussian profile at known centres: `Mzlab` gives the centres, `Profilo` the profile points,
//! `File` the centroids of the file. A reader that keeps the maker's centroids and the profile apart (as the Thermo one does): `Mzlab` reduces the
//! profile, never copies the maker's centroids; a file with only centroids refuses `Mzlab` (review H4-B).

use mzlab_core::error::{Error, Result};
use mzlab_core::mzml::{self, Chromatogram, Item, Spectrum};
use mzlab_core::readers::{ChromatogramEntry, Field, Format, Reader, Sample, ScanEntry};
use mzlab_core::readers_mzml::{Conversion, Peaks};

const CENTRI: [f64; 3] = [101.0, 102.5, 104.0];

struct Finto {
    campioni: Vec<Sample>,
    indice: Vec<ScanEntry>,
    profilo_ok: bool,
    /// Scans before this index have centroids only; scans from it onward keep profile points.
    profile_from: usize,
    /// When set, only this exact scan index keeps profile points (overrides `profile_from`).
    profile_at: Option<usize>,
    /// If true, `scan_profile` violates the contract by returning a centroid spectrum when `profilo_ok` is false (verifies `profile_of` defense-in-depth).
    fake_profile: bool,
    /// The scans are the maker's centroids (0.01 Da off the true centres) and the profile is only in `scan_profile`.
    doppio: bool,
}

fn finto_n(n: usize, profilo_ok: bool) -> Finto {
    Finto {
        campioni: vec![Sample {
            id: 0,
            name: "a".into(),
            scansioni: n,
            size: None,
        }],
        indice: (0..n)
            .map(|k| ScanEntry {
                id: k.to_string(),
                rt: k as f64,
                livello: 1,
                polarita: 1,
                tic: 0.0,
                base_peak: None,
                filtro: String::new(),
                precursore: None,
                position: None,
            })
            .collect(),
        profilo_ok,
        profile_from: 0,
        profile_at: None,
        fake_profile: false,
        doppio: false,
    }
}

fn finto(profilo_ok: bool) -> Finto {
    finto_n(5, profilo_ok)
}

fn thermo_like() -> Finto {
    Finto {
        doppio: true,
        ..finto(true)
    }
}

/// The maker's centroids of the double reader: the centres moved by 0.01 Da (about 100 ppm), so that a copy of them shows.
fn centroid_maker(k: usize) -> Spectrum {
    let mut s = spettro(k, false);
    s.mz.iter_mut().for_each(|m| *m += 0.01);
    s
}

fn spettro(k: usize, profile: bool) -> Spectrum {
    let (mz, y): (Vec<f64>, Vec<f64>) = if profile {
        (0..400)
            .map(|i| {
                let m = 100.0 + f64::from(i) * 0.01;
                let g = |c: f64| 1000.0 * (-((m - c) / 0.2).powi(2)).exp();
                (m, CENTRI.iter().map(|&c| g(c)).sum::<f64>())
            })
            .unzip()
    } else {
        (CENTRI.to_vec(), vec![1000.0, 900.0, 800.0])
    };
    Spectrum {
        index: k,
        level: 1,
        rt: k as f64,
        polarity: 1,
        profile,
        mz,
        intensity: y.iter().map(|&v| v as f32).collect(),
        ..Spectrum::default()
    }
}

impl Finto {
    fn has_profile_at(&self, k: usize) -> bool {
        self.profilo_ok && self.profile_at.map_or(k >= self.profile_from, |at| k == at)
    }
}

impl Reader for Finto {
    fn format(&self) -> Format {
        Format::Altro("finto")
    }
    fn samples(&self) -> &[Sample] {
        &self.campioni
    }
    fn index(&mut self, _c: usize) -> Result<&[ScanEntry]> {
        Ok(&self.indice)
    }
    // The scans as the reader gives them: profile, or the centroids of the maker when no profile exists.
    fn scan(&mut self, _c: usize, k: usize) -> Result<Spectrum> {
        if self.doppio || !self.has_profile_at(k) {
            return Ok(if self.doppio {
                centroid_maker(k)
            } else {
                spettro(k, false)
            });
        }
        Ok(spettro(k, true))
    }
    fn scan_profile(&mut self, _c: usize, k: usize) -> Result<Option<Spectrum>> {
        if self.has_profile_at(k) {
            return Ok(Some(spettro(k, true)));
        }
        Ok(self.fake_profile.then(|| centroid_maker(k)))
    }
    fn scan_header(&mut self, _c: usize, _k: usize) -> Result<Vec<Field>> {
        Ok(Vec::new())
    }
    fn chromatograms(&mut self, _c: usize) -> Result<Vec<ChromatogramEntry>> {
        Ok(Vec::new())
    }
    fn chromatogram(&mut self, _c: usize, _id: &str) -> Result<Chromatogram> {
        Err(Error::new("err.test"))
    }
    fn method(&mut self, _c: usize) -> Result<String> {
        Ok(String::new())
    }
}

fn convert(l: &mut Finto, peaks: Peaks) -> Result<(String, Vec<Spectrum>)> {
    let conv = Conversion {
        peaks,
        ..Conversion::default()
    };
    let bytes = conv.write(l, 0, Vec::new(), &mut |_, _| {})?;
    let mut v = Vec::new();
    mzml::parse(bytes.as_slice(), |i| {
        if let Item::Spectrum(s) = i {
            v.push(s);
        }
    })?;
    Ok((String::from_utf8(bytes).unwrap(), v))
}

#[test]
fn lettori_mzml_picchi_mzlab_gives_the_centres_within_half_a_ppm() {
    let (doc, spettri) = convert(&mut finto(true), Peaks::Mzlab).unwrap();
    assert!(doc.contains("MS:1000035") && !doc.contains("MS:1000128"));
    assert!(doc.contains("mzLab centroids"));
    // the width is written with what it rests on: measured on the peaks of the scans, or the fallback
    assert!(
        doc.contains("w_basis=measured on ") || doc.contains("w_basis=fallback"),
        "{doc}"
    );
    assert_eq!(spettri.len(), 5);
    for s in &spettri {
        assert_eq!(s.mz.len(), CENTRI.len(), "scan {}", s.index);
        for (m, c) in s.mz.iter().zip(CENTRI) {
            assert!((m - c).abs() / c * 1e6 < 0.5, "{m} vs {c}");
        }
    }
}

#[test]
fn lettori_mzml_picchi_profilo_gives_the_profile_points() {
    let (doc, spettri) = convert(&mut finto(true), Peaks::Profilo).unwrap();
    assert!(doc.contains("MS:1000128") && !doc.contains("MS:1000035"));
    assert!(spettri.iter().all(|s| s.profile && s.mz.len() == 400));
    let e = convert(&mut finto(false), Peaks::Profilo).unwrap_err();
    assert_eq!(e.key, "err.conv.noProfile");
}

#[test]
fn lettori_mzml_picchi_file_keeps_the_scans_of_the_reader() {
    let (doc, spettri) = convert(&mut finto(true), Peaks::File).unwrap();
    assert!(doc.contains("MS:1000128") && !doc.contains("MS:1000035"));
    assert!(spettri.iter().all(|s| s.mz.len() == 400));
}

#[test]
fn mzlab_reduces_the_profile_of_a_reader_that_keeps_the_maker_centroids_apart() {
    let (doc, spettri) = convert(&mut thermo_like(), Peaks::Mzlab).unwrap();
    assert!(doc.contains("MS:1000035") && doc.contains("mzLab centroids"));
    assert_eq!(spettri.len(), 5);
    for s in &spettri {
        assert!(!s.profile);
        assert_eq!(s.mz.len(), CENTRI.len(), "scan {}", s.index);
        for (m, c) in s.mz.iter().zip(CENTRI) {
            assert!(
                (m - c).abs() / c * 1e6 < 0.5,
                "{m} vs {c}: the maker's centroids were copied"
            );
        }
    }
    // `File` keeps the maker's centroids: the two outputs differ
    let (_, file) = convert(&mut thermo_like(), Peaks::File).unwrap();
    assert!((file[0].mz[0] - (CENTRI[0] + 0.01)).abs() < 1e-9);
}

#[test]
fn mzlab_on_a_file_with_only_centroids_refuses() {
    let e = convert(&mut finto(false), Peaks::Mzlab).unwrap_err();
    assert_eq!(e.key, "err.conv.mzlabNoProfile");
}

#[test]
fn mixed_profile_and_centroid_run_with_centroid_scan_0_succeeds_for_mzlab() {
    let mut mixed = Finto {
        profile_from: 1,
        ..thermo_like()
    };
    let (doc, spettri) = convert(&mut mixed, Peaks::Mzlab).unwrap();
    assert!(doc.contains("MS:1000035") && doc.contains("mzLab centroids"));
    assert!((spettri[0].mz[0] - (CENTRI[0] + 0.01)).abs() < 1e-9);
    for s in &spettri[1..] {
        for (m, c) in s.mz.iter().zip(CENTRI) {
            assert!(
                (m - c).abs() / c * 1e6 < 0.5,
                "scan {}: {m} vs {c}",
                s.index
            );
        }
    }
}

#[test]
fn non_profile_scan_profile_fallback_is_rejected_everywhere() {
    let mut bad = Finto {
        fake_profile: true,
        doppio: true,
        ..finto(false)
    };
    assert_eq!(
        convert(&mut bad, Peaks::Mzlab).unwrap_err().key,
        "err.conv.mzlabNoProfile"
    );
    assert_eq!(
        convert(&mut bad, Peaks::Profilo).unwrap_err().key,
        "err.conv.noProfile"
    );
}

#[test]
fn mzlab_finds_profile_at_unprobed_tail_or_odd_index() {
    let mut tail = Finto {
        doppio: true,
        profile_from: 64,
        ..finto_n(65, true)
    };
    let (doc, spettri) = convert(&mut tail, Peaks::Mzlab).unwrap();
    assert!(doc.contains("MS:1000035") && doc.contains("mzLab centroids"));
    assert!((spettri[64].mz[0] - CENTRI[0]).abs() / CENTRI[0] * 1e6 < 0.5);

    let mut odd = Finto {
        doppio: true,
        profile_at: Some(1),
        ..finto_n(128, true)
    };
    let (_, odd_sp) = convert(&mut odd, Peaks::Mzlab).unwrap();
    assert!((odd_sp[1].mz[0] - CENTRI[0]).abs() / CENTRI[0] * 1e6 < 0.5);
    assert!((odd_sp[0].mz[0] - (CENTRI[0] + 0.01)).abs() < 1e-9);
}

/// A run with profile surveys and centroid product scans (#8591): the profile where there is one, the other scans as they are, both named in the file.
#[test]
fn a_mixed_run_keeps_the_scans_without_a_profile() {
    for from in [0, 1, 4, 64] {
        let mut l = Finto {
            doppio: true,
            profile_from: from,
            ..finto_n(65, true)
        };
        let (doc, spettri) = convert(&mut l, Peaks::Profilo).unwrap();
        let content = &doc[..doc.find("</fileContent>").unwrap()];
        assert!(content.contains("MS:1000128"), "from {from}");
        assert_eq!(content.contains("MS:1000127"), from > 0, "from {from}");
        assert_eq!(spettri.len(), 65);
        for (k, s) in spettri.iter().enumerate() {
            let want = if k < from {
                centroid_maker(k)
            } else {
                spettro(k, true)
            };
            assert_eq!((s.profile, &s.mz), (want.profile, &want.mz), "scan {k}");
        }
    }
}

#[test]
fn the_source_gives_the_profile_a_reader_keeps_apart() {
    use mzlab_core::idxread::Scan;
    use mzlab_core::source::{ReaderSource, Scansioni};
    let sc = Scan {
        k: Some(1),
        ..Scan::default()
    };
    let mut thermo = thermo_like();
    let apart = ReaderSource {
        l: &mut thermo,
        c: 0,
    }
    .profile_points(&sc)
    .unwrap()
    .expect("the profile");
    assert!(apart.0.len() > CENTRI.len() && apart.0.len() == apart.1.len());
    // the peaks of the scan stay the maker's centroids
    let mut thermo = thermo_like();
    let (mz, _) = ReaderSource {
        l: &mut thermo,
        c: 0,
    }
    .spettro(&sc)
    .unwrap();
    assert_eq!(mz.len(), CENTRI.len());
    // a reader without profile of its own gives none
    let mut plain = finto(false);
    assert!(ReaderSource {
        l: &mut plain,
        c: 0
    }
    .profile_points(&sc)
    .unwrap()
    .is_none());
}
