//! `formula.ms1` on a synthetic negative table with one doubly charged row: the ion is searched as an anion (`[M]-`), so the true formula is found at its true error,
//! and the browser's functions (`ms1_text`, `ms1_rows`, `ms1_join`) give the bytes of `flow run`.

use mzlab_core::json::Value;
use mzlab_feat::flow_formula_ms1::{ms1_join, ms1_rows, ms1_text};
use mzlab_feat::flow_ms2::json_params;

use crate::flow_ident_tests::fixture;
use crate::flow_match_web_tests::resolved;

/// m/z of the ion C16H26O12 with charge 2-: the atoms plus two electrons, per charge.
const MZ: f64 = 205.071_76;

/// An mzML of polarity `pol` with one ion of charge `z` at `mz` and its 13C peaks, a Gaussian peak at 3.0 min and a flat noise floor.
fn mzml(mz: f64, z: f64, pol: i8) -> Vec<u8> {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "anion".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 120;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let a = 3.0e6 * (-0.5 * ((rt - 3.0) / 0.07f64).powi(2)).exp();
        let mut peaks = vec![
            (mz, a as f32),
            (mz + 1.003_35 / z, (a * 0.178) as f32),
            (mz + 2.006_7 / z, (a * 0.034) as f32),
            (150.0 + (i % 7) as f64, 2e3),
        ];
        peaks.retain(|p| p.1 > 100.0);
        peaks.sort_by(|x, y| x.0.total_cmp(&y.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: pol,
            profile: false,
            filter: format!(
                "{} c ESI Full ms [100.000-400.000]",
                if pol < 0 { "-" } else { "+" }
            ),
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

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"an.mzML","type":"mzml"}],"steps":[
    {"id":"t","step":"features.table@1","in":{"source":["file:an.mzML"]},"params":{"polarity":-1}},
    {"id":"f1","step":"formula.ms1@1","in":{"features":"t.report","index":["file:an.mzML"]},"params":{"ion":"[M-H]-","z":2,"tol_ppm":5,"max_results":100,"elements":"C:0-30,H:0-60,O:0-20"}}]}"#;

#[test]
fn a_doubly_charged_anion_is_found_at_its_true_error_and_the_browser_agrees() {
    let dir = fixture("neg_multi");
    let bytes = mzml(MZ, 2.0, -1);
    std::fs::write(dir.join("an.mzML"), &bytes).unwrap();
    let (run, prov) =
        crate::flow::run_plan(PLAN.as_bytes(), &dir, &dir.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let text = std::fs::read_to_string(dir.join("work/f1.json")).unwrap();
    let f1 = mzlab_core::json::parse(text.as_bytes()).unwrap();
    let feats = f1.get("features").unwrap().arr();
    assert_eq!(feats.len(), 1, "one feature");
    let result = feats[0].get("result").unwrap();
    // the ion searched is named, next to the charge that was given
    assert_eq!(
        result.get("ion_searched").and_then(Value::str),
        Some("[M]-")
    );
    assert_eq!(
        result
            .get("charge")
            .and_then(|c| c.get("value"))
            .and_then(Value::f64),
        Some(2.0)
    );
    let cands = result.get("candidates").unwrap().arr();
    let hit = cands
        .iter()
        .find(|c| c.get("formula").and_then(Value::str) == Some("C16H26O12"))
        .unwrap_or_else(|| panic!("C16H26O12 lost: {}", &text[..text.len().min(800)]));
    let err = hit.get("error_ppm").and_then(Value::f64).unwrap();
    assert!(err.abs() < 1.0, "error {err} ppm");

    // the functions of the page give the bytes of the CLI
    let table = std::fs::read(dir.join("work/t.csv")).unwrap();
    let p = json_params(&resolved(PLAN, "f1")).unwrap();
    assert_eq!(
        ms1_text(&p, &table, &[("an.mzML", &bytes)], usize::MAX).unwrap(),
        text
    );
    let rows = ms1_rows(&p, &table, &["an.mzML"], (0, &bytes), (0, usize::MAX)).unwrap();
    let joined: Vec<String> = rows.into_iter().map(|r| r.1).collect();
    assert_eq!(ms1_join(&joined), text);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Glucose as its acetate anion and as the cation that lost water: `formula.ms1` gives M itself among its candidates, `formula.ms2` names the ion and explains
/// its fragments, and the browser's function gives the bytes of `flow run`.
#[test]
fn acetate_and_water_loss_are_searched_and_the_browser_agrees() {
    for (name, ion, ms2_name, mz, pol, peaks) in [
        (
            "acetate",
            "[M+CH3COO]-",
            "[M+CH3COO]-",
            239.077_241,
            -1,
            "59.01385 1000\n179.05611 600\n",
        ),
        (
            "water",
            "[M+H-H2O]+",
            "[M-H2O+H]+",
            163.060_1,
            1,
            "145.04954 1000\n85.02841 600\n",
        ),
    ] {
        let dir = fixture(&format!("ion_{name}"));
        let bytes = mzml(mz, 1.0, pol);
        std::fs::write(dir.join("an.mzML"), &bytes).unwrap();
        let plan = PLAN
            .replace("\"polarity\":-1", &format!("\"polarity\":{pol}"))
            .replace(
                "\"ion\":\"[M-H]-\",\"z\":2",
                &format!("\"ion\":\"{ion}\",\"z\":1"),
            );
        crate::flow::run_plan(plan.as_bytes(), &dir, &dir.join("work"), 1, None).unwrap();
        let text = std::fs::read_to_string(dir.join("work/f1.json")).unwrap();
        assert!(text.contains("\"neutral\":\"C6H12O6\""), "{ion}: {text}");
        let table = std::fs::read(dir.join("work/t.csv")).unwrap();
        let p = json_params(&resolved(&plan, "f1")).unwrap();
        let web = ms1_text(&p, &table, &[("an.mzML", &bytes)], usize::MAX).unwrap();
        assert_eq!(web, text, "{ion}");

        let mode = if pol < 0 { "Negative" } else { "Positive" };
        let mgf = format!("BEGIN IONS\nTITLE=q\nPEPMASS={mz}\nIONMODE={mode}\n{peaks}END IONS\n");
        let of = r#"{"features":[{"id":"F1","result":{"candidates":[{"neutral":"C6H12O6"}]}}]}"#;
        let ms2 = super::run_with("subformula", 1e6, &mgf, of);
        assert!(
            ms2.contains(&format!("\"adduct\":\"{ms2_name}\""))
                && ms2.contains("\"n_explained\":2"),
            "{ion}: {ms2}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
