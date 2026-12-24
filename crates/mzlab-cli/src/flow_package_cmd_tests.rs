//! `flow save` and `flow open` on a real run of three synthetic files: the folder a package opens into saves to the same bytes, with its decision and its
//! identities, the raw files are linked by content, a file changed after the run is refused, nothing is replaced without `--force`.

use std::path::{Path, PathBuf};

use mzlab_core::json::{parse, Value};

use crate::flow_run_tests::{fixture, flow_run, p};
use crate::{execute, Outcome};

fn cli(args: &[&str]) -> Outcome {
    execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn ok(args: &[&str]) -> String {
    let o = cli(args);
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

/// The root of a finished run (`root/out`) whose last table has an identified and decided row.
fn run(tag: &str) -> PathBuf {
    let (dir, _) = fixture(tag);
    let (plan, data, out) = (dir.join("plan.json"), dir.join("data"), dir.join("out"));
    let o = flow_run(&[p(&plan), "--in", p(&data), "--out", p(&out)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let who =
        r#"[{"id":1,"level":"L3","name":"=Alpha, \"a\"","alternatives":["Beta"],"polarity":"+"}]"#;
    std::fs::write(out.join("gap.identities.json"), who).unwrap();
    let (table, who) = (out.join("gap.mzfeat"), out.join("gap.identities.json"));
    let mut a = vec!["table", "attrib", p(&table), "--identities", p(&who)];
    a.extend(["--decide", "1", "--level", "L2", "--reason", "RT, checked"]);
    ok(&a);
    ok(&["table", "tag", p(&table), "--id", "2", "--add", "check"]);
    let (other, hits) = (dir.join("spectral_matches.tsv"), out.join("gap.hits.json"));
    let said = "mappingFeatureId\treferenceName\tsimilarity\tsharedPeaks\n2\tInvented B\t0.8\t5\n";
    std::fs::write(&other, said).unwrap();
    let back = ["table", "attrib", p(&table), "--return", p(&other)];
    ok(&[&back[..], &["--out", p(&hits)]].concat());
    dir
}

fn traces(package: &Path, data: &Path) -> String {
    let a = ["flow", "open", p(package), "--in", p(data), "--json"];
    let v = parse(ok(&a).as_bytes()).unwrap();
    v.get("traces").and_then(Value::str).unwrap().to_string()
}

#[test]
fn a_run_saved_opened_and_saved_again_gives_the_same_bytes() {
    let dir = run("pkg_round");
    let (out, a, b) = (
        dir.join("out"),
        dir.join("a.flowpkg"),
        dir.join("b.flowpkg"),
    );
    let info = ok(&["flow", "save", p(&out), "--out", p(&a), "--json"]);
    let v = parse(info.as_bytes()).unwrap();
    assert_eq!(v.get("schema").and_then(Value::str), Some("flowpkg-info/1"));
    assert_eq!(v.get("decisions").and_then(Value::f64), Some(1.0));
    for path in [
        "attrib/gap.json",
        "tags/gap.json",
        "hits/gap.json",
        "tables/ali.mzfeat",
        "tables/gap.mzfeat",
        "plan.json",
    ] {
        assert!(info.contains(&format!("\"path\":\"{path}\"")), "{path}");
    }
    assert!(!info.contains(".mzidx\",\"role\""), "indexes stay out");

    let again = dir.join("again");
    ok(&["flow", "open", p(&a), "--out", p(&again)]);
    for name in [
        "plan.json",
        "prov.json",
        "report.json",
        "gap.mzfeat",
        "gap.tags.json",
        "gap.hits.json",
    ] {
        let read = |d: &Path| std::fs::read(d.join(name)).unwrap();
        assert_eq!(read(&out), read(&again), "{name}");
    }
    ok(&["flow", "save", p(&again), "--out", p(&b)]);
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());

    // the CSV of the package is the CSV of the document `table attrib` gives in the opened folder
    let (table, who) = (again.join("gap.mzfeat"), again.join("gap.identities.json"));
    let doc = dir.join("doc.json");
    let ask = [
        "table",
        "attrib",
        p(&table),
        "--identities",
        p(&who),
        "--out",
        p(&doc),
    ];
    ok(&ask);
    for kind in mzlab_ops::flowpkg::long::KINDS {
        let csv = |f: &Path| ok(&["table", "long", p(f), "--kind", kind]);
        assert_eq!(csv(&a), csv(&doc), "{kind}");
    }
    assert!(ok(&["table", "long", p(&a), "--kind", "decisions"]).contains(",L2,\"RT, checked\","));
}

#[test]
fn the_raw_files_are_found_by_content_and_never_needed() {
    let dir = run("pkg_raw");
    let (a, data) = (dir.join("a.flowpkg"), dir.join("data"));
    ok(&["flow", "save", p(&dir.join("out")), "--out", p(&a)]);
    assert_eq!(traces(&a, &data), "all");
    std::fs::rename(data.join("s_t000.mzML"), data.join("renamed.mzML")).unwrap();
    assert_eq!(traces(&a, &data), "all", "a new name is the same file");
    std::fs::remove_file(data.join("renamed.mzML")).unwrap();
    assert_eq!(traces(&a, &data), "some");
    std::fs::remove_dir_all(&data).unwrap();
    std::fs::remove_dir_all(dir.join("out")).unwrap();
    ok(&["flow", "open", p(&a), "--out", p(&dir.join("again"))]);
    ok(&["flow", "tables", p(&dir.join("again"))]);
}

#[test]
fn nothing_is_replaced_and_a_changed_run_is_refused() {
    let dir = run("pkg_refuse");
    let (out, a, again) = (dir.join("out"), dir.join("a.flowpkg"), dir.join("again"));
    let save = ["flow", "save", p(&out), "--out", p(&a)];
    ok(&["flow", "save", p(&out), "--out", p(&a), "--dry-run"]);
    assert!(!a.exists(), "a dry run writes nothing");
    ok(&save);
    assert_eq!(cli(&save).code, 6);
    let open = ["flow", "open", p(&a), "--out", p(&again)];
    ok(&open);
    assert_eq!(cli(&open).code, 6);
    ok(&["flow", "open", p(&a), "--out", p(&again), "--force"]);

    let mut table = std::fs::read(out.join("gap.mzfeat")).unwrap();
    table.push(0);
    std::fs::write(out.join("gap.mzfeat"), table).unwrap();
    let o = cli(&["flow", "save", p(&out), "--out", p(&a), "--force"]);
    assert_eq!(o.code, 3);
    assert!(o.stderr.contains("err.pack.flowChanged"), "{}", o.stderr);

    let mut bytes = std::fs::read(&a).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 1;
    std::fs::write(&a, bytes).unwrap();
    assert_eq!(cli(&["flow", "open", p(&a)]).code, 3, "a damaged package");
    assert_eq!(
        cli(&["flow", "save", p(&dir.join("no")), "--out", "x"]).code,
        4
    );
    assert_eq!(cli(&["flow", "save", p(&out)]).code, 2);
    assert_eq!(cli(&["flow", "open"]).code, 2);
}

/// The search of transformation products ends with two outputs that are not what their kind says: the JSON marks of `tp.filter` are a `table`, the
/// feature table of `tp.link` is a `tp`.
#[test]
fn a_run_with_transformation_products_is_saved_with_their_table() {
    let dir = run("pkg_tp");
    let out = dir.join("out");
    let gap = std::fs::read(out.join("gap.mzfeat")).unwrap();
    let marks = br#"{"rows":[]}"#;
    std::fs::write(out.join("tpl.mzfeat"), &gap).unwrap();
    std::fs::write(out.join("tpf.json"), marks).unwrap();
    let sha = mzlab_core::budget::sha256_hex;
    let entity = |key: &str, kind: &str, label: &str, bytes: &[u8]| {
        let sha = sha(bytes);
        format!(r#""{key}":{{"type":"{kind}","label":"{label}","sha256":"{sha}"}},"#)
    };
    let more = entity("tpl.tp", "tp", "tpl.mzfeat", &gap)
        + &entity("tpf.table", "table", "tpf.json", marks);
    let prov = std::fs::read_to_string(out.join("prov.json")).unwrap();
    let at = prov.find("\"entity\"").unwrap();
    let at = at + prov[at..].find('{').unwrap() + 1;
    let prov = format!("{}{more}{}", &prov[..at], &prov[at..]);
    std::fs::write(out.join("prov.json"), prov).unwrap();

    let file = dir.join("tp.flowpkg");
    let info = ok(&["flow", "save", p(&out), "--out", p(&file), "--json"]);
    for path in ["tables/tpl.mzfeat", "tables/gap.mzfeat", "attrib/gap.json"] {
        assert!(info.contains(&format!("\"path\":\"{path}\"")), "{path}");
    }
    assert!(!info.contains("tables/tpf.json") && info.contains("tpf.json"));
    let again = dir.join("again");
    ok(&["flow", "open", p(&file), "--out", p(&again)]);
    assert_eq!(std::fs::read(again.join("tpf.json")).unwrap(), marks);
}

#[test]
fn the_names_the_run_gave_go_into_the_package_and_come_back() {
    let dir = run("pkg_names");
    let (out, a, b) = (
        dir.join("out"),
        dir.join("a.flowpkg"),
        dir.join("b.flowpkg"),
    );
    // the output of `annot.level`: a row with a rival, and one the user has named already
    let annot = r#"{"format":"annot/1","rows":[{"id":"2","level":"L2","name":"Gamma","rivals":[{"name":"Delta","score":0.5,"why":"lower_score"}]},{"id":"1","level":"L3","name":"Zeta"}]}"#;
    std::fs::write(out.join("lev.json"), annot).unwrap();
    let sha = mzlab_core::budget::sha256_hex(annot.as_bytes());
    let entity = format!(
        r#""entity":{{"lev.annotations":{{"label":"lev.json","sha256":"{sha}","type":"annot"}},"#
    );
    let prov = std::fs::read_to_string(out.join("prov.json")).unwrap();
    let named = prov.replacen(r#""entity":{"#, &entity, 1);
    assert_ne!(prov, named);
    std::fs::write(out.join("prov.json"), named).unwrap();

    let info = ok(&["flow", "save", p(&out), "--out", p(&a), "--json"]);
    let v = parse(info.as_bytes()).unwrap();
    let shown = v.get("shown").and_then(Value::str);
    assert_eq!(shown, Some("attrib/gap.json"));
    assert!(matches!(v.get("problem"), Some(Value::Null)));
    // the decision made before the names is still there
    assert_eq!(v.get("decisions").and_then(Value::f64), Some(1.0));
    let csv = ok(&["table", "long", p(&a), "--kind", "candidates"]);
    for name in ["Gamma", "Delta", "Alpha"] {
        assert!(csv.contains(name), "{name}: {csv}");
    }
    assert!(!csv.contains("Zeta"), "{csv}");
    let again = dir.join("again");
    ok(&["flow", "open", p(&a), "--out", p(&again)]);
    ok(&["flow", "save", p(&again), "--out", p(&b)]);
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}
