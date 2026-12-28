//! Imaging runs of the Bruker flex series whose spectra are in `.mcf` containers (docs/agenti/bruker-flex.md), on runs made in the test. Invented numbers only.
#![cfg(feature = "brukerflex")]

#[path = "shared/reader_text.rs"]
mod reader_text;
#[path = "shared/via_session.rs"]
mod via_session;

mod common_baf;
mod common_mcf;
mod common_sqlite;

use common_mcf::*;
use mzlab_core::error::Error;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED};
use mzlab_core::scantable::SIZE;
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

fn key(m: &Members) -> String {
    try_open(m).err().unwrap().key.to_string()
}

#[test]
fn an_image_is_a_spectrum_for_each_pixel_in_the_order_of_time() {
    let mut l = open(&run("img.d", &image()));
    assert_eq!(l.format().id(), "bruker-flex");
    assert_eq!(l.samples()[0].name, "img.d");
    assert_eq!(l.missing(0), 0);
    let ix = l.index(0).unwrap().to_vec();
    let names: Vec<&str> = ix.iter().map(|e| e.filtro.as_str()).collect();
    assert_eq!(
        names,
        [
            "TOF MS reflector [0_R00X012Y034/1]",
            "TOF MS reflector [0_R00X013Y034/1]",
            "TOF MS reflector [0_R00X012Y035/1]",
        ]
    );
    // the GUID as Windows writes it
    assert_eq!(ix[0].id, "uuid=00000a01-0000-0000-feff-ffffffffffff");
    let total = (3 * (POINTS - 3) + 700 + 5000 + 650) as f64;
    assert_eq!((ix[0].tic, ix[0].base_peak), (total, Some(5000.0)));
    assert_eq!((ix[0].livello, ix[0].polarita), (1, 1));
    assert!((ix[2].rt - 20.0 / 60.0).abs() < 1e-9);

    let s = l.scan(0, 0).unwrap();
    assert_eq!(
        (s.mz.len(), s.intensity[PEAK], s.profile),
        (POINTS, 5000.0, true)
    );
    assert!((s.mz[PEAK] - 896.0).abs() < 1e-9, "{}", s.mz[PEAK]);
    let h = l.scan_header(0, 0).unwrap();
    let field = |n: &str| h.iter().find(|x| x.name == n).map(|x| x.valore.as_str());
    assert_eq!((field("DELAY"), field("DW")), (Some("15252"), Some("0.5")));
    assert_eq!(
        (field("SPOTNO"), field("CalStat")),
        (Some("R00X012Y034"), None)
    );
}

#[test]
fn the_mzml_names_the_containers_and_the_method_the_calibration() {
    let mut l = open(&run("img.d", &image()));
    let t = mzml(l.as_mut());
    for want in [
        "accession=\"MS:1002302\" name=\"Bruker Container format\"",
        "accession=\"MS:1002303\" name=\"Bruker Container nativeID format\"",
        "id=\"uuid=00000a01-0000-0000-feff-ffffffffffff\"",
        "name=\"img.d/Storage.mcf_idx\"",
        "name=\"laser shots\" value=\"250\"",
        "name=\"spot\" value=\"R00X012Y034\"",
        "name=\"IMS:1000050 position x\" value=\"12\"",
        "name=\"IMS:1000051 position y\" value=\"34\"",
    ] {
        assert!(t.contains(want), "{want}");
    }
    // the container of the results is not a source
    assert_eq!(t.matches("<sourceFile ").count(), 5);
    let doc = l.method(0).unwrap();
    assert!(
        doc.contains("TOF with a cubic term") && !doc.contains("warnings"),
        "{doc}"
    );
}

#[test]
fn a_law_without_its_cubic_term_and_a_run_without_a_law() {
    let mut p = Pixel::new("B1", 1);
    p.law = Some([15_252.5, 0.5, 100.0, 4e6, 0.25, 0.0, 0.0]);
    let mut l = open(&run("x.d", &[p.clone()]));
    let mz = l.scan(0, 0).unwrap().mz;
    let at = |m: f64| 100.0 + 500.0 * m.sqrt() + 0.25 * m;
    let time = |i: usize| 15_252.5 + 0.5 * i as f64;
    assert!((0..POINTS).all(|i| (at(mz[i]) - time(i)).abs() < 1e-8));
    assert!(l.method(0).unwrap().contains("\"TOF\""));

    // the parameters alone: the rounded start and no cubic term, and it is said
    p.law = None;
    let mut l = open(&run("x.d", &[p]));
    let mz = l.scan(0, 0).unwrap().mz;
    assert!((at(mz[9]) - (15_252.0 + 4.5)).abs() < 1e-8);
    let doc = l.method(0).unwrap();
    assert!(doc.contains("calibrator missing is not known"), "{doc}");
}

#[test]
fn a_damaged_pixel_is_counted_and_the_others_are_read() {
    let mut p = image();
    // counts that do not decode to what the file declares
    p[1].most = Some(4999);
    let whole = run("img.d", &p);
    via_session::loses_the_same(|| open(&whole));
    let mut l = open(&whole);
    let loss = l.losses(0).unwrap();
    assert_eq!(
        (loss.declared, loss.read, loss.cause),
        (3, 2, SPECTRUM_DAMAGED)
    );

    // a container cut in the last spectrum
    let mut cut = run("img.d", &image());
    let k = cut.iter().position(|m| m.0.ends_with("_1.mcf")).unwrap();
    let n = cut[k].1.len();
    cut[k].1.truncate(n - 20);
    via_session::loses_the_same(|| open(&cut));
    let mut l = open(&cut);
    assert_eq!((l.index(0).unwrap().len(), l.missing(0)), (2, 1));
    // and one with nothing left
    cut[k].1.truncate(100);
    assert_eq!(key(&cut), "err.file.brukerDamaged");
}

#[test]
fn a_folder_without_one_of_its_containers_names_it() {
    for file in ["_1.mcf", "_2.mcf_idx"] {
        let mut m = run("img.d", &image());
        m.retain(|x| !x.0.ends_with(file));
        let e = try_open(&m).err().unwrap();
        assert_eq!(e.key, "err.file.brukerNoBin");
        assert!(e.to_string().contains(file), "{e}");
    }
    // the results may be left behind
    let mut m = run("img.d", &image());
    m.retain(|x| !x.0.contains("_3."));
    assert_eq!(open(&m).index(0).unwrap().len(), 3);
}

#[test]
fn containers_of_another_program_are_not_a_run() {
    let mut m = run("lc.d", &image());
    m[0].1 = storage("DataAnalysis");
    assert_eq!(key(&m), "err.file.notAccepted");
}

/// A rapifleX names its acquisition engine as the program, does not declare the largest count and has a high floor.
#[test]
fn a_run_of_the_acquisition_engine_is_known_by_its_parameters() {
    let mut p = image();
    for x in &mut p {
        x.most = Some(-1);
        x.counts.iter_mut().for_each(|y| *y += 1700);
    }
    let mut l = open(&run_of("img.d", &p, "acqe.exe", &[(36, "NTBCal")]));
    assert_eq!((l.format().id(), l.missing(0)), ("bruker-flex", 0));
    assert_eq!(l.index(0).unwrap()[0].base_peak, Some(6700.0));
    let s = l.scan(0, 0).unwrap();
    assert_eq!((s.intensity[0], s.intensity[PEAK]), (1703.0, 6700.0));
    assert!((s.mz[PEAK] - 896.0).abs() < 1e-9, "{}", s.mz[PEAK]);
    // the same program with other parameters is another instrument
    let other = run_of("img.d", &p, "acqe.exe", &[]);
    assert_eq!(key(&other), "err.file.notAccepted");
}

#[test]
fn the_folder_is_a_run_whatever_its_name() {
    use mzlab_lettori::folder::{holds_run, is_run, lost_suffix};
    let root = std::env::temp_dir().join(format!("mzlab-mcf-{}", std::process::id()));
    for name in ["img.d", "img"] {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for (n, b) in run(name, &image()) {
            std::fs::write(root.join(n), b).unwrap();
        }
        assert!(is_run(&dir) && holds_run(&dir));
        let lost = (name == "img").then_some(".D");
        assert_eq!(lost_suffix(&dir), lost);
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// Two columns and two rows, 25 µm by 60 µm, with the target at `motor` of each.
fn raster(motor: impl Fn(i32, i32) -> Option<String>) -> Vec<(String, String)> {
    let spots = ["R00X012Y034", "R00X013Y034", "R00X012Y035", "R00X013Y035"];
    let pixel = |(k, spot): (i32, &'static str)| Pixel {
        motor: motor(k % 2, k / 2),
        ..Pixel::new(spot, 10 + k as u32)
    };
    let pixels: Vec<Pixel> = (0..).zip(spots).map(pixel).collect();
    let mut l = open(&run("img.d", &pixels));
    let mut all = l.mzml_header(0).unwrap().unwrap().run_params;
    all.retain(|(n, _)| SIZE.contains(&n.as_str()));
    all
}

#[test]
fn the_places_of_the_target_give_the_size_of_a_pixel() {
    let at = |x, y| Some(format!("({}.0,{}.0)", 25 * x - 4000, 900 - 60 * y));
    let size = [(SIZE[0], "25"), (SIZE[1], "60")].map(|(n, v)| (n.into(), v.into()));
    assert_eq!(raster(at), size);
    // no place, or one that is no pair of numbers: no size, and the image is there
    assert_eq!(raster(|_, _| None), []);
    assert_eq!(raster(|_, _| Some("()".into())), []);
}
