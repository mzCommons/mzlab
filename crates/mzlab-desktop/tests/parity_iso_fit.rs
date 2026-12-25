//! `ion fit` in the app (`rpc.rs` op `isofit`), in the CLI and in the site: the app's rpc, `mzlab_core::isofit::fit_text` (what the library `.wasm` exports as
//! `iso_fit`) and the bytes of `mzlab-cli ion fit` give the same `iso-fit/1` text and the same CSV table (`format` `csv`), and the `.wasm` too when `MZLAB_ISOFIT_WASM_PKG` names its package
//! (`tests/test_iso_fit_wasm.py`). A request the function refuses has the same error key everywhere. Formulas and points are invented.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_desktop::State;
use serde_json::json;
use std::path::Path;
use std::process::Command;

/// Formula, adduct, points, extra request members, the same as `--set` values.
type Case = (
    &'static str,
    &'static str,
    Vec<(f64, f64)>,
    &'static str,
    Vec<&'static str>,
);

/// A unit-resolution profile cluster (step 0.1 Da, the mass scale 0.15 Da high) and centroid sticks a few ppm off; an element outside the
/// core table (Se) checks that the three have the same isotopes.
fn cases() -> Vec<Case> {
    let heights = [
        (247.04, 900.0),
        (248.04, 105.0),
        (249.04, 585.0),
        (250.04, 68.0),
        (251.03, 97.0),
    ];
    let mut profile = Vec::new();
    for i in 0..80 {
        let m = 245.0 + 0.1 * f64::from(i);
        let y: f64 = heights
            .iter()
            .map(|(c, h)| h * (-0.5 * ((m - c - 0.15) / 0.3_f64).powi(2)).exp())
            .sum();
        profile.push((m, (y * 100.0).round() / 100.0));
    }
    vec![
        ("C10H12Cl2N2O", "[M+H]+", profile, "", vec![]),
        (
            "C12H17N3O2",
            "[M+H]+",
            vec![
                (236.1397, 5000.0),
                (237.1425, 690.0),
                (238.1451, 61.0),
                (236.9, 400.0),
            ],
            ",\"mode\":\"hr\",\"r200\":60000,\"tol_ppm\":8,\"scale\":\"mono\",\"min_rel\":0.5",
            vec!["mode=hr,r200=60000,tol_ppm=8", "scale=mono,min_rel=0.5"],
        ),
        (
            "C6H13NO2Se",
            "[M+Na]+",
            vec![
                (230.0, 180.0),
                (232.0, 480.0),
                (234.0, 1000.0),
                (236.0, 190.0),
            ],
            ",\"kind\":\"centroid\"",
            vec!["kind=centroid"],
        ),
        (
            "C10H12Cl2N2O",
            "[M+H]+",
            vec![
                (247.04, 800.0),
                (248.04, 117.0),
                (249.04, 648.0),
                (250.04, 76.0),
                (251.03, 108.0),
            ],
            ",\"kind\":\"centroid\",\"saturation\":800",
            vec!["kind=centroid,saturation=800"],
        ),
        (
            "C60H90N12O14",
            "[M+5H]5+",
            vec![
                (241.541, 1000.0),
                (241.742, 690.0),
                (241.942, 280.0),
                (242.143, 85.0),
            ],
            ",\"kind\":\"centroid\"",
            vec!["kind=centroid"],
        ),
    ]
}

fn request(formula: &str, adduct: &str, pts: &[(f64, f64)], more: &str) -> String {
    let mz: Vec<f64> = pts.iter().map(|p| p.0).collect();
    let y: Vec<f64> = pts.iter().map(|p| p.1).collect();
    format!(
        "{{\"formula\":{},\"adduct\":{}{more},\"mz\":{},\"y\":{}}}",
        json!(formula),
        json!(adduct),
        json!(mz),
        json!(y)
    )
}

/// The `.wasm` through Node, `{s}` or `{e}`.
fn wasm(dir: &Path, req: &str) -> Option<serde_json::Value> {
    let pkg = std::env::var("MZLAB_ISOFIT_WASM_PKG").ok()?;
    let p = dir.join("request.json");
    std::fs::write(&p, req).unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/isofit_wasm_node.js"))
        .args([Path::new(&pkg), &p])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn iso_fit_matches_across_app_cli_and_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    for (formula, adduct, pts, more, sets) in cases() {
        let req = request(formula, adduct, &pts, more);
        let want = mzlab_core::isofit::fit_text(&req).unwrap();
        let app = text(st.rpc("isofit", &json!({"request": req}), &[]).unwrap());
        assert_eq!(app, want, "{formula}");
        // the CLI reads the points of a spectrum file (the `points` of `spectrum get`) and builds the same request
        let spec = dir.path().join("spectrum.json");
        std::fs::write(
            &spec,
            json!({"schema": "spectrum/1", "points": pts}).to_string(),
        )
        .unwrap();
        let ion = format!("formula={formula},adduct={adduct}");
        let mut a: Vec<String> = ["ion", "fit", &spec.to_string_lossy(), "--set", &ion]
            .map(String::from)
            .to_vec();
        for s in sets {
            a.extend(["--set".to_string(), s.to_string()]);
        }
        let o = mzlab_cli::execute(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("{want}\n"),
            "{formula}"
        );
        if let Some(w) = wasm(dir.path(), &req) {
            assert_eq!(w["s"].as_str(), Some(want.as_str()), "{formula}: {w}");
        }
        // the CSV table of the same comparison: the same bytes from the three
        let req_csv = request(formula, adduct, &pts, &format!("{more},\"format\":\"csv\""));
        let want_csv = mzlab_core::isofit::fit_text(&req_csv).unwrap();
        let app_csv = text(st.rpc("isofit", &json!({"request": req_csv}), &[]).unwrap());
        assert_eq!(app_csv, want_csv, "{formula} csv");
        a.extend(["--set".to_string(), "format=csv".to_string()]);
        let o = mzlab_cli::execute(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            want_csv,
            "{formula} csv"
        );
        if let Some(w) = wasm(dir.path(), &req_csv) {
            assert_eq!(
                w["s"].as_str(),
                Some(want_csv.as_str()),
                "{formula} csv: {w}"
            );
        }
        assert!(want_csv.starts_with("stick,") && want_csv.contains("\nscore,"));
        let v: serde_json::Value = serde_json::from_str(&want).unwrap();
        assert_eq!(v["schema"], "iso-fit/1");
        assert!(
            v["score"]["found"].as_i64().unwrap() >= 3,
            "{formula}: {want}"
        );
    }
    // the profile case: read as a profile from its spacing, and the 0.15 Da of the mass scale is the answer, not hidden
    let (f, ad, pts, more, _) = cases().remove(0);
    let v: serde_json::Value =
        serde_json::from_str(&mzlab_core::isofit::fit_text(&request(f, ad, &pts, more)).unwrap())
            .unwrap();
    assert_eq!(v["kind"]["value"], "profile");
    assert!(
        (v["sticks"][0]["d_mz_da"].as_f64().unwrap() - 0.15).abs() < 0.08,
        "{}",
        v["sticks"][0]
    );
}

#[test]
fn a_refused_request_has_the_same_error_key_everywhere() {
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    let pts = [(236.14, 5.0)];
    for (more, key) in [
        (",\"nope\":1", "err.iso.fit.param"),
        (",\"min_rel\":-1", "err.iso.fit.value"),
        (",\"mode\":\"hr\",\"formula2\":1", "err.iso.fit.param"),
    ] {
        let req = request("C12H17N3O2", "[M+H]+", &pts, more);
        assert_eq!(mzlab_core::isofit::fit_text(&req).unwrap_err().key, key);
        let app = st.rpc("isofit", &json!({"request": req}), &[]);
        assert!(app.err().unwrap().to_string().contains(key), "{more}");
        if let Some(w) = wasm(dir.path(), &req) {
            assert!(w["e"].as_str().unwrap().contains(key), "{w}");
        }
    }
    // an element with no isotope data and an unknown adduct: the engine's own keys, the same in the three
    for (formula, adduct, key) in [
        ("C2H5Xx", "[M+H]+", "err."),
        ("C2H6O", "[M+Q]+", "err.adduct.unknown"),
    ] {
        let req = request(formula, adduct, &pts, "");
        let e = mzlab_core::isofit::fit_text(&req).unwrap_err();
        assert!(e.key.starts_with(key), "{}", e.key);
        let app = st.rpc("isofit", &json!({"request": req}), &[]);
        assert!(app.err().unwrap().to_string().contains(e.key), "{formula}");
        if let Some(w) = wasm(dir.path(), &req) {
            assert!(w["e"].as_str().unwrap().contains(e.key), "{w}");
        }
    }
}
