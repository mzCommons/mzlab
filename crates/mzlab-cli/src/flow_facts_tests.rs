//! `flow auto` and `flow batch` on a container with several samples (the invented two-sample MRM `.wiff` of `flow_mrm_vendor_tests.rs`): each sample is an input
//! and a column, the table is the one of the converted files, `--sample` chooses, an empty or broken sample is left out alone and said.

use std::path::{Path, PathBuf};

use mzlab_core::flow::auto::{compile, Auto, Facts, Options};

use super::read_all;
use crate::flow_mrm::vendor_tests::{made, to_mzml, TOOLS, VENDOR};

fn args(list: &[&str], d: &Path) -> Vec<String> {
    let of = |a: &&str| {
        if a.contains('.') || *a == "out" || *a == "out2" {
            d.join(a).to_string_lossy().into_owned()
        } else {
            a.to_string()
        }
    };
    list.iter().map(of).collect()
}

fn planned(facts: &[Facts]) -> Auto {
    compile(facts, &Options::default(), &crate::flow::steps()).unwrap()
}

/// One sample `id` of a container `run.wiff` of `count`, or a file of its own.
fn sample(name: &str, sample: &str, count: u32) -> Facts {
    Facts {
        name: name.into(),
        sha256: "ab".repeat(32),
        kind: "raw".into(),
        acquisition: "mrm".into(),
        resolution: "lr".into(),
        samples: count,
        sample: sample.into(),
        ..Facts::default()
    }
}

#[test]
fn a_batch_of_one_container_is_the_batch_of_its_converted_files() {
    let Some(d) = made("batch_wiff", &["-c", VENDOR, TOOLS]) else {
        return;
    };
    to_mzml(&d, 1);
    to_mzml(&d, 2);
    let batch = |list: &[&str]| super::super::flow_batch::run(args(list, &d));
    let v = batch(&["v.wiff", "--out", "out"]);
    assert_eq!(v.code, 0, "{}", v.stderr);
    assert_eq!(batch(&["s1.mzML", "s2.mzML", "--out", "out2"]).code, 0);
    let table = |out: &str| {
        let t = std::fs::read(d.join(out).join("g1/run/mrm.mzfeat")).unwrap();
        mzlab_feat::store::read_table(&t).unwrap().0
    };
    let (a, b) = (table("out"), table("out2"));
    assert_eq!((a.mz.len(), a.area.len()), (2, 4));
    assert_eq!(
        (&a.mz, &a.q3, &a.area, &a.state),
        (&b.mz, &b.q3, &b.area, &b.state)
    );
    let one = batch(&["v.wiff", "--sample", "2", "--dry-run", "--json"]);
    let text = String::from_utf8(one.stdout).unwrap();
    assert!(
        text.contains("v.wiff@2") && !text.contains("v.wiff@1"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_wrong_choice_of_samples_stops_the_command() {
    let Some(d) = made("facts_wiff", &["-c", VENDOR, TOOLS]) else {
        return;
    };
    to_mzml(&d, 1);
    let code = |files: &[&str], ids: &[u32]| {
        let files: Vec<PathBuf> = files.iter().map(|f| d.join(f)).collect();
        read_all(&files, Some(ids)).err().map(|o| o.code)
    };
    assert_eq!(code(&["v.wiff"], &[9]), Some(crate::exit::SELECTOR));
    assert_eq!(code(&["s1.mzML"], &[1]), Some(crate::exit::USAGE));
    assert_eq!(code(&["s1.mzML", "v.wiff"], &[2]), None);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_samples_keep_the_order_of_their_ids_and_the_names_of_the_columns() {
    let mut files: Vec<Facts> = (1..=11)
        .rev()
        .map(|i| sample(&format!("run.wiff@{i}"), &format!("blank_{i}"), 11))
        .collect();
    files.push(sample("run.wiff@12", "blank_1", 11));
    let a = planned(&files);
    let g = &a.groups[0];
    assert!(
        a.skipped.is_empty() && g.notes.is_empty(),
        "{:?} {:?}",
        a.skipped,
        g.notes
    );
    assert_eq!(
        g.files[8..],
        ["run.wiff@9", "run.wiff@10", "run.wiff@11", "run.wiff@12"]
    );
    assert!(g.roles.iter().all(|r| r.role == "blank"), "{:?}", g.roles);
    for column in [
        "blank_2.wiff",
        "blank_1 (run #1).wiff",
        "blank_1 (run #12).wiff",
    ] {
        assert!(
            g.samples_json.contains(column),
            "{column}: {}",
            g.samples_json
        );
    }
}

#[test]
fn an_empty_sample_is_left_out_alone_and_the_same_sample_twice_counts_once() {
    let mut empty = sample("run.wiff@1", "", 3);
    empty.acquisition = "empty".into();
    let files = [
        empty,
        sample("run.wiff@2", "a", 3),
        sample("run.wiff@3", "b", 3),
        sample("copy.wiff@2", "a", 3),
    ];
    let a = planned(&files);
    assert_eq!(a.groups[0].files, ["copy.wiff@2", "run.wiff@3"]);
    let said: Vec<_> = a
        .skipped
        .iter()
        .map(|s| (s.file.as_str(), s.reason))
        .collect();
    assert_eq!(
        said,
        [("run.wiff@1", "not_lc_ms"), ("run.wiff@2", "duplicate")]
    );
}

/// A PRM run with survey scans gets the high-resolution preset and its MS2 scans linked; without a survey there is no table to make, and it is left out.
#[test]
fn a_prm_run_is_planned_when_it_has_a_survey() {
    let facts = |ms1: u32| {
        let doc = format!(
            r#"{{"files":[{{"samples":[{{"items":{{"items":[{{"info":{{"mode":"prm","ms1":{ms1},"scans":90,"polarity":"positive"}},"hr":true}}]}}}}]}}]}}"#
        );
        mzlab_core::flow::facts_of_info("targets.raw", "raw", None, doc.as_bytes()).unwrap()
    };
    let with = planned(&[facts(90)]);
    let g = &with.groups[0];
    assert_eq!(
        (g.preset.as_str(), g.acquisition.as_str()),
        ("hrms", "ms2-targeted")
    );
    assert!(g.plan.steps.iter().any(|s| s.step == "features.ms2_link"));

    let without = planned(&[facts(0)]);
    assert!(without.groups.is_empty());
    let s = &without.skipped[0];
    assert_eq!(
        (s.reason, s.detail.as_str()),
        ("unknown_acquisition", "prm")
    );
}

/// A diaPASEF folder whose window moves at every mobility scan: the facts come from the joined windows and are the ones of the whole list. With a cache the
/// index is the one of the file, because the other commands take it from there.
#[test]
fn the_facts_of_a_moving_window_are_read_on_the_joined_windows() {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/bruker_sweep/moving.d");
    let text = at.to_string_lossy().into_owned();
    let whole = crate::file_info_cmd::run(vec![text]).stdout;
    let windows = |doc: &[u8]| {
        let doc = String::from_utf8_lossy(doc).into_owned();
        ["\"ms2\":240,", "\"ms2\":20,"].map(|n| doc.contains(n))
    };
    assert_eq!(windows(&whole), [true, false]);
    let joined = super::info(&at, &[]).ok().unwrap();
    assert_eq!(windows(&joined), [false, true]);
    let facts = |doc: &[u8]| {
        format!(
            "{:?}",
            mzlab_core::flow::facts_of_info("moving.d", "raw", None, doc).unwrap()
        )
    };
    assert_eq!(facts(&joined), facts(&whole));
    assert!(facts(&whole).contains("\"dia\""), "{}", facts(&whole));

    let cache = tempfile::tempdir().unwrap();
    let mut flag = vec![
        "--cache".to_string(),
        cache.path().to_string_lossy().into_owned(),
    ];
    crate::idx_cache::take_flag(&mut flag).unwrap();
    let kept = super::info(&at, &[]).ok().unwrap();
    crate::idx_cache::set(None);
    assert_eq!(windows(&kept), [true, false]);
}

/// Two runs of one name in two folders are two inputs of the plan, and `flow run` finds both in the paths given to it.
#[test]
fn two_files_of_one_name_in_two_folders_are_both_planned_and_found_again() {
    let d = tempfile::tempdir().unwrap();
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let mut files = Vec::new();
    for (day, from) in [
        ("day1", "FullScan-0min.mzML"),
        ("day2", "FullScan-10min.mzML"),
        ("day3", "FullScan-0min.mzML"),
    ] {
        std::fs::create_dir(d.path().join(day)).unwrap();
        files.push(d.path().join(day).join("S1.mzML"));
        std::fs::copy(ex.join(from), files.last().unwrap()).unwrap();
    }
    let (facts, lost) = super::read_all(&files, None).ok().unwrap();
    assert!(lost.is_empty());
    let names: Vec<&str> = facts.iter().map(|(_, f)| f.name.as_str()).collect();
    assert_eq!(names, ["S1.mzML", "S1 (day2).mzML", "S1 (day3).mzML"]);

    let text = |p: &Path| p.to_string_lossy().into_owned();
    let (out, runs) = (text(&d.path().join("plans")), text(&d.path().join("run")));
    let mut args: Vec<String> = files.iter().map(|p| text(p)).collect();
    args.extend(["--out".to_string(), out.clone(), "--json".into()]);
    let auto = super::super::flow_auto::run(args);
    let doc = String::from_utf8(auto.stdout).unwrap();
    assert_eq!(auto.code, 0, "{doc}");
    // day3 holds the bytes of day1: a copy, not another run
    assert!(
        doc.contains("\"reason\":\"duplicate\"") && !doc.contains("duplicate_name"),
        "{doc}"
    );
    let plan = format!("{out}/g1/mzflow.json");
    let folders: Vec<String> = ["day1", "day2", "day3"]
        .iter()
        .map(|x| text(&d.path().join(x)))
        .collect();
    for given in [
        folders,
        vec![text(&files[2]), text(&files[1]), text(&files[0])],
    ] {
        let mut args = vec![plan.clone(), "--in".into()];
        args.extend(given);
        args.push(format!("{out}/g1/samples.json"));
        args.extend(["--out".to_string(), runs.clone(), "--dry-run".into()]);
        let r = crate::flow_run::run(args, None);
        assert_eq!(r.code, 0, "{}", r.stderr);
    }
}

/// The files are read on several threads: the facts, the files left out and the notes of the partial reads are those of a pass over one file at a time.
#[test]
fn many_files_read_together_answer_in_their_order() {
    use crate::convert_fixtures::{folder, mzxml};
    let d = folder("facts_order");
    let whole = mzxml::mzxml(
        &mzxml::run(),
        mzxml::Opz {
            zlib: false,
            ..mzxml::FLAT
        },
    );
    let files: Vec<PathBuf> = (0..12)
        .map(|k| {
            let (name, bytes) = match k % 4 {
                1 => (format!("cut{k}.mzXML"), &whole[..whole.len() / 2]),
                3 => (format!("bad{k}.mzXML"), &b"nothing to read"[..]),
                _ => (format!("whole{k}.mzXML"), &whole[..]),
            };
            let f = d.join(name);
            std::fs::write(&f, bytes).unwrap();
            f
        })
        .collect();
    let told = |files: &[PathBuf]| {
        let seen = crate::partial_read::count();
        let (facts, out) = read_all(files, None).unwrap_or_default();
        let notes: Vec<String> = crate::partial_read::take(seen)
            .into_iter()
            .map(|p| p.message)
            .collect();
        (facts, out, notes)
    };
    let (facts, out, notes) = told(&files);
    assert_eq!(
        (facts.len(), out.len(), notes.len()),
        (9, 3, 3),
        "{notes:?}"
    );
    let mut one = (Vec::new(), Vec::new());
    for f in &files {
        let (x, _, n) = told(std::slice::from_ref(f));
        one.0.extend(x);
        one.1.extend(n);
    }
    assert_eq!(format!("{facts:?}"), format!("{:?}", one.0));
    assert_eq!(notes, one.1);
    let left: Vec<String> = out.iter().map(|s| s.file.clone()).collect();
    assert_eq!(left, ["bad3.mzXML", "bad7.mzXML", "bad11.mzXML"]);
    // the threads work with the cache of the command: the indexes of the two different good files are kept
    let cache = d.join("cache");
    let mut flag = vec!["--cache".to_string(), cache.to_string_lossy().into_owned()];
    crate::idx_cache::take_flag(&mut flag).unwrap();
    let (again, ..) = told(&files);
    crate::idx_cache::set(None);
    let kept = std::fs::read_dir(&cache).map_or(0, |e| {
        e.flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "mzidx"))
            .count()
    });
    assert_eq!((again.len(), kept), (9, 2));
    let _ = std::fs::remove_dir_all(&d);
}
