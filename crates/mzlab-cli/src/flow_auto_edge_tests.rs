//! Edge cases of `flow auto` (#6355): mixed polarity, the dia preset, `--set` per group, library names, unreadable files.
use super::tests::{f, run};
use mzlab_core::flow::auto::{compile, Library, Options};

fn info_json(items: &[(&str, &str)]) -> Vec<u8> {
    let list: Vec<String> = items
        .iter()
        .map(|(mode, pol)| {
            format!(
                "{{\"hr\":true,\"info\":{{\"mode\":\"{mode}\",\"polarity\":\"{pol}\",\"sha256\":\"ab\",\"instrument\":\"inst\"}}}}"
            )
        })
        .collect();
    format!(
        "{{\"files\":[{{\"samples\":[{{\"items\":{{\"items\":[{}]}}}}]}}]}}",
        list.join(",")
    )
    .into_bytes()
}

#[test]
fn a_file_with_scans_of_both_polarities_is_in_a_group_for_each() {
    let items = [("full", "positive"), ("full", "negative")];
    let info = info_json(&items);
    let both = mzlab_core::flow::facts_of_info("mixed.mzML", "mzml", None, &info).unwrap();
    assert_eq!(both.polarity, vec![-1, 1]);
    let a = run(&[both.clone(), f("ok.mzML", "full", "hr", 1)], "auto");
    let of = |p: i8| a.groups.iter().find(|g| g.polarity == p).unwrap();
    assert!(of(1).files.iter().any(|n| n == "mixed.mzML"));
    assert_eq!(of(-1).files, ["mixed.mzML"]);
    let note = "1 of 1 files hold scans of both polarities: this group reads the negative ones";
    assert!(of(-1).notes.iter().any(|n| n == note));
    // a preset that does not take it leaves it out once
    let a = run(&[both], "mrm");
    assert!(a.groups.is_empty());
    assert_eq!(a.skipped.len(), 1);
}

#[test]
fn a_file_without_a_polarity_is_positive_when_it_says_electron_ionization_else_the_user_answers() {
    let read = |extra: &str| {
        let doc = String::from_utf8(info_json(&[("full", "unknown")])).unwrap();
        let doc = doc.replace("\"instrument\"", &format!("{extra}\"instrument\""));
        mzlab_core::flow::facts_of_info("a.mzML", "mzml", None, doc.as_bytes()).unwrap()
    };
    let said = |a: &mzlab_core::flow::auto::Auto| {
        let g = &a.groups[0];
        let d = g.decisions.iter().find(|d| d.param == "polarity").unwrap();
        assert!(g.notes.contains(&d.reason), "{:?}", g.notes);
        (g.polarity, d.reason.clone())
    };
    let gc = read("\"ei\":true,");
    assert_eq!(
        (gc.polarity.as_slice(), gc.polarity_from.as_str()),
        (&[1][..], "ei")
    );
    let (p, why) = said(&run(std::slice::from_ref(&gc), "auto"));
    assert!(
        p == 1 && why.contains("deduced from electron ionization"),
        "{why}"
    );

    let mut mute = read("");
    assert_eq!(
        run(std::slice::from_ref(&mute), "auto").skipped[0].reason,
        "unknown_polarity"
    );
    mute.answer_polarity(-1);
    let (p, why) = said(&run(std::slice::from_ref(&mute), "auto"));
    assert!(
        p == -1 && why.contains("negative is the answer of the user"),
        "{why}"
    );

    // a file that declares its polarity keeps it, and its plan does not change
    let declared = f("ok.mzML", "dda", "hr", 1);
    let mut asked = declared.clone();
    asked.answer_polarity(-1);
    assert_eq!(asked, declared);
    let r = run(&[declared], "auto");
    assert!(
        !r.groups[0].notes.iter().any(|n| n.contains("polarity")),
        "{:?}",
        r.groups[0].notes
    );
}

#[test]
fn preset_dia_on_a_file_that_is_not_dia_is_a_mismatch_and_dia_without_windows_keeps_ms1_only() {
    for (acq, res) in [("full", "lr"), ("mrm", "lr"), ("dda", "hr")] {
        let a = run(&[f("x.mzML", acq, res, 1)], "dia");
        assert!(a.groups.is_empty(), "{acq}");
        assert_eq!(a.skipped[0].reason, "preset_mismatch", "{acq}");
    }
    let opts = Options {
        preset: "dia".into(),
        libraries: vec![Library {
            name: "lib.mzlib".into(),
            sha256: "ab".repeat(32),
            bytes: Some(5),
        }],
        ..Options::default()
    };
    let a = compile(&[f("d.mzML", "dia", "hr", 1)], &opts, &crate::flow::steps()).unwrap();
    let steps: Vec<_> = a.groups[0]
        .plan
        .steps
        .iter()
        .map(|s| s.step.as_str())
        .collect();
    assert!(a.groups[0].reason.contains("MS1 only"));
    assert!(
        !steps.contains(&"table.match") && !steps.iter().any(|s| s.contains("ms2_link")),
        "{steps:?}"
    );
    assert!(a.groups[0].problems.is_empty());
}

#[test]
fn an_edit_goes_to_the_groups_that_hold_the_step_and_fails_only_when_none_does() {
    let files = [f("a.mzML", "dda", "hr", 1), f("m.mzML", "mrm", "lr", 1)];
    let opts = |set: &str| Options {
        sets: vec![set.into()],
        ..Options::default()
    };
    let reg = crate::flow::steps();
    let a = compile(&files, &opts("det.min_height=1000"), &reg).unwrap();
    assert_eq!(a.groups.len(), 2);
    assert!(a
        .groups
        .iter()
        .any(|g| g.decisions.iter().any(|d| d.origin == "edit")));
    let e = compile(&files, &opts("nope.min_height=1000"), &reg).unwrap_err();
    assert_eq!(e.key, "err.cli.set");
}

#[test]
fn two_libraries_with_one_file_name_or_a_name_the_plan_keeps_are_refused() {
    let lib = |n: &str| Library {
        name: n.into(),
        sha256: "ab".repeat(32),
        bytes: Some(5),
    };
    for libs in [
        vec![lib("lib.msp"), lib("lib.msp")],
        vec![lib("samples.json")],
    ] {
        let opts = Options {
            libraries: libs,
            ..Options::default()
        };
        let e = compile(&[f("a.mzML", "dda", "hr", 1)], &opts, &crate::flow::steps()).unwrap_err();
        assert_eq!(e.key, "err.flow.auto.library");
    }
}

#[test]
fn an_unreadable_file_is_left_out_and_the_others_are_planned() {
    let dir = std::env::temp_dir().join(format!("flow_auto_unreadable_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let junk = dir.join("junk.mzML");
    std::fs::write(&junk, b"not a file of any reader").unwrap();
    let good = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/HRMS-0min.mzML");
    let o = super::run(vec![
        junk.to_string_lossy().into_owned(),
        good.to_string_lossy().into_owned(),
        "--json".into(),
        "--dry-run".into(),
    ]);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(text.contains("\"unreadable\""), "{text}");
    assert!(
        text.contains("\"groups\":[{"),
        "the readable file is planned: {text}"
    );
    // nothing readable at all: the failure of the first file is the answer
    let o = super::run(vec![junk.to_string_lossy().into_owned(), "--json".into()]);
    assert_ne!(o.code, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn when_every_file_is_left_out_auto_and_batch_say_which_and_why() {
    let good = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/HRMS-0min.mzML");
    let args = || {
        let file = good.to_string_lossy().into_owned();
        [&file, "--preset", "mrm", "--json", "--dry-run"].map(String::from)
    };
    for (name, o) in [
        ("auto", super::run(args().to_vec())),
        ("batch", super::super::flow_batch::run(args().to_vec())),
    ] {
        assert_ne!(o.code, 0, "{name}");
        for part in [
            "1 of 1 files left out",
            "HRMS-0min.mzML: preset_mismatch",
            "--preset",
        ] {
            assert!(o.stderr.contains(part), "{name}: {}", o.stderr);
        }
    }
}

#[test]
fn no_plan_names_every_file_and_what_the_preset_takes() {
    let files = [f("a.mzML", "sim", "hr", 1), f("b.mzML", "mrm", "hr", 1)];
    let text = super::none_planned(&run(&files, "q1"));
    for part in [
        "2 of 2 files left out",
        "  a.mzML: preset_mismatch, preset q1 does not take sim at hr resolution; it takes full, dda, sim, epi, ms2-targeted at lr resolution\n",
        "  b.mzML: preset_mismatch, preset q1 does not take mrm at hr resolution",
    ] {
        assert!(text.contains(part), "{text}");
    }
    // the choice of the program says the same as the preset asked by name
    let auto = super::none_planned(&run(&files[..1], "auto"));
    assert!(
        auto.contains("it takes full, dda, ms2-targeted at hr"),
        "{auto}"
    );
}

#[test]
fn a_library_that_no_step_reads_is_said_with_the_reason() {
    let notes = |acq: &str, res: &str, library: bool| {
        let lib = Library {
            name: "lib.mzlib".into(),
            sha256: "ab".repeat(32),
            bytes: Some(5),
        };
        let opts = Options {
            preset: "auto".into(),
            libraries: library.then_some(lib).into_iter().collect(),
            ..Options::default()
        };
        let a = compile(&[f("a.mzML", acq, res, 1)], &opts, &crate::flow::steps()).unwrap();
        if res == "lr" && acq != "mrm" {
            let group = &a.groups[0];
            assert_eq!(group.preset, "q1");
            assert!(
                group.problems.is_empty(),
                "{acq} {library} {:?}",
                group.problems
            );
            if let Some(level) = group.plan.steps.iter().find(|s| s.step == "annot.level") {
                assert!(level
                    .params
                    .iter()
                    .any(|(k, v)| k == "resolution" && v.str() == Some("unit")));
            }
            for step in ["table.match", "annot.level", "export.annotations"] {
                assert_eq!(
                    group.plan.steps.iter().any(|s| s.step == step),
                    library && acq != "full",
                    "{acq} {step}"
                );
            }
        }
        let list = a.groups[0].notes.iter();
        let said: Vec<_> = list.filter(|n| n.contains("library")).cloned().collect();
        let text = super::text_of(&a);
        assert!(said
            .iter()
            .all(|n| text.contains(&format!("  note: {n}\n"))));
        said.join("; ")
    };
    let (q1, mrm) = (
        "these files have no MS2 spectra to match",
        "preset mrm has no library",
    );
    for (acq, res, said) in [
        ("full", "lr", q1),
        ("mrm", "lr", mrm),
        ("full", "hr", "no MS2"),
    ] {
        let n = notes(acq, res, true);
        assert!(
            n.contains("the library is not used") && n.contains(said),
            "{acq} {res}: {n}"
        );
        assert_eq!(notes(acq, res, false), "", "{acq} {res}");
    }
    for acq in ["dda", "ms2-targeted", "epi"] {
        assert_eq!(notes(acq, "lr", true), "");
        assert!(notes(acq, "lr", false).contains("no library given"));
    }
    assert_eq!(notes("dda", "hr", true), "");
    assert!(notes("dda", "hr", false).contains("no library given"));
}

#[test]
fn a_missing_value_does_not_consume_the_json_flag() {
    for flag in [
        "--out",
        "--lib",
        "--lists",
        "--suspects",
        "--tp",
        "--preset",
    ] {
        let args = ["flow", "auto", "study.mzML", "--dry-run", flag, "--json"].map(String::from);
        let result = crate::execute(&args);
        assert_eq!(result.code, crate::exit::USAGE, "{flag}");
        let body = String::from_utf8(result.stdout).unwrap();
        assert!(body.contains("err.cli.usage"), "{body}");
        assert!(body.contains(&format!("{flag} needs a value")), "{body}");
    }
}
