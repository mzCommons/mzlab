//! A file name read from a plan, a run archive or a cache index stays under the folder it belongs to, for `flow run`, `flow archive` and the cache.

use super::*;
use crate::flow_run_tests::{fixture, flow_run, p};

#[test]
fn a_name_stays_under_its_folder() {
    for ok in ["a.mzML", "sub/a.mzML", "./a.mzML", "a..b"] {
        assert!(is_below(ok), "{ok}");
    }
    for no in ["", "/a.mzML", "../a.mzML", "sub/../../a.mzML", ".."] {
        assert!(!is_below(no), "{no}");
    }
}

#[test]
fn a_fence_holds_until_it_is_dropped() {
    let root = std::env::temp_dir().join(format!("mzlab_fence_{}", std::process::id()));
    std::fs::create_dir_all(root.join("in")).unwrap();
    let root = root.canonicalize().unwrap();
    {
        let _f = enter(&root.join("in"));
        assert!(allowed(&root.join("in")));
        assert!(!allowed(&root));
    }
    assert!(allowed(&root));
    std::fs::remove_dir_all(&root).unwrap();
}

/// A plan of one index whose input is `name`, written in a folder of its own beside `data/`.
fn plan_of(dir: &Path, name: &str) -> PathBuf {
    let at = dir.join("plans");
    std::fs::create_dir_all(&at).unwrap();
    let name = name.replace('\\', "\\\\");
    let text = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"{name}","type":"raw"}}],"steps":[{{"id":"idx","step":"index.mzidx@1","in":{{"source":["file:{name}"]}}}}]}}"#
    );
    std::fs::write(at.join("plan.json"), text).unwrap();
    at.join("plan.json")
}

#[test]
fn a_plan_names_files_under_its_folder_or_the_input_folders() {
    let (dir, _) = fixture("fence_plan");
    let (data, out) = (dir.join("data"), dir.join("out"));
    let full = data.join("s_t000.mzML");
    for name in [p(&full), "../data/s_t000.mzML"] {
        let plan = plan_of(&dir, name);
        for more in [&[][..], &["--in", p(&data)][..]] {
            let mut args = vec![p(&plan), "--out", p(&out), "--dry-run"];
            args.extend(more);
            let o = flow_run(&args);
            assert_eq!(o.code, 4, "{name}: {}", o.stderr);
            assert!(o.stderr.contains("not found"), "{name}: {}", o.stderr);
        }
    }
    // a folder below is still a place a plan may name
    let plan = plan_of(&dir, "data/s_t000.mzML");
    let o = flow_run(&[p(&plan), "--in", p(&dir), "--out", p(&out), "--dry-run"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_archive_takes_no_input_from_another_folder() {
    let (dir, _) = fixture("fence_archive");
    let (data, out) = (dir.join("data"), dir.join("out"));
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&data),
        "--out",
        p(&out),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let kept = std::fs::read_to_string(out.join("plan.json")).unwrap();
    let other = data.join("s_t000.mzML");
    let named = p(&other).replace('\\', "\\\\");
    std::fs::write(out.join("plan.json"), kept.replace("s_t000.mzML", &named)).unwrap();
    let zip = dir.join("run.zip");
    let o = crate::execute(
        &[
            "flow",
            "archive",
            p(&out),
            "--out",
            p(&zip),
            "--dry-run",
            "--json",
        ]
        .map(String::from),
    );
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(text.contains("input.missing"), "{text} {}", o.stderr);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_cache_index_that_names_another_folder_is_not_used_and_deletes_nothing() {
    let (dir, _) = fixture("fence_cache");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let run = || {
        let o = flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]);
        assert_eq!(o.code, 0, "{}", o.stderr);
    };
    run();
    let keep = dir.join("keep.txt");
    std::fs::write(&keep, "mine").unwrap();
    let index = out.join("cache").join("index.json");
    let text = std::fs::read_to_string(&index).unwrap();
    assert!(text.contains("\"gap.mzfeat\""), "{text}");
    let full = p(&keep).replace('\\', "\\\\");
    for name in [full.as_str(), "../keep.txt"] {
        // an entry of another run: its key is of no step of this plan
        let old = text
            .replace("\"gap.mzfeat\"", &format!("\"{name}\""))
            .replace("\"key\":\"", "\"key\":\"0");
        std::fs::write(&index, old).unwrap();
        run();
        assert!(keep.exists(), "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_cache_entry_made_from_a_file_elsewhere_is_made_again() {
    let (dir, _) = fixture("fence_lineage");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let run = |extra: &[&str]| {
        let mut a = vec![p(&plan), "--in", p(&data), "--out", p(&out)];
        a.extend(extra);
        let o = flow_run(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        std::fs::read_to_string(out.join("prov.json")).unwrap()
    };
    run(&[]);
    let index = out.join("cache").join("index.json");
    let text = std::fs::read_to_string(&index).unwrap();
    let away = dir.join("away.mzidx");
    std::fs::copy(out.join("idx-s_t000.mzidx"), &away).unwrap();
    let full = p(&away).replace('\\', "\\\\");
    for (key, list) in [("first", false), ("index", true)] {
        for name in [full.as_str(), "../away.mzidx"] {
            let (a, b) = if list { ("[", "]") } else { ("", "") };
            let old = format!("\"{key}\":{a}\"idx-s_t000.mzidx\"{b}");
            assert!(text.contains(&old), "{old}: {text}");
            let new = format!("\"{key}\":{a}\"{name}\"{b}");
            std::fs::write(&index, text.replace(&old, &new)).unwrap();
            let prov = run(&[]);
            assert!(prov.matches("\"cached\":true").count() < 4, "{key} {name}");
            assert!(!std::fs::read_to_string(&index)
                .unwrap()
                .contains("away.mzidx"));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
