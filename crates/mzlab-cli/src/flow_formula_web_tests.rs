//! The browser runs `formula.ms1`, `formula.ms2` and `annot.level` with the library functions the CLI wraps (`mzlab_feat::flow_formula_ms1`, `flow_formula_ms2`, `flow_level`). Each test runs the plan
//! natively on the synthetic caffeine file and calls the function the page calls, with the resolved parameters the page sends, and asks for the same bytes.

use mzlab_core::json::{self, Value};
use mzlab_feat::flow_formula_ms1::{ms1_join, ms1_rows, ms1_text};
use mzlab_feat::flow_formula_ms2::{ms2_text, WARN_SUB};
use mzlab_feat::flow_level::level_text;
use mzlab_feat::flow_ms2::json_params;

#[path = "flow_formula_wiring_tests.rs"]
mod wiring;

#[path = "flow_formula_neg_multi_tests.rs"]
mod neg_multi;

use crate::flow_ident_tests::{caffeine_mgf, caffeine_mzml, fixture};
use crate::flow_match_web_tests::resolved;

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"caf.mzML","type":"mzml"},{"name":"caf.mgf","type":"spectra"},{"name":"hits.json","type":"candidates"}],"steps":[
    {"id":"t","step":"features.table@1","in":{"source":["file:caf.mzML"]},"params":{"polarity":1}},
    {"id":"f1","step":"formula.ms1@1","in":{"features":"t.report","index":["file:caf.mzML"]},"params":{"tol_ppm":3,"max_results":4}},
    {"id":"f2","step":"formula.ms2@1","in":{"spectra":"file:caf.mgf","formulas":"f1.formulas"}},
    {"id":"f3","step":"formula.ms2@1","in":{"spectra":"file:caf.mgf","formulas":"f1.formulas"},"algorithm":"h_rearrangement"},
    {"id":"l","step":"annot.level@1","in":{"candidates":"file:hits.json","formulas":"f1.formulas"}}]}"#;

/// One library hit on the feature of the file, in the `candidates/1` the matcher writes.
fn hits(feature: &str) -> String {
    format!(
        r#"{{"format":"candidates/1","hits":[{{"query":"{feature}","source":"library","algorithm":"spectral_entropy","name":"caffeine","inchikey":"RYYVLZVUVIJVGH-UHFFFAOYSA-N","score":0.95,"shared":8,"mass_ppm":1.0,"library_peaks":9}}]}}"#
    )
}

#[test]
fn formulas_and_levels_in_the_libraries_give_the_bytes_of_the_cli() {
    let dir = fixture("web_formula");
    let (mzml, mgf) = (caffeine_mzml(), caffeine_mgf());
    std::fs::write(dir.join("caf.mzML"), &mzml).unwrap();
    std::fs::write(dir.join("caf.mgf"), &mgf).unwrap();
    // the feature id is the one of the table, so the hit is written after a first run
    std::fs::write(dir.join("hits.json"), hits("0")).unwrap();
    let first = PLAN.replace(
        r#",
    {"id":"l","step":"annot.level@1","in":{"candidates":"file:hits.json","formulas":"f1.formulas"}}"#,
        "",
    );
    crate::flow::run_plan(first.as_bytes(), &dir, &dir.join("w0"), 1, None).unwrap();
    let f1 = mzlab_core::json::parse(&std::fs::read(dir.join("w0/f1.json")).unwrap()).unwrap();
    let id = f1.get("features").unwrap().arr()[0]
        .get("id")
        .and_then(|v| v.str())
        .unwrap()
        .to_string();
    std::fs::write(dir.join("hits.json"), hits(&id)).unwrap();
    let (run, prov) =
        crate::flow::run_plan(PLAN.as_bytes(), &dir, &dir.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let made = |n: &str| std::fs::read_to_string(dir.join("work").join(n)).unwrap();

    // formula.ms1: the whole text, and the rows of each file joined as the page does
    let table = std::fs::read(dir.join("work/t.csv")).unwrap();
    let p1 = json_params(&resolved(PLAN, "f1")).unwrap();
    assert_eq!(
        ms1_text(&p1, &table, &[("caf.mzML", &mzml)], usize::MAX).unwrap(),
        made("f1.json")
    );
    let rows = ms1_rows(&p1, &table, &["caf.mzML"], (0, &mzml), (0, usize::MAX)).unwrap();
    let joined: Vec<String> = rows.into_iter().map(|r| r.1).collect();
    assert_eq!(ms1_join(&joined), made("f1.json"));
    // a feature the file does not hold is refused as the CLI does
    let e = ms1_text(&p1, &table, &[], usize::MAX).unwrap_err();
    assert_eq!(e.key, "err.flow.formula.file");
    // below the read estimate both routes refuse the same way, before the file is decoded
    use mzlab_core::mzml_estimate::{bytes, inputs};
    let cap = bytes(&inputs(&mzml), mzml.len()) - (2 << 20);
    let cli = ms1_text(&p1, &table, &[("caf.mzML", &mzml)], cap).unwrap_err();
    let web = ms1_rows(&p1, &table, &["caf.mzML"], (0, &mzml), (mzml.len(), cap)).unwrap_err();
    assert_eq!((cli.key, &cli.params), (web.key, &web.params));
    assert_eq!(cli.key, "error.memoryBudget");
    assert!(
        cli.params.contains(&("fase", "read".to_string())),
        "{cli:?}"
    );

    // formula.ms2, both algorithms
    let f1_text = made("f1.json");
    for (id, alg) in [("f2", ""), ("f3", "h_rearrangement")] {
        let p = json_params(&resolved(PLAN, id)).unwrap();
        let web = ms2_text(alg, &p, ("caf.mgf", mgf.as_bytes()), &[f1_text.as_bytes()]).unwrap();
        assert_eq!(web, made(&format!("{id}.json")), "{id}");
    }

    // annot.level: the hit and the formulas of the feature give a level other than the one without evidence
    let level = level_text(&[hits(&id).as_bytes()], &[f1_text.as_bytes()]).unwrap();
    assert_eq!(level, made("l.json"));
    assert!(
        !level.contains("\"level\":\"5\"") && !level.contains("\"level\":\"0\""),
        "{level}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// formula.ms2 when the sub-formula grid of an ion is over max_subformulas: the candidate is kept with no fragment and names the limit in
// both algorithms; under the limit nothing is added (synthetic caffeine spectrum, C8H10N4O2, [M+H]+).
const MGF: &str = "BEGIN IONS\nTITLE=caf\nPEPMASS=195.08765\nCHARGE=1+\nIONMODE=Positive\n138.06619 1000\n110.07127 600\n83.06037 150\nEND IONS\n";
const FORMULAS: &str =
    r#"{"features":[{"id":"F1","result":{"candidates":[{"neutral":"C8H10N4O2"}]}}]}"#;

fn run(alg: &str, max: f64) -> String {
    run_mgf(alg, max, MGF)
}

fn run_mgf(alg: &str, max: f64, mgf: &str) -> String {
    run_with(alg, max, mgf, FORMULAS)
}

fn run_with(alg: &str, max: f64, mgf: &str, formulas: &str) -> String {
    let p: Vec<(String, Value)> = [
        ("ppm_ion", 5.0),
        ("ppm_frag", 5.0),
        ("max_subformulas", max),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), Value::Num(v)))
    .collect();
    ms2_text(alg, &p, ("caf.mgf", mgf.as_bytes()), &[formulas.as_bytes()]).unwrap()
}

#[test]
fn a_grid_over_the_limit_is_named_on_the_candidate() {
    // C8H11N4O2+: 9 x 12 x 5 x 3 = 1620 cells
    for alg in ["subformula", "h_rearrangement"] {
        let over = run(alg, 1000.0);
        assert!(
            over.contains(&format!("\"warning\":\"{WARN_SUB}\"")),
            "{alg}: {over}"
        );
        assert!(over.contains("\"n_explained\":0"), "{alg}: {over}");
        let under = run(alg, 3_000_000.0);
        assert!(!under.contains("warning"), "{alg}: {under}");
        assert!(!under.contains("\"n_explained\":0"), "{alg}: {under}");
    }
}

#[test]
fn a_fragment_without_the_sodium_is_listed_and_not_scored() {
    // caffeine [M+Na]+ 217.06960: C6H7N3ONa+ keeps the sodium, C6H8N3O+ lost it
    let mgf = "BEGIN IONS\nTITLE=caf\nPEPMASS=217.06960\nCHARGE=1+\nIONMODE=Positive\n160.04813 1000\n138.06619 1000\nEND IONS\n";
    for alg in ["subformula", "h_rearrangement"] {
        let text = run_mgf(alg, 3_000_000.0, mgf);
        assert!(text.contains("\"adduct\":\"[M+Na]+\""), "{alg}: {text}");
        assert!(
            text.contains("\"n_explained\":1,\"frac_explained\":0.5"),
            "{alg}: {text}"
        );
        let (scored, lost) = text
            .split_once("\"fragments_without_metal\":")
            .expect(&text);
        assert!(
            scored.contains("\"formula\":\"C6H7N3NaO\""),
            "{alg}: {text}"
        );
        assert!(
            lost.contains("\"formula\":\"C6H8N3O\"") && lost.contains("\"loss\":\"C2H2NNaO\""),
            "{alg}: {text}"
        );
    }
    assert!(!run("subformula", 3_000_000.0).contains("fragments_without_metal"));
}

#[test]
fn of_two_formulas_that_explain_the_same_peaks_the_ms1_score_puts_one_first() {
    // C2H6N+ and C3H5N2+ are sub-formulas of both ions, which are 2 ppm apart
    let mgf = "BEGIN IONS\nTITLE=caf\nPEPMASS=195.08765\nCHARGE=1+\nIONMODE=Positive\n44.04948 500\n69.04472 1000\nEND IONS\n";
    let with = r#"{"features":[{"id":"F1","result":{"candidates":[{"neutral":"C8H10N4O2","score":0.9},{"neutral":"C4H13N5O2P","score":0.4}]}}]}"#;
    for alg in ["subformula", "h_rearrangement"] {
        let v = json::parse(run_with(alg, 3_000_000.0, mgf, with).as_bytes()).unwrap();
        let c = v.get("spectra").unwrap().arr()[0]
            .get("candidates")
            .unwrap()
            .arr();
        let num = |i: usize, k: &str| c[i].get(k).and_then(Value::f64).unwrap();
        assert_eq!(c.len(), 2, "{alg}");
        assert_eq!(num(0, "frac_explained"), num(1, "frac_explained"), "{alg}");
        assert_eq!(c[0].get("formula").unwrap().str(), Some("C8H10N4O2"));
        assert_eq!((num(0, "ms1_score"), num(1, "ms1_score")), (0.9, 0.4));
        assert!(num(0, "score") > num(1, "score"), "{alg}");
    }
    // a file without scores has none to show
    assert!(run("subformula", 3_000_000.0).contains("\"ms1_score\":null"));
}

/// The formulas listed for a caffeine spectrum taken at `seconds` (no time when empty).
fn listed(seconds: &str, formulas: &str) -> Vec<String> {
    let time = match seconds {
        "" => String::new(),
        s => format!("RTINSECONDS={s}\n"),
    };
    let mgf = MGF.replace("CHARGE=1+\n", &format!("CHARGE=1+\n{time}"));
    let v = json::parse(run_with("subformula", 3_000_000.0, &mgf, formulas).as_bytes()).unwrap();
    v.get("spectra").unwrap().arr()[0]
        .get("candidates")
        .unwrap()
        .arr()
        .iter()
        .map(|c| c.get("formula").unwrap().str().unwrap().to_string())
        .collect()
}

#[test]
fn a_spectrum_takes_the_formulas_of_the_feature_of_its_own_time() {
    let two = r#"{"features":[{"id":"F1","mz":195.0877,"rt":2.0,"result":{"candidates":[{"neutral":"C8H10N4O2"}]}},{"id":"F2","mz":195.0877,"rt":5.0,"result":{"candidates":[{"neutral":"C4H13N5O2P"}]}},{"id":"F3","mz":300.1,"rt":2.1,"result":{"candidates":[{"neutral":"C9H17N3O7"}]}}]}"#;
    assert_eq!(listed("126", two), ["C8H10N4O2"]);
    assert_eq!(listed("290", two), ["C4H13N5O2P"]);
    // without the time of the spectrum, or of the features, nothing tells them apart
    assert_eq!(listed("", two).len(), 2);
    let untimed = two.replace("\"rt\":2.0,", "").replace("\"rt\":5.0,", "");
    assert_eq!(listed("126", &untimed).len(), 2);
}

#[test]
fn a_radical_neutral_goes_after_the_others_in_ms2_too() {
    // the one that breaks LEWIS has the better MS1 score
    let with = r#"{"features":[{"id":"F1","result":{"candidates":[{"neutral":"C4H13N5O2P","score":0.99,"rules_failed":["LEWIS"]},{"neutral":"C8H10N4O2","score":0.1,"rules_failed":[]}]}}]}"#;
    assert_eq!(listed("", with), ["C8H10N4O2", "C4H13N5O2P"]);
    let kept = with.replace("[\"LEWIS\"]", "[]");
    let mut plain = listed("", &kept);
    plain.sort();
    assert_eq!(plain, ["C4H13N5O2P", "C8H10N4O2"]);
}
