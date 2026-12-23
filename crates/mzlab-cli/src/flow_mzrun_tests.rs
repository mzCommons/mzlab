//! `flow record` and `flow verify` on a real run of the synthetic base chain: the record verifies, the same run gives the same bytes, a changed byte is named.
//! The chains need a build that names its commit (a git checkout, or `MZLAB_COMMIT` at build time): `flow run` writes it, `flow record` needs it.

use crate::flow_run_tests::{fixture, flow_run, p};
use mzlab_core::budget::sha256_hex;

/// When `MZLAB_JSON_SAMPLES` names a folder the document is left there for `tests/test_cli_json.py`.
fn sample(name: &str, bytes: &[u8]) {
    if let Some(dir) = std::env::var_os("MZLAB_JSON_SAMPLES") {
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

fn cli(args: &[&str]) -> crate::Outcome {
    crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// A run folder as `flow run` leaves it (the commit is the one of this build, never patched in) and the `samples/1` that gives every file its role;
/// `hashed` false leaves each SHA-256 empty, as `sample table --names` does.
fn run_folder(tag: &str, hashed: bool) -> (std::path::PathBuf, std::path::PathBuf) {
    let (dir, files) = fixture(tag);
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let o = flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let list: Vec<mzlab_core::samples::Sample> = files
        .iter()
        .enumerate()
        .map(|(k, (n, b))| {
            let sha = if hashed { sha256_hex(b) } else { String::new() };
            mzlab_core::samples::Sample::new(n, &sha, k as u32 + 1)
        })
        .collect();
    let roles = dir.join("roles.json");
    std::fs::write(&roles, mzlab_core::samples::to_json(&list)).unwrap();
    (out, roles)
}

#[test]
fn a_record_of_a_run_verifies_and_is_the_same_bytes_twice() {
    let (out, roles) = run_folder("mzrun_a", true);
    let rec = |extra: &[&str]| {
        let mut a = vec!["flow", "record", p(&out), "--roles", p(&roles)];
        a.extend(extra);
        cli(&a)
    };
    let (a, b) = (rec(&[]), rec(&[]));
    assert_eq!(a.code, 0, "{}", a.stderr);
    assert_eq!(a.stdout, b.stdout);
    let file = out.join("run.mzrun.json");
    assert_eq!(rec(&["--out", p(&file)]).code, 0);
    assert_eq!(std::fs::read(&file).unwrap(), a.stdout);
    let v = cli(&["flow", "verify", p(&file)]);
    assert_eq!((v.code, v.stdout.len()), (0, 0), "{}", v.stderr);
    let text = String::from_utf8(a.stdout).unwrap();
    std::fs::write(
        &file,
        text.replacen("\"revisions\":0", "\"revisions\":1", 1),
    )
    .unwrap();
    let v = cli(&["flow", "verify", p(&file)]);
    assert_eq!(
        (v.code, v.stdout.len(), v.stderr.as_str()),
        (3, 0, "self_sha256\n")
    );
    let j = cli(&["flow", "verify", p(&file), "--json"]);
    let j_out = String::from_utf8(j.stdout).unwrap();
    assert_eq!(j.code, 3);
    // one error/1 (code 3) that carries the verify/1 report
    assert!(
        j_out.starts_with("{\"schema\":\"error/1\",\"code\":3,"),
        "{j_out}"
    );
    let report = j_out
        .split_once("\"report\":")
        .unwrap()
        .1
        .strip_suffix("}\n")
        .unwrap();
    sample("verify.json", report.as_bytes());
    assert!(
        report.starts_with("{\"schema\":\"verify/1\",\"ok\":false,"),
        "{report}"
    );
    assert!(
        report.ends_with("\"problems\":[\"self_sha256\"]}"),
        "{report}"
    );
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

#[test]
fn usage_mistakes_exit_2() {
    for a in [
        &["flow", "record"][..],
        &["flow", "record", "x"],
        &["flow", "verify"],
        &["flow", "verify", "/nope.json"],
    ] {
        assert_eq!(cli(a).code, crate::exit::usage_or_missing(a), "{a:?}");
    }
}

#[test]
fn roles_without_sha256_take_it_from_the_run_and_the_record_verifies() {
    let (out, roles) = run_folder("mzrun_b", false);
    let file = out.join("run.mzrun.json");
    let r = cli(&[
        "flow",
        "record",
        p(&out),
        "--roles",
        p(&roles),
        "--out",
        p(&file),
    ]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stderr.contains("(warn.mzrun.roleSha)"), "{}", r.stderr);
    let v = cli(&["flow", "verify", p(&file), "--json"]);
    assert_eq!(v.code, 0, "{}", v.stderr);
    assert!(String::from_utf8(v.stdout)
        .unwrap()
        .starts_with("{\"schema\":\"verify/1\",\"ok\":true,"));
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

#[test]
fn samples_table_on_real_files_gives_roles_that_record_accepts() {
    let (dir, _) = fixture("mzrun_c");
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    assert_eq!(
        flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]).code,
        0
    );
    let mut paths: Vec<String> = std::fs::read_dir(&data)
        .unwrap()
        .map(|e| e.unwrap().path().to_string_lossy().into_owned())
        .collect();
    paths.sort();
    let mut args = vec!["sample", "table"];
    args.extend(paths.iter().map(String::as_str));
    let t = cli(&args);
    assert_eq!(t.code, 0, "{}", t.stderr);
    let table = String::from_utf8(t.stdout).unwrap();
    assert!(
        !table.contains("\"sha256\":\"\""),
        "every file is hashed: {table}"
    );
    let roles = dir.join("table.json");
    std::fs::write(&roles, table).unwrap();
    let r = cli(&["flow", "record", p(&out), "--roles", p(&roles)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_role_that_matches_no_input_is_refused_with_the_names_the_run_has() {
    let (out, roles) = run_folder("mzrun_d", false);
    let text = std::fs::read_to_string(&roles).unwrap();
    let first = mzlab_core::samples::from_json(text.as_bytes()).unwrap()[0]
        .file
        .clone();
    std::fs::write(&roles, text.replacen(&first, "nothing.mzML", 1)).unwrap();
    let r = cli(&["flow", "record", p(&out), "--roles", p(&roles)]);
    assert_eq!(r.code, 3);
    assert!(
        r.stderr.contains("nothing.mzML") && r.stderr.contains(&first),
        "{}",
        r.stderr
    );
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

#[test]
fn a_run_made_without_a_commit_is_refused_with_the_key_and_the_hint() {
    let (out, roles) = run_folder("mzrun_e", true);
    let prov = std::fs::read_to_string(out.join("prov.json")).unwrap();
    // a build with a commit has the key to take out; one without (no git, no MZLAB_COMMIT) already has none
    if let Some(start) = prov.find("\"commit\":\"") {
        let end = start + prov[start..].find(',').unwrap() + 1;
        let text = format!("{}{}", &prov[..start], &prov[end..]);
        std::fs::write(out.join("prov.json"), text).unwrap();
    }
    let r = cli(&["flow", "record", p(&out), "--roles", p(&roles)]);
    assert_eq!(r.code, 3);
    assert!(
        r.stderr.contains("(err.mzrun.commit)") && r.stderr.contains("MZLAB_COMMIT"),
        "{}",
        r.stderr
    );
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

#[test]
fn a_plan_with_a_samples_input_records_and_a_missing_scan_role_has_a_hint() {
    let (out, roles) = run_folder("mzrun_samples", true);
    let plan = out.join("plan.json");
    let text = std::fs::read_to_string(&plan).unwrap();
    let extra = format!(
        r#""inputs":[{{"name":"samples.json","sha256":"{}","bytes":2,"type":"samples"}},"#,
        sha256_hex(b"{}")
    );
    assert_eq!(text.matches("\"inputs\":[").count(), 1);
    std::fs::write(&plan, text.replacen("\"inputs\":[", &extra, 1)).unwrap();
    let o = cli(&["flow", "record", p(&out), "--roles", p(&roles)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let rec = String::from_utf8(o.stdout).unwrap();
    assert!(rec.contains("\"alias\":\"samples.json\""));
    // an empty roles file leaves the scan inputs without a role
    let empty = out.join("empty.json");
    std::fs::write(&empty, mzlab_core::samples::to_json(&[])).unwrap();
    let o = cli(&["flow", "record", p(&out), "--roles", p(&empty)]);
    assert_eq!(o.code, 3);
    assert!(o.stderr.contains("hint: pass --roles"), "{}", o.stderr);
}

#[test]
fn decisions_of_a_session_log_go_into_the_record_with_their_actor() {
    let (out, roles) = run_folder("mzrun_dec", true);
    let log = out.join("session.jsonl");
    std::fs::write(
        &log,
        concat!(
            "{\"actor\":\"user\",\"op\":\"stat_pca\",\"t\":\"T1\"}\n",
            "{\"actor\":\"agent\",\"after\":\"blank\",\"before\":\"sample\",\"op\":\"decision_role\",\"t\":\"T2\",\"target\":\"S01\"}\n",
            "{\"kind\":\"param\",\"target\":\"detect.ppm\",\"before\":5,\"after\":8,\"actor\":\"user\"}\n"
        ),
    )
    .unwrap();
    let run = |extra: &[&str]| {
        let mut a = vec!["flow", "record", p(&out), "--roles", p(&roles)];
        a.extend(extra);
        cli(&a)
    };
    let o = run(&["--decisions", p(&log)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("decisions: 2 taken"), "{}", o.stderr);
    let rec = String::from_utf8(o.stdout.clone()).unwrap();
    assert!(rec.contains("\"min_reader\":2"));
    assert!(rec.contains("\"kind\":\"param\",\"seq\":2"));
    let file = out.join("dec.mzrun.json");
    std::fs::write(&file, &o.stdout).unwrap();
    assert_eq!(cli(&["flow", "verify", p(&file)]).code, 0);
    // the same log, the same bytes; no log, the bytes of reader 1
    assert_eq!(run(&["--decisions", p(&log)]).stdout, o.stdout);
    assert!(String::from_utf8(run(&[]).stdout)
        .unwrap()
        .contains("\"min_reader\":1"));
    // a bad line is refused with exit 3 and the line named
    std::fs::write(
        &log,
        "{\"kind\":\"colour\",\"target\":\"x\",\"before\":1,\"after\":2}\n",
    )
    .unwrap();
    let o = run(&["--decisions", p(&log)]);
    assert_eq!(o.code, 3);
    assert!(
        o.stderr.contains("err.mzrun.decision") || o.stderr.contains("decision"),
        "{}",
        o.stderr
    );
}

/// A synthetic `.wiff` with one sample per name in `names`, its folder and the plan that indexes `inputs`, run into `dir/out`.
fn wiff_run(tag: &str, names: &str, inputs: &[&str]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let made = std::process::Command::new("python3")
        .arg(tools.join("wiff_grande.py"))
        .arg(dir.join("in"))
        .args(["--name", "b", "--scans", "12", "--points", "40"])
        .args(["--samples", &names.split(',').count().to_string()])
        .args(["--names", names])
        .output()
        .expect("python3 is needed by this test");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let list = |f: &dyn Fn(&&str) -> String| inputs.iter().map(f).collect::<Vec<_>>().join(",");
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{}],"steps":[{{"id":"idx","step":"index.mzidx@1","in":{{"source":[{}]}}}}]}}"#,
        list(&|n| format!(r#"{{"name":"{n}","type":"raw"}}"#)),
        list(&|n| format!(r#""file:{n}""#))
    );
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&dir.join("in")),
        "--out",
        p(&dir.join("out")),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    dir
}

/// `sample table` of the `.wiff` of `dir`, kept as `roles.json`; its text.
fn wiff_roles(dir: &std::path::Path) -> String {
    let t = cli(&["sample", "table", p(&dir.join("in/b.wiff"))]);
    assert_eq!(t.code, 0, "{}", t.stderr);
    std::fs::write(dir.join("roles.json"), &t.stdout).unwrap();
    String::from_utf8(t.stdout).unwrap()
}

/// The (alias, role) of the scan inputs of a record.
fn roles_in(record: &[u8]) -> Vec<(String, String)> {
    let v = mzlab_core::json::parse(record).unwrap();
    let text = |i: &mzlab_core::json::Value, k: &str| i.get(k).unwrap().str().unwrap().to_string();
    let ins = v.get("inputs").unwrap().arr();
    ins.iter()
        .map(|i| (text(i, "alias"), text(i, "role")))
        .collect()
}

#[test]
fn the_roles_of_sample_table_fit_a_run_on_a_wiff_and_another_hash_is_named() {
    let dir = wiff_run("mzrun_wiff1", "Blank_1", &["b.wiff"]);
    let table = wiff_roles(&dir);
    let args = [
        "flow",
        "record",
        p(&dir.join("out")),
        "--roles",
        p(&dir.join("roles.json")),
    ]
    .map(String::from);
    let r = crate::execute(&args);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(roles_in(&r.stdout).len(), 1);
    // the hash of the .wiff alone, as `sample table` gave it before
    let sha = mzlab_core::samples::from_json(table.as_bytes()).unwrap()[0]
        .sha256
        .clone();
    let alone = sha256_hex(&std::fs::read(dir.join("in/b.wiff")).unwrap());
    assert_ne!(sha, alone);
    std::fs::write(dir.join("roles.json"), table.replace(&sha, &alone)).unwrap();
    let r = crate::execute(&args);
    assert_eq!(r.code, 3);
    assert!(
        r.stderr.contains("err.mzrun.roleHash")
            && r.stderr.contains(&sha)
            && r.stderr.contains(&alone),
        "{}",
        r.stderr
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_sample_of_a_wiff_keeps_its_role_through_the_cli_and_mcp() {
    use crate::cmd::mcp::{tests as mcp, Share};
    let dir = wiff_run("mzrun_wiff2", "Std_5min,Blank_1", &["b.wiff@1", "b.wiff@2"]);
    wiff_roles(&dir);
    let want =
        [("b.wiff@1", "std"), ("b.wiff@2", "blank")].map(|(a, r)| (a.to_string(), r.to_string()));
    let (out, roles) = (dir.join("out"), dir.join("roles.json"));
    let r = cli(&["flow", "record", p(&out), "--roles", p(&roles)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(roles_in(&r.stdout), want);
    let mut s = mcp::server("mzrun_wiff2", Share::Summary);
    s.root = dir.canonicalize().unwrap();
    // full paths: the server program moves to its root, this test cannot. From `dir`, because on Windows the resolved root starts with `\\?\`, which the server
    // refuses in an argument
    let at = |n: &str| dir.join(n).to_string_lossy().replace('\\', "/");
    let args = format!(
        r#"{{"args":["{}"],"flags":{{"roles":"{}","out":"{}"}}}}"#,
        at("out"),
        at("roles.json"),
        at("mcp.mzrun.json")
    );
    let m = mcp::call(&mut s, "flow_record", &args);
    assert_eq!(
        m.get("isError").unwrap().bool(),
        Some(false),
        "{}",
        mcp::text_of(&m)
    );
    assert_eq!(std::fs::read(dir.join("mcp.mzrun.json")).unwrap(), r.stdout);
    // the roles of a longer series serve the run of one sample; a sample with no role is refused
    let one = wiff_run("mzrun_wiff3", "Std_5min,Blank_1", &["b.wiff@2"]);
    let r = cli(&["flow", "record", p(&one.join("out")), "--roles", p(&roles)]);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(roles_in(&r.stdout), want[1..]);
    let list = mzlab_core::samples::from_json(&std::fs::read(&roles).unwrap()).unwrap();
    std::fs::write(&roles, mzlab_core::samples::to_json(&list[..1])).unwrap();
    let r = cli(&["flow", "record", p(&out), "--roles", p(&roles)]);
    assert_eq!(r.code, 3);
    assert!(r.stderr.contains("err.mzrun.roleMissing"), "{}", r.stderr);
    for d in [dir, one] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn sample_table_hashes_the_folder_of_a_maker_as_a_run_does() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/bruker_sweep/moving.d");
    let t = cli(&["sample", "table", p(&folder)]);
    assert_eq!(t.code, 0, "{}", t.stderr);
    let list = mzlab_core::samples::from_json(&t.stdout).unwrap();
    let want = crate::flow_set::digest_for(&folder, false).unwrap().1;
    assert_eq!(
        (list[0].file.as_str(), list[0].sha256.as_str()),
        ("moving.d", want.as_str())
    );
}
