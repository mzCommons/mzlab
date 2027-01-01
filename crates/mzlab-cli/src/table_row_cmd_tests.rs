//! `mzlab-cli table row` on a table of two synthetic mzML files (indexes on disk): `row/2` and `row_traces/2` are the bytes of the engine function the app and the site call,
//! the same row with the samples proposed or given, and the exit codes (2, 4, 5) are pinned. Synthetic data only.

use std::path::PathBuf;

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

use crate::execute;
use crate::tests::{mzml, page_table};

pub(super) fn run(args: &[String]) -> (u8, String, String) {
    let o = execute(args);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn a(args: &[&str]) -> Vec<String> {
    ["table", "row"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect()
}

pub(crate) struct Case {
    pub(crate) dir: PathBuf,
    pub(super) table: Vec<u8>,
    pub(super) samples: String,
}

pub(crate) fn case(tag: &str) -> Case {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_row_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("idx")).unwrap();
    let files = vec![
        ("s_t0.mzML".to_string(), mzml(0.0)),
        ("s_t10.mzML".to_string(), mzml(10.0)),
    ];
    for (n, b) in &files {
        let mut src = b.clone();
        let p = prepare(&mut src, b.len() as u64, n).unwrap();
        let idx = build_mzml_to_vec(&p.table, b, 64 << 20).unwrap().0;
        std::fs::write(dir.join("idx").join(n.replace(".mzML", ".mzidx")), idx).unwrap();
    }
    let (table, inputs) = page_table(&files, "");
    std::fs::write(dir.join("t.mzfeat"), &table).unwrap();
    let list = inputs
        .iter()
        .map(|(n, s)| format!("{{\"name\":\"{n}\",\"sha256\":\"{s}\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    let samples = core::samples_json(&format!("{{\"files\":[{list}]}}")).unwrap();
    std::fs::write(dir.join("samples.json"), &samples).unwrap();
    Case {
        dir,
        table,
        samples,
    }
}

pub(super) fn p(c: &Case, f: &str) -> String {
    c.dir.join(f).to_string_lossy().into_owned()
}

pub(super) fn first_id(c: &Case) -> u32 {
    let v = mzlab_core::json::parse(
        core::view_json(&mut Slice(&c.table), c.table.len() as u64, &c.samples, "")
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    v.get("rows").unwrap().arr()[0].f64().unwrap() as u32
}

#[test]
fn the_row_and_its_traces_are_the_bytes_of_the_engine() {
    let c = case("bytes");
    let id = first_id(&c);
    let size = c.table.len() as u64;
    let row = core::row_json(&mut Slice(&c.table), size, &c.samples, id, "").unwrap();
    assert!(row.starts_with("{\"schema\":\"row/2\""));
    let (code, out, err) = run(&a(&[
        &p(&c, "t.mzfeat"),
        "--id",
        &id.to_string(),
        "--samples",
        &p(&c, "samples.json"),
    ]));
    assert_eq!((code, out), (0, format!("{row}\n")), "{err}");
    assert_eq!(err, "");
    let idx = |k: usize| {
        let f = std::fs::read(
            c.dir
                .join("idx")
                .join(["s_t0", "s_t10"][k].to_string() + ".mzidx"),
        )
        .unwrap();
        mzlab_core::idxread::Index::open(f.clone(), f.len() as u64)
    };
    let traces =
        core::row_traces_json(&mut Slice(&c.table), size, &c.samples, id, 0.0, idx).unwrap();
    assert!(traces.starts_with("{\"schema\":\"row_traces/2\""));
    let args = a(&[
        &p(&c, "t.mzfeat"),
        "--id",
        &id.to_string(),
        "--samples",
        &p(&c, "samples.json"),
        "--traces",
        "--index",
        &p(&c, "idx"),
    ]);
    let (code, out, err) = run(&args);
    assert_eq!((code, out), (0, format!("{row}\n{traces}\n")), "{err}");
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn without_samples_they_are_proposed_and_noted_on_stderr() {
    let c = case("prop");
    let id = first_id(&c).to_string();
    let (code, out, err) = run(&a(&[&p(&c, "t.mzfeat"), "--id", &id]));
    assert_eq!(code, 0, "{err}");
    assert!(err.starts_with("note.table.row.samples:"), "{err}");
    let (_, given, _) = run(&a(&[
        &p(&c, "t.mzfeat"),
        "--id",
        &id,
        "--samples",
        &p(&c, "samples.json"),
    ]));
    assert_eq!(out, given);
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_exit_codes_are_pinned() {
    let c = case("exit");
    let t = p(&c, "t.mzfeat");
    // an id the table does not have: 5 (a selector that names nothing)
    let (code, out, err) = run(&a(&[&t, "--id", "4000000"]));
    assert_eq!(code, 5, "{err}");
    // a JSON command answers a failure with `error/1` on stdout (the contract of the JSON commands)
    assert!(out.contains("\"error_key\":\"error.rowNotFound\""), "{out}");
    assert!(err.contains("4000000"), "{err}");
    // usage: no --id, --traces without --index, --index without --traces
    for args in [
        vec![t.as_str()],
        vec![&t, "--id", "1", "--traces"],
        vec![&t, "--id", "1", "--index", "x"],
        vec![&t, "--id", "x"],
    ] {
        assert_eq!(run(&a(&args)).0, 2, "{args:?}");
    }
    // a table that is not there, an index folder with no index
    assert_eq!(run(&a(&[&p(&c, "none.mzfeat"), "--id", "1"])).0, 4);
    let id = first_id(&c).to_string();
    let empty = c.dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let args = a(&[
        &t,
        "--id",
        &id,
        "--traces",
        "--index",
        &empty.to_string_lossy(),
    ]);
    assert_eq!(run(&args).0, 4);
    // --out in a folder that is not there
    assert_eq!(
        run(&a(&[&t, "--id", &id, "--out", &p(&c, "no/such/out.json")])).0,
        6
    );
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_keys_are_those_of_the_schemas() {
    use mzlab_core::json::{parse, Value};
    let keys = |v: &Value| v.entries().iter().map(|e| e.0.clone()).collect::<Vec<_>>();
    let props = |s: &str| keys(parse(s.as_bytes()).unwrap().get("properties").unwrap());
    let c = case("keys");
    let id = first_id(&c).to_string();
    let args = a(&[
        &p(&c, "t.mzfeat"),
        "--id",
        &id,
        "--samples",
        &p(&c, "samples.json"),
        "--traces",
        "--index",
        &p(&c, "idx"),
    ]);
    let (code, out, err) = run(&args);
    assert_eq!(code, 0, "{err}");
    let (row, traces) = out.trim_end().split_once('\n').unwrap();
    let (row, traces) = (
        parse(row.as_bytes()).unwrap(),
        parse(traces.as_bytes()).unwrap(),
    );
    assert_eq!(
        keys(&row),
        props(include_str!("../../../docs/schemi/row-2.json"))
    );
    assert_eq!(
        keys(&traces),
        props(include_str!("../../../docs/schemi/row_traces-2.json"))
    );
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_task_words_find_the_command() {
    for q in [
        "row of the table",
        "one feature row of the table",
        "xic of every file of one feature",
        "charts of rows in one file for a phone",
        "traces file beside the table for the phone viewer",
    ] {
        let (code, out, _) = run(&[
            "commands".into(),
            "--find".into(),
            q.into(),
            "--json".into(),
        ]);
        assert_eq!(code, 0);
        let v = mzlab_core::json::parse(out.as_bytes()).unwrap();
        let top: Vec<&str> = v
            .get("matches")
            .unwrap()
            .arr()
            .iter()
            .take(3)
            .filter_map(|m| m.get("name").and_then(|n| n.str()))
            .collect();
        assert!(top.contains(&"table row"), "{q:?}: {top:?}");
    }
}

fn idx_of(
    c: &Case,
) -> impl Fn(usize) -> mzlab_core::error::Result<mzlab_core::idxread::Index<Vec<u8>>> + '_ {
    |k| {
        let f = std::fs::read(
            c.dir
                .join("idx")
                .join(["s_t0", "s_t10"][k].to_string() + ".mzidx"),
        )
        .unwrap();
        mzlab_core::idxread::Index::open(f.clone(), f.len() as u64)
    }
}

#[test]
fn a_set_is_the_bytes_of_the_engine_and_each_line_is_a_row_traces() {
    let c = case("set");
    let id = first_id(&c);
    let (t, s, idx) = (p(&c, "t.mzfeat"), p(&c, "samples.json"), p(&c, "idx"));
    // `3,` is a set of one; the line after the header is the one `--traces` prints after row/2
    let (code, out, err) = run(&a(&[
        &t,
        "--id",
        &format!("{id},"),
        "--samples",
        &s,
        "--traces",
        "--index",
        &idx,
    ]));
    assert_eq!(code, 0, "{err}");
    let want = core::row_traces_set_text(
        &mut Slice(&c.table),
        c.table.len() as u64,
        &c.samples,
        &[id],
        0.0,
        idx_of(&c),
    )
    .unwrap();
    assert_eq!(out, want);
    let (head, rest) = out.split_once('\n').unwrap();
    assert!(
        head.starts_with("{\"schema\":\"row_traces_set/1\",\"table_sha256\":\""),
        "{head}"
    );
    assert!(
        head.ends_with(&format!(",\"ppm\":-0.35,\"rows\":1,\"ids\":[{id}]}}")),
        "{head}"
    );
    let (_, both, _) = run(&a(&[
        &t,
        "--id",
        &id.to_string(),
        "--samples",
        &s,
        "--traces",
        "--index",
        &idx,
    ]));
    assert_eq!(both.lines().nth(1).unwrap(), rest.trim_end());
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn all_writes_every_row_and_the_samples_are_noted() {
    let c = case("all");
    let (code, out, err) = run(&a(&[
        &p(&c, "t.mzfeat"),
        "--id",
        "all",
        "--traces",
        "--index",
        &p(&c, "idx"),
    ]));
    assert_eq!(code, 0, "{err}");
    assert!(err.starts_with("note.table.row.samples:"), "{err}");
    let n = out.lines().count() - 1;
    assert!(
        n > 0
            && out
                .lines()
                .next()
                .unwrap()
                .contains(&format!("\"rows\":{n},")),
        "{out}"
    );
    assert!(out
        .lines()
        .skip(1)
        .all(|l| l.starts_with("{\"schema\":\"row_traces/2\"")));
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_exit_codes_of_a_set_are_pinned() {
    let c = case("setexit");
    let (t, idx) = (p(&c, "t.mzfeat"), p(&c, "idx"));
    let (code, out, _) = run(&a(&[&t, "--id", "1,4000000", "--traces", "--index", &idx]));
    assert_eq!(code, 5);
    assert!(out.contains("\"error_key\":\"error.rowNotFound\""), "{out}");
    // a list without --traces, a repeated id, a word, only commas
    for args in [
        vec![&t[..], "--id", "1,2"],
        vec![&t, "--id", "all"],
        vec![&t, "--id", "1,1", "--traces", "--index", &idx],
        vec![&t, "--id", "1,x", "--traces", "--index", &idx],
        vec![&t, "--id", ",", "--traces", "--index", &idx],
    ] {
        assert_eq!(run(&a(&args)).0, 2, "{args:?}");
    }
    let empty = c.dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        run(&a(&[
            &t,
            "--id",
            "all",
            "--traces",
            "--index",
            &empty.to_string_lossy()
        ]))
        .0,
        4
    );
    assert_eq!(
        run(&a(&[
            &t,
            "--id",
            "all",
            "--traces",
            "--index",
            &idx,
            "--out",
            &p(&c, "no/such/out.mztraces")
        ]))
        .0,
        6
    );
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_header_keys_are_those_of_the_schema() {
    use mzlab_core::json::parse;
    let c = case("setkeys");
    let (_, out, _) = run(&a(&[
        &p(&c, "t.mzfeat"),
        "--id",
        "all",
        "--samples",
        &p(&c, "samples.json"),
        "--traces",
        "--index",
        &p(&c, "idx"),
    ]));
    let keys =
        |v: &mzlab_core::json::Value| v.entries().iter().map(|e| e.0.clone()).collect::<Vec<_>>();
    let schema =
        parse(include_str!("../../../docs/schemi/row_traces_set-1.json").as_bytes()).unwrap();
    assert_eq!(
        keys(&parse(out.lines().next().unwrap().as_bytes()).unwrap()),
        keys(schema.get("properties").unwrap())
    );
    let _ = std::fs::remove_dir_all(&c.dir);
}

/// The folder of a `flow run` names its indexes `idx-STEM.mzidx`: `--index` takes it as it is.
#[test]
fn the_folder_of_a_flow_run_is_an_index_folder() {
    let c = case("flowidx");
    let (t, idx, id) = (p(&c, "t.mzfeat"), p(&c, "idx"), first_id(&c).to_string());
    let args = a(&[&t, "--id", &id, "--traces", "--index", &idx]);
    let want = run(&args);
    assert_eq!(want.0, 0, "{}", want.2);
    for n in ["s_t0", "s_t10"] {
        let at = |pre: &str| c.dir.join("idx").join(format!("{pre}{n}.mzidx"));
        std::fs::rename(at(""), at("idx-")).unwrap();
    }
    assert_eq!(run(&args), want);
    let _ = std::fs::remove_dir_all(&c.dir);
}

/// #10556: `flow run` turns spaces, dots and parentheses of a file name into `_` in the name of its index, and gives two names that then
/// meet a short hash; the three commands that read the run folder find each file's own index.
#[test]
fn the_indexes_of_a_flow_run_are_found_for_names_with_spaces_dots_and_parentheses() {
    let (dir, _) = crate::flow_run_tests::fixture("rownames");
    let data = dir.join("data");
    let mut text = std::fs::read_to_string(dir.join("plan.json")).unwrap();
    // the last two clean to the same root
    for (from, to) in [
        ("s_t000.mzML", "s 0.5ppm.mzML"),
        ("s_t010.mzML", "s (2).mzML"),
        ("s_t030.mzML", "s _2).mzML"),
    ] {
        std::fs::rename(data.join(from), data.join(to)).unwrap();
        text = text.replace(from, to);
    }
    std::fs::write(dir.join("plan.json"), text).unwrap();
    let d = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let (plan, data, out) = (d("plan.json"), d("data"), d("out"));
    let o = crate::flow_run_tests::flow_run(&[&plan, "--in", &data, "--out", &out]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let table = d("out/gap.mzfeat");
    let row = run(&a(&[&table, "--id", "1", "--traces", "--index", &out]));
    assert_eq!(row.0, 0, "{}", row.2);
    let card = ["table", "card", &table, "--index", &out, "--id", "1"].map(String::from);
    let o = execute(&card);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let html = String::from_utf8(o.stdout).unwrap();
    assert!(!html.contains("0 input files"), "a slot with no file list");
    // these files have no MS2: the command says so only after it has found every index (a missing one is `err.cli.file`)
    let spectra = ["table", "spectra", &table, "--index", &out].map(String::from);
    let o = execute(&spectra);
    assert!(o.stderr.contains("err.tablems2.none"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}
