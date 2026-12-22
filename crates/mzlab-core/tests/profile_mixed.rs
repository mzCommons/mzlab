//! `/api/spectrum` and `/api/spectra` on the profile files that gave no spectrum (#6399): a level with profile and centroid scans, points closer than
//! 1e-4 Da, a file of both polarities read one polarity at a time. Synthetic data only.

use mzlab_core::idxread::Index;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::upload::prepare;
use serde_json::Value;

const LOW: &str = "ITMS + p ESI Full ms [100.00-500.00]";
const HIGH: &str = "FTMS + p ESI Full ms [100.0000-500.0000]";

/// The mzML and its index.
fn files(spectra: &[Spectrum]) -> (Vec<u8>, Routes<Vec<u8>>) {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "mixed".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(spectra.len()).unwrap();
    for s in spectra {
        w.spectrum(s).unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let p = prepare(&mut mzml.clone(), mzml.len() as u64, "mixed.mzML").unwrap();
    let (idx, _) = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap();
    let len = idx.len() as u64;
    (mzml, Routes::new(Index::open(idx, len).unwrap()))
}

/// The answer as the site, the app and the CLI get it: the route that may read the mzML, then the index alone.
fn ask((mzml, r): &mut (Vec<u8>, Routes<Vec<u8>>), path: &str, q: &str) -> Value {
    let q = Query::parse(q);
    let first = r.mzml_route(path, &q, mzml).unwrap();
    let text = first.or_else(|| r.handle(path, &q).unwrap());
    serde_json::from_str(&text.unwrap_or_else(|| panic!("{path}: no answer"))).unwrap()
}

fn scan(i: usize, level: u8, filter: &str, profile: bool, pts: Vec<(f64, f32)>) -> Spectrum {
    let (mz, intensity) = pts.into_iter().unzip();
    let precursor = (level > 1).then_some(410.2);
    Spectrum {
        index: i,
        id: format!("scan={}", i + 1),
        level,
        rt: i as f64,
        polarity: 1,
        profile,
        filter: filter.into(),
        precursor,
        mz,
        intensity,
        ..Default::default()
    }
}

/// A line at `at` of height `h` on a grid of `step` Da, with 25 points on each side.
fn hump(at: f64, h: f64, step: f64) -> Vec<(f64, f32)> {
    (-25..=25)
        .map(|k| {
            (
                at + f64::from(k) * step,
                (h * (-0.5 * (f64::from(k) / 4.0).powi(2)).exp()) as f32,
            )
        })
        .collect()
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

/// The height of the line within `tol` of `at`, zero when there is none.
fn line(v: &Value, (m, y): (&str, &str), at: f64, tol: f64) -> f64 {
    let (mz, y) = (nums(&v[m]), nums(&v[y]));
    mz.iter()
        .zip(&y)
        .filter(|(m, _)| (**m - at).abs() <= tol)
        .map(|(_, y)| *y)
        .fold(0.0, f64::max)
}

/// Profile scans at 0, 1 and 2 min (a line at 200.1 of height 900), centroid scans at 3 and 4 min (200.1: 400, 300.2: 50).
fn mixed(level: u8, filter: &str, step: f64) -> (Vec<u8>, Routes<Vec<u8>>) {
    let s: Vec<Spectrum> = (0..5)
        .map(|i| {
            if i < 3 {
                scan(i, level, filter, true, hump(200.1, 900.0, step))
            } else {
                scan(i, level, filter, false, vec![(200.1, 400.0), (300.2, 50.0)])
            }
        })
        .collect();
    files(&s)
}

#[test]
fn a_window_of_one_kind_is_read_as_that_kind() {
    for (level, filter, step) in [(1, LOW, 0.06), (2, LOW, 0.06), (1, HIGH, 0.002)] {
        let mut f = mixed(level, filter, step);
        let p = ask(
            &mut f,
            "/api/spectrum",
            &format!("rt0=0&rt1=2&level={level}"),
        );
        assert_eq!(
            (p["mode"].as_str(), p["scans"].as_i64()),
            (Some("profile"), Some(3)),
            "{filter} {level}"
        );
        assert!(
            (line(&p, ("pmz", "py"), 200.1, 0.01) - 900.0).abs() < 1.0,
            "{p}"
        );
        let c = ask(
            &mut f,
            "/api/spectrum",
            &format!("rt0=3&rt1=4&level={level}"),
        );
        assert_eq!(
            (c["mode"].as_str(), c["scans"].as_i64()),
            (Some("centroid"), Some(2)),
            "{filter} {level}"
        );
        assert_eq!(line(&c, ("mz", "y"), 200.1, 0.01), 400.0);
        assert!(p.get("mixed").is_none() && c.get("mixed").is_none());
        // one scan of each kind
        for (rt, mode) in [(1, "profile"), (3, "centroid")] {
            let v = ask(
                &mut f,
                "/api/spectrum",
                &format!("rt0={rt}&rt1={rt}&level={level}"),
            );
            assert_eq!(v["mode"], mode, "{filter} {level} at {rt}");
        }
    }
}

#[test]
fn a_window_of_both_kinds_is_the_mean_of_all_its_scans() {
    for (level, filter, step) in [(1, LOW, 0.06), (2, LOW, 0.06), (1, HIGH, 0.002)] {
        let mut f = mixed(level, filter, step);
        let v = ask(
            &mut f,
            "/api/spectrum",
            &format!("rt0=0&rt1=4&level={level}"),
        );
        assert_eq!(
            (v["mode"].as_str(), v["scans"].as_i64()),
            (Some("centroid"), Some(5))
        );
        assert_eq!(
            (
                v["mixed"]["profile"].as_i64(),
                v["mixed"]["centroid"].as_i64()
            ),
            (Some(3), Some(2))
        );
        // (3 x 900 + 2 x 400) / 5 and 2 x 50 / 5: every scan counts once, one line for the ion both kinds have
        assert!(
            (line(&v, ("mz", "y"), 200.1, 0.01) - 700.0).abs() < 1.0,
            "{filter} {level}: {v}"
        );
        assert_eq!(line(&v, ("mz", "y"), 300.2, 0.01), 20.0);
        assert_eq!(nums(&v["mz"]).len(), 2, "{v}");
        let s = ask(
            &mut f,
            "/api/spectrum",
            &format!("rt0=0&rt1=4&level={level}&mode=sum"),
        );
        assert!(
            (line(&s, ("mz", "y"), 200.1, 0.01) - 3500.0).abs() < 5.0,
            "{s}"
        );
        assert_eq!(line(&s, ("mz", "y"), 300.2, 0.01), 100.0);
    }
}

#[test]
fn the_picked_scans_of_a_mixed_level_keep_their_own_kind() {
    for (filter, step) in [(LOW, 0.06), (HIGH, 0.002)] {
        let mut f = mixed(1, filter, step);
        let v = ask(&mut f, "/api/spectra", "i0=1&i1=4&level=1");
        let s = v["scans"].as_array().unwrap();
        let modes: Vec<&str> = s.iter().map(|x| x["mode"].as_str().unwrap()).collect();
        assert_eq!(
            modes,
            ["profile", "profile", "centroid", "centroid"],
            "{filter}"
        );
        assert!((line(&s[0], ("pmz", "py"), 200.1, 0.01) - 900.0).abs() < 1.0);
        assert_eq!(
            (
                nums(&s[3]["mz"]).len(),
                line(&s[3], ("mz", "y"), 300.2, 0.01)
            ),
            (2, 50.0)
        );
    }
}

#[test]
fn points_closer_than_a_tenth_of_a_mda_still_make_a_spectrum() {
    // three points per line, 0.12 or 0.16 mDa apart (an ion mobility converter writes them so): their common spacing is 0.04 mDa, zero to 4 decimals
    let lines = [(150.05, 1.2e-4), (250.1, 1.6e-4)];
    let pts = || {
        lines.iter().flat_map(|&(at, gap)| {
            (-1..=1).map(move |k| (at + f64::from(k) * gap, if k == 0 { 80.0 } else { 0.0 }))
        })
    };
    let s: Vec<Spectrum> = (0..4)
        .map(|i| scan(i, 1, HIGH, true, pts().collect()))
        .collect();
    let mut f = files(&s);
    assert!(f.1.idx.sections[0].f4);
    let v = ask(&mut f, "/api/spectrum", "rt0=0&rt1=3&level=1");
    assert_eq!(
        (v["mode"].as_str(), v["scans"].as_i64()),
        (Some("profile"), Some(4))
    );
    for (at, _) in lines {
        assert!(
            (line(&v, ("pmz", "py"), at, 0.002) - 80.0).abs() < 1.0,
            "{at}: {v}"
        );
    }
}

#[test]
fn each_polarity_of_a_profile_file_gives_its_spectrum() {
    let s: Vec<Spectrum> = (0..6)
        .map(|i| {
            let neg = i % 2 == 1;
            let mut s = scan(
                i,
                1,
                if neg {
                    "ITMS - p ESI Full ms [100.00-500.00]"
                } else {
                    LOW
                },
                true,
                hump(if neg { 180.0 } else { 220.0 }, 600.0, 0.06),
            );
            s.polarity = if neg { -1 } else { 1 };
            s
        })
        .collect();
    let mut f = files(&s);
    for (pol, at) in [(1, 220.0), (-1, 180.0)] {
        f.1.pol = Some(pol);
        let v = ask(&mut f, "/api/spectrum", "rt0=0&rt1=5&level=1");
        assert_eq!(
            (v["mode"].as_str(), v["scans"].as_i64()),
            (Some("profile"), Some(3)),
            "{pol}"
        );
        assert!(
            (line(&v, ("pmz", "py"), at, 0.01) - 600.0).abs() < 1.0,
            "{pol}: {v}"
        );
    }
}

#[test]
fn a_level_the_file_lacks_is_an_empty_spectrum_and_the_reason_names_the_scans() {
    let mut f = mixed(1, LOW, 0.06);
    let v = ask(&mut f, "/api/spectrum", "rt0=0&rt1=4&level=3");
    assert_eq!((v["scans"].as_i64(), nums(&v["mz"]).len()), (Some(0), 0));
    assert_eq!(f.1.unanswered(3).key, "err.spectrum.unread");
    assert_eq!(files(&[]).1.unanswered(1).key, "err.scan.none");
}

/// The most decimals the m/z of `v[key]` are written with.
fn decimals(v: &Value, key: &str) -> usize {
    let text = |x: &Value| x.to_string().split_once('.').map_or(0, |(_, d)| d.len());
    v[key].as_array().unwrap().iter().map(text).max().unwrap()
}

#[test]
fn a_high_resolution_profile_level_has_the_decimals_of_its_centroid_twin() {
    let at = 151.034567;
    let level = |filter: &str, step: f64, profile: bool| {
        let pts = if profile {
            hump(at, 900.0, step)
        } else {
            vec![(at, 900.0)]
        };
        files(&[0, 1, 2].map(|i| scan(i, 1, filter, profile, pts.clone())))
    };
    for (filter, step, nd) in [(HIGH, 0.0013, 5), (LOW, 0.06, 3)] {
        let mut f = level(filter, step, true);
        for (hr, nd) in [("", nd), ("&hr=0", 3)] {
            let whole = ask(&mut f, "/api/spectrum", &format!("rt0=0&rt1=2&level=1{hr}"));
            let one = ask(&mut f, "/api/spectrum", &format!("rt0=1&rt1=1&level=1{hr}"));
            let picked = ask(&mut f, "/api/spectra", &format!("i0=1&i1=1&level=1{hr}"));
            let scan = ask(&mut f, "/api/scan", &format!("sid=1{hr}"));
            let mean = ask(&mut f, "/api/scanavg", &format!("sids=0,1{hr}"));
            for v in [&whole, &one, &picked["scans"][0], &scan, &mean] {
                assert_eq!(
                    (decimals(v, "mz"), decimals(v, "pmz")),
                    (nd, nd),
                    "{filter}{hr}: {v}"
                );
            }
        }
        // the peak is where the ion is, to the decimals written, and the centroid twin has as many
        if nd == 5 {
            let v = ask(&mut f, "/api/spectra", "i0=1&i1=1&level=1");
            let peak = nums(&v["scans"][0]["mz"])[0];
            assert!((peak - at).abs() < 2e-5, "{peak}");
            let c = ask(
                &mut level(filter, step, false),
                "/api/spectrum",
                "rt0=1&rt1=1&level=1",
            );
            assert_eq!(
                (c["mode"].as_str(), decimals(&c, "mz")),
                (Some("centroid"), nd)
            );
        }
    }
}
