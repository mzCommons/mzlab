//! The role the user gives a file (`--file-role`, `role` of the facts): it wins over the name in the plan, in the sample list and in the groups.

use mzlab_core::flow::auto::{Auto, Facts, Group};
use mzlab_core::flow::auto_input::facts_list;
use mzlab_core::flow::auto_json;
use mzlab_core::samples::{from_json, Sample};

use super::facts::{give_roles, give_times, role_word, time_word};
use super::tests::{f, run};

fn with(role: &str, x: Facts) -> Facts {
    Facts {
        role: role.into(),
        ..x
    }
}

fn sample(g: &Group, file: &str) -> Sample {
    let list = from_json(g.samples_json.as_bytes()).unwrap();
    list.into_iter().find(|s| s.file == file).unwrap()
}

fn one(files: &[Facts]) -> Group {
    let mut r: Auto = run(files, "auto");
    assert_eq!(r.groups.len(), 1);
    r.groups.remove(0)
}

#[test]
fn the_role_of_the_user_wins_over_the_name() {
    let file = |n: &str| f(n, "full", "lr", 1);
    let g = one(&[
        with("t0", file("mix_30min.mzML")),
        with("blank", file("mix_7.mzML")),
        with("blank", file("wash_1.mzML")),
        with("sample", file("blank_1.mzML")),
        with("sample", file("mix_0min.mzML")),
        with("qc", file("mix_60min.mzML")),
        file("mix_90min.mzML"),
        file("other.mzML"),
    ]);
    let role = |n: &str| {
        let r = g.roles.iter().find(|r| r.file == n).unwrap();
        (r.role.as_str(), r.doubtful, r.chosen)
    };
    assert_eq!(role("mix_30min.mzML"), ("t0", false, true));
    assert_eq!(role("mix_7.mzML"), ("blank", false, true));
    assert_eq!(role("blank_1.mzML"), ("sample", false, true));
    assert_eq!(role("mix_0min.mzML"), ("sample", false, true));
    assert_eq!(role("mix_60min.mzML"), ("qc", false, true));
    assert_eq!(role("mix_90min.mzML"), ("sample", false, false));
    assert_eq!(role("other.mzML"), ("sample", true, false));
    // the list the steps read: a time zero is at 0, a sample is not, a blank of the user is a blank to subtract
    assert_eq!(sample(&g, "mix_30min.mzML").time_min, Some(0.0));
    assert_eq!(sample(&g, "mix_0min.mzML").role(), "sample");
    assert_eq!(sample(&g, "wash_1.mzML").blank_kind, None);
    assert_eq!(sample(&g, "mix_60min.mzML").time_min, None);
    assert_eq!(sample(&g, "mix_90min.mzML").time_min, Some(90.0));
}

#[test]
fn a_full_scan_the_user_calls_a_blank_joins_the_dda_files_and_one_he_does_not_stays_apart() {
    let dda = || f("mix_30min.mzML", "dda", "hr", 1);
    let full = |n: &str| f(n, "full", "hr", 1);
    assert_eq!(run(&[dda(), full("water.mzML")], "auto").groups.len(), 2);
    let named = run(&[dda(), full("blank_1.mzML")], "auto");
    assert_eq!(named.groups.len(), 1);
    let mine = [dda(), with("blank", full("water.mzML"))];
    assert_eq!(run(&mine, "auto").groups.len(), 1);
    let mine = [dda(), with("sample", full("blank_1.mzML"))];
    assert_eq!(run(&mine, "auto").groups.len(), 2);
}

#[test]
fn only_a_role_of_the_user_changes_the_document() {
    let files = [
        f("blank_1.mzML", "full", "lr", 1),
        f("mix_30min.mzML", "full", "lr", 1),
    ];
    let plain = auto_json(&run(&files, "auto"));
    assert!(!plain.contains("\"from\":\"user\""));
    let mine = [with("blank", files[0].clone()), files[1].clone()];
    let mine = auto_json(&run(&mine, "auto"));
    assert_eq!(mine.replace(",\"from\":\"user\"", ""), plain);
}

#[test]
fn the_request_of_the_page_and_the_option_read_the_same_roles() {
    let read = |role: &str| {
        let text = format!("[{{\"name\":\"a.mzML\",\"role\":\"{role}\"}}]");
        facts_list(&text).map(|l| l[0].role.clone())
    };
    assert_eq!(read("QC").unwrap(), "qc");
    assert_eq!(read("control").unwrap(), "dark");
    assert_eq!(read("").unwrap(), "");
    assert_eq!(read("nothing").unwrap_err().key, "error.badRole");
    assert_eq!(
        role_word("a=b.mzML=QC").unwrap(),
        ("a=b.mzML".into(), "qc".into())
    );
    for bad in ["a.mzML", "=qc", "a.mzML=nothing"] {
        assert!(role_word(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_container_gives_its_role_to_every_sample_and_an_unknown_file_is_a_usage_error() {
    let of = |n: &str| ("in/set.wiff".into(), f(n, "full", "lr", 1));
    let mut facts = vec![of("set.wiff@1"), of("set.wiff@2")];
    let roles = |l: &[(&str, &str)]| -> Vec<(String, String)> {
        l.iter()
            .map(|(n, r)| (n.to_string(), r.to_string()))
            .collect()
    };
    let both = roles(&[("set.wiff", "sample"), ("set.wiff@2", "blank")]);
    assert!(give_roles(&mut facts, &both).is_ok());
    assert_eq!(
        (facts[0].1.role.as_str(), facts[1].1.role.as_str()),
        ("sample", "blank")
    );
    let o = give_roles(&mut facts, &roles(&[("other.wiff", "qc")]));
    assert_eq!(o.err().map(|o| o.code), Some(2));
}

#[test]
fn a_time_of_the_user_wins_over_the_name_and_zero_is_the_time_zero() {
    let at = |n: &str, time_min: Option<Option<f64>>| Facts {
        time_min,
        ..f(n, "full", "lr", 1)
    };
    let g = one(&[
        at("mix_a.mzML", Some(Some(0.0))),
        at("mix_b.mzML", Some(Some(7.5))),
        at("mix_0min.mzML", Some(None)),
        at("blank_1.mzML", Some(Some(5.0))),
        at("mix_30min.mzML", None),
    ]);
    let of = |n: &str| (sample(&g, n).role().to_string(), sample(&g, n).time_min);
    assert_eq!(of("mix_a.mzML"), ("t0".into(), Some(0.0)));
    assert_eq!(of("mix_b.mzML"), ("sample".into(), Some(7.5)));
    assert_eq!(of("mix_0min.mzML"), ("sample".into(), None));
    assert_eq!(of("blank_1.mzML"), ("blank".into(), None));
    assert_eq!(of("mix_30min.mzML"), ("sample".into(), Some(30.0)));
    let read = |t: &str| facts_list(&format!("[{{\"name\":\"a.mzML\"{t}}}]")).unwrap()[0].time_min;
    assert_eq!(read(""), None);
    assert_eq!(read(",\"time_min\":null"), Some(None));
    assert_eq!(read(",\"time_min\":5"), Some(Some(5.0)));
}

#[test]
fn the_option_of_the_time_reads_minutes_or_none() {
    assert_eq!(
        time_word("a=b.mzML=5").unwrap(),
        ("a=b.mzML".into(), Some(5.0))
    );
    assert_eq!(time_word("a.mzML=none").unwrap(), ("a.mzML".into(), None));
    for bad in ["a.mzML", "=5", "a.mzML=-1", "a.mzML=2h", "a.mzML=NaN"] {
        assert!(time_word(bad).is_err(), "{bad}");
    }
    let mut facts = vec![("in/a.mzML".into(), f("a.mzML", "full", "lr", 1))];
    assert!(give_times(&mut facts, &[("a.mzML".into(), Some(0.0))]).is_ok());
    assert_eq!(facts[0].1.time_min, Some(Some(0.0)));
    let o = give_times(&mut facts, &[("b.mzML".into(), None)]);
    assert_eq!(o.err().map(|o| o.code), Some(2));
}
