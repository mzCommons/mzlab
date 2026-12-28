//! FT-ICR runs whose spectra are in `.mcf` containers (docs/agenti/bruker-mcf.md), on runs made in the test. Invented numbers only.
#![cfg(feature = "brukerflex")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_baf;
#[cfg(feature = "tutte")]
mod common_ftms;
mod common_mcf;
mod common_sqlite;

use common_mcf::icr::{image, mz, run, Shot, LINE, PEAK};
use mzlab_core::error::Error;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, TRUNCATED};
use reader_text::mzml;

type Members = Vec<(String, Vec<u8>)>;

fn try_open(m: &Members) -> Result<Box<dyn Reader>, Error> {
    let member = |(name, b): &(String, Vec<u8>)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    };
    let members = m.iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::desktop())
}

fn open(m: &Members) -> Box<dyn Reader> {
    try_open(m).unwrap()
}

#[test]
fn an_image_is_a_spectrum_for_each_pixel_in_the_order_of_time() {
    let mut l = open(&run("img.d", &image()));
    assert_eq!((l.format().id(), l.missing(0)), ("bruker-mcf", 0));
    assert_eq!(l.samples()[0].name, "img.d");
    let ix = l.index(0).unwrap().to_vec();
    let times: Vec<f64> = ix.iter().map(|e| e.rt).collect();
    assert_eq!(times, [0.05, 0.25, 0.5]);
    assert_eq!(ix[0].id, "uuid=00000a01-0000-0000-feff-ffffffffffff");
    assert_eq!(ix[0].filtro, "FTICR MS");
    assert_eq!((ix[0].livello, ix[0].polarita), (1, -1));
    assert_eq!((ix[0].tic, ix[0].base_peak), (5100.5, Some(5100.5)));

    // the ion with a zero on each side: the long stretches of zeros are left out
    let s = l.scan(0, 0).unwrap();
    assert!(
        s.profile && s.mz.is_sorted() && s.mz.len() < 10,
        "{:?}",
        s.mz
    );
    let k = s.intensity.iter().position(|&y| y == 5000.25).unwrap();
    assert!((s.mz[k] / mz(PEAK as f64) - 1.0).abs() < 1e-14);
    assert_eq!((s.intensity[k - 1], s.intensity[k + 1]), (700.5, 1650.0));
    let h = l.scan_header(0, 0).unwrap();
    let field = |n: &str| h.iter().find(|x| x.name == n).map(|x| x.valore.as_str());
    assert_eq!(
        (field("PATCHNO"), field("NumLaserShots")),
        (Some("R00X012Y034"), Some("20"))
    );
}

#[test]
fn the_mzml_says_the_instrument_the_place_and_the_files() {
    let mut l = open(&run("img.d", &image()));
    let text = mzml(l.as_mut());
    for want in [
        "accession=\"MS:1002302\" name=\"Bruker Container format\"",
        "accession=\"MS:1001548\" name=\"Bruker Daltonics solarix series",
        "accession=\"MS:1000079\"",
        "accession=\"MS:1000075\"",
        "accession=\"MS:1000129\"",
        "name=\"img.d/Storage.mcf_idx\"",
        "name=\"spot\" value=\"R00X012Y034\"",
        "name=\"IMS:1000050 position x\" value=\"12\"",
        "value=\"1234.007\"",
        "startTimeStamp=\"2031-02-03T04:05:06",
    ] {
        assert!(text.contains(want), "{want}");
    }
    // the empty signal is not a source
    assert_eq!(text.matches("<sourceFile ").count(), 5);
    let doc = l.method(0).unwrap();
    assert!(doc.contains("ftmsControl") && !doc.contains("masslistarray"));
}

#[test]
fn a_run_of_lines_alone_and_one_without_its_calibrations() {
    let mut s = Shot::new("R00X001Y001", 1.0);
    s.profile = false;
    let mut l = open(&run("x.d", &[s.clone()]));
    let p = l.scan(0, 0).unwrap();
    assert!(!p.profile && p.intensity == [5100.5]);
    assert!((p.mz[0] / mz(LINE) - 1.0).abs() < 1e-14);

    // the parameters repeat the constants
    s.calibrated = false;
    let again = open(&run("x.d", &[s])).scan(0, 0).unwrap();
    assert_eq!(again.mz, p.mz);
}

#[test]
fn a_fragment_spectrum_has_its_precursor() {
    let mut s = Shot::new("R00X001Y001", 1.0);
    s.ion = Some(655.5);
    let mut l = open(&run("x.d", &[s]));
    let e = l.index(0).unwrap()[0].clone();
    assert_eq!((e.livello, e.precursore), (2, Some(655.5)));
    assert_eq!(e.filtro, "FTICR MS2 655.5000");
}

#[test]
fn a_cut_container_is_counted_and_damage_is_never_silent() {
    let mut m = run("img.d", &image());
    let k = m.iter().position(|x| x.0.ends_with("_1.mcf")).unwrap();
    // the profile of the last pixel is before its lines
    let n = m[k].1.len();
    m[k].1.truncate(n - 200);
    via_session::loses_the_same(|| open(&m));
    let mut l = open(&m);
    let loss = l.losses(0).unwrap();
    assert_eq!((loss.declared, loss.read, loss.cause), (3, 2, TRUNCATED));
    m[k].1.truncate(400);
    assert!(try_open(&m).is_err());

    let mut s = Shot::new("R00X001Y001", 1.0);
    // a profile that is not what the file declares
    s.most = Some(4999.0);
    let e = open(&run("x.d", &[s.clone()])).scan(0, 0).err().unwrap();
    assert_eq!(e.key, "err.file.brukerDamaged");
    // a calibration of an unknown kind: no mass is guessed
    (s.most, s.mode) = (None, 7);
    let e = open(&run("x.d", &[s])).scan(0, 0).err().unwrap();
    assert_eq!(e.key, "err.file.brukerDamaged");

    let mut m = run("img.d", &image());
    m.retain(|x| !x.0.ends_with("_2.mcf"));
    assert_eq!(try_open(&m).err().unwrap().key, "err.file.brukerNoBin");
}

/// `analysis.baf` or a signal with its method is the run; the containers are read when there is neither.
#[test]
#[cfg(feature = "tutte")]
fn the_signal_with_its_method_comes_before_the_containers() {
    let id = |m: &Members| open(m).format().id().to_string();
    let mut m = run("x.d", &image());
    let signal = common_ftms::folder("x.d", 2);
    let method = |x: &&(String, Vec<u8>)| x.0.ends_with(".method");
    // the empty `ser` of an imaging run has its method too
    m.extend(signal.iter().filter(method).cloned());
    assert_eq!(id(&m), "bruker-mcf");
    m.retain(|x| !x.0.ends_with("/ser"));
    assert_eq!(id(&m), "bruker-mcf");
    m.extend(signal.into_iter().filter(|x| x.0.ends_with("/ser")));
    assert_eq!(id(&m), "bruker-ftms");
}

/// Whatever byte is wrong, the reader answers: every value it gives is finite and in order, or an error says what is damaged.
#[test]
fn a_changed_byte_never_stops_the_program() {
    let whole = run("x.d", &image()[..1]);
    for k in 0..whole.len() {
        let n = whole[k].1.len();
        for at in (0..n).step_by((n / 200).max(1)) {
            for new in [0x00, 0xFF, whole[k].1[at] ^ 0x10] {
                let mut m = whole.clone();
                m[k].1[at] = new;
                let Ok(mut l) = try_open(&m) else { continue };
                let _ = l.method(0);
                for j in 0..l.index(0).map_or(0, |ix| ix.len()) {
                    if let Ok(s) = l.scan(0, j) {
                        assert!(s.mz.is_sorted() && s.mz.iter().all(|v| v.is_finite()));
                        assert!(s.intensity.iter().all(|v| v.is_finite()));
                    }
                }
            }
        }
    }
}
