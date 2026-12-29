//! `flow auto`: groups, presets, roles, the edits of the user, and that site, app and CLI get the same bytes (they all call `mzlab_core::flow::auto`).

use mzlab_core::flow::auto::{compile, Auto, Facts, Library, Options};
use mzlab_core::flow::{auto_json, canonical, check, parse, plan_json, Platform};

pub(super) fn f(name: &str, acq: &str, res: &str, pol: i8) -> Facts {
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

pub(super) fn run(files: &[Facts], preset: &str) -> Auto {
    let opts = Options {
        preset: preset.into(),
        ..Options::default()
    };
    compile(files, &opts, &crate::flow::steps()).unwrap()
}

fn lr_series() -> Vec<Facts> {
    vec![
        f("blank_1.mzML", "full", "lr", 1),
        f("s_5min.mzML", "full", "lr", 1),
        f("s_10min.mzML", "full", "lr", 1),
    ]
}

#[test]
fn the_plan_bytes_do_not_depend_on_the_order_of_the_files() {
    let a = lr_series();
    let mut b = a.clone();
    b.reverse();
    assert_eq!(auto_json(&run(&a, "auto")), auto_json(&run(&b, "auto")));
}

#[test]
fn every_preset_makes_a_plan_that_passes_the_step_check_and_reruns_from_its_file() {
    let reg = crate::flow::steps();
    let cases = [
        (lr_series(), "q1"),
        // an ion trap: the same MS1 and product-ion scans as a Q1 file with EPI
        (vec![f("a.mzML", "dda", "lr", 1)], "q1"),
        (vec![f("a.mzML", "mrm", "lr", 1)], "mrm"),
        (
            vec![f("a.mzML", "dda", "hr", 1), f("b.mzML", "dda", "hr", 1)],
            "hrms",
        ),
    ];
    for (files, preset) in cases {
        let r = run(&files, "auto");
        assert_eq!(r.groups.len(), 1, "{preset}");
        let g = &r.groups[0];
        assert_eq!(g.preset, preset);
        assert!(g.problems.is_empty(), "{preset}: {:?}", g.problems);
        // the exported plan is a plan: it parses again to the same bytes and checks
        let text = plan_json(&g.plan);
        let again = parse(text.as_bytes()).unwrap();
        assert_eq!(plan_json(&again), text);
        assert!(check(&again, &reg, Platform::Native).is_empty());
    }
}

#[test]
fn files_that_cannot_be_aligned_together_are_split_with_a_reason() {
    let files = vec![
        f("a_pos.mzML", "full", "hr", 1),
        f("b_neg.mzML", "full", "hr", -1),
        f("c_unit.mzML", "full", "lr", 1),
        f("d_dda.mzML", "dda", "hr", 1),
        Facts {
            lc: "other".into(),
            ..f("e_lc.mzML", "full", "hr", 1)
        },
    ];
    let r = run(&files, "auto");
    assert_eq!(r.groups.len(), 5);
    assert!(r
        .groups
        .iter()
        .all(|g| g.files.len() == 1 && !g.reason.is_empty()));
    assert_eq!(r.groups.iter().filter(|g| g.preset == "q1").count(), 1);
    let neg = r.groups.iter().find(|g| g.files == ["b_neg.mzML"]).unwrap();
    assert_eq!(neg.polarity, -1);
    let det = neg
        .decisions
        .iter()
        .find(|d| d.instance == "det" && d.param == "polarity")
        .unwrap();
    assert_eq!((det.value.as_str(), det.origin), ("-1", "group"));
}

#[test]
fn a_duplicate_file_and_unknown_metadata_are_left_out_and_said() {
    let mut files = lr_series();
    files.push(Facts {
        name: "copy.mzML".into(),
        ..files[1].clone()
    });
    files.push(Facts {
        resolution: String::new(),
        ..f("x.mzML", "full", "", 1)
    });
    files.push(Facts {
        polarity: vec![],
        ..f("y.mzML", "full", "lr", 1)
    });
    files.push(f("w.mzML", "msn", "hr", 1));
    files.push(f("v.mzML", "weird", "hr", 1));
    let r = run(&files, "auto");
    let why: Vec<_> = r
        .skipped
        .iter()
        .map(|s| (s.file.as_str(), s.reason))
        .collect();
    assert_eq!(
        why,
        [
            ("s_5min.mzML", "duplicate"),
            ("v.mzML", "unknown_acquisition"),
            ("w.mzML", "not_lc_ms"),
            ("x.mzML", "unknown_resolution"),
            ("y.mzML", "unknown_polarity")
        ]
    );
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.groups[0].files.len(), 3);
}

#[test]
fn roles_come_from_the_names_and_a_doubtful_name_is_a_sample_shown_as_doubtful() {
    let r = run(
        &[
            f("Blank_01.mzML", "full", "lr", 1),
            f("run7.mzML", "full", "lr", 1),
            f("std_5ppm.mzML", "full", "lr", 1),
        ],
        "auto",
    );
    let role = |n: &str| {
        r.groups[0]
            .roles
            .iter()
            .find(|x| x.file == n)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (
            role("Blank_01.mzML").role.as_str(),
            role("Blank_01.mzML").doubtful
        ),
        ("blank", false)
    );
    assert_eq!(
        (role("run7.mzML").role.as_str(), role("run7.mzML").doubtful),
        ("sample", true)
    );
    // the list is written in the order of the names, never by position in the call
    let json = &r.groups[0].samples_json;
    assert!(json.find("Blank_01").unwrap() < json.find("run7").unwrap());
}

#[test]
fn dia_needs_valid_windows_and_otherwise_stays_ms1() {
    let none = run(&[f("a.mzML", "dia", "hr", 1)], "auto");
    assert_eq!(none.groups[0].preset, "hrms");
    assert!(none.groups[0].reason.contains("MS1 only"));
    let ok = run(
        &[Facts {
            mixed: false,
            windows_ok: true,
            ..f("a.mzML", "dia", "hr", 1)
        }],
        "auto",
    );
    assert_eq!(ok.groups[0].preset, "dia");
    assert!(
        ok.groups[0].problems.is_empty(),
        "{:?}",
        ok.groups[0].problems
    );
    // a DIA run names no precursor: its spectra are made from the rows of the table, and only then can a library be searched
    let ms2 = ok.groups[0].plan.steps.iter().find(|s| s.id == "ms2");
    let text = plan_json(&ok.groups[0].plan);
    assert!(
        ms2.is_some() && text.contains("\"dia_pseudo\":true"),
        "{text}"
    );
    assert!(!text.contains("spectra.match"), "{text}");
}

#[test]
fn a_preset_that_does_not_fit_leaves_the_files_out_with_the_reason() {
    let r = run(&lr_series(), "hrms");
    assert!(r.groups.is_empty());
    assert!(r.skipped.iter().all(|s| s.reason == "preset_mismatch"));
    assert!(compile(
        &lr_series(),
        &Options {
            preset: "nope".into(),
            ..Options::default()
        },
        &crate::flow::steps()
    )
    .is_err());
}

#[test]
fn the_match_needs_a_library_and_a_missing_one_is_said() {
    let files = vec![f("a.mzML", "dda", "hr", 1)];
    let without = run(&files, "auto");
    assert!(without.groups[0]
        .notes
        .iter()
        .any(|n| n.contains("no library")));
    assert!(!without.groups[0]
        .plan
        .steps
        .iter()
        .any(|s| s.step == "table.match" || s.step == "annot.level"));
    let opts = Options {
        preset: "auto".into(),
        libraries: vec![Library {
            name: "lib.mzlib".into(),
            sha256: "ab".repeat(32),
            bytes: Some(5),
        }],
        ..Options::default()
    };
    let with = compile(&files, &opts, &crate::flow::steps()).unwrap();
    // the hits alone name nothing: the level step turns them into the names of the rows
    for step in ["table.match", "annot.level"] {
        let steps = &with.groups[0].plan.steps;
        assert!(steps.iter().any(|s| s.step == step), "{step}");
    }
    assert!(
        with.groups[0].problems.is_empty(),
        "{:?}",
        with.groups[0].problems
    );
}

#[test]
fn a_container_with_several_samples_plans_the_first_and_says_so() {
    let r = run(
        &[Facts {
            samples: 3,
            ..f("run.wiff", "full", "lr", 1)
        }],
        "auto",
    );
    assert!(r.groups[0].notes.iter().any(|n| n.contains("3 samples")));
}

#[test]
fn an_edit_of_the_user_wins_and_is_logged_as_an_edit() {
    let opts = Options {
        preset: "auto".into(),
        sets: vec!["det.min_height=9000".into()],
        ..Options::default()
    };
    let r = compile(&lr_series(), &opts, &crate::flow::steps()).unwrap();
    let d = r.groups[0]
        .decisions
        .iter()
        .find(|d| d.instance == "det" && d.param == "min_height")
        .unwrap();
    assert_eq!((d.value.as_str(), d.origin), ("9000", "edit"));
    let bad = Options {
        preset: "auto".into(),
        sets: vec!["det.nope=1".into()],
        ..Options::default()
    };
    assert!(compile(&lr_series(), &bad, &crate::flow::steps()).is_err());
}

#[test]
fn every_value_of_the_decisions_has_origin_unit_and_reason() {
    let r = run(&lr_series(), "auto");
    for d in &r.groups[0].decisions {
        assert!(["recipe", "group", "estimate", "edit"].contains(&d.origin));
        assert!(!d.reason.is_empty(), "{}.{}", d.instance, d.param);
    }
    let tol = r.groups[0]
        .decisions
        .iter()
        .find(|d| d.instance == "ali" && d.param == "tol_da" && d.origin == "recipe")
        .unwrap();
    assert_eq!(tol.unit, "Da");
}

/// `MAX_GAP` of `trace_params.rs` is 1 (detect; the gap fill reads 2 from its own default) and the detect default says so: the resolved plan of every preset carries it.
#[test]
fn the_detect_gap_is_one_in_the_resolved_plan() {
    let reg = crate::flow::steps();
    for g in run(&lr_series(), "auto")
        .groups
        .iter()
        .chain(run(&[f("a.mzML", "dda", "hr", 1)], "auto").groups.iter())
    {
        let det = g
            .plan
            .steps
            .iter()
            .find(|s| s.step == "features.detect")
            .unwrap();
        let step = reg.iter().find(|s| s.id == "features.detect").unwrap();
        let text = canonical(det, step).unwrap().text();
        assert!(text.contains("\"max_gap\":1"), "{text}");
    }
}

#[test]
fn the_cli_writes_one_plan_and_one_sample_list_per_group() {
    let dir = std::env::temp_dir().join(format!("mzlab-flow-auto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let r = run(&lr_series(), "auto");
    assert!(super::write_plans(&r, &dir).is_ok());
    let plan = std::fs::read(dir.join("g1/mzflow.json")).unwrap();
    assert!(parse(&plan).is_ok());
    assert!(dir.join("g1/samples.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_blank_without_ms2_joins_the_dda_group_of_its_series() {
    let files = vec![
        f("SIN_blank.mzML", "full", "hr", 1),
        f("SIN_t0.mzML", "dda", "hr", 1),
        f("SIN_t10min.mzML", "dda", "hr", 1),
    ];
    let r = run(&files, "auto");
    assert_eq!(
        r.groups.len(),
        1,
        "{:?}",
        r.groups.iter().map(|g| &g.files).collect::<Vec<_>>()
    );
    assert_eq!(r.groups[0].files.len(), 3);
    assert!(r.groups[0]
        .roles
        .iter()
        .any(|x| x.file == "SIN_blank.mzML" && x.role == "blank"));
    // the order of the files does not matter
    let mut b = files.clone();
    b.reverse();
    assert_eq!(auto_json(&r), auto_json(&run(&b, "auto")));
}

#[test]
fn a_full_scan_sample_is_not_pulled_into_a_dda_group_and_two_dda_groups_keep_the_blank_apart() {
    let own = run(
        &[
            f("SIN_blank.mzML", "full", "hr", 1),
            f("SIN_a.mzML", "dda", "hr", -1),
        ],
        "auto",
    );
    assert_eq!(own.groups.len(), 2, "another polarity: another group");
    let s = run(
        &[
            f("run_1.mzML", "full", "hr", 1),
            f("run_2.mzML", "dda", "hr", 1),
        ],
        "auto",
    );
    assert_eq!(
        s.groups.len(),
        2,
        "a full scan that is not a blank stays in its own group"
    );
}

#[test]
fn the_name_of_a_folded_blank_never_changes_the_mode_of_the_group() {
    let lib = Library {
        name: "lib.mzlib".into(),
        sha256: "ab".repeat(32),
        bytes: Some(5),
    };
    let opts = Options {
        preset: "auto".into(),
        libraries: vec![lib],
        ..Options::default()
    };
    let steps_of = |blank: &str| {
        let files = vec![
            f(blank, "full", "hr", 1),
            f("SIN_t0.mzML", "dda", "hr", 1),
            f("SIN_t10min.mzML", "dda", "hr", 1),
        ];
        let a = compile(&files, &opts, &crate::flow::steps()).unwrap();
        assert_eq!(a.groups.len(), 1, "{blank}");
        a.groups[0]
            .plan
            .steps
            .iter()
            .map(|s| s.step.clone())
            .collect::<Vec<_>>()
    };
    let (early, late) = (steps_of("SIN_blank.mzML"), steps_of("ZZZ_blank.mzML"));
    assert_eq!(early, late);
    assert!(
        early.iter().any(|s| s == "table.match")
            && early
                .iter()
                .any(|s| s.starts_with("features.link") || s.contains("link"))
    );
}

#[path = "flow_auto_waters_tests.rs"]
mod waters;
