//! `estimate` on one invented high-resolution run saved as profile scans and as centroids: the proposed values describe the detection of `features`, which
//! centroids the profile copy first, so both copies give the same ions and the same tolerance; `centroid=off` measures the points as they are.

use super::{doc, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_feat::lrscreen::Switch;
use mzlab_ops::run::feat::run::preview;

/// The points of one ion of height `top`: a point every third of the FWHM (m/z / 25,000) in a profile, one alone in a centroid scan.
fn ion(mz: f64, top: f64, profile: bool) -> Vec<(f64, f32)> {
    let side = if profile { 5 } else { 0 };
    (-side..=side)
        .map(|k| {
            let x = f64::from(k) / 3.0;
            let y = top * (-2.7726 * x * x).exp();
            (mz * (1.0 + x / 25_000.0), y as f32)
        })
        .collect()
}

/// 90 MS1 scans of 9 ions, one chromatographic peak each, over the noise.
fn mzml(profile: bool) -> Vec<u8> {
    let head = Header {
        run: "p".into(),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &head).unwrap();
    w.open_spectra(90).unwrap();
    for i in 0..90usize {
        let rt = 1.0 + 0.02 * i as f64;
        let mut peaks: Vec<(f64, f32)> = Vec::new();
        for j in 0..9usize {
            let top = 4e6 / (1.0 + j as f64)
                * (-0.5 * ((rt - 1.4 - 0.12 * j as f64) / 0.05).powi(2)).exp();
            // an error of about 1 ppm from scan to scan, the same in both copies
            let error = 1.5e-6 * ((i * 7 + j * 5) % 11) as f64 / 5.0 - 1.5e-6;
            let mz = (150.1234 + 37.0417 * j as f64) * (1.0 + error);
            peaks.extend(ion(mz, top, profile));
        }
        // the noise of the instrument, 40 weak ions at a new place in every scan
        for j in 0..40usize {
            let mz = 451.0 + 1.1 * j as f64 + 0.0137 * ((i * 31 + j * 17) % 61) as f64;
            let y = 2000.0 * (1.6 * (((i * 13 + j * 29) % 37) as f64 / 18.0 - 1.0)).exp();
            peaks.extend(ion(mz, y, profile));
        }
        peaks.retain(|p| p.1 > 20.0);
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile,
            filter: "FTMS + p ESI Full ms [100.0000-500.0000]".into(),
            precursor: None,
            mz: peaks.iter().map(|p| p.0).collect(),
            intensity: peaks.iter().map(|p| p.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

fn folder(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_ep_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Detections used and proposed tolerance, from an `estimates/1` or a preview.
fn counted(v: &Value) -> (f64, f64) {
    let ppm = v.get("ppm").and_then(|p| p.get("value"));
    (
        v.get("n").and_then(Value::f64).unwrap(),
        ppm.and_then(Value::f64).unwrap(),
    )
}

#[test]
fn the_profile_copy_of_a_run_proposes_what_its_centroid_copy_does() {
    let d = folder("cli");
    let got: Vec<(f64, f64)> = [true, false]
        .iter()
        .map(|&profile| {
            let f = d.join(format!("{profile}.mzML"));
            std::fs::write(&f, mzml(profile)).unwrap();
            let v = doc(&[f.to_str().unwrap(), "--json"]);
            counted(&v.get("files").unwrap().arr()[0])
        })
        .collect();
    assert_eq!((got[0].0, got[1].0), (9.0, 9.0), "one detection per ion");
    assert!(got[1].1 < 6.0, "the invented error is about 1 ppm: {got:?}");
    assert!((got[0].1 - got[1].1).abs() < 0.5, "{got:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// The floor proposed is the one the detection takes from the same noise: on a wide lump mode + 3 sigma passes the proposed minimum height, and a plan that
/// followed it lost most of the weak features.
#[test]
fn the_proposed_floor_is_the_one_of_the_detection_and_stays_below_the_minimum_height() {
    let d = folder("floor");
    for profile in [true, false] {
        let f = d.join(format!("{profile}.mzML"));
        std::fs::write(&f, mzml(profile)).unwrap();
        let v = doc(&[f.to_str().unwrap(), "--json"]);
        let file = &v.get("files").unwrap().arr()[0];
        let num = |a: &str, b: &str| file.get(a).unwrap().get(b).and_then(Value::f64).unwrap();
        let (floor, mode) = (num("noise", "floor"), num("noise", "mode"));
        let three_sigma = mode * 10f64.powf(3.0 * num("noise", "sigma"));
        assert!(three_sigma > 3.0 * mode, "a wide lump: {three_sigma}");
        assert!((floor / (3.0 * mode) - 1.0).abs() < 1e-3, "{floor} {mode}");
        assert!(floor < num("min_height", "value"));
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The panel of the page and of the app (`preview`) follows the switch `centroid` of the recipe, as the detection does.
#[test]
fn the_preview_reads_what_the_recipe_detects_on() {
    let d = folder("preview");
    let (f, idx) = (d.join("p.mzML"), d.join("0.mzidx"));
    std::fs::write(&f, mzml(true)).unwrap();
    crate::build_index_of(&f, "", &idx, mzlab_core::budget_auto::native_index_budget()).unwrap();
    let mut index = crate::open(&idx).unwrap();
    let mut r = mzlab_ops::run::feat::run::recipe_for("", &mut index).unwrap();
    let mut n = |sw: Switch| {
        r.screen.centroid = sw;
        let text = preview(&mut index, &r, false).unwrap();
        counted(&mzlab_core::json::parse(text.as_bytes()).unwrap())
    };
    assert_eq!(n(Switch::Auto).0, 9.0);
    assert!(
        n(Switch::Off).0 > 9.0,
        "the points of a profile are several traces"
    );
    let _ = std::fs::remove_dir_all(&d);
}
