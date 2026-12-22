//! The module `aperti` reads a gzip-compressed mzML (`x.mzML.gz`): plain and numpress arrays inside, and the hostile cases (docs/agenti/readers-open.md).
#![cfg(feature = "aperti")]

mod common;

use common::*;
use flate2::write::GzEncoder;
use flate2::Compression;
use mzlab_core::numpress::Np;
use mzlab_core::readers::Limits;
use std::io::Write;

fn gz(b: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

fn abre(
    name: &str,
    b: Vec<u8>,
    l: &Limits,
) -> Result<Box<dyn mzlab_core::readers::Reader>, &'static str> {
    mzlab_lettori::open(file_set(name, b), l).map_err(|e| e.key)
}

#[test]
fn an_mzml_gz_with_flat_arrays_returns_exact() {
    let scan = scans();
    let mut l = abre(
        "run.mzML.gz",
        gz(&mzml_di(&scan, Cod::Piano, None)),
        &Limits::sito(),
    )
    .unwrap();
    assert_eq!(l.samples()[0].scansioni, scan.len());
    for (k, x) in scan.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        assert_eq!(s.mz, x.mz, "scan {k}");
    }
    // the mzML written from it is a plain file the engine reads
    let out = written_mzml(&mut l);
    assert_eq!(
        mzlab_core::mzml::read(&out[..]).unwrap().spectra.len(),
        scan.len()
    );
}

#[test]
fn an_mzml_gz_with_numpress_opens() {
    let scan = scans();
    let cod = Cod::Np {
        intensities: Np::Slof,
        zlib: true,
    };
    let mut l = abre(
        "run.mzML.gz",
        gz(&mzml_di(&scan, cod, None)),
        &Limits::sito(),
    )
    .unwrap();
    assert_eq!(l.scan(0, 0).unwrap().mz.len(), scan[0].mz.len());
}

/// A download stopped midway: the spectra that inflated open, and `mancanti` counts those the run header declared and the cut took.
#[test]
fn a_truncated_gz_opens_with_the_spectra_it_has() {
    let scan = scans();
    let good = gz(&mzml_di(&scan, Cod::Piano, None));
    let mut whole = abre("a.mzML.gz", good.clone(), &Limits::sito()).unwrap();
    assert_eq!(whole.missing(0), 0);
    let mut l = abre(
        "a.mzML.gz",
        good[..good.len() * 3 / 4].to_vec(),
        &Limits::sito(),
    )
    .unwrap();
    let ha = l.samples()[0].scansioni;
    assert!(ha > 0 && ha < scan.len(), "{ha} of {}", scan.len());
    assert_eq!(ha + l.missing(0), scan.len());
    assert_eq!(l.scan(0, 0).unwrap().mz, scan[0].mz);
}

#[test]
fn hostile_cases_give_a_key() {
    let scan = scans();
    let good = gz(&mzml_di(&scan, Cod::Piano, None));
    let key = |name: &str, b: Vec<u8>, l: &Limits| abre(name, b, l).err();
    // cut before anything inflated: a damaged gzip, the key of the page's inflate (tests/gz_borders.rs)
    assert_eq!(
        key("a.mzML.gz", good[..12].to_vec(), &Limits::sito()),
        Some("err.file.zlib")
    );
    // not gzip at all, and gzip of something that is not an mzML
    assert_eq!(
        key("a.mzML.gz", b"<mzML></mzML>".to_vec(), &Limits::sito()),
        Some("err.file.notAccepted")
    );
    assert_eq!(
        key("a.mzML.gz", gz(b"hello world"), &Limits::sito()),
        Some("err.file.notAccepted")
    );
}

/// The app and the CLI inflate to disk: the byte limit of the memory no longer refuses a file the site opens, and the scans are those of the plain twin.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_gz_inflating_past_the_memory_limit_opens_with_the_scans_it_holds() {
    let scan = scans();
    let plain = mzml_di(&scan, Cod::Piano, None);
    let mut little = Limits::sito();
    // above one spectrum (still read in memory) and below the whole inflated file
    little.byte = plain.len() as u64 / 2;
    assert!(plain.len() as u64 > little.byte);
    let mut from_gz = abre("a.mzML.gz", gz(&plain), &little).unwrap();
    assert_eq!(from_gz.samples()[0].scansioni, scan.len());
    for (k, x) in scan.iter().enumerate() {
        // the plain twin is not a reader of the `aperti` module alone: the scans written into the file are the reference
        let a = from_gz.scan(0, k).unwrap();
        assert_eq!(a.mz, x.mz, "scan {k}");
    }
}

/// `x.mzXML.gz` in the app and the CLI (registry, `tutte`): the scans of the inflated mzXML, exactly. The site gunzips it into OPFS with `mzlab_core::gunzip` and gives the
/// `.mzXML` to the module, which is the same reader: the mzML both write is the same.
#[cfg(feature = "tutte")]
#[test]
fn an_mzxml_gz_opens_like_its_mzxml() {
    let flat = common::mzxml::mzxml(&common::mzxml::run(), common::mzxml::FLAT);
    let mut from_gz = abre("run.mzXML.gz", gz(&flat), &Limits::sito()).unwrap();
    let mut from_flat = abre("run.mzXML", flat.clone(), &Limits::sito()).unwrap();
    let n = from_flat.samples()[0].scansioni;
    assert!(n > 0);
    assert_eq!(from_gz.samples()[0].scansioni, n);
    assert_eq!(written_mzml(&mut from_gz), written_mzml(&mut from_flat));
    // the bytes the site writes into OPFS before the module reads them
    let mut g = mzlab_core::gunzip::Gunzip::new(u64::MAX);
    let mut site = Vec::new();
    for p in gz(&flat).chunks(333) {
        site.extend(g.push(p).unwrap());
    }
    site.extend(g.finish().unwrap().0);
    assert_eq!(site, flat);
}

/// Programs that sort by intensity, or add points at the end, write m/z out of order: every spectrum opens, in ascending m/z, each point with its
/// intensity, and none counts as damaged.
#[cfg(feature = "tutte")]
#[test]
fn points_out_of_order_are_sorted_and_never_a_damaged_scan() {
    fn turned<T: Clone>(v: &[T]) -> Vec<T> {
        let mut v = v.to_vec();
        v.rotate_left(1);
        v
    }
    let sound = scans();
    let mut mixed = scans();
    for x in &mut mixed {
        (x.mz, x.intensities) = (turned(&x.mz), turned(&x.intensities));
    }
    let (runs, mut runs_mixed) = (common::mzxml::run(), common::mzxml::run());
    for x in &mut runs_mixed {
        (x.mz, x.it) = (turned(&x.mz), turned(&x.it));
    }
    let xml = |r: &[common::mzxml::Sc]| common::mzxml::mzxml(r, common::mzxml::FLAT);
    for (name, a, b) in [
        (
            "run.mzML.gz",
            gz(&mzml_di(&sound, Cod::Piano, None)),
            gz(&mzml_di(&mixed, Cod::Piano, None)),
        ),
        ("run.mzXML", xml(&runs), xml(&runs_mixed)),
    ] {
        let mut a = abre(name, a, &Limits::sito()).unwrap();
        let mut b = abre(name, b, &Limits::sito()).unwrap();
        for k in 0..a.samples()[0].scansioni {
            let (x, y) = (a.scan(0, k).unwrap(), b.scan(0, k).unwrap());
            assert_eq!((x.mz, x.intensity), (y.mz, y.intensity), "{name} {k}");
        }
        assert!(!b.losses(0).unwrap().partial(), "{name}");
    }
}

/// An ion mobility frame holds the same m/z once for each mobility: such a spectrum is data, not a damaged scan.
#[cfg(feature = "tutte")]
#[test]
fn an_mz_repeated_many_times_is_data() {
    let mut scan = scans();
    for x in &mut scan {
        let first = x.mz[0];
        x.mz[..20].fill(first);
    }
    let mut r = common::mzxml::run();
    r[0].mz[..20].fill(100.5);
    let xml = common::mzxml::mzxml(&r, common::mzxml::FLAT);
    let packed = gz(&mzml_di(&scan, Cod::Piano, None));
    for (name, b, mz) in [
        ("run.mzML.gz", packed, &scan[0].mz),
        ("run.mzXML", xml, &r[0].mz),
    ] {
        let mut l = abre(name, b, &Limits::sito()).unwrap();
        assert_eq!(&l.scan(0, 0).unwrap().mz, mz, "{name}");
        assert!(!l.losses(0).unwrap().partial(), "{name}");
    }
}
