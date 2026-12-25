//! `estimate` (AU-6) on the synthetic mzML of the flow tests: each file's numbers are the ones `features.estimate` writes in a plan, the medians are computed from
//! them, the `--set` lines of `--emit-set` are accepted by the checker, and the exit codes and the shape of the contract hold.

use mzlab_core::flow::{check, parse, Platform};
use mzlab_core::json::{self, Value};

use crate::execute;
use crate::flow::steps;
use crate::flow_run::apply_set;
use crate::flow_run_tests::{fixture, p};

fn run(args: &[&str]) -> crate::Outcome {
    let mut a = vec!["estimate".to_string()];
    a.extend(args.iter().map(|x| x.to_string()));
    execute(&a)
}

fn doc(args: &[&str]) -> Value {
    let o = run(args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    json::parse(&o.stdout).expect("JSON")
}

fn paths(d: &std::path::Path) -> Vec<String> {
    ["s_t000", "s_t010", "s_t030"]
        .iter()
        .map(|k| p(&d.join("data").join(format!("{k}.mzML"))).to_string())
        .collect()
}

#[test]
fn the_files_carry_the_numbers_of_the_plan_step_and_the_medians_follow_from_them() {
    let (d, _) = fixture("estimate_cmd");
    let files = paths(&d);
    let mut args: Vec<&str> = files.iter().map(String::as_str).collect();
    args.extend(["--axis", "da", "--json"]);
    let v = doc(&args);
    assert_eq!(v.get("schema").and_then(Value::str), Some("estimate/1"));
    assert!(v.get("citation").is_some());
    let s = v.get("summary").unwrap();
    assert_eq!(s.get("files").and_then(Value::f64), Some(3.0));
    assert_eq!(s.get("estimated").and_then(Value::f64), Some(3.0));
    // the same numbers as the step in a plan
    let plan = std::fs::read_to_string(d.join("plan.json"))
        .unwrap()
        .replace(
            "{\"id\":\"det\"",
            "{\"id\":\"est\",\"step\":\"features.estimate@1\",\"in\":{\"index\":[\"idx.index\"]},\"params\":{\"axis\":\"Da\"}},\n{\"id\":\"det\"",
        );
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    crate::flow::run_plan(plan.as_bytes(), &d.join("data"), &work, 1, None).unwrap();
    for (i, k) in ["s_t000", "s_t010", "s_t030"].iter().enumerate() {
        let want = json::parse(
            std::fs::read_to_string(work.join(format!("est-{k}.json")))
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
        let got = &v.get("files").unwrap().arr()[i];
        for key in [
            "n",
            "noise",
            "min_height",
            "ppm",
            "fwhm",
            "rt_tol",
            "dead",
            "da",
            "axis",
            "polarity",
        ] {
            assert_eq!(
                got.get(key).map(mzlab_core::flow::value_text),
                want.get(key).map(mzlab_core::flow::value_text),
                "{k} {key}"
            );
        }
    }
    // each median is the median of its per-file values
    let mut seen = 0;
    for val in v.get("values").unwrap().arr() {
        let mut xs: Vec<f64> = val
            .get("per_file")
            .unwrap()
            .arr()
            .iter()
            .filter_map(|f| f.get("value").and_then(Value::f64))
            .collect();
        xs.sort_by(f64::total_cmp);
        let med = val.get("median").and_then(Value::f64);
        match xs.len() {
            0 => assert!(med.is_none()),
            n => {
                let want = if n % 2 == 1 {
                    xs[n / 2]
                } else {
                    (xs[n / 2 - 1] + xs[n / 2]) / 2.0
                };
                assert_eq!(med, Some(want));
                assert_eq!(val.get("min").and_then(Value::f64), Some(xs[0]));
                assert_eq!(val.get("max").and_then(Value::f64), Some(xs[n - 1]));
                seen += 1;
            }
        }
    }
    assert!(seen >= 2, "only {seen} values were measured");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn emit_set_prints_lines_for_the_instances_of_the_plan_and_the_checker_accepts_them() {
    let (d, _) = fixture("estimate_set");
    let files = paths(&d);
    let plan_path = p(&d.join("plan.json")).to_string();
    let mut args: Vec<&str> = files.iter().map(String::as_str).collect();
    args.extend(["--axis", "da", "--emit-set", &plan_path]);
    let o = run(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.contains("--set det.min_height="), "{text}");
    assert!(text.contains("# min_height: median of 3 file(s)"), "{text}");
    let reg = steps();
    let mut plan = parse(&std::fs::read(d.join("plan.json")).unwrap()).unwrap();
    let mut n = 0;
    for line in text.lines() {
        let set = line
            .trim_start_matches("--set ")
            .split("   #")
            .next()
            .unwrap();
        apply_set(&mut plan, &reg, set).unwrap_or_else(|e| panic!("{set}: {e}"));
        n += 1;
    }
    assert!(n >= 2);
    let bad: Vec<&str> = check(&plan, &reg, Platform::Native)
        .iter()
        .map(|p| p.error_key)
        .filter(|k| k.starts_with("err.flow.param"))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
    // the plan on disk is untouched and a second run gives the same lines
    assert_eq!(run(&args).stdout, text.as_bytes());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_other_axis_is_skipped_with_its_reason_and_few_files_are_noted_not_refused() {
    let (d, _) = fixture("estimate_axis");
    let files = paths(&d);
    let v = doc(&[&files[0], "--axis", "da", "--json"]);
    let skipped = v.get("skipped").unwrap().arr();
    assert!(skipped
        .iter()
        .any(|s| s.get("param").and_then(Value::str) == Some("ppm")
            && s.get("reason").and_then(Value::str) == Some("axis")));
    let notes = v.get("notes").unwrap().arr();
    assert!(notes
        .iter()
        .any(|n| n.get("key").and_then(Value::str) == Some("note.estimate.fewFiles")));
    // no plan: the instance is the last part of the step id
    assert!(v.get("params").unwrap().arr().iter().any(|p| p
        .get("set")
        .and_then(Value::str)
        .is_some_and(|s| s.starts_with("detect."))));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_parameter_a_value_can_set_exists_in_its_step() {
    let reg = steps();
    for (step, param, algorithm) in mzlab_core::estimates::targets() {
        let s = reg
            .iter()
            .filter(|s| s.id == step)
            .max_by_key(|s| s.version)
            .unwrap_or_else(|| panic!("no step {step}"));
        let found = if algorithm.is_empty() {
            s.param(param)
        } else {
            s.algorithm_param(algorithm, param)
        };
        assert!(found.is_some(), "{step} has no parameter {param}");
    }
}

#[test]
fn exit_codes_a_missing_file_4_usage_2_a_bad_plan_3_and_a_file_that_cannot_be_read_1() {
    assert_eq!(run(&["no/such/file.mzML"]).code, 4);
    assert_eq!(run(&[]).code, 2);
    let (d, _) = fixture("estimate_exit");
    let files = paths(&d);
    assert_eq!(run(&[&files[0], "--axis", "x"]).code, 2);
    assert_eq!(run(&[&files[0], "--polarity", "2"]).code, 2);
    assert_eq!(run(&[&files[0], "--emit-set", &files[0]]).code, 3);
    assert_eq!(run(&[&files[0], "--emit-set", "no/plan.json"]).code, 4);
    // a file that is not a data file: its entry has the error, the readable one is answered, exit 1
    let junk = d.join("junk.mzML");
    std::fs::write(&junk, b"not xml").unwrap();
    let o = run(&[&files[0], p(&junk), "--json"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    // exit 1 is one `error/1`; the estimate of the readable file rides in `report`
    let e = json::parse(&o.stdout).unwrap();
    assert_eq!(e.get("schema").and_then(Value::str), Some("error/1"));
    let v = e.get("report").unwrap();
    assert_eq!(
        v.get("summary")
            .and_then(|s| s.get("no_estimate"))
            .and_then(Value::f64),
        Some(1.0)
    );
    assert!(v.get("files").unwrap().arr()[1].get("error").is_some());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_json_is_the_core_document_plus_the_citation_member_and_nothing_else() {
    let (d, _) = fixture("estimate_bytes");
    let files = paths(&d);
    let mut args: Vec<&str> = files.iter().map(String::as_str).collect();
    args.extend(["--axis", "da", "--json"]);
    let o = run(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    let v = json::parse(text.as_bytes()).unwrap();
    // the body the command gave the core: the files of the document, no plan
    let body = format!(
        "{{\"files\":{},\"plan\":null}}",
        mzlab_core::jsonb::write(v.get("files").unwrap())
    );
    let core = mzlab_core::estimates::route(&body).unwrap();
    // the `blank` member is the blank route's text on the same files (roles from the names), added before the citation
    let blank_body = format!(
        "{{\"files\":{},\"samples\":null}}",
        mzlab_core::jsonb::write(v.get("files").unwrap())
    );
    let blank = mzlab_core::estimates_blank::route(&blank_body).unwrap();
    let core = format!(
        "{},\"blank\":{}}}\n",
        core.trim_end().strip_suffix('}').unwrap(),
        blank.trim_end()
    );
    let cut = text.rfind(",\"citation\":").expect("citation member");
    assert_eq!(format!("{}}}\n", &text[..cut]), core);
    // the group that fed each proposal is named in its rule and in the `--emit-set` comment
    let plan = d.join("plan.json");
    let o = run(&[&files[0], &files[1], "--axis", "da", "--emit-set", p(&plan)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let lines = String::from_utf8(o.stdout).unwrap();
    assert!(lines.contains("polarity 1 axis Da"), "{lines}");
    let rule = v.get("params").unwrap().arr()[0]
        .get("rule")
        .and_then(Value::str)
        .unwrap();
    assert!(rule.contains("polarity 1 and axis Da"), "{rule}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_citation_is_added_only_to_an_object() {
    assert!(crate::estimate_cmd::with_citation("{\"a\":1}\n").ends_with("}\n"));
    assert!(crate::estimate_cmd::with_citation("{\"a\":1}\n").contains(",\"citation\":"));
    assert_eq!(crate::estimate_cmd::with_citation("[1]"), "[1]");
    assert_eq!(crate::estimate_cmd::with_citation(""), "");
}

#[test]
fn usage_errors_carry_their_keys() {
    let (d, _) = fixture("estimate_keys");
    let files = paths(&d);
    for (a, key) in [
        (vec![], "err.cli.estimate.needsFile"),
        (
            vec![files[0].as_str(), "--axis", "x"],
            "err.cli.estimate.axis",
        ),
        (
            vec![files[0].as_str(), "--polarity", "2"],
            "err.cli.estimate.polarity",
        ),
    ] {
        let o = run(&a);
        assert_eq!(o.code, 2);
        assert!(o.stderr.contains(key), "{key}: {}", o.stderr);
    }
    // the settings of the search do nothing without it
    for (flag, value) in [
        ("--files", "2"),
        ("--budget", "20s"),
        ("--weights", "iso=2"),
    ] {
        let o = run(&[files[0].as_str(), flag, value]);
        assert_eq!(o.code, 2);
        assert!(
            o.stderr.contains(&format!("{flag} goes with --optimize")),
            "{}",
            o.stderr
        );
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[path = "estimate_blank_tests.rs"]
mod blank;
#[path = "estimate_drift_tests.rs"]
mod drift;
#[path = "estimate_nominal_tests.rs"]
mod nominal;
#[path = "estimate_profile_tests.rs"]
mod profile;

/// Three synthetic `estimates/1` of one axis: FWHM 0.12 min (7.2 s) as the median, dead time 0.5 min.
pub(crate) fn synthetic_body(axis: &str, plan: &str) -> String {
    let file = |name: &str, k: f64| {
        format!(
            "{{\"schema\":\"estimates/1\",\"file\":\"{name}\",\"polarity\":1,\"axis\":\"{axis}\",\"n\":90,\
\"noise\":{{\"floor\":1000}},\"min_height\":{{\"value\":9000}},\"ppm\":{{\"value\":null,\"n\":0}},\
\"fwhm\":{{\"value\":{},\"n\":30}},\"rt_tol\":0.24,\"dead\":0.5,\"da\":{{\"value\":null,\"n\":0}},\"defect\":null}}",
            0.12 * k
        )
    };
    format!(
        "{{\"files\":[{},{},{}],\"plan\":{plan}}}",
        file("a.mzML", 1.0),
        file("b.mzML", 1.5),
        file("c.mzML", 0.75)
    )
}

fn proposal(v: &Value, set_start: &str) -> Option<Value> {
    v.get("params")?
        .arr()
        .iter()
        .find(|p| {
            p.get("set")
                .and_then(Value::str)
                .is_some_and(|s| s.starts_with(set_start))
        })
        .cloned()
}

#[test]
fn the_fwhm_sets_the_centwave_peak_width_and_the_dead_time_the_end_of_the_dead_volume() {
    let v = json::parse(
        mzlab_core::estimates::route(&synthetic_body("Da", "null"))
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    // 0.12 min = 7.2 s: from half to twice, in seconds; the evidence (min, max) is in seconds too
    let w = proposal(&v, "detect.peak_width_s=").expect("peak width");
    assert_eq!(
        w.get("set").and_then(Value::str),
        Some("detect.peak_width_s=3.6,14.4")
    );
    assert_eq!(w.get("unit").and_then(Value::str), Some("s"));
    assert_eq!(w.get("from").and_then(Value::str), Some("fwhm"));
    assert_eq!(w.get("min").and_then(Value::f64), Some(5.4));
    assert_eq!(w.get("max").and_then(Value::f64), Some(10.8));
    assert_eq!(w.get("points").and_then(Value::f64), Some(90.0));
    let rule = w.get("rule").and_then(Value::str).unwrap();
    assert!(
        rule.contains("half to twice") && rule.contains("centwave only"),
        "{rule}"
    );
    let d = proposal(&v, "dig_lr.rt_min=").expect("dead volume");
    assert_eq!(d.get("set").and_then(Value::str), Some("dig_lr.rt_min=0.5"));
    assert_eq!(d.get("unit").and_then(Value::str), Some("min"));
    assert_eq!(d.get("step").and_then(Value::str), Some("tp.dig_lr"));
    // the ppm axis has no unit-resolution series: the dead volume is for the other axis, the width is not
    let v = json::parse(
        mzlab_core::estimates::route(&synthetic_body("ppm", "null"))
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    assert!(proposal(&v, "dig_lr.").is_none());
    assert!(proposal(&v, "detect.peak_width_s=").is_some());
    assert!(v.get("skipped").unwrap().arr().iter().any(|s| {
        s.get("param").and_then(Value::str) == Some("rt_min")
            && s.get("reason").and_then(Value::str) == Some("axis")
    }));
}

#[test]
fn the_peak_width_is_proposed_only_to_the_centwave_instances_of_a_plan_and_the_checker_accepts_it()
{
    let plan = "{\"format\":\"mzflow/2\",\"steps\":[\
{\"id\":\"det\",\"step\":\"features.detect@1\",\"params\":{}},\
{\"id\":\"cw\",\"step\":\"features.detect@1\",\"algorithm\":\"centwave\",\"params\":{\"peak_width_s\":[5,30]}},\
{\"id\":\"dig\",\"step\":\"tp.dig_lr@1\",\"params\":{\"rt_min\":0.3}}]}";
    let v = json::parse(
        mzlab_core::estimates::route(&synthetic_body("Da", plan))
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    // the default algorithm has no width parameter: the instance `det` is left alone, with the reason
    assert!(proposal(&v, "det.peak_width_s=").is_none());
    assert!(v.get("skipped").unwrap().arr().iter().any(|s| {
        s.get("param").and_then(Value::str) == Some("peak_width_s")
            && s.get("reason").and_then(Value::str) == Some("algorithm")
            && s.get("instance").and_then(Value::str) == Some("det")
    }));
    let w = proposal(&v, "cw.peak_width_s=").expect("centwave instance");
    assert_eq!(
        mzlab_core::flow::value_text(w.get("current").unwrap()),
        "[5,30]",
        "the value the plan has now"
    );
    let d = proposal(&v, "dig.rt_min=").expect("dig_lr instance");
    assert_eq!(d.get("current").and_then(Value::f64), Some(0.3));
    // `--set` accepts both lines on the plan they came from
    let reg = steps();
    let mut parsed = parse(plan.as_bytes()).unwrap();
    for set in ["cw.peak_width_s=3.6,14.4", "dig.rt_min=0.5"] {
        assert!(proposal(&v, set.split('=').next().unwrap()).is_some());
        apply_set(&mut parsed, &reg, set).unwrap_or_else(|e| panic!("{set}: {e}"));
    }
    let bad: Vec<&str> = check(&parsed, &reg, Platform::Native)
        .iter()
        .map(|p| p.error_key)
        .filter(|k| k.starts_with("err.flow.param"))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn the_cycle_of_the_files_gives_min_points_as_half_the_points_of_a_peak() {
    let (d, _) = fixture("estimate_cycle");
    let files = paths(&d);
    let mut args: Vec<&str> = files.iter().map(String::as_str).collect();
    args.extend(["--axis", "da", "--json"]);
    let v = doc(&args);
    let val = |name: &str| {
        v.get("values")
            .unwrap()
            .arr()
            .iter()
            .find(|m| m.get("name").and_then(Value::str) == Some(name))
            .and_then(|m| m.get("median").and_then(Value::f64))
    };
    let (fwhm, cycle) = (val("fwhm"), val("cycle"));
    let cycle = cycle.expect("every file carries its MS1 cycle");
    assert!(cycle > 0.0);
    let p = v
        .get("params")
        .unwrap()
        .arr()
        .iter()
        .find(|p| p.get("param").and_then(Value::str) == Some("min_points"));
    match (fwhm, p) {
        (Some(w), Some(p)) => {
            let want = (w / cycle / 2.0).floor().max(3.0);
            assert_eq!(p.get("value").and_then(Value::f64), Some(want));
            assert_eq!(p.get("unit").and_then(Value::str), Some("points"));
            assert_eq!(
                p.get("set").and_then(Value::str),
                Some(format!("detect.min_points={want}").as_str())
            );
        }
        (None, None) => {}
        _ => panic!("min_points is proposed exactly when the FWHM is measured"),
    }
}

#[path = "estimate_preset_tests.rs"]
mod preset;
