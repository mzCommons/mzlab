//! The reader of the Bruker flex series (docs/agenti/bruker-flex.md) on samples made in the test: MS and LIFT spectra, damaged and missing files, what is not flex.
//! Invented numbers only.
#![cfg(feature = "brukerflex")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_flex;

use common_flex::*;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED};
use reader_text::mzml;

type Members = Vec<(String, Vec<u8>)>;

fn fileset(m: &Members) -> FileSet {
    let member = |(name, b): &(String, Vec<u8>)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    };
    FileSet {
        members: m.iter().map(member).collect(),
    }
}

fn open(m: &Members) -> Box<dyn Reader> {
    mzlab_lettori::open(fileset(m), &Limits::desktop()).unwrap()
}

#[test]
fn a_sample_is_every_spectrum_below_it_in_the_order_of_time() {
    let mut l = open(&sample("plate/mix", &plate()));
    assert_eq!(l.format().id(), "bruker-flex");
    assert_eq!(l.samples()[0].name, "plate/mix");
    let ix = l.index(0).unwrap().to_vec();
    let of = |k: usize| (ix[k].livello, ix[k].filtro.as_str(), ix[k].precursore);
    assert_eq!(of(0), (1, "TOF MS reflector [0_B1/1/1SRef]", None));
    assert_eq!(of(1), (1, "TOF MS reflector [0_B2/1/1SRef]", None));
    assert_eq!(of(2), (1, "TOF MS linear [0_A10/1/1SLin]", None));
    let lift = "TOF MS2 650.5000 LIFT [0_B2/1/650.5.LIFT/1SRef]";
    assert_eq!(of(3), (2, lift, Some(650.5)));
    assert_eq!(
        (ix[0].id.as_str(), ix[3].id.as_str()),
        ("file=SRC1", "file=SRC4")
    );
    assert_eq!((ix[0].rt, ix[3].rt), (0.0, 0.5));
    assert_eq!(
        (ix[0].tic, ix[0].base_peak, ix[0].polarita),
        (1372.0, Some(900.0), 1)
    );

    // every sample of the digitizer, little and big endian
    let (a, b) = (l.scan(0, 0).unwrap(), l.scan(0, 1).unwrap());
    assert_eq!(
        (a.mz.len(), a.intensity[50], a.profile),
        (1500, 900.0, true)
    );
    assert!((a.mz[50] - 1600.0).abs() < 1e-9);
    assert_eq!((&a.mz, &a.intensity), (&b.mz, &b.intensity));
    let c = l.scan(0, 2).unwrap();
    assert!((c.mz[50] - 1599.66).abs() < 1e-9);
    let d = l.scan(0, 3).unwrap();
    assert!((d.mz[6210] - 400.0).abs() < 1e-9 && d.intensity[6210] == 700.0);

    // the trace is of the MS spectra
    let t = l.chromatogram(0, "TIC").unwrap();
    assert_eq!(t.intensity, [1372.0; 3]);
    let field = |f: &[mzlab_core::readers::Field], n: &str| {
        f.iter().find(|x| x.name == n).map(|x| x.valore.clone())
    };
    let h = l.scan_header(0, 0).unwrap();
    assert_eq!(field(&h, "CMT1").as_deref(), Some("caf\u{e9}"));
    assert_eq!((field(&h, "NTBCal"), field(&h, "D")), (None, None));
}

#[test]
fn the_mzml_says_what_the_files_say() {
    let t = mzml(open(&sample("mix", &plate())).as_mut());
    for want in [
        "accession=\"MS:1001534\" name=\"Bruker Daltonics flex series\"",
        "ultraflex TOF/TOF",
        "accession=\"MS:1000825\" name=\"Bruker FID format\"",
        "accession=\"MS:1000540\" name=\"FlexControl\"",
        "version=\"9.8.7\"",
        "<sourceFile id=\"SRC1\" name=\"mix/0_B1/1/1SRef/fid\"",
        "<sourceFile id=\"SRC5\" name=\"mix/0_B1/1/1SRef/acqus\"",
        "accession=\"MS:1002000\" name=\"LIFT\"",
        "name=\"selected ion m/z\" value=\"650.5\"",
        "name=\"laser shots\" value=\"250\"",
        "startTimeStamp=\"2031-02-03T0",
    ] {
        assert!(t.contains(want), "{want}");
    }
    assert_eq!(t.matches("name=\"profile spectrum\"").count(), 4);
}

#[test]
fn the_method_marks_who_and_where() {
    let doc = open(&sample("mix", &plate())).method(0).unwrap();
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let field = |n: &str| {
        let f = v["fields"].as_array().unwrap();
        f.iter().find(|x| x["key"] == n).unwrap().clone()
    };
    assert_eq!(field("OpId")["identity"], true);
    assert_eq!(field("ACQMETH")["identity"], true);
    assert_eq!(field("NoSHOTS")["value"], "250");
    let rules = "LIFT, TOF, TOF with the high-precision correction";
    assert_eq!(field("m/z calibration")["value"], rules);
    assert!(v.get("warnings").is_none());

    let mut odd = Shot::ms("0_B1/1/1SRef", 1).with("SPType", "1");
    odd.calibrator = "V9.0CCalibrator 77 1".into();
    let doc = open(&sample("mix", &[odd])).method(0).unwrap();
    assert!(doc.contains("calibrator 77 is not known") && doc.contains("SPType 1 is not known"));
}

#[test]
fn a_damaged_spectrum_is_counted_and_the_others_are_read() {
    let mut m = sample("mix", &plate());
    // the fid of the first spectrum in time is cut, the parameters of the second are not there
    let at = |m: &Members, n: &str| m.iter().position(|x| x.0 == n).unwrap();
    let k = at(&m, "mix/0_B1/1/1SRef/fid");
    m[k].1.truncate(999);
    let k = at(&m, "mix/0_B2/1/1SRef/acqus");
    m.remove(k);
    via_session::loses_the_same(|| open(&m));
    let mut l = open(&m);
    assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (2, 2));
    let loss = l.losses(0).unwrap();
    assert_eq!(
        (loss.declared, loss.read, loss.cause),
        (4, 2, SPECTRUM_DAMAGED)
    );
    // nothing left: the error of the first
    let mut one = sample("mix", &[Shot::ms("0_B1/1/1SRef", 1)]);
    one[0].1.truncate(10);
    let e = mzlab_lettori::open(fileset(&one), &Limits::desktop())
        .err()
        .unwrap();
    assert_eq!(e.key, "err.file.brukerDamaged");
}

/// The end of a `fid` is zeros, as in a copy that did not arrive: the counts that are there stay and the spectrum is counted. The digitizer writes its noise
/// up to the last count, so a whole `fid` with noise is told apart; one without noise has long rows of zeros anywhere and says nothing.
#[test]
fn a_fid_whose_end_is_blank_is_counted() {
    let read = |counts: Vec<i32>| {
        let mut shots = common_flex::plate();
        let n = shots.len();
        shots[0].counts = counts;
        let mut l = open(&common_flex::sample("x", &shots));
        assert_eq!(l.index(0).unwrap().len(), n);
        l.losses(0).unwrap().lost()
    };
    let noisy: Vec<i32> = (0..3000).map(|i| i % 7).collect();
    assert_eq!(read(noisy.clone()), 0);
    for from in [0, 1000, 2700] {
        let mut blank = noisy.clone();
        blank[from..].fill(0);
        assert_eq!(read(blank), 1, "{from}");
    }
    let mut quiet = vec![0; 3000];
    (quiet[100], quiet[900]) = (50, 70);
    assert_eq!(read(quiet), 0);
}

#[test]
fn a_spectrum_without_its_fid_or_with_cut_parameters_is_counted() {
    let at = |m: &Members, n: &str| m.iter().position(|x| x.0 == n).unwrap();
    let whole = sample("mix", &plate());
    let left = |m: &Members| {
        let mut l = open(m);
        let loss = l.losses(0).unwrap();
        assert_eq!((loss.declared, loss.cause), (4, SPECTRUM_DAMAGED));
        (l.index(0).unwrap().len(), loss.read)
    };
    let mut m = whole.clone();
    m.remove(at(&m, "mix/0_B1/1/1SRef/fid"));
    assert_eq!(left(&m), (3, 3));
    // the cut falls after the numbers of the flight times and before the calibration
    let mut m = whole;
    let k = at(&m, "mix/0_B1/1/1SRef/acqus");
    let text = String::from_utf8_lossy(&m[k].1).to_string();
    m[k].1.truncate(text.find("##$CMT1").unwrap());
    assert_eq!(left(&m), (3, 3));

    // the first parameters found are empty: the sample is still one of this series
    m[k].1.clear();
    assert_eq!(left(&m), (3, 3));

    let mut none = sample("mix", &[Shot::ms("0_B1/1/1SRef", 1)]);
    none.remove(0);
    let e = mzlab_lettori::open(fileset(&none), &Limits::desktop());
    let e = e.err().unwrap();
    assert_eq!(e.key, "err.file.brukerDamaged");
    assert!(e.to_string().contains("no fid beside"), "{e}");
}

#[test]
fn acqu_alone_and_a_folder_without_a_spot() {
    let mut s = Shot::ms("1SRef", 1);
    s.file = "acqu";
    s.date = String::new();
    let mut m = sample("anywhere", &[s]);
    let mut l = open(&m);
    assert_eq!(l.samples()[0].name, "anywhere/1SRef");
    assert_eq!(l.index(0).unwrap()[0].rt, 0.0);
    // an NMR experiment has the same two names
    let text = String::from_utf8_lossy(&m[1].1).replace("Bruker Flex Series", "spect");
    m[1].1 = text.into_bytes();
    assert!(mzlab_lettori::open(fileset(&m), &Limits::desktop()).is_err());
}

#[test]
fn the_folders_on_the_disk() {
    use mzlab_lettori::folder::{flex_takes, holds_run, is_flex, is_run, lost_suffix};
    let root = std::env::temp_dir().join(format!("mzlab-flex-{}", std::process::id()));
    let mut all = sample("plate/mix", &plate());
    all.push(("nmr/1/fid".into(), vec![0; 8]));
    all.push(("nmr/1/acqus".into(), b"##$TD= 2\n".to_vec()));
    for (n, b) in &all {
        let p = root.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    }
    for (dir, yes) in [
        ("plate/mix", true),
        ("plate/mix/0_B2", true),
        ("plate/mix/0_B1/1/1SRef", true),
        ("plate", false),
        ("nmr", false),
        ("nmr/1", false),
        ("nothing", false),
    ] {
        assert_eq!(is_flex(&root.join(dir)), yes, "{dir}");
        assert_eq!(is_run(&root.join(dir)), yes, "{dir}");
    }
    // the main file of a run makes its folder one, whatever the name; a folder that holds runs is looked through
    for (n, yes) in [
        ("lost/qc/analysis.baf", true),
        ("lost/ch/DATA.MS", true),
        ("lost/mh/AcqData/MSScan.bin", true),
        ("lost/wa/_FUNC001.DAT", true),
        ("lost/no/AcqData/other.bin", false),
        ("lost/wrong/analysis.txt", false),
    ] {
        let p = root.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        let dir = root.join(n.split('/').take(2).collect::<Vec<_>>().join("/"));
        assert_eq!((holds_run(&dir), is_run(&dir)), (yes, yes), "{n}");
        let end = if n.contains("FUNC") { ".raw" } else { ".D" };
        assert_eq!(lost_suffix(&dir), yes.then_some(end), "{n}");
    }
    assert!(!is_run(&root.join("lost")));
    // the name of a run on a folder of runs: each run on its own, never one run mixed from their files (RAW-FOLDER-SET)
    for (n, yes) in [
        ("batch.raw/S1.raw/_FUNC001.DAT", true),
        ("batch.raw/S2.raw/_FUNC005.DAT", true),
        ("batch.D/S1.D/data.ms", true),
        ("batch.D/S2.D/data.ms", true),
        ("own.D/data.ms", false),
        ("own.D/old1.D/data.ms", true),
        ("own.D/old2.D/data.ms", true),
        ("one.D/one.D/data.ms", true),
        ("cdf.raw/S101.CDF", false),
        ("cdf.raw/S102.CDF", false),
    ] {
        let p = root.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        assert!(!yes || is_run(p.parent().unwrap()), "{n}");
    }
    for (dir, yes) in [
        ("batch.raw", false),
        ("batch.D", false),
        ("cdf.raw", false),
        ("own.D", true),
        ("one.D", true),
    ] {
        assert_eq!(is_run(&root.join(dir)), yes, "{dir}");
    }
    assert!(flex_takes("mix/0_B1/1/1SRef/ACQUS") && !flex_takes("mix/0_B1/1/1SRef/pdata/1/1r"));
    std::fs::remove_dir_all(&root).unwrap();
}
