//! `tp.link@2` in a plan over the synthetic identity series (invented molecules, `tools/feat_synthetic.py --only identita`: blank, dark, t0 and three
//! treated files with a parent and its products): the base chain makes the table, `tp.link` gives the `.mzfeat` with `tp/2` and `interp/1`. The same
//! files put through the calls of the page by hand (hypotheses searched, proofs, interpretation) give the same bytes; a second run gives them again.
//! Skipped without python3 and numpy (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::budget::MemBudget;
use mzlab_core::idxread::Index;
use mzlab_core::samples::{propose, to_json};
use mzlab_feat::hypo::m2obs::M2Obs;
use mzlab_feat::hypo::{generate, HypoParams, Inputs, Rules};
use mzlab_feat::interp::ms2link::LinkParams;
use mzlab_feat::interp::run::run_to_with;
use mzlab_feat::interp::store;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{read_table_from, Slice};
use mzlab_feat::table::Aligned;
use mzlab_feat::tp::TpRoles;
use mzlab_ops::run::feat::run::{self, RowSources};
use mzlab_ops::run::feat::run_tp;

use crate::flow_base::Files;

pub(crate) const FORMULA: &str = "C22H31N3O4S";
const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
const NAMES: [&str; 6] = [
    "SIN_blank",
    "SIN_dark",
    "SIN_t0",
    "SIN_t05min",
    "SIN_t10min",
    "SIN_t20min",
];

pub(crate) fn series(tag: &str) -> Option<PathBuf> {
    let out = std::env::temp_dir().join(format!("mzlab_cli_link_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/feat_synthetic.py"))
        .arg(&out)
        .args(["--only", "identita"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 or numpy missing"
        );
        eprintln!("skipped: python3/numpy not available");
    }
    ok.then_some(out)
}

pub(crate) fn hypotheses() -> String {
    let inp = Inputs {
        parent: FORMULA,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: None,
    };
    let rules = Rules::parse_profile(RULES, None).unwrap();
    generate(&rules, &inp, &HypoParams::default())
        .unwrap()
        .to_json()
}

/// The folder of the run: the six mzML, the samples, the parent (with its time) and the hypotheses of `tp.generate`.
pub(crate) fn fixture(out: &Path, parent: &str, hyp: &str) -> PathBuf {
    let dir = out.join("run");
    std::fs::create_dir_all(dir.join("work")).unwrap();
    for n in NAMES {
        std::fs::copy(
            out.join("identita").join(format!("{n}.mzML")),
            dir.join(format!("{n}.mzML")),
        )
        .unwrap();
    }
    let files: Vec<_> = NAMES
        .iter()
        .map(|n| (format!("{n}.mzML"), String::new(), String::new()))
        .collect();
    std::fs::write(dir.join("samples.json"), to_json(&propose(&files))).unwrap();
    std::fs::write(dir.join("parent.json"), parent).unwrap();
    std::fs::write(dir.join("hyp.json"), hyp).unwrap();
    dir
}

pub(crate) fn plan(params: &str) -> String {
    let raw: Vec<String> = NAMES
        .iter()
        .map(|n| format!(r#"{{"name":"{n}.mzML","type":"raw"}}"#))
        .collect();
    let src: Vec<String> = NAMES
        .iter()
        .map(|n| format!(r#""file:{n}.mzML""#))
        .collect();
    format!(
        r#"{{"format":"mzflow/2","inputs":[{},{{"name":"samples.json","type":"samples"}},{{"name":"parent.json","type":"structure"}},{{"name":"hyp.json","type":"transform"}}],"steps":[
        {{"id":"idx","step":"index.mzidx@1","in":{{"source":[{}]}}}},
        {{"id":"det","step":"features.detect@3","in":{{"index":["idx.index"]}}}},
        {{"id":"ali","step":"features.align@1","in":{{"peaks":["det.peaks"]}}}},
        {{"id":"gap","step":"features.gapfill@1","in":{{"table":"ali.table","index":["idx.index"]}}}},
        {{"id":"lnk","step":"tp.link@2","in":{{"table":"gap.table","samples":"file:samples.json","parent":"file:parent.json","index":["idx.index"],"hypotheses":"file:hyp.json"}},"params":{params}}}]}}"#,
        raw.join(","),
        src.join(",")
    )
}

pub(crate) fn run(dir: &Path, params: &str) -> Result<Vec<u8>, String> {
    let (done, prov) =
        crate::flow::run_plan(plan(params).as_bytes(), dir, &dir.join("work"), 2, None)
            .map_err(|e| e.key.to_string())?;
    if !done.skipped.is_empty() || prov.contains("\"error\"") {
        return Err(prov);
    }
    Ok(std::fs::read(dir.join("work/lnk.mzfeat")).unwrap())
}

/// The calls of the page on the files the base chain left in the work folder.
fn by_hand(dir: &Path, tune: &dyn Fn(&mut HypoParams), rules: &[u8]) -> Vec<u8> {
    by_hand_with(dir, tune, rules, &[])
}

/// The table "per ion" the run gives to `tp.link`, made by hand.
fn ions_by_hand(recipe: &Recipe, peaks: &[PathBuf], idx: &[PathBuf]) -> Option<Aligned> {
    let open = |k: usize| {
        let f = std::fs::File::open(&idx[k]).unwrap();
        let n = f.metadata().unwrap().len();
        Index::open(f, n)
    };
    let budget = MemBudget::mb(mzlab_core::budget_auto::native_auto_mb());
    mzlab_ops::run::feat::run_ions::family_ions(
        recipe,
        &mut Files(peaks.to_vec()),
        &mut |k| open(k),
        &budget,
    )
    .unwrap()
}

/// `by_hand` with the compounds of imported lists among the hypotheses (`flow_link_biot_tests.rs`).
pub(crate) fn by_hand_with(
    dir: &Path,
    tune: &dyn Fn(&mut HypoParams),
    rules: &[u8],
    imported: &[mzlab_feat::hypo::Imported],
) -> Vec<u8> {
    let w = dir.join("work");
    let idx: Vec<PathBuf> = NAMES
        .iter()
        .map(|k| w.join(format!("idx-{k}.mzidx")))
        .collect();
    let peaks: Vec<PathBuf> = NAMES
        .iter()
        .map(|k| w.join(format!("det-{k}.mzfeatf")))
        .collect();
    let open = |p: &PathBuf| {
        let f = std::fs::File::open(p).unwrap();
        let n = f.metadata().unwrap().len();
        Index::open(f, n)
    };
    let mut recipe = run::recipe_for_estimated("", &mut open(&idx[0]).unwrap()).unwrap();
    recipe.detect.polarity = Some(1);
    let table = std::fs::read(w.join("gap.mzfeat")).unwrap();
    let samples = std::fs::read_to_string(dir.join("samples.json")).unwrap();
    let roles = TpRoles::from_json(&samples).unwrap();
    let mut ix: Vec<_> = idx.iter().map(|p| open(p).unwrap()).collect();
    let mut hp = run_tp::base_params(&recipe);
    tune(&mut hp);
    let hypo = run::hypotheses_stored_with(
        &mut ix,
        &mut Files(peaks.clone()),
        rules,
        "",
        FORMULA,
        Some(1.0),
        None,
        &hp,
        imported,
    )
    .unwrap();
    let mz = 434.210804;
    // the run ranks the products: the same ranking as `run_tp::link_evidence`, with no structure and the threshold of the engine
    let ranking = run::Ranking {
        pieces: mzlab_feat::hypo::Structure::parse("").unwrap().pieces,
        min_score: mzlab_feat::tp::SCORE_MIN,
    };
    let mut with_tp = Vec::new();
    let mut again = Files(peaks.clone());
    let mut reopen = |k: usize| open(&idx[k]);
    let ions = ions_by_hand(&recipe, &peaks, &idx);
    run::evidence_sources_to(
        &mut Slice(&table),
        table.len() as u64,
        &hypo,
        &roles.minutes,
        Some(&roles),
        Some((mz, 1.0)),
        &recipe,
        &MemBudget::mb(mzlab_core::budget_auto::native_auto_mb()),
        Some(RowSources {
            stored: &mut again,
            open: &mut reopen,
            ranking: Some(&ranking),
            ions: ions.as_ref(),
        }),
        &mut with_tp,
    )
    .unwrap();
    let mut out = Vec::new();
    let parent = format!(r#"{{"neutral":"{FORMULA}","adduct":"[M+H]+","rt":1}}"#);
    run_to_with(
        &mut Slice(&with_tp),
        with_tp.len() as u64,
        (&parent, &hypo.registry.to_json(), 1),
        &LinkParams::default(),
        &mut reopen,
        &mut Vec::<Index<std::fs::File>>::new(),
        &mut out,
    )
    .unwrap();
    out
}

#[test]
fn the_plan_gives_the_table_with_the_view_and_the_interpretation_of_the_page() {
    let Some(out) = series("plan") else { return };
    let dir = fixture(
        &out,
        &format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#),
        &hypotheses(),
    );
    let got = run(&dir, "{}").unwrap();
    // `features.align`, `features.gapfill` and `tp.link` open each index once
    let opens = crate::flow_base::flow_indexes_tests::take(&dir);
    assert_eq!(opens.len(), NAMES.len(), "{opens:?}");
    assert!(opens.iter().all(|(_, n)| *n == 3), "{opens:?}");
    assert_eq!(got, by_hand(&dir, &|_| {}, RULES));
    let (t, _) = read_table_from(&mut Slice(&got), got.len() as u64).unwrap();
    assert_eq!(
        t.tp.status.len(),
        t.len(),
        "the view of the products is there"
    );
    assert!(
        store::read_meta(&mut Slice(&got), got.len() as u64)
            .unwrap()
            .is_some(),
        "so is the interpretation"
    );
    // a second run reads its steps from the folder and gives the same bytes
    assert_eq!(got, run(&dir, "{}").unwrap());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn the_thresholds_reach_the_interpretation_and_a_wrong_input_is_refused() {
    let Some(out) = series("thresholds") else {
        return;
    };
    let dir = fixture(
        &out,
        &format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#),
        &hypotheses(),
    );
    let got = run(&dir, r#"{"purity_min":0.99,"select_ppm":3}"#).unwrap();
    let (meta, _) = store::read_meta(&mut Slice(&got), got.len() as u64)
        .unwrap()
        .unwrap();
    let params = meta.get("params").unwrap();
    assert_eq!(params.get("purity_min").and_then(|v| v.f64()), Some(0.99));
    assert_eq!(params.get("select_ppm").and_then(|v| v.f64()), Some(3.0));
    // hypotheses that are not the ones of this parent
    std::fs::write(dir.join("hyp.json"), "{}").unwrap();
    assert!(run(&dir, "{}").is_err());
    let _ = std::fs::remove_dir_all(&out);
}

/// The registry of a `tp.generate` with three generations, a cap, the log or the filter: `tp.link` reads the parameters from the registry, so the plan gives
/// the bytes of the calls of the page under those parameters; a registry no run could make (here one with a hypothesis taken out) is still refused.
#[test]
fn a_registry_of_three_generations_is_linked_under_its_own_parameters() {
    let Some(out) = series("generations") else {
        return;
    };
    let parent = format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#);
    let make = |tune: &dyn Fn(&mut HypoParams)| {
        let mut hp = HypoParams::default();
        tune(&mut hp);
        let inp = Inputs {
            parent: FORMULA,
            suspects: None,
            families: &[],
            imported: &[],
            fragments: &[],
            groups: None,
        };
        let rules = Rules::parse_profile(RULES, None).unwrap();
        generate(&rules, &inp, &hp).unwrap().to_json()
    };
    let cases: [&dyn Fn(&mut HypoParams); 4] = [
        &|h| {
            h.max_steps = 3;
            h.max_per_generation = 5;
        },
        &|h| {
            h.max_steps = 3;
            h.generation_log = true;
        },
        &|h| {
            h.formula_filter = true;
            h.filter_steps = 3;
        },
        // an observed M+2/M from a `raw-isotopes/1` record: the registry carries its file and sigma
        &|h| {
            h.formula_filter = true;
            h.m2_ref = Some(0.25);
            h.m2_obs = Some(M2Obs {
                file: "dark.mzML".into(),
                sigma: Some(0.01),
            });
        },
    ];
    for tune in cases {
        let dir = fixture(&out, &parent, &make(tune));
        let got = run(&dir, "{}").unwrap();
        assert_eq!(got, by_hand(&dir, tune, RULES));
    }
    // not a registry of `tp.generate`: one hypothesis taken out of the text
    let text = make(cases[0]);
    let cut = text.find("{\"id\":3,").expect("a third hypothesis");
    let end = cut + text[cut..].find("},{").unwrap() + 3;
    let dir = fixture(&out, &parent, &format!("{}{}", &text[..cut], &text[end..]));
    let err = run(&dir, "{}").unwrap_err();
    assert!(err.contains("err.flow.link.hypotheses"), "{err}");
    // a filter block whose counts no run could write (one digit added to `m2_off`) is refused too
    let text = make(cases[3]);
    assert!(text.contains("\"m2_sigma\":0.01"), "{text}");
    let dir = fixture(&out, &parent, &text.replace("\"m2_off\":", "\"m2_off\":9"));
    let err = run(&dir, "{}").unwrap_err();
    assert!(err.contains("err.flow.link.hypotheses"), "{err}");
    let _ = std::fs::remove_dir_all(&out);
}

/// The roles of the samples reach the run: with a t0 the report has no warning, without one `tp.link` records `warn.flow.link.noT0`.
#[test]
fn a_series_without_t0_is_flagged_in_the_report() {
    let Some(out) = series("not0") else { return };
    let dir = fixture(
        &out,
        &format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#),
        &hypotheses(),
    );
    let flagged = |dir: &Path| {
        let (_, prov) =
            crate::flow::run_plan(plan("{}").as_bytes(), dir, &dir.join("work"), 2, None).unwrap();
        prov.contains(crate::flow_link::WARN_NO_T0)
    };
    assert!(!flagged(&dir), "t0 is there");
    let roles =
        TpRoles::from_json(&std::fs::read_to_string(dir.join("samples.json")).unwrap()).unwrap();
    assert!(!crate::flow_link::no_t0(&roles));
    let files: Vec<_> = NAMES
        .iter()
        .map(|n| {
            (
                format!("{}.mzML", n.replace("_t0", "_untimed")),
                String::new(),
                String::new(),
            )
        })
        .collect();
    // the roles read from untimed names, under the names of the files of the table (the samples are matched to them by name)
    let untimed = to_json(&propose(&files)).replace("_untimed", "_t0");
    assert!(crate::flow_link::no_t0(
        &TpRoles::from_json(&untimed).unwrap()
    ));
    std::fs::write(dir.join("samples.json"), untimed).unwrap();
    assert!(flagged(&dir), "the report says the series has no t0");
    let _ = std::fs::remove_dir_all(&out);
}

/// A series without times (by voltage, pH or dose): the samples are the treated files of gate 1, the products come out and the record says no time was
/// there. Without a treated file, or without one to compare it with, the error names the missing role.
#[test]
fn a_series_without_times_gives_its_products_and_a_missing_role_is_named() {
    let Some(out) = series("notimes") else { return };
    // the values of the fixture are invented, so the score of the engine does not apply to them: this test is about the roles
    let params = r#"{"min_score":-99}"#;
    let parent = format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#);
    let dir = fixture(&out, &parent, &hypotheses());
    let timed = std::fs::read(dir.join("samples.json")).unwrap();
    let products = |bytes: &[u8]| -> Vec<u64> {
        let (t, _) = read_table_from(&mut Slice(bytes), bytes.len() as u64).unwrap();
        let rows = (0..t.len()).filter(|&r| t.tp.status[r] == mzlab_feat::tp::ST_TP);
        rows.map(|r| t.mz[r].to_bits()).collect()
    };
    let want = products(&run(&dir, params).unwrap());
    assert!(!want.is_empty());
    // the same files without times: the treated ones have the kind `role`, the controls `control`
    let link = |role: &str, control: &str| {
        let mut list = mzlab_core::samples::from_json(&timed).unwrap();
        for s in &mut list {
            s.kind = if s.role() == "sample" { role } else { control }.into();
            s.set_time(None, "min");
        }
        std::fs::write(dir.join("samples.json"), to_json(&list)).unwrap();
        let work = dir.join("work");
        let got = crate::flow::run_plan(plan(params).as_bytes(), &dir, &work, 2, None);
        got.unwrap().1
    };
    let prov = link("sample", "blank");
    assert!(prov.contains(crate::flow_link::WARN_NO_TIMES), "{prov}");
    let got = products(&std::fs::read(dir.join("work/lnk.mzfeat")).unwrap());
    assert!(want.iter().all(|m| got.contains(m)), "{want:?} {got:?}");
    let prov = link("blank", "blank");
    assert!(prov.contains("err.flow.link.noTreated"), "{prov}");
    let prov = link("sample", "sample");
    assert!(prov.contains("err.flow.link.noControl"), "{prov}");
    let _ = std::fs::remove_dir_all(&out);
}

/// A rule file of its own (one hydroxylation) on the `rules` port of `tp.link`: the registry made with it is linked, the bytes are those of the page's
/// calls under that file, and without the port (the bundled rules) the same registry is still refused.
#[test]
fn a_registry_made_with_a_user_rule_file_is_linked_through_the_rules_port() {
    let Some(out) = series("rules_port") else {
        return;
    };
    let own = br#"{"format":"regole_tp","version":3,"default_profile":"p","profiles":{"p":{"rules":[{"id":"oh","name":"hydroxylation","formula_delta":"+O","max_steps":1,"prediction_level":3,"source":"transformation_table","rt_direction":"more_polar"}]}}}"#;
    let inp = Inputs {
        parent: FORMULA,
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: None,
    };
    let rules = Rules::parse_profile(own, None).unwrap();
    let hyp = generate(&rules, &inp, &HypoParams::default())
        .unwrap()
        .to_json();
    let dir = fixture(
        &out,
        &format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#),
        &hyp,
    );
    std::fs::write(dir.join("rules.json"), own).unwrap();
    let err = run(&dir, "{}").unwrap_err();
    assert!(err.contains("err.flow.link.hypotheses"), "{err}");
    let with_port = plan("{}")
        .replace(
            r#"{"name":"hyp.json","type":"transform"}"#,
            r#"{"name":"hyp.json","type":"transform"},{"name":"rules.json","type":"transform"}"#,
        )
        .replace(
            r#""hypotheses":"file:hyp.json""#,
            r#""hypotheses":"file:hyp.json","rules":"file:rules.json""#,
        );
    let (done, prov) =
        crate::flow::run_plan(with_port.as_bytes(), &dir, &dir.join("work"), 2, None).unwrap();
    assert!(
        done.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let got = std::fs::read(dir.join("work/lnk.mzfeat")).unwrap();
    assert_eq!(got, by_hand(&dir, &|_| {}, own));
    // a rule file other than the one the registry was made with is refused too
    std::fs::write(dir.join("rules.json"), RULES).unwrap();
    std::fs::create_dir_all(dir.join("work2")).unwrap();
    let (_, prov) =
        crate::flow::run_plan(with_port.as_bytes(), &dir, &dir.join("work2"), 2, None).unwrap();
    assert!(prov.contains("err.flow.link.hypotheses"), "{prov}");
    let _ = std::fs::remove_dir_all(&out);
}

// `lib.rs` is at its line limit, so the plan with BioTransformer lists hangs here.
#[path = "flow_link_biot_tests.rs"]
mod biot;
#[path = "flow_link_member_tests.rs"]
mod member;

/// The `.mzfeat` of `tp.link` cannot carry the pairing notes: they are its `pairing` output (`tp-pairing/1`), which the run record lists. A sample whose file
/// is not in the series is left out and a file with no sample takes the role of its name; the hr `.wasm` gives the same bytes (`tests/test_link_biot_wasm.py`).
#[test]
fn the_pairing_choices_are_a_document_of_the_run() {
    let Some(out) = series("pairing") else { return };
    let dir = fixture(
        &out,
        &format!(r#"{{"formula":"{FORMULA}","rt":1.0}}"#),
        &hypotheses(),
    );
    let files: Vec<_> = NAMES
        .iter()
        .filter(|n| !n.ends_with("dark"))
        .chain(&["SIN_gone"])
        .map(|n| (format!("{n}.mzML"), String::new(), String::new()))
        .collect();
    std::fs::write(dir.join("samples.json"), to_json(&propose(&files))).unwrap();
    let (_, prov) =
        crate::flow::run_plan(plan("{}").as_bytes(), &dir, &dir.join("work"), 2, None).unwrap();
    assert!(prov.contains("lnk.pairing.json"), "{prov}");
    let doc = std::fs::read_to_string(dir.join("work/lnk.pairing.json")).unwrap();
    assert_eq!(
        doc,
        concat!(
            r#"{"schema":"tp-pairing/1","pairing":[{"action":"left_out","file":"SIN_gone.mzML","role":"sample","evidence":""},"#,
            r#"{"action":"proposed","file":"SIN_dark.mzML","role":"dark","evidence":"dark"}]}"#
        )
    );
    let _ = std::fs::remove_dir_all(&out);
}
