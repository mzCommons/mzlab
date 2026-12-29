//! `flow auto` with the TP option: how the molecule is read (name, formula, ambiguity, impossible), the chain of each kind of group, and what is never done
//! (no kinetics from one file, no MRM chain, no guess among several records).

use mzlab_core::flow::auto::{compile, Auto, Facts, Options};
use mzlab_core::flow::auto_tp::{parent_json, Candidate, Parent, TpRequest};
use mzlab_core::flow::{auto_json, check, plan_json, Platform};
use std::path::Path;

fn f(name: &str, acq: &str, res: &str, pol: i8) -> Facts {
    Facts {
        name: name.into(),
        sha256: format!(
            "{:0>64}",
            name.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        ),
        bytes: Some(10),
        kind: "mzml".into(),
        acquisition: acq.into(),
        resolution: res.into(),
        polarity: vec![pol],
        lc: "inst".into(),
        mixed: false,
        windows_ok: false,
        samples: 1,
        sample: String::new(),
        container: String::new(),
        lock_mass: String::new(),
        functions: String::new(),
        role: String::new(),
        time_min: None,
        polarity_from: String::new(),
        acquired: String::new(),
    }
}

fn cand(id: &str, name: &str, formula: &str, smiles: &str) -> Candidate {
    Candidate {
        id: id.into(),
        name: name.into(),
        formula: formula.into(),
        smiles: smiles.into(),
        synonyms: vec![],
    }
}

fn run(files: &[Facts], tp: TpRequest) -> Auto {
    let opts = Options {
        tp: Some(tp),
        ..Options::default()
    };
    compile(files, &opts, &crate::flow::steps()).unwrap()
}

fn ethanol() -> TpRequest {
    TpRequest {
        query: "Ethanol".into(),
        candidates: vec![cand("a1", "ethanol", "C2H6O", "CCO")],
        ..TpRequest::default()
    }
}

fn hr_series() -> Vec<Facts> {
    ["blank_1.mzML", "s_t0.mzML", "s_30min.mzML", "s_60min.mzML"]
        .iter()
        .map(|n| f(n, "dda", "hr", 1))
        .collect()
}

fn steps_of(a: &Auto) -> Vec<String> {
    a.groups[0]
        .plan
        .steps
        .iter()
        .map(|s| s.id.clone())
        .collect()
}

#[test]
fn a_name_of_the_catalogue_gets_the_hr_chain_that_passes_the_check() {
    let a = run(&hr_series(), ethanol());
    assert!(matches!(a.tp, Some(Parent::Found(_))));
    let g = &a.groups[0];
    assert!(g.problems.is_empty(), "{:?}", g.problems);
    let ids = steps_of(&a);
    for id in [
        "tpg", "tpl", "tpf", "tps", "tpu", "tpq", "tpn", "tpd", "tpp",
    ] {
        assert!(ids.contains(&id.to_string()), "{id} in {ids:?}");
    }
    let t = g.tp.as_ref().unwrap();
    assert_eq!((t.status, t.adduct.as_str()), ("planned", "[M+H]+"));
    // C2H6O = 46.041865; plus a proton
    assert!((t.expected_mz.unwrap() - 47.049141).abs() < 1e-5);
    // the areas of the products come from a high-resolution window, not from the half dalton of a unit one
    for id in ["tpu", "tpq"] {
        let s = g.plan.steps.iter().find(|s| s.id == id).unwrap();
        let da = s.params.iter().find(|(k, _)| k == "da").map(|(_, v)| v);
        assert_eq!(da.and_then(|v| v.f64()), Some(0.01), "{id}");
    }
    let text = plan_json(&g.plan);
    assert!(
        text.contains("\"max_per_generation\":100") && text.contains("\"generation_log\":true")
    );
    assert!(check(&g.plan, &crate::flow::steps(), Platform::Native).is_empty());
}

#[test]
fn the_search_does_not_need_the_parent_in_the_files_and_says_so_before_start() {
    let a = run(&hr_series(), ethanol());
    assert!(a.groups[0]
        .notes
        .iter()
        .any(|n| n.contains("runs even if the parent is absent")));
}

#[test]
fn several_records_for_one_name_are_never_guessed() {
    let mut r = ethanol();
    r.candidates.push(cand("a2", "ETHANOL", "C2H6O", "CCO"));
    let a = run(&hr_series(), r);
    assert!(matches!(&a.tp, Some(Parent::Ambiguous(l)) if l.len() == 2));
    assert_eq!(a.groups[0].tp.as_ref().unwrap().status, "no_parent");
    assert!(!steps_of(&a).contains(&"tpg".to_string()));
    assert!(auto_json(&a).contains("\"state\":\"ambiguous\""));
}

#[test]
fn an_impossible_formula_and_an_unknown_name_stop_the_chain() {
    for (q, key) in [("Zz5H2", "impossible"), ("Nothingine", "unknown")] {
        let a = run(
            &hr_series(),
            TpRequest {
                query: q.into(),
                ..TpRequest::default()
            },
        );
        assert_eq!(a.tp.as_ref().unwrap().key(), key, "{q}");
        assert!(!steps_of(&a).contains(&"tpg".to_string()));
    }
}

#[test]
fn a_formula_without_structure_is_searched_and_the_group_says_the_rules_with_groups_are_off() {
    let a = run(
        &hr_series(),
        TpRequest {
            query: "C9H10O3".into(),
            ..TpRequest::default()
        },
    );
    assert_eq!(a.tp, Some(Parent::Formula("C9H10O3".into())));
    let ids = steps_of(&a);
    assert!(ids.contains(&"tpg".to_string()) && ids.contains(&"tpn".to_string()));
    assert!(!ids.contains(&"tpp".to_string()), "a formula has no zones");
    assert!(a.groups[0].notes.iter().any(|n| n.contains("formula only")));
}

#[test]
fn isomers_of_a_formula_do_not_turn_a_formula_into_a_record() {
    let r = TpRequest {
        query: "C2H6O".into(),
        candidates: vec![
            cand("a1", "ethanol", "C2H6O", "CCO"),
            cand("a2", "dimethyl ether", "C2H6O", "COC"),
        ],
        ..TpRequest::default()
    };
    assert_eq!(resolve_of(r), Parent::Formula("C2H6O".into()));
}

fn resolve_of(r: TpRequest) -> Parent {
    mzlab_core::flow::auto_tp::resolve(&r)
}

#[test]
fn a_unit_resolution_group_gets_the_weak_dig_apart_and_mrm_gets_no_chain() {
    let files = vec![
        f("s_1.mzML", "full", "lr", 1),
        f("s_2.mzML", "full", "lr", 1),
        f("m_1.mzML", "mrm", "lr", 1),
    ];
    let a = run(&files, ethanol());
    let lr = a.groups.iter().find(|g| g.preset == "q1").unwrap();
    assert!(lr.problems.is_empty(), "{:?}", lr.problems);
    assert_eq!(lr.tp.as_ref().unwrap().status, "weak");
    assert!(
        lr.plan.steps.iter().any(|s| s.id == "tpd") && !lr.plan.steps.iter().any(|s| s.id == "tpl")
    );
    let mrm = a.groups.iter().find(|g| g.preset == "mrm").unwrap();
    assert_eq!(mrm.tp.as_ref().unwrap().status, "not_acquired");
    assert!(mrm.notes.iter().any(|n| n.contains("not acquired")));
    assert!(!mrm.plan.steps.iter().any(|s| s.id.starts_with("tp")));
}

#[test]
fn kinetics_need_confirmed_roles_and_more_than_one_time() {
    // one file: never
    let one = run(
        &[f("s_30min.mzML", "dda", "hr", 1)],
        TpRequest {
            roles_confirmed: true,
            ..ethanol()
        },
    );
    assert!(!steps_of(&one).contains(&"tpk".to_string()));
    assert_eq!(one.groups[0].tp.as_ref().unwrap().kinetics, "no_times");
    // times in the names but not confirmed: no step
    let un = run(&hr_series(), ethanol());
    assert_eq!(
        un.groups[0].tp.as_ref().unwrap().kinetics,
        "needs_confirmation"
    );
    assert!(!steps_of(&un).contains(&"tpk".to_string()));
    // confirmed: the step is planned and the plan still checks
    let ok = run(
        &hr_series(),
        TpRequest {
            roles_confirmed: true,
            ..ethanol()
        },
    );
    assert_eq!(ok.groups[0].tp.as_ref().unwrap().kinetics, "ready");
    let judged = ["tpk", "tpo", "tpe"];
    assert!(judged.iter().all(|i| steps_of(&ok).iter().any(|s| s == i)));
    for a in [&one, &un] {
        assert!(!judged.iter().any(|i| steps_of(a).iter().any(|s| s == i)));
    }
    assert!(
        ok.groups[0].problems.is_empty(),
        "{:?}",
        ok.groups[0].problems
    );
}

#[test]
fn the_cap_and_the_adduct_follow_the_request_and_the_negative_group_takes_its_own() {
    let r = TpRequest {
        max_per_generation: 40,
        ..ethanol()
    };
    let a = run(
        &[
            f("n_1.mzML", "dda", "hr", -1),
            f("n_2.mzML", "dda", "hr", -1),
        ],
        r,
    );
    let t = a.groups[0].tp.as_ref().unwrap();
    assert_eq!(t.adduct, "[M-H]-");
    assert!(plan_json(&a.groups[0].plan).contains("\"max_per_generation\":40"));
    let bad = run(
        &hr_series(),
        TpRequest {
            adduct: "[M-H]-".into(),
            ..ethanol()
        },
    );
    assert_eq!(bad.groups[0].tp.as_ref().unwrap().status, "polarity");
}

/// The adduct asked reaches the search: `tp.generate` takes it, `parent.json` says it, and a plan with the default adduct keeps its bytes.
#[test]
fn the_adduct_asked_reaches_the_steps_and_the_default_one_leaves_the_plan_as_it_was() {
    let with = |files: &[Facts], adduct: &str| {
        let r = TpRequest {
            adduct: adduct.into(),
            ..ethanol()
        };
        let a = run(files, r);
        (plan_json(&a.groups[0].plan), a.groups[0].notes.join(" "))
    };
    let (sodium, _) = with(&hr_series(), "[M+Na]+");
    assert_eq!(
        sodium.matches("\"adduct\":\"[M+Na]+\"").count(),
        1,
        "{sodium}"
    );
    assert_eq!(with(&hr_series(), "[M+H]+").0, with(&hr_series(), "").0);
    assert!(!with(&hr_series(), "").0.contains("adduct"));
    // unit resolution: only the parent takes the adduct, and the plan says so
    let lr = [
        f("s_t0.mzML", "full", "lr", 1),
        f("s_30min.mzML", "full", "lr", 1),
    ];
    assert!(with(&lr, "[M+Na]+")
        .1
        .contains("[M+Na]+ is used for the parent only"));
    let file = |adduct: &str| parent_json(&Parent::Formula("C2H6O".into()), adduct, "").unwrap();
    assert!(file("[M+Na]+").contains("\"adduct\":\"[M+Na]+\""));
    assert!(!file("[M+H]+").contains("adduct"));
}

#[test]
fn the_dialog_and_the_flag_take_a_set_of_reactions() {
    use mzlab_core::flow::auto_input::tp_request;
    let doc = |extra: &str| format!("{{\"query\":\"ethanol\"{extra}}}");
    assert_eq!(tp_request(&doc("")).unwrap().profile, "");
    assert_eq!(
        tp_request(&doc(",\"profile\":\"metabolism_I_II\""))
            .unwrap()
            .profile,
        "metabolism_I_II"
    );
    assert!(tp_request(&doc(",\"profile\":\"a b\"")).is_err());
    // a name the rule file lacks and a frozen set stop at the flag, with the key the engine gives
    for (name, key) in [
        ("nothing", "error.hypo.profile"),
        ("ozone_chlorine", "error.hypo.profileFrozen"),
    ] {
        let mut o = Options {
            tp: Some(TpRequest {
                query: "ethanol".into(),
                profile: name.into(),
                ..TpRequest::default()
            }),
            ..Options::default()
        };
        let out = super::tp_args::resolve(&mut o).unwrap_err();
        assert_eq!(
            out.error.as_ref().map(|e| e.key.as_str()),
            Some(key),
            "{name}"
        );
    }
}

#[test]
fn without_the_option_the_bytes_are_those_of_flow_auto() {
    let plain = compile(&hr_series(), &Options::default(), &crate::flow::steps()).unwrap();
    assert!(!auto_json(&plain).contains("\"tp\""));
}

/// End to end on the synthetic identity series (invented molecules, `tools/feat_synthetic.py`): `flow auto --tp` writes the plan, the plan runs, and the
/// target list of the missing products holds every true product of the answer file. Skipped without python3 and numpy.
#[test]
fn the_plan_of_the_option_runs_on_the_synthetic_series_and_covers_every_true_product() {
    let Some(dir) = crate::flow_link_tests::series("autotp") else {
        return;
    };
    let files = dir.join("identita");
    let work = dir.join("run");
    std::fs::create_dir_all(work.join("out")).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let mut args: Vec<String> = ["SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]
        .iter()
        .map(|n| {
            files
                .join(format!("{n}.mzML"))
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let plans = dir.join("plans");
    args.extend(
        ["--tp", crate::flow_link_tests::FORMULA, "--out"]
            .map(String::from)
            .into_iter()
            .chain([plans.to_string_lossy().into_owned(), "--json".into()]),
    );
    let o = super::run(args);
    assert_eq!(o.code, 0, "{}", String::from_utf8_lossy(&o.stdout));
    // the expected m/z of the dialog is the parent of the answer file (SIN-001, [M+H]+)
    assert!(String::from_utf8_lossy(&o.stdout).contains("\"expected_mz\":434.210804"));
    for n in ["SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"] {
        std::fs::copy(
            files.join(format!("{n}.mzML")),
            work.join(format!("{n}.mzML")),
        )
        .unwrap();
    }
    std::fs::copy(plans.join("g1/samples.json"), work.join("samples.json")).unwrap();
    std::fs::copy(plans.join("g1/parent.json"), work.join("parent.json")).unwrap();
    let plan = std::fs::read(plans.join("g1/mzflow.json")).unwrap();
    let (done, prov) = crate::flow::run_plan(&plan, &work, &work.join("out"), 2, None).unwrap();
    assert!(
        done.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let targets = std::fs::read_to_string(work.join("out/tpu.csv")).unwrap();
    let mz_of_targets: Vec<f64> = targets
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').nth(1)?.parse().ok())
        .collect();
    let truth = std::fs::read_to_string(files.join("verita.csv")).unwrap();
    let products: Vec<f64> = truth
        .lines()
        .skip(1)
        .filter(|l| l.split(',').nth(1).is_some_and(|r| r.starts_with("tp")))
        .filter_map(|l| l.split(',').nth(2)?.parse().ok())
        .collect();
    assert!(!products.is_empty());
    for m in products {
        assert!(
            mz_of_targets.iter().any(|t| (t - m).abs() < 0.003),
            "product {m} is not a target"
        );
    }
    the_csv_is_the_table_of_the_page(&work);
    the_filter_reads_the_table_of_the_products(&files, &dir.join("plans2"), &work);
    check_structure_sidecar(&dir);
}

fn check_structure_sidecar(dir: &Path) {
    use crate::flow_link_tests::{fixture, plan};
    assert!(!dir.join("run/out/tp-hypotheses.json").exists());
    // Invented graph with the same neutral formula as the synthetic parent.
    let parent = r#"{"smiles":"CCCCCCOc1ccc(NC(=O)Nc2ccc(S(=O)(=O)NCCC)cc2)cc1","rt":1}"#;
    let work = fixture(dir, parent, "");
    // Supply the known synthetic product through the imported list, keeping the standard score gates.
    std::fs::write(
        work.join("mine.csv"),
        concat!(
            "Metabolite ID,Molecular formula,Reaction,Enzyme(s),Biosystem,Precursor ID,SMILES\n",
            "SYN0001,C23H29N3O7S,Oxidation,Test,Synthetic,parent,",
            "O=CCCCCCOc1ccc(NC(=O)Nc2ccc(S(=O)(=O)NCCC)cc2C(=O)O)cc1\n"
        ),
    )
    .unwrap();
    let plan = plan("{}")
        .replace(r#"{"name":"hyp.json","type":"transform"}"#, r#"{"name":"mine.csv","type":"structure"}"#)
        .replace("file:hyp.json", "gen.hypotheses")
        .replace(r#"{"id":"lnk""#, r#"{"id":"gen","step":"tp.generate@1","in":{"parent":"file:parent.json","imported":["file:mine.csv"]}},{"id":"tpl""#);
    let out = work.join("structure");
    std::fs::create_dir_all(&out).unwrap();
    let (done, prov) = crate::flow::run_plan(plan.as_bytes(), &work, &out, 2, None).unwrap();
    assert!(
        done.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let bytes = std::fs::read(out.join("tp-hypotheses.json")).unwrap();
    let doc = mzlab_core::json::parse(&bytes).unwrap();
    assert_eq!(doc.get("schema").unwrap().str(), Some("tp-hypotheses/1"));
    let table = std::fs::read(out.join("tpl.mzfeat")).unwrap();
    let (t, _) = mzlab_feat::store::read_table(&table).unwrap();
    let rows = doc.get("rows").unwrap();
    let mut assessed = 0;
    for i in 0..t.len() {
        if let Some(h) = rows.get(&t.id(i).to_string()) {
            assert_eq!(t.tp.status[i], mzlab_feat::tp::ST_TP);
            assert!(h.get("tier").is_some());
            assessed += 1;
        }
    }
    assert!(assessed > 0);
}

fn the_filter_reads_the_table_of_the_products(files: &Path, plans: &Path, work: &Path) {
    // with a row filter: the view and the CSV are made on the table with the products, not on the one before them
    let areas: Vec<f64> = page_rows(work).iter().map(|r| r.2).collect();
    let mut sorted = areas.clone();
    sorted.sort_by(f64::total_cmp);
    let cut = sorted[sorted.len() / 2];
    let o = super::run(filtered(files, plans, cut));
    assert_eq!(o.code, 0, "{}", String::from_utf8_lossy(&o.stdout));
    let plan = std::fs::read(plans.join("g1/mzflow.json")).unwrap();
    let (_, prov) = crate::flow::run_plan(&plan, work, &work.join("out"), 2, None).unwrap();
    assert!(!prov.contains("\"error\""), "{prov}");
    let kept: Vec<String> = page_rows(work)
        .into_iter()
        .filter(|r| r.2 >= cut)
        .map(|r| r.0)
        .collect();
    let csv: Vec<String> = csv_rows(work, "tpc").into_iter().map(|r| r.0).collect();
    assert!(!kept.is_empty() && kept.len() < areas.len());
    assert_eq!(csv, kept);
}

/// The arguments of a plan with the molecule and the smallest area of a row.
fn filtered(files: &Path, out: &Path, area: f64) -> Vec<String> {
    let mut args: Vec<String> = ["SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]
        .iter()
        .map(|n| files.join(format!("{n}.mzML")).to_string_lossy().into())
        .collect();
    let set = format!("flt.min_area={area}");
    let out = out.to_string_lossy();
    let more = ["--tp", crate::flow_link_tests::FORMULA, "--set", &set];
    args.extend(more.iter().map(|a| a.to_string()));
    args.extend(["--out", &out, "--json"].map(String::from));
    args
}

/// ID, status and largest area of the rows of `tpl.mzfeat`, the table the page shows.
fn page_rows(work: &Path) -> Vec<(String, String, f64)> {
    let bytes = std::fs::read(work.join("out/tpl.mzfeat")).unwrap();
    let (t, _) = mzlab_feat::store::read_table(&bytes).unwrap();
    (0..t.len())
        .map(|r| {
            let cells = &t.area[r * t.n_files..(r + 1) * t.n_files];
            let area = cells.iter().copied().fold(0.0, f64::max);
            let word = mzlab_feat::tp::status_word(t.tp.status[r]);
            (t.id(r).to_string(), word.to_string(), area)
        })
        .collect()
}

/// ID and `tp_status` of the rows of a CSV of the run.
fn csv_rows(work: &Path, step: &str) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(work.join(format!("out/{step}.csv"))).unwrap();
    let mut lines = text.lines().map(|l| l.split(',').collect::<Vec<_>>());
    let head = lines.next().unwrap();
    let status = head.iter().position(|h| *h == "tp_status");
    lines
        .map(|l| {
            let word = status.map_or("", |c| l[c]);
            (l[0].to_string(), word.to_string())
        })
        .collect()
}

fn the_csv_is_the_table_of_the_page(work: &Path) {
    let page: Vec<_> = page_rows(work).into_iter().map(|r| (r.0, r.1)).collect();
    assert_eq!(csv_rows(work, "tpc"), page);
    // the plain table has no status, and never more rows
    let plain = csv_rows(work, "csv");
    assert!(page.iter().any(|r| r.1 == "parent"));
    assert!(plain.len() <= page.len() && plain.iter().all(|r| r.1.is_empty()));
}

#[test]
fn a_group_without_a_file_to_compare_with_says_so_before_the_run() {
    let missing = |names: &[&str]| {
        let files: Vec<Facts> = names.iter().map(|n| f(n, "dda", "hr", 1)).collect();
        let a = run(&files, ethanol());
        let line = crate::flow_run::link_warning(&a.groups[0].plan, &a.groups[0].samples_json);
        let said = a.groups[0].tp.as_ref().unwrap().missing;
        assert_eq!(line.is_some(), !said.is_empty(), "{line:?}");
        assert_eq!(auto_json(&a).contains("\"missing\":"), !said.is_empty());
        said
    };
    assert_eq!(missing(&["mix_a.mzML", "mix_b.mzML"]), "control");
    assert_eq!(missing(&["blank_1.mzML", "blank_2.mzML"]), "treated");
    assert_eq!(missing(&["mix_a.mzML", "blank_1.mzML"]), "");
    // the time zero of a series is read from its names
    assert_eq!(
        missing(&["C0_Lamp.mzML", "C2_Lamp.mzML", "C5_Lamp.mzML"]),
        ""
    );
}

#[path = "flow_auto_course_tests.rs"]
mod course;

#[path = "flow_auto_profile_tests.rs"]
mod profiles;
