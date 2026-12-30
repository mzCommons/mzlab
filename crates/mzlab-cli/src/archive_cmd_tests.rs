//! `flow archive` on a synthetic run: the same folder gives the same bytes, the members and their notes, the dry run, and one test per exit code
//! the command can reach here (8, a file rewritten while archived, needs a race). The ZIP itself is opened by Python alone in `tests/test_flow_archive.py`.

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};

use crate::convert_fixtures::mzxml;
use crate::flow_run_tests::{fixture, flow_run, p};

/// The base chain of `flow_run_tests` plus an mzXML indexed by a second step: a run folder `run` beside `data`.
fn made(tag: &str) -> PathBuf {
    let (dir, _) = fixture(&format!("arch_{tag}"));
    let o = mzxml::Opz {
        zlib: false,
        ..mzxml::FLAT
    };
    // one input already indexed (kept as it is); the others are plain (given an index)
    let plain = std::fs::read(dir.join("data/s_t000.mzML")).unwrap();
    let mut indexed = Vec::new();
    mzlab_core::mzmlwrite::reindex::plain_to_indexed(&plain[..], &mut indexed).unwrap();
    std::fs::write(dir.join("data/s_t000.mzML"), indexed).unwrap();
    std::fs::write(dir.join("data/v.mzXML"), mzxml::mzxml(&mzxml::run(), o)).unwrap();
    let plan = std::fs::read_to_string(dir.join("plan.json")).unwrap();
    let plan = plan
        .replacen("\"inputs\":[", "\"inputs\":[{\"name\":\"v.mzXML\",\"type\":\"raw\"},", 1)
        .replacen(
            "\"steps\":[",
            "\"steps\":[\n{\"id\":\"vix\",\"step\":\"index.mzidx@1\",\"in\":{\"source\":[\"file:v.mzXML\"]}},",
            1,
        );
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    let run = dir.join("run");
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&dir.join("data")),
        "--out",
        p(&run),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    dir
}

fn archive(args: &[&str]) -> crate::Outcome {
    let mut a = vec!["flow".to_string(), "archive".to_string()];
    a.extend(args.iter().map(|x| x.to_string()));
    crate::execute(&a)
}

fn doc(o: &crate::Outcome) -> Value {
    parse(&o.stdout).unwrap()
}

fn files(v: &Value) -> Vec<(String, String, Option<String>)> {
    v.get("files")
        .unwrap()
        .arr()
        .iter()
        .map(|f| {
            let s = |k| f.get(k).and_then(Value::str).map(str::to_string);
            (s("path").unwrap(), s("kind").unwrap(), s("note"))
        })
        .collect()
}

#[test]
fn the_same_run_folder_gives_the_same_archive() {
    let d = made("same");
    let (run, data, zip) = (d.join("run"), d.join("data"), d.join("a.zip"));
    // the ions to look for of a study of products: a table without data files, so without areas to export
    let ions = r#"{"format":"hypotheses/3","polarity":1,"hypotheses":[{"id":1,"mz":301.1,"mass":300.0927,"adduct":"[M+H]+","label":"A","sources":["rule"]}]}"#;
    let ions = mzlab_feat::flow_suspects::suspects_table(&[], ions.as_bytes()).unwrap();
    std::fs::write(run.join("tps.mzfeat"), ions).unwrap();
    let o = archive(&[p(&run), "--in", p(&data), "--out", p(&zip), "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let first = std::fs::read(&zip).unwrap();
    let v = doc(&o);
    assert_eq!(v.get("schema").unwrap().str(), Some("archive/1"));
    assert_eq!(v.get("bytes").unwrap().f64(), Some(first.len() as f64));
    assert_eq!(
        v.get("sha256").unwrap().str(),
        Some(mzlab_core::budget::sha256_hex(&first).as_str())
    );
    let f = files(&v);
    assert_eq!(
        (f[0].0.as_str(), f[1].0.as_str()),
        ("README.txt", "MANIFEST.sha256")
    );
    let note = |path: &str| {
        f.iter()
            .find(|x| x.0 == path)
            .map(|x| (x.1.clone(), x.2.clone()))
    };
    let kept = Some((
        "input".to_string(),
        Some("indexed mzML, kept as it is".to_string()),
    ));
    assert_eq!(note("inputs/s_t000.mzML"), kept);
    let ions = Some((
        "run".to_string(),
        Some("a list of ions to look for, without areas".to_string()),
    ));
    assert_eq!(note("run/tps.mzfeat"), ions);
    assert_eq!(note("tables/tps.csv"), None);
    let given = Some((
        "input".to_string(),
        Some("index added by mzLab, the mzML element unchanged".to_string()),
    ));
    assert_eq!(note("inputs/s_t010.mzML"), given);
    let conv = Some((
        "input".to_string(),
        Some("converted to indexed mzML by mzLab".to_string()),
    ));
    assert_eq!(note("inputs/v.mzXML.mzML"), conv);
    for t in [
        "tables/gap.csv",
        "tables/gap.mzTab",
        "run/plan.json",
        "run/prov.json",
        "schemas/archive-1.json",
    ] {
        assert!(note(t).is_some(), "{t}: {f:?}");
    }
    // an input kept as it is hashes as the run read it
    let sha = |name: &str| mzlab_core::budget::sha256_hex(&std::fs::read(data.join(name)).unwrap());
    let listed = v
        .get("files")
        .unwrap()
        .arr()
        .iter()
        .find(|x| x.get("path").and_then(Value::str) == Some("inputs/s_t000.mzML"))
        .unwrap();
    assert_eq!(
        listed.get("sha256").unwrap().str(),
        Some(sha("s_t000.mzML").as_str())
    );
    let again = archive(&[p(&run), "--in", p(&data), "--out", p(&zip), "--force"]);
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(std::fs::read(&zip).unwrap(), first);
    assert!(String::from_utf8_lossy(&again.stdout).starts_with("archived "));
    assert!(!d.join(".a.zip.mzarchive-work").exists() && !d.join(".a.zip.mzarchive-tmp").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_dry_run_lists_and_writes_nothing() {
    let d = made("dry");
    let zip = d.join("a.zip");
    let o = archive(&[
        p(&d.join("run")),
        "--in",
        p(&d.join("data")),
        "--out",
        p(&zip),
        "--dry-run",
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = doc(&o);
    assert_eq!(v.get("dry_run").and_then(Value::bool), Some(true));
    assert!(v.get("sha256").unwrap().is_null());
    let f = files(&v);
    assert!(
        f.iter().any(|x| x.0 == "inputs/v.mzXML.mzML")
            && f.iter().any(|x| x.0 == "tables/gap.mzTab")
    );
    let left: Vec<&str> = v
        .get("left_out")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|l| l.get("reason")?.str())
        .collect();
    assert_eq!(left, ["run.folder"]);
    assert!(!zip.exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn existing_work_and_temporary_files_survive_dry_run_write_and_failure() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let run = d.join("run");
    std::fs::create_dir(&run).unwrap();
    for file in ["plan.json", "prov.json"] {
        std::fs::write(run.join(file), "{}").unwrap();
    }
    let zip = d.join("bundle.zip");
    let work = d.join(".bundle.zip.mzarchive-work");
    let temp = d.join(".bundle.zip.mzarchive-tmp");
    std::fs::create_dir(&work).unwrap();
    let keep = work.join("keep.txt");
    for path in [&keep, &temp] {
        std::fs::write(path, "original").unwrap();
    }
    let check = |count| {
        for path in [&keep, &temp] {
            assert_eq!(std::fs::read_to_string(path).unwrap(), "original");
        }
        assert_eq!(std::fs::read_dir(d).unwrap().count(), count);
    };
    let dry = archive(&[p(&run), "--out", p(&zip), "--dry-run", "--json"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert_eq!(doc(&dry).get("dry_run").and_then(Value::bool), Some(true));
    assert!(!zip.exists());
    check(3);

    let saved = archive(&[p(&run), "--out", p(&zip), "--json"]);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    assert!(zip.is_file());
    check(4);

    // Replacing a directory with a file fails after staging the archive.
    std::fs::remove_file(&zip).unwrap();
    std::fs::create_dir(&zip).unwrap();
    let failed = archive(&[p(&run), "--out", p(&zip), "--force", "--json"]);
    assert_eq!(failed.code, 6, "{}", failed.stderr);
    assert!(zip.is_dir());
    check(4);
}

fn code(args: &[&str]) -> (u8, String) {
    let o = archive(args);
    (o.code, o.stderr)
}

#[test]
fn every_exit_code_it_can_reach() {
    let d = made("codes");
    let (run, data, zip) = (d.join("run"), d.join("data"), d.join("a.zip"));
    let (r, z) = (p(&run), p(&zip));
    assert_eq!(code(&[r, "--in", p(&data)]).0, 2, "no --out");
    assert_eq!(
        code(&[p(&d.join("nothing")), "--out", z]).0,
        4,
        "no run folder"
    );
    // an input not found: the archive is written all the same, and says what it lacks
    let empty = d.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let o = archive(&[r, "--in", p(&empty), "--out", z, "--json"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let left = doc(&o);
    let reasons: Vec<&str> = left
        .get("left_out")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|l| l.get("reason")?.str())
        .collect();
    assert_eq!(
        reasons,
        [
            "run.folder",
            "input.missing",
            "input.missing",
            "input.missing",
            "input.missing"
        ]
    );
    assert!(zip.exists());
    assert_eq!(
        code(&[r, "--in", p(&data), "--out", z]).0,
        6,
        "exists without --force"
    );
    std::fs::write(run.join("prov.json"), "{").unwrap();
    assert_eq!(
        code(&[r, "--in", p(&data), "--out", z, "--force"]).0,
        3,
        "prov.json is not JSON"
    );
    std::fs::remove_file(run.join("prov.json")).unwrap();
    assert_eq!(
        code(&[r, "--in", p(&data), "--out", z, "--force"]).0,
        4,
        "no prov.json"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_entry_lists_the_codes_the_help_names() {
    let help = super::HELP;
    for c in [
        "0 done",
        "1 written",
        "2 usage",
        "3 plan.json",
        "4 RUNDIR",
        "6 the archive",
        "8 a file",
    ] {
        assert!(help.contains(c), "{c}");
    }
    let o = crate::execute(&["commands".into(), "--json".into()]);
    let text = String::from_utf8_lossy(&o.stdout);
    let at = text.find("{\"synopsis\":\"flow archive ").unwrap();
    // the whole listing writes the codes as one string of digits (`commands/2`)
    let entry = &text[at..at + text[at..].find("\"}").unwrap() + 2];
    assert!(entry.ends_with("\"exit_codes\":\"0123468\"}"), "{entry}");
}

/// A run folder of mzML inputs only plus a `.wiff` pair (made up bytes, no step reads it) and an `.mzML.gz` named in its plan.
fn with_originals(tag: &str) -> PathBuf {
    let d = made(tag);
    let data = d.join("data");
    std::fs::write(data.join("x.wiff"), b"not a real wiff").unwrap();
    std::fs::write(data.join("x.wiff.scan"), b"not a real scan").unwrap();
    let plain = std::fs::read(data.join("s_t010.mzML")).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, &plain).unwrap();
    std::fs::write(data.join("g.mzML.gz"), gz.finish().unwrap()).unwrap();
    let plan = d.join("run/plan.json");
    let text = std::fs::read_to_string(&plan).unwrap().replacen(
        "\"inputs\":[",
        "\"inputs\":[{\"name\":\"x.wiff\",\"type\":\"raw\"},{\"name\":\"g.mzML.gz\",\"type\":\"raw\"},",
        1,
    );
    std::fs::write(&plan, text).unwrap();
    d
}

#[test]
fn vendor_keeps_the_originals_and_nothing_changes_without_it() {
    let d = with_originals("vendor");
    let (run, data) = (d.join("run"), d.join("data"));
    let go = |zip: &str, more: &[&str]| {
        let zip = d.join(zip);
        let mut a = vec![p(&run), "--in", p(&data), "--out", p(&zip), "--json"];
        a.extend(more);
        let o = archive(&a);
        (o, std::fs::read(&zip).unwrap())
    };
    let (plain, plain_zip) = go("a.zip", &[]);
    // the made up .wiff cannot be converted: left out, the archive partial (exit 1) with or without --vendor
    assert_eq!(plain.code, 1, "{}", plain.stderr);
    let v = doc(&plain);
    assert!(files(&v).iter().all(|f| f.1 != "vendor"), "{v:?}");
    let readme = |zip: &[u8]| String::from_utf8_lossy(zip).contains("inputs/vendor/");
    assert!(!readme(&plain_zip));
    let (kept, kept_zip) = go("b.zip", &["--vendor"]);
    assert_eq!(kept.code, 1, "{}", kept.stderr);
    let f = files(&doc(&kept));
    let want = "SCIEX WIFF with its .wiff.scan (SCIEX)".to_string();
    for (path, body) in [
        ("inputs/vendor/x.wiff", &b"not a real wiff"[..]),
        ("inputs/vendor/x.wiff.scan", &b"not a real scan"[..]),
    ] {
        let row = f.iter().find(|x| x.0 == path).expect(path);
        assert_eq!((row.1.as_str(), row.2.as_ref()), ("vendor", Some(&want)));
        let line = format!("{}  {path}\n", mzlab_core::budget::sha256_hex(body));
        assert!(String::from_utf8_lossy(&kept_zip).contains(&line), "{path}");
    }
    assert!(readme(&kept_zip));
    // the mzML.gz comes out as an mzML given an index, with or without --vendor
    let gz = f.iter().find(|x| x.0 == "inputs/g.mzML").expect("gz");
    assert_eq!(
        gz.2.as_deref(),
        Some("unzipped from gzip; index added by mzLab, the mzML element unchanged")
    );
    assert!(files(&v).iter().any(|x| x.0 == "inputs/g.mzML"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn vendor_changes_no_byte_when_no_input_was_converted() {
    let (dir, _) = fixture("arch_novendor");
    let (run, data) = (dir.join("run"), dir.join("data"));
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&data),
        "--out",
        p(&run),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let make = |zip: &str, more: &[&str]| {
        let zip = dir.join(zip);
        let mut a = vec![p(&run), "--in", p(&data), "--out", p(&zip)];
        a.extend(more);
        assert_eq!(archive(&a).code, 0);
        std::fs::read(&zip).unwrap()
    };
    assert_eq!(make("a.zip", &[]), make("b.zip", &["--vendor"]));
    let _ = std::fs::remove_dir_all(&dir);
}
