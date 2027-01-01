use std::collections::BTreeSet;
use std::path::PathBuf;

use mzlab_core::json::{parse, Value};

use crate::execute;

/// The synthetic infusion of the route `/api/msntree` (an MS2 of 305 and two MS3), public.
fn msn() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/ref/msntree_rotta/msn.mzML")
}

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_graph_of_a_file_with_the_formula_of_its_ion() {
    let f = msn();
    let o = run(&[
        "msn",
        "graph",
        f.to_str().unwrap(),
        "--formula",
        "C14H15N3O5+",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("msn-graph/1"));
    assert_eq!(
        v.get("source").unwrap().get("name").unwrap().str(),
        Some("msn.mzML")
    );
    let choices: Vec<&str> = v
        .get("nodes")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|n| n.get("formula")?.get("choice")?.str())
        .collect();
    assert_eq!(
        choices,
        [
            "C14H15N3O5",
            "C12H15N3O",
            "C13H10NO4",
            "C9H8NO2",
            "C10H8NO3"
        ]
    );
    // the 261 of the file is not a sub-formula of the ion: it leaves the graph with its fragment, and its path is noted
    let c = v.get("counts").unwrap();
    assert_eq!(c.get("discarded_formula").unwrap().f64(), Some(2.0));
}

#[test]
fn a_truth_file_gives_one_line_of_numbers() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_msn_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let truth = dir.join("truth.json");
    let t = r#"{"nodes":[{"path":[305],"formula":"C14H15N3O5"},{"path":[305,244],"formula":"C13H10NO4"},{"path":[305,261],"formula":"C13H9N2O4"}]}"#;
    std::fs::write(&truth, t).unwrap();
    let f = msn();
    let o = run(&[
        "msn",
        "graph",
        f.to_str().unwrap(),
        "--formula",
        "C14H15N3O5 [M]+",
        "--truth",
        truth.to_str().unwrap(),
        "--summary",
    ]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let r = String::from_utf8(o.stdout).unwrap();
    assert_eq!(r.lines().count(), 1);
    let v = mzlab_core::json::parse(r.as_bytes()).unwrap();
    let n = |k: &str| v.get(k).and_then(|x| x.f64());
    assert_eq!(
        (
            n("truth_paths"),
            n("paths_found"),
            n("correct_formula_among_candidates"),
            n("unique_and_correct")
        ),
        (Some(3.0), Some(2.0), Some(2.0), Some(2.0))
    );
    assert!(n("ppm_max_correct").unwrap() <= 10.0);
    assert!(r.starts_with("{\"schema\":\"msn-summary/1\""));
    // only numbers: no formula and no name of the file in the line
    let body = r.trim_start_matches("{\"schema\":\"msn-summary/1\"");
    assert!(!body.contains('C') && !body.contains("msn"));
}

/// `--summary` alone is the small document, a few hundred bytes, with no truth keys.
#[test]
fn summary_without_a_truth_file_is_a_small_document() {
    let f = msn();
    let o = run(&["msn", "graph", f.to_str().unwrap(), "--summary"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert!(v.get("nodes").and_then(|x| x.f64()).unwrap() > 0.0);
    assert!(v.get("truth_paths").is_none());
    assert!(o.stdout.len() < 1000 && o.stdout.ends_with(b"\n"));
    assert_eq!(
        run(&["msn", "graph", f.to_str().unwrap(), "--truth", "t.json"]).code,
        2
    );
}

#[test]
fn bad_arguments_are_refused() {
    assert_eq!(run(&["msn", "graph"]).code, 2);
    assert_eq!(
        run(&["msn", "graph", "x.mzML", "--truth", "t.json"]).code,
        2
    );
    assert_eq!(
        run(&["msn", "graph", "x.mzML", "--ppm-formula", "dieci"]).code,
        2
    );
    assert_eq!(run(&["msn", "graph", "--help"]).code, 0);
}

/// Every flag of `msn graph` that has a step parameter next to it; `t` is a truth file.
const SMILES: &str = "CCOC(=O)c1c[nH]c2ccccc12";

fn flag_cases(t: &str) -> Vec<Vec<&str>> {
    vec![
        vec!["--low-mz", "200"],
        vec!["--wide-ppm", "30"],
        vec!["--min-evidence", "2"],
        vec!["--activation", "cid"],
        vec!["--isotopes"],
        vec!["--pick", "244=C13H10NO4"],
        vec!["--interpret", "--loss-ppm", "5"],
        vec!["--rules", "--loss-tol-mda", "5"],
        vec![
            "--smiles",
            SMILES,
            "--breaks",
            "--max-bonds",
            "1",
            "--struct-ppm",
            "5",
        ],
        vec!["--smiles", SMILES, "--structures", "n3"],
        vec!["--smiles", SMILES, "--structures", "all"],
        vec!["--export", "csv", "--clean", "--node", "all"],
        vec!["--truth", t, "--summary"],
    ]
}

/// The English flags work and a flag that does not exist is refused: no alias is kept.
#[test]
fn only_the_english_flags_are_accepted() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_msn_flags_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let truth = dir.join("t.json");
    std::fs::write(
        &truth,
        r#"{"nodes":[{"path":[305],"formula":"C14H15N3O5"}]}"#,
    )
    .unwrap();
    let t = truth.to_str().unwrap();
    let f = msn();
    let go = |flags: &[&str]| {
        let mut a = vec![
            "msn",
            "graph",
            f.to_str().unwrap(),
            "--formula",
            "C14H15N3O5+",
        ];
        a.extend(flags);
        run(&a)
    };
    for flags in flag_cases(t) {
        let o = go(&flags);
        assert_eq!(o.code, 0, "{flags:?}: {}", o.stderr);
    }
    assert_eq!(go(&["--no-such-flag"]).code, 2);
    // the refusals name the flags
    let r = run(&["msn", "graph", "x.mzML", "--truth", "t.json"]);
    assert_eq!(r.code, 2);
    assert!(r.stderr.contains("--truth needs --summary"), "{}", r.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The help shows the English flags and the step parameter next to them, and no former name.
#[test]
fn help_shows_the_english_flags_only() {
    let h = String::from_utf8(run(&["msn", "graph", "--help"]).stdout).unwrap();
    assert!(h.contains("--low-mz N") && h.contains("(param low_mz)"));
    assert!(!h.contains("old names still accepted"));
}

// Every key and string value of the MSn JSON outputs on the synthetic infusion holds no Italian word of `tools/italian_words.tsv`.

fn italian() -> BTreeSet<String> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/italian_words.tsv");
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').next())
        .filter(|w| w.len() >= 4)
        .map(str::to_lowercase)
        .collect()
}

/// The Italian words among the keys and string values of `v`, as `path: word`.
fn hits(v: &Value, path: &str, words: &BTreeSet<String>, out: &mut Vec<String>) {
    let check = |text: &str, out: &mut Vec<String>| {
        for w in text.split(|c: char| !c.is_alphabetic()) {
            if words.contains(&w.to_lowercase()) {
                out.push(format!("{path}: {w}"));
            }
        }
    };
    match v {
        // i18n keys (`warn.msngrafo.isolation`) are identifiers of the lang files, outside the scope of the format rename
        Value::Str(s) if s.starts_with("warn.") || s.starts_with("err.") => {}
        Value::Str(s) => check(s, out),
        Value::Arr(a) => a.iter().for_each(|x| hits(x, path, words, out)),
        Value::Obj(o) => {
            for (k, x) in o {
                check(k, out);
                hits(x, &format!("{path}/{k}"), words, out);
            }
        }
        _ => {}
    }
}

fn assert_english(what: &str, text: &[u8]) {
    let v = parse(text).unwrap_or_else(|_| panic!("{what} is not JSON"));
    let mut found = vec![];
    hits(&v, what, &italian(), &mut found);
    found.dedup();
    assert!(found.is_empty(), "Italian words in {what}: {found:?}");
}

#[test]
fn the_msn_json_outputs_hold_no_italian_word() {
    let d = std::env::temp_dir().join(format!("mzlab_msn_english_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let f = msn();
    let ion = ["--formula", "C14H15N3O5+"];
    let smi = ["--smiles", "CCOC(=O)c1c[nH]c2ccccc12"];
    let all = [
        &["msn", "graph", f.to_str().unwrap()][..],
        &ion[..],
        &smi[..],
        &["--interpret", "--rules", "--breaks", "--structures", "all"][..],
    ]
    .concat();
    let g = run(&all);
    assert_eq!(g.code, 0, "{}", g.stderr);
    assert_english("msn graph", &g.stdout);
    let gp = d.join("g.json");
    std::fs::write(&gp, &g.stdout).unwrap();
    let plain = run(&[&["msn", "graph", f.to_str().unwrap()][..], &ion[..]].concat());
    let pp = d.join("p.json");
    std::fs::write(&pp, &plain.stdout).unwrap();

    let c = run(&["msn", "complete", pp.to_str().unwrap()]);
    assert_eq!(c.code, 0, "{}", c.stderr);
    assert_english("msn graph complete", &c.stdout);

    let lib = d.join("lib.json");
    let (l, p) = (lib.to_str().unwrap(), pp.to_str().unwrap());
    let add = [
        &["msn", "lib", "add", l, f.to_str().unwrap(), "--id", "STD-1"][..],
        &ion[..],
    ]
    .concat();
    assert_eq!(run(&add).code, 0);
    assert_english("msn lib", std::fs::read(&lib).unwrap().as_slice());
    let s = run(&["msn", "lib", "search", l, p]);
    assert_eq!(s.code, 0, "{}", s.stderr);
    assert_english("msn-search", &s.stdout);

    let cmp = run(&["msn", "compare", p, p]);
    assert_eq!(cmp.code, 0, "{}", cmp.stderr);
    assert_english("msn-compare", &cmp.stdout);

    let truth = d.join("truth.json");
    std::fs::write(
        &truth,
        r#"{"nodes":[{"path":[305],"formula":"C14H15N3O5"},{"path":[305,244],"formula":"C13H10NO4"}]}"#,
    )
    .unwrap();
    let t = run(&[
        &["msn", "graph", f.to_str().unwrap()][..],
        &ion[..],
        &["--truth", truth.to_str().unwrap(), "--summary"][..],
    ]
    .concat());
    assert_eq!(t.code, 0, "{}", t.stderr);
    assert_english("msn graph --truth --summary", &t.stdout);

    let lines = "{\"schema\":\"msn-rules/1\",\"records\":[{\"id\":\"R\",\"layer\":\"hcd\",\"pol\":1,\"v\":{\"n\":2,\"it\":100,\"a\":2,\"ia\":100,\"b\":0,\"ib\":0,\"c\":1,\"ic\":80,\"r\":{\"loss_c2h2o_acetyl\":1}}}]}\n";
    let lf = d.join("lines.json");
    std::fs::write(&lf, lines).unwrap();
    let sum = run(&["msn", "rules", "sum", lf.to_str().unwrap()]);
    assert_eq!(sum.code, 0, "{}", sum.stderr);
    assert_english("msn rules sum", &sum.stdout);
    let _ = std::fs::remove_dir_all(&d);
}

/// A file whose scans carry no path of precursors has no graph: the error says it, the library stays without an entry of nothing.
#[test]
fn a_file_without_the_path_of_its_scans_is_an_error_not_an_empty_graph() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_msn_nopath_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let text = std::fs::read_to_string(msn()).unwrap();
    let (file, lib) = (dir.join("plain.mzML"), dir.join("lib.json"));
    // the same length: the offsets of the index stay
    let bare = [
        ("@cid", "#cid"),
        ("MS:1000827", "MS:9000827"),
        ("MS:1000744", "MS:9000744"),
    ];
    let bare = bare.iter().fold(text, |t, (a, b)| t.replace(a, b));
    std::fs::write(&file, bare).unwrap();
    let (f, l) = (file.display().to_string(), lib.display().to_string());
    let ion = "C14H15N3O5+";
    for a in [
        &["msn", "graph", &f][..],
        &["msn", "graph", &f, "--summary"],
        &["msn", "lib", "add", &l, &f, "--id", "x", "--formula", ion],
    ] {
        let o = run(a);
        assert_eq!(o.code, 1, "{a:?}: {}", o.stderr);
        assert!(o.stderr.contains("err.tree.noPath"), "{a:?}: {}", o.stderr);
    }
    assert!(!lib.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `nan` as a window matched nothing: the graph came out with half of its nodes and exit 0.
#[test]
fn a_window_that_is_no_number_is_refused() {
    let f = msn();
    let ask = |option: &str, value: &str| {
        let f = f.to_str().unwrap();
        run(&["msn", "graph", f, "--formula", "C14H15N3O5+", option, value])
    };
    for option in [
        "--ppm-formula",
        "--low-mz",
        "--wide-ppm",
        "--struct-ppm",
        "--loss-ppm",
        "--cutoff-q",
        "--loss-tol-mda",
        "--min-evidence",
    ] {
        for bad in ["nan", "inf", "-5", "x"] {
            let o = ask(option, bad);
            assert_eq!(o.code, 2, "{option} {bad}");
            let said = format!("{option} needs a number from 0 up");
            assert!(o.stderr.contains(&said), "{}", o.stderr);
        }
    }
    assert_eq!(ask("--ppm-formula", "0").code, 0);
}

#[test]
fn graph_grouping_matches_the_scan_route() {
    use mzlab_core::msngraph::{from_request, graph_json};
    let file = msn();
    let path = file.to_str().unwrap();
    let dir = std::env::temp_dir().join(format!("mzlab_cli_msn_groups_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let idx = dir.join("groups.mzidx");
    crate::build_index(&file, &idx, mzlab_core::budget_auto::native_index_budget()).unwrap();
    let sha = mzlab_core::budget::sha256_hex_read(std::fs::File::open(&idx).unwrap()).unwrap();
    let scans = crate::open(&idx).unwrap().scans;
    let default = run(&["msn", "graph", path]);
    assert_eq!(default.code, 0);
    for tol in ["nom", "0.01", "10ppm"] {
        for ce in ["1", "0"] {
            let (opts, group) = from_request(&|key| match key {
                "tol" => Some(tol.into()),
                "ce" => Some(ce.into()),
                _ => None,
            })
            .unwrap();
            let mut input = std::fs::File::open(&file).unwrap();
            let (_, expected) =
                graph_json(&scans, &mut input, ("msn.mzML", &sha), (&opts, &group)).unwrap();
            let mut args = vec!["msn", "graph", path, "--precursor-tol", tol];
            if ce == "0" {
                args.push("--merge-energies");
            }
            let got = run(&args);
            assert_eq!(got.code, 0, "{}", got.stderr);
            assert!(
                got.stdout == format!("{expected}\n").as_bytes(),
                "{tol} {ce}"
            );
            if tol == "nom" && ce == "1" {
                assert_eq!(got.stdout, default.stdout);
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn graph_rejects_invalid_precursor_grouping() {
    for tol in [
        "",
        "0",
        "-1",
        "NaN",
        "inf",
        "0ppm",
        "ppm",
        "--merge-energies",
    ] {
        assert_eq!(
            run(&["msn", "graph", "unused", "--precursor-tol", tol]).code,
            2
        );
    }
}

#[test]
fn an_export_with_no_spectrum_says_so() {
    let f = msn();
    let export = |extra: &[&str]| {
        let mut a = vec!["msn", "graph", f.to_str().unwrap(), "--export"];
        a.extend(extra);
        crate::said::listen(|| run(&a))
    };
    for empty in [
        &["msp", "--activation", "hcd"][..],
        &["csv", "--node", "n99"],
    ] {
        let (o, heard) = export(empty);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(
            heard.iter().any(|l| l.contains("no spectrum to export")),
            "{empty:?}: {heard:?}"
        );
    }
    let (o, heard) = export(&["csv"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(heard.is_empty(), "{heard:?}");
}
