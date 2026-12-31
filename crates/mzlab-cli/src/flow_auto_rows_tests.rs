//! The two row switches of `flow auto` (`--set flt.blank_ratio=3`, `--set flt.qc_cv_max=30`): the plan gets `table.filter`, and the table it exports is the
//! filtered one; a group that cannot judge a rule leaves it out and says so.

use mzlab_core::flow::auto::{compile, Auto, Facts, Group, Options};
use mzlab_core::flow::{plan_json, Plan};
use mzlab_core::json::{parse, Value};

use super::tests::{f, run};

fn asked(files: &[Facts], sets: &[&str]) -> mzlab_core::error::Result<Auto> {
    let opts = Options {
        preset: "auto".into(),
        sets: sets.iter().map(|s| s.to_string()).collect(),
        ..Options::default()
    };
    compile(files, &opts, &crate::flow::steps())
}

fn series(acq: &str, res: &str, pol: i8, names: &[&str]) -> Vec<Facts> {
    names.iter().map(|n| f(n, acq, res, pol)).collect()
}

/// The parameters of the filter as text, and what the export reads.
fn rows(g: &Group) -> (Option<String>, String) {
    let plan = parse(plan_json(&g.plan).as_bytes()).unwrap();
    let step = |id: &str| {
        let all = plan.get("steps").unwrap().arr();
        all.iter()
            .find(|s| s.get("id").and_then(Value::str) == Some(id))
            .cloned()
    };
    let table = step("csv").unwrap();
    let table = table.get("in").unwrap().get("table").unwrap();
    let table = table.str().or(table.arr().first().and_then(Value::str));
    let given = step("flt").map(|s| {
        let Some(Value::Obj(ps)) = s.get("params") else {
            return String::new();
        };
        let one = |(k, v): &(String, Value)| format!("{k}={}", v.f64().unwrap());
        ps.iter().map(one).collect::<Vec<_>>().join(" ")
    });
    (given, table.unwrap().to_string())
}

const FULL: &[&str] = &[
    "blank_1.mzML",
    "s_5min.mzML",
    "s_10min.mzML",
    "qc_1.mzML",
    "qc_2.mzML",
    "qc_3.mzML",
];

#[test]
fn every_preset_takes_the_two_switches_and_exports_the_rows_kept() {
    let sets = ["flt.blank_ratio=3", "flt.qc_cv_max=30"];
    for (acq, res) in [("full", "lr"), ("dda", "hr"), ("mrm", "lr")] {
        let r = asked(&series(acq, res, 1, FULL), &sets).unwrap();
        let g = &r.groups[0];
        assert!(g.problems.is_empty(), "{acq}: {:?}", g.problems);
        let want = (
            Some("blank_ratio=3 qc_cv_max=30".to_string()),
            "flt.table".into(),
        );
        assert_eq!(rows(g), want, "{acq}");
        let told = |p: &str| {
            let d = g.decisions.iter().find(|d| d.param == p).unwrap();
            (d.instance.as_str(), d.origin)
        };
        assert_eq!(told("blank_ratio"), ("flt", "edit"));
        assert_eq!(told("qc_cv_max"), ("flt", "edit"));
    }
}

#[test]
fn without_the_switches_the_plan_is_the_one_it_was() {
    let r = run(&series("dda", "hr", 1, FULL), "auto");
    assert_eq!(rows(&r.groups[0]), (None, "gap.table".into()));
    let r = run(&series("mrm", "lr", 1, FULL), "auto");
    assert_eq!(rows(&r.groups[0]), (None, "mrm.table".into()));
}

#[test]
fn a_rule_a_group_cannot_judge_is_left_out_of_that_group_alone() {
    let mut files = series("full", "lr", 1, &["blank_1.mzML", "s_5min.mzML"]);
    files.extend(series("full", "lr", -1, &["n_5min.mzML", "qc_1.mzML"]));
    let r = asked(&files, &["flt.blank_ratio=3", "flt.qc_cv_max=30"]).unwrap();
    let of = |pol: i8| r.groups.iter().find(|g| g.polarity == pol).unwrap();
    let (pos, neg) = (of(1), of(-1));
    assert_eq!(
        rows(pos),
        (Some("blank_ratio=3".into()), "flt.table".into())
    );
    assert!(pos.notes.iter().any(|n| n.contains("0 QC files")));
    // no rule is left: no filter, and the export reads the whole table
    assert_eq!(rows(neg), (None, "gap.table".into()));
    assert!(neg
        .notes
        .iter()
        .any(|n| n.contains("no file of this group")));
    assert!(neg.notes.iter().any(|n| n.contains("1 QC files")));
    assert!(neg.problems.is_empty() && pos.problems.is_empty());
    let steps = |p: &Plan| p.steps.iter().any(|s| s.id == "flt");
    assert!(steps(&pos.plan) && !steps(&neg.plan));
    // fewer QC files are enough when the user says so
    let two = series("full", "lr", 1, &["s_5min.mzML", "qc_1.mzML", "qc_2.mzML"]);
    let r = asked(&two, &["flt.qc_cv_max=30", "flt.qc_min_files=2"]).unwrap();
    let kept = Some("qc_cv_max=30 qc_min_files=2".to_string());
    assert_eq!(rows(&r.groups[0]).0, kept);
}

#[test]
fn a_wrong_edit_of_the_filter_is_refused_even_when_no_group_keeps_it() {
    let files = series("full", "lr", 1, &["s_5min.mzML"]);
    for bad in ["flt.no_such=1", "flt.blank_ratio=many"] {
        assert_eq!(asked(&files, &[bad]).unwrap_err().key, "err.cli.set");
    }
}

#[test]
fn an_edit_of_identify_adds_its_step_to_the_accurate_mass_presets_only() {
    let has = |acq: &str, res: &str, sets: &[&str]| {
        let r = asked(&series(acq, res, 1, FULL), sets)?;
        assert!(
            r.groups[0].problems.is_empty(),
            "{:?}",
            r.groups[0].problems
        );
        let ids = r.groups[0].plan.steps.iter().map(|s| s.id.clone());
        Ok::<_, mzlab_core::error::Error>(
            ids.filter(|i| ["frm", "cls", "flt", "hal", "bkg"].contains(&i.as_str()))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        has("dda", "hr", &["frm.tol_ppm=5"]).unwrap(),
        ["frm", "cls"]
    );
    let both = ["frm.tol_ppm=5", "flt.blank_ratio=3"];
    assert_eq!(has("full", "hr", &both).unwrap(), ["frm", "cls", "flt"]);
    assert!(has("dda", "hr", &[]).unwrap().is_empty());
    let all = ["frm.tol_ppm=5", "bkg.ppm=5", "hal.ppm=5"];
    assert_eq!(
        has("dia", "hr", &all).unwrap(),
        ["hal", "bkg", "frm", "cls"]
    );
    // the classes read the formulas: their settings alone ask for nothing
    assert!(has("dda", "hr", &["cls.count_first=true"]).is_err());
    // a nominal mass has no formula, contaminant or isotope pattern: the edit names a step this preset does not know
    for one in all {
        assert!(has("full", "lr", &[one]).is_err());
    }
}

#[test]
fn the_trend_needs_two_times_and_the_check_of_the_values_needs_nothing() {
    let ids = |names: &[&str], res: &str| {
        let r = asked(
            &series("full", res, 1, names),
            &["trd.min_fold=2", "pls.width_max=30"],
        );
        let g = r.unwrap().groups.remove(0);
        assert!(g.problems.is_empty(), "{:?}", g.problems);
        let of = |id: &str| g.plan.steps.iter().any(|s| s.id == id);
        let said = g
            .notes
            .iter()
            .any(|n| n.starts_with("the trend is left out"));
        (of("trd"), of("pls"), said)
    };
    for res in ["hr", "lr"] {
        assert_eq!(
            ids(&["s_t0.mzML", "s_30min.mzML"], res),
            (true, true, false)
        );
        assert_eq!(
            ids(&["s_5min.mzML", "s_30min.mzML"], res),
            (true, true, false)
        );
        assert_eq!(
            ids(&["s_30min.mzML", "blank_1.mzML"], res),
            (false, true, true)
        );
    }
    // no edit, no step
    let r = asked(&series("full", "hr", 1, FULL), &[]).unwrap();
    assert!(!r.groups[0]
        .plan
        .steps
        .iter()
        .any(|s| s.id == "trd" || s.id == "pls"));
}

/// The parameters of the comparison of the conditions, and whether a note says that they are a proposal.
fn conditions(names: &[&str], res: &str, sets: &[&str]) -> (Option<String>, bool) {
    let r = asked(&series("full", res, 1, names), sets).unwrap();
    let g = &r.groups[0];
    assert!(g.problems.is_empty(), "{:?}", g.problems);
    let step = g.plan.steps.iter().find(|s| s.id == "cnd");
    let one = |(k, v): &(String, Value)| format!("{k}={}", v.str().unwrap_or("true"));
    let said = g.notes.iter().any(|n| n.starts_with("proposed from"));
    (
        step.map(|s| s.params.iter().map(one).collect::<Vec<_>>().join(" | ")),
        said,
    )
}

#[test]
fn a_study_without_times_compares_its_conditions_and_a_timed_one_does_not() {
    let study = ["blank_1.mzML", "acid_1.mzML", "acid_2.mzML", "base_1.mzML"];
    for res in ["hr", "lr"] {
        let want = "conditions=acid=acid_1.mzML,acid_2.mzML;base=base_1.mzML | proposed=true";
        assert_eq!(conditions(&study, res, &[]), (Some(want.into()), true));
        assert_eq!(conditions(FULL, res, &[]), (None, false));
    }
    // what the user writes is no proposal, and nothing is added to it
    let set = ["cnd.conditions=a=acid*;b=base*"];
    let want = "conditions=a=acid*;b=base*";
    assert_eq!(conditions(&study, "hr", &set), (Some(want.into()), false));
}

#[test]
fn formulas_asked_of_files_with_ms2_are_ordered_with_the_spectra_too() {
    let ids = |acq: &str, sets: &[&str]| {
        let r = asked(&series(acq, "hr", 1, FULL), sets).unwrap();
        let g = &r.groups[0];
        assert!(g.problems.is_empty(), "{:?}", g.problems);
        let ids = g.plan.steps.iter().map(|s| s.id.clone());
        ids.filter(|i| ["ms2", "fms"].contains(&i.as_str()))
            .collect::<Vec<_>>()
    };
    for acq in ["dda", "ms2-targeted"] {
        assert_eq!(ids(acq, &["frm.tol_ppm=5"]), ["ms2", "fms"]);
        assert!(ids(acq, &[]).is_empty());
    }
    // without valid isolation windows a DIA file is planned on MS1 only
    assert!(ids("dia", &["frm.tol_ppm=5"]).is_empty());
    assert!(ids("full", &["frm.tol_ppm=5"]).is_empty());
    let mut dia = series("dia", "hr", 1, FULL);
    dia.iter_mut().for_each(|f| f.windows_ok = true);
    let r = asked(&dia, &["frm.tol_ppm=5"]).unwrap();
    let has = |id: &str| r.groups[0].plan.steps.iter().any(|s| s.id == id);
    assert!(has("ms2") && has("fms"), "{:?}", r.groups[0].notes);
}
