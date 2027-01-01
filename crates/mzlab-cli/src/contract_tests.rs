//! The agent contract on every command of the table: `--help`/`-h`, unknown options, `--json`, exit codes 4 and 5, `error/1`, a newline at the end of stdout; python3 builds the synthetic `.wiff` (`tools/wiff_grande.py`) and without it the test fails.
use crate::cmd::entries;
use crate::{
    execute, ion_pattern_cmd::fit::tests::MISSING as FIT, pack_cmd::tests::MISSING as PACK,
    raw_cmd::tests::MISSING as RAW, samples_import::tests::MISSING as IMPORT,
    samples_pair::check::tests::MISSING as CHECK, samples_pair::tests::MISSING as PAIR,
    spectrum_cmd::match_tests::MISSING as MATCH, spectrum_cmd::residual_tests::MISSING as RESID,
    spectrum_cmd::HEADER_MISSING as HEADER, Outcome,
};
use std::path::{Path, PathBuf};
use std::process::Command;
/// The commands that read an input, each with a path that does not exist: exit 4, and under `--json` an error/1 with code 4.
pub(crate) const MISSING: &[&[&str]] = &[
    &["flow", "queue", "/nonexistent/x.json", "--dry-run"],
    &["sirius", "send", "/nonexistent/x.ms"],
    &["study", "sheet", "/no/a.csv"],
    &["study", "join", "/no/a.csv", "--samples", "/no/s.csv"],
    &["ms2", "annotate", "C", "--spectrum", "/nonexistent/s"],
    &["ms2", "checks", "1", "--ms1", "/nonexistent/m"],
    &["estimate", "/nonexistent/x.mzML"],
    &["table", "qc", "/nonexistent/t.mzfeat"],
    &["flow", "missing", "/nonexistent/run", "--mz", "100"],
    &["flow", "results", "/nonexistent/run"],
    &["flow", "preview", "signal", "/no/x.mzML"],
    &["file", "sequence", "/nonexistent/x.sld"],
    &[
        "file",
        "mgf",
        "/nonexistent/x.mzML",
        "--out",
        "/nonexistent/o",
    ],
    &["lib", "default", "/no/x.mzML", "--catalog", "/no/c.json"],
    &["lib", "edit", "/no/lib.msp"],
    &["spectrum", "injections", "/no/x.mzML"],
    &["lib", "find", "x", "/no/lib.mgf"],
    &["lib", "import", "/no/lib.msp", "--dir", "."],
    &["lib", "manifest", "/no/lib.mgf"],
    &["campaign", "decide", "/nonexistent/c", "--decision", "{}"],
    &["mol", "parent-ms2", "/nonexistent/x.mzML", "--scan", "1"],
    &["mol", "sites", "/no/s.json", "--reactivity", "/no/r"],
    &["sample", "design", "propose", "--samples", "/no/s.json"],
    &["sample", "design", "validate", "/nonexistent/d.json"],
    &["sample", "design", "canonical", "/nonexistent/d.json"],
    &["features", "/nonexistent/x.mzML"],
    &["table", "check", "/no/assignments.csv"],
    &["table", "compare", "/no/t", "--ref", "a", "--blank", "b"],
    &["table", "pair", "/no/p.csv", "/no/n.csv"],
    &["table", "parent-msn", "/no/t.mzfeat"],
    &["table", "polpair", "/no/p.mzfeat", "/no/n.mzfeat"],
    &["table", "diff", "/no/a.mzfeat", "/no/b.mzfeat"],
    &["table", "pfas", "/no/t.csv"],
    &["table", "row", "/no/t.mzfeat", "--id", "1"],
    &["table", "slots", "/no/t.mzfeat", "--id", "1"],
    &["table", "card", "/no/t.mzfeat", "--id", "1"],
    &["table", "kinetics", "/no/t.mzfeat", "--id", "1"],
    &["table", "products", "/no/t.mzfeat"],
    &["table", "evidence", "/no/t.mzfeat", "--rows", "1"],
    &["table", "tag", "/no/t.mzfeat", "--list"],
    &["table", "attrib", "/no/t.mzfeat"],
    &["table", "long", "/no/t.json", "--kind", "areas"],
    &["flow", "save", "/no/run", "--out", "/no/x"],
    &["flow", "open", "/no/x"],
    &["table", "uv", "/no/t", "--id", "1", "--pda", "/no/x"],
    &["quant", "targets", "--targets", "/no/t.csv", "/no/x.mzML"],
    &["quant", "union", "/no/t.csv"],
    &["quant", "peptides", "--targets", "/no/p.csv", "/no/x.mzML"],
    &["quant", "carryover", "/no/t.csv", "--samples", "/no/s.json"],
    &["quant", "semi", "/no/t.mzfeat", "--standards", "/no/s.csv"],
    &["quant", "lipids", "/no/t.csv", "--standards", "/no/s.csv"],
    &["quant", "ion-ratio", "/no/x.mzML", "--standards", "x.mzML"],
    &["file", "convert", "/nonexistent/x.mzML", "--out", "/tmp"],
    &["file", "mzpeak", "/nonexistent/x.mzML", "--out", "/tmp"],
    &["file", "mzml", "/nonexistent/x.mzML", "--out", "/tmp"],
    &[
        "file",
        "figure",
        "/nonexistent/x",
        "--format",
        "pdf",
        "--out",
        "x.pdf",
    ],
    &["file", "validate", "/nonexistent/x.mzML"],
    &["file", "channels", "/nonexistent/x.mzML"],
    &["file", "items", "/nonexistent/x.mzML"],
    &["file", "functions", "/nonexistent/x.mzML"],
    &["file", "method", "/nonexistent/x.mzML"],
    &["method", "check", "/no/x.dam", "/no/x.mzML"],
    &["layout", "check", "/no/x.json"],
    &["layout", "render", "/n/l.json", "/n/m", "--out", "/n/o"],
    &["file", "info", "/nonexistent/x.mzML"],
    &[
        "file",
        "unzip",
        "/nonexistent/x.zip",
        "--out",
        "/nonexistent/o",
    ],
    &[
        "file",
        "index",
        "/nonexistent/x.mzML",
        "--cache",
        "/nonexistent/cache",
    ],
    &["trace", "chrom", "/nonexistent/x.mzML", "--id", "tic"],
    &["trace", "cascade", "/nonexistent/x.mzML"],
    &[
        "trace",
        "xic",
        "/nonexistent/x.mzML",
        "--mz",
        "100",
        "--ppm",
        "10",
    ],
    &["spectrum", "get", "/nonexistent/x.mzML", "--rt", "1"],
    &["spectrum", "list", "/nonexistent/x.mzML"],
    &["spectrum", "export", "/x", "--format", "mgf", "--rt", "1"],
    &[
        "spectrum",
        "compare",
        "/nonexistent/x.mzML",
        "--a-rt",
        "1",
        "--b-rt",
        "1",
    ],
    &["trace", "background", "/nonexistent/x.mzML"],
    &[
        "spectrum",
        "dda-window",
        "/nonexistent/x.mzML",
        "--from",
        "1",
        "--to",
        "2",
    ],
    &["dad", "spectrum", "/nonexistent/x.mzML", "--rt", "1"],
    &["sample", "removal", "/nonexistent/reactor.json"],
    &["sample", "export", "/nonexistent/s.json"],
    &["sample", "roles", "--names", "/nonexistent/n.txt"],
    &["sample", "preview", "--names", "/nonexistent/n.txt"],
    &["sample", "list", "/nonexistent/x.mzML"],
    &["sample", "select", "/nonexistent/x.mzML", "--sample", "1"],
    &["file", "list", "/nonexistent/dir"],
    &[
        "peak",
        "table",
        "/nonexistent/x.mzML",
        "--windows",
        "/nonexistent/w.json",
    ],
    &[
        "peak",
        "split",
        "/nonexistent/x.mzML",
        "--tr",
        "1",
        "--a",
        "1",
        "--b",
        "2",
    ],
    &["peak", "edges", "/nonexistent/t.csv", "--at", "1"],
    &["peak", "auto", "/nonexistent/t.csv"],
    &["peak", "auto-lr", "/nonexistent/t.csv"],
    &["peak", "noise", "/nonexistent/t.csv"],
    &["peak", "qc", "/no/t.mzML", "--mz", "3", "--rt", "5"],
    &["peak", "candidates", "/nonexistent/t.csv"],
    &["peak", "alkanes", "/nonexistent/x.mzML"],
    &[
        "peak",
        "area",
        "/nonexistent/t.csv",
        "--from",
        "1",
        "--to",
        "2",
    ],
    &[
        "peak",
        "window",
        "/nonexistent/t.csv",
        "--end",
        "1",
        "--other",
        "2",
        "--at",
        "1",
    ],
    &["ion", "simulate", "/nonexistent/simulation.json"],
    &["ion", "match", "1", "--tables", "/nonexistent/t.json"],
    &["search", "18", "--table", "/nonexistent/t.json"],
    &["ion", "formula", "1", "--spectrum", "/nonexistent/s.txt"],
    &["ion", "glycan", "600.2", "--spectrum", "/nonexistent/s.txt"],
    &["search", "commands", "x", "--items", "/no/c.json"],
    &["msn", "graph", "/nonexistent/g.json"],
    &["msn", "tree", "/nonexistent/tree.mzML"],
    &["msn", "lib", "export", "/nonexistent/lib.json"],
    &["msn", "rules", "sum", "/nonexistent/lines.json"],
    &[
        "db",
        "insilico",
        "pack",
        "/nonexistent/x.csv",
        "/tmp/mzlab_contract_unused",
    ],
    &["db", "normative", "listings", "/nonexistent/pack"],
    &[
        "llm",
        "replay",
        "/nonexistent/r.jsonl",
        "--conv",
        "/nonexistent/c.json",
    ],
    &["llm", "context", "/nonexistent/dir"],
    &[
        "flow",
        "run",
        "/nonexistent/p.json",
        "--out",
        "/tmp/mzlab_contract_unused",
    ],
    &["flow", "check", "/nonexistent/p.json"],
    &["flow", "report", "/nonexistent/run"],
    &["flow", "archive", "/no/run", "--out", "/no/a.zip"],
    &["flow", "tables", "/nonexistent/run"],
    &["flow", "signals", "/nonexistent/det.mzfeatf"],
    &[
        "flow",
        "record",
        "/nonexistent/run",
        "--roles",
        "/nonexistent/r.json",
    ],
    &["flow", "verify", "/nonexistent/r.json"],
    &["flow", "bp4nta", "/nonexistent/r.json"],
    &["flow", "command", "/nonexistent/p.json"],
    &["flow", "auto", "/nonexistent/a.mzML"],
    &["flow", "batch", "/nonexistent/a.mzML", "--out", "/tmp/mzb"],
    &[
        "flow",
        "sweep",
        "/nonexistent/a.mzML",
        "--out",
        "/tmp/mzb",
        "--vary",
        "det.floor=1",
    ],
    &["mol", "label", "/nonexistent/r.json"],
    &["mol", "anal", "/nonexistent/r.json"],
    &["mol", "check", "/nonexistent/r.json"],
    &["mol", "cip", "/nonexistent/r.json"],
    &["mol", "measure", "/nonexistent/r.json"],
    &["mol", "hilite", "/nonexistent/r.json"],
    &["mol", "frag-atoms", "/nonexistent/r.json"],
    &["mol", "sel", "/nonexistent/r.json"],
    &["mol", "link", "/nonexistent/r.json"],
    &["mol", "export", "/nonexistent/r.json"],
    &["mol", "draw", "/nonexistent/x.mol"],
    &["mol", "open", "/nonexistent/f.cdxml"],
    &["mol", "cut", "/nonexistent/m.mol", "--set", "bonds=1-2"],
    &["mol", "mech", "/nonexistent/r.json"],
    &["mol", "product", "/nonexistent/r.json"],
    &["file", "inventory", "/nonexistent/x.wiff"],
    &["db", "ref-list", "/nonexistent/l.csv"],
    &["dad", "subtract", "/no/x.mzML", "/no/y.mzML"],
    &["dad", "trace", "/nonexistent/x.mzML"],
    &["dad", "ms-at", "/nonexistent/x.mzML", "--rt", "1"],
    &["trace", "mobility", "/nonexistent/x.mzML"],
    &["trace", "image", "/nonexistent/x.imzML"],
    &["trace", "tic-ion", "/nonexistent/x.mzML", "--rt", "1"],
    &["table", "mobility", "/no/t.mzfeat", "/no/x.mzML"],
    &["table", "spectra", "/no/t.mzfeat", "--index", "/no"],
    &["dad", "delay", "/nonexistent/x.mzML"],
    &["dad", "peaks", "/nonexistent/x.mzML"],
    &["dad", "purity", "/nonexistent/x.mzML", "--rt", "1,2"],
    &["msn", "complete", "/nonexistent/g.json"],
    &["msn", "compare", "/nonexistent/a", "/nonexistent/b"],
    &[
        "msn",
        "figure",
        "/nonexistent/g.json",
        "--out",
        "/tmp/mzlab_contract_unused",
    ],
    &[
        "msn",
        "lib",
        "add",
        "/nonexistent/l.json",
        "/nonexistent/x.mzML",
        "--id",
        "a",
        "--formula",
        "C",
    ],
    &["msn", "lib", "build", "/nonexistent/m.tsv"],
    &[
        "msn",
        "lib",
        "search",
        "/nonexistent/l.json",
        "/nonexistent/g.json",
    ],
    &[
        "db",
        "normative",
        "pack",
        "/nonexistent/n",
        "/tmp/mzlab_contract_unused",
    ],
    &[
        "db",
        "normative",
        "import-official",
        "svhc",
        "/nonexistent/a.csv",
        "/nonexistent/b",
        "/tmp/mzlab_contract_unused",
    ],
    &["llm", "inspect", "/nonexistent/d"],
    &["llm", "params", "/nonexistent/d"],
    &[
        "llm",
        "eval",
        "/nonexistent/d",
        "--replay",
        "/nonexistent/r",
    ],
    &[
        "file",
        "verify",
        "/nonexistent/o.wiff",
        "--against",
        "/nonexistent/s.wiff",
    ],
    &["mol", "parent", "/nonexistent/p.mol"],
    &["mol", "biot", "/nonexistent/out.csv"],
    &["serve", "/nonexistent/site"],
    &["search", "peptides", "/nonexistent/r", "--fasta", "/x"],
    &["search", "glyco", "/nonexistent/r", "--fasta", "/x"],
    &["quant", "dia", "/nonexistent/r", "--fasta", "/x"],
    &["quant", "proteins", "/nonexistent/r", "--fasta", "/x"],
    &["mol", "fukui", "/nonexistent/r.json"],
];
#[path = "contract_no_file.rs"]
mod no_file;
use no_file::NO_FILE;
#[path = "contract_schema_tests.rs"]
mod schema_keys;
pub(crate) fn run(a: &[&str]) -> Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}
pub(crate) fn text(o: &Outcome) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
/// Every command path of the table: one per entry.
fn paths() -> Vec<Vec<String>> {
    entries()
        .map(|e| e.name.split(' ').map(String::from).collect())
        .collect()
}
/// One error/1 document on stdout, with the code, and nothing else there (kept beside the verdict tests).
pub(crate) use crate::contract_verdict_tests::one_error;
#[test]
fn help_and_h_print_the_help_and_nothing_runs() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_contract_help_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (file, written) = (dir.join("in.mzML"), dir.join("written.out"));
    std::fs::write(&file, b"not an mzML: reading it would be an error").unwrap();
    for p in paths() {
        for flag in ["--help", "-h"] {
            // bare, and after a file and an output path that a command which ran would read and write
            for extra in [
                vec![],
                vec![file.to_str().unwrap(), "--out", written.to_str().unwrap()],
            ] {
                let mut a: Vec<&str> = p.iter().map(String::as_str).collect();
                a.extend(extra);
                a.push(flag);
                let o = run(&a);
                assert_eq!(o.code, 0, "{a:?}: {}", o.stderr);
                assert!(
                    !o.stdout.is_empty() && o.stderr.is_empty(),
                    "{a:?}: {}",
                    o.stderr
                );
                assert!(text(&o).ends_with('\n'), "{a:?}");
            }
        }
    }
    assert!(
        !written.exists(),
        "a command ran instead of printing its help"
    );
    for a in [&["--help"][..], &["-h"]] {
        let o = run(a);
        assert!(text(&o).contains("Start here:") && o.code == 0, "{a:?}");
    }
    assert!(!text(&run(&["features", "--help"])).contains("Start here:"));
    let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn an_unknown_option_is_exit_2_and_under_json_one_error_document_for_every_command() {
    for e in entries() {
        let name: Vec<&str> = e.name.split(' ').collect();
        let mut plain = name.clone();
        plain.push("--bogus");
        let o = run(&plain);
        assert_eq!(o.code, 2, "{plain:?}: {}", o.stderr);
        let mut json = plain.clone();
        json.push("--json");
        let v = one_error(&run(&json), 2, &format!("{json:?}"));
        assert_eq!(v["command"], e.name, "{json:?}");
    }
}

#[test]
fn a_command_without_a_json_form_says_so_and_never_reports_an_unknown_option() {
    let v = one_error(
        &run(&["features", "x.mzML", "--json"]),
        2,
        "features --json",
    );
    assert_eq!(v["error_key"], "err.cli.json.unsupported");
    assert!(!v["message"].as_str().unwrap().contains("unknown option"));
}
#[test]
fn a_missing_input_is_exit_4_for_every_command_that_reads_one() {
    let cases: Vec<_> = MISSING
        .iter()
        .chain(PACK)
        .chain(RAW)
        .chain(IMPORT)
        .chain(PAIR)
        .chain(CHECK)
        .chain(FIT)
        .chain(RESID)
        .chain(MATCH)
        .chain(HEADER)
        .collect();
    for a in &cases {
        let o = run(a);
        assert_eq!(o.code, 4, "{a:?}: {}", o.stderr);
        let args: Vec<String> = a.iter().map(|w| w.to_string()).collect();
        let (e, _) = crate::cmd::find(&args).unwrap();
        let listed = crate::catalog::exits_of(e, &crate::catalog::usage_of(e));
        assert!(listed.contains(&4), "{}: the catalog lacks exit 4", e.name);
        let mut j: Vec<&str> = a.to_vec();
        j.push("--json");
        let o = run(&j); // no JSON form: 2; the others: the code of the failure
        if crate::cmd::reads_json(&a[..a.len().min(2)].join(" "))
            || crate::cmd::reads_json(a[0])
            || crate::cmd::json_by_default(a[0])
            || crate::cmd::json_by_default(&a[..2].join(" "))
        {
            one_error(&o, 4, &format!("{j:?}"));
        }
    }
    for e in entries() {
        let words: Vec<&str> = e.name.split(' ').collect();
        let covered = cases
            .iter()
            .any(|a| a.len() >= words.len() && a[..words.len()] == words[..])
            || NO_FILE.contains(&e.name);
        assert!(
            covered,
            "{}: add a missing-input case to MISSING or list it in NO_FILE",
            e.name
        );
    }
}
pub(crate) fn wiff(name: &str) -> (PathBuf, String) {
    let dir =
        std::env::temp_dir().join(format!("mzlab_cli_contract_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let made = Command::new("python3")
        .arg(tools.join("wiff_grande.py"))
        .arg(dir.join("in"))
        .args(["--samples", "3", "--scans", "40", "--points", "50"])
        .output()
        .expect("python3 is needed by this test");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let f = dir.join("in/grande.wiff").to_string_lossy().into_owned();
    (dir, f)
}
#[test]
fn the_json_of_the_catalogs_starts_with_its_schema_and_every_stdout_ends_with_a_newline() {
    for a in [
        vec!["flow", "steps", "--json", "--id", "features.detect"],
        vec!["llm", "tools"],
        vec!["sample", "group", "a_1.mzML", "a_2.mzML"],
        vec!["ion", "pattern", "C6H12O6", "[M+H]+"],
        vec!["ion", "elements"],
        vec!["help-md"],
        vec!["--version"],
    ] {
        let o = run(&a);
        assert_eq!(o.code, 0, "{a:?}: {}", o.stderr);
        let out = text(&o);
        assert!(out.ends_with('\n'), "{a:?}");
        if a[0] != "help-md" && a[0] != "--version" {
            let v: serde_json::Value =
                serde_json::from_str(&out).unwrap_or_else(|e| panic!("{a:?}: {e}: {out}"));
            assert!(v.is_object(), "{a:?}");
        }
    }
    for a in [
        vec!["flow", "steps", "--json", "--id", "features.detect"],
        vec!["llm", "tools"],
    ] {
        let flat: String = text(&run(&a)).split_whitespace().collect();
        assert!(flat.starts_with("{\"schema\":"), "{a:?}");
    }
}
