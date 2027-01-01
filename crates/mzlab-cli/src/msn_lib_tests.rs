use std::path::PathBuf;

use crate::execute;

fn msn() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/ref/msntree_rotta/msn.mzML")
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_msnlib_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn add_writes_the_entry_once_and_the_library_is_the_one_of_the_route() {
    let d = dir("add");
    let lib = d.join("lib.json");
    let (l, f) = (lib.to_str().unwrap(), msn());
    let args = [
        "msn",
        "lib",
        "add",
        l,
        f.to_str().unwrap(),
        "--id",
        "STD-1",
        "--formula",
        "C14H15N3O5+",
    ];
    // --dry-run checks the files and writes nothing
    let mut dry = args.to_vec();
    dry.push("--dry-run");
    let planned = run(&dry);
    assert_eq!(planned.code, 0, "{}", planned.stderr);
    assert!(!lib.exists());
    let v = mzlab_core::json::parse(&planned.stdout).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("msn-lib-op/1"));
    assert_eq!(v.get("dry_run").unwrap().bool(), Some(true));
    let o = run(&args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.contains("added"), "{}", o.stderr);
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert_eq!(v.get("added").unwrap().bool(), Some(true));
    assert_eq!(v.get("ids").unwrap().arr()[0].str(), Some("STD-1"));
    let first = std::fs::read_to_string(&lib).unwrap();
    assert!(first.starts_with("{\"schema\":\"msn-lib/1\""), "{first}");
    // the graph inside is the graph the command prints
    let g = run(&[
        "msn",
        "graph",
        f.to_str().unwrap(),
        "--formula",
        "C14H15N3O5+",
    ]);
    let g = String::from_utf8(g.stdout).unwrap();
    assert!(
        first.contains(g.trim_end()),
        "the entry holds the graph of msn graph"
    );
    let again = run(&args);
    assert!(again.stderr.contains("already there"), "{}", again.stderr);
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), first);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_entry_keeps_the_bond_breaks_of_its_graph_and_the_table_of_the_entry_shows_them() {
    let d = dir("breaks");
    let lib = d.join("lib.json");
    let (l, f) = (lib.to_str().unwrap(), msn());
    let o = run(&[
        "msn",
        "lib",
        "add",
        l,
        f.to_str().unwrap(),
        "--id",
        "STD-1",
        "--formula",
        "C14H15N3O5+",
        "--smiles",
        "CCOC(=O)c1c[nH]c2ccccc12",
        "--breaks",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = mzlab_core::json::parse(&std::fs::read(&lib).unwrap()).unwrap();
    let g = v.get("entries").unwrap().arr()[0].get("graph").unwrap();
    assert!(g.get("breaks").is_some(), "the entry holds the key rotture");
    let csv = mzlab_core::msngraph::table_text(g, "nodes", false);
    assert!(csv.lines().next().unwrap().contains("bond_break"), "{csv}");
    let e = run(&["msn", "lib", "export", l, "--all"]);
    assert_eq!(e.code, 0, "{}", e.stderr);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn build_reads_a_manifest_and_export_gives_msp() {
    let d = dir("build");
    std::fs::copy(msn(), d.join("msn.mzML")).unwrap();
    std::fs::write(
        d.join("manifest.tsv"),
        "id\tneutral_formula\texpected_adduct\tfile\nSTD-1\tC14H14N3O5\t[M+H]+\tmsn.mzML\n",
    )
    .unwrap();
    let m = d.join("manifest.tsv");
    let o = run(&["msn", "lib", "build", m.to_str().unwrap()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let lib = d.join("manifest.json");
    // stdout is the one msn-lib-op/1 document of what was written
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert!(
        o.stdout.starts_with(b"{\"schema\":\"msn-lib-op/1\""),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert!(o.stdout.ends_with(b"}\n"));
    assert_eq!(v.get("op").unwrap().str(), Some("build"));
    assert_eq!(v.get("dry_run").unwrap().bool(), Some(false));
    assert_eq!(v.get("ids").unwrap().arr().len(), 1);
    assert_eq!(
        v.get("library_bytes").unwrap().f64(),
        Some(std::fs::metadata(&lib).unwrap().len() as f64)
    );
    // the same entry as `add` with the ion typed by hand
    let other = d.join("other.json");
    let f = msn();
    let a = run(&[
        "msn",
        "lib",
        "add",
        other.to_str().unwrap(),
        f.to_str().unwrap(),
        "--id",
        "STD-1",
        "--formula",
        "C14H14N3O5 [M+H]+",
    ]);
    assert_eq!(a.code, 0, "{}", a.stderr);
    assert_eq!(std::fs::read(&lib).unwrap(), std::fs::read(&other).unwrap());
    let e = run(&["msn", "lib", "export", lib.to_str().unwrap()]);
    let msp = String::from_utf8(e.stdout).unwrap();
    assert!(msp.starts_with("Name: STD-1 "), "{msp}");
    assert!(msp.contains("MS2") && !msp.contains("MS3"), "{msp}");
    assert!(
        msp.contains("Formula: C14H15N3O5") && msp.contains("Ion_mode: P"),
        "{msp}"
    );
    let all = run(&["msn", "lib", "export", lib.to_str().unwrap(), "--all"]);
    assert!(String::from_utf8(all.stdout).unwrap().contains("MS3"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn usage_errors_are_exit_2_and_help_is_printed() {
    assert_eq!(run(&["msn", "lib", "add"]).code, 2);
    assert_eq!(run(&["msn", "lib", "nope"]).code, 2);
    let h = run(&["msn", "lib", "add", "--help"]);
    assert!(String::from_utf8(h.stdout).unwrap().contains("msn-lib/1"));
}

#[test]
fn massbank_export_reads_back_like_the_msp_one_and_carries_ms_type_and_path() {
    use mzlab_lib::parse::{parse_all, Format};
    let d = dir("massbank");
    let lib = d.join("lib.json");
    let f = msn();
    let a = run(&[
        "msn",
        "lib",
        "add",
        lib.to_str().unwrap(),
        f.to_str().unwrap(),
        "--id",
        "STD-1",
        "--formula",
        "C14H15N3O5+",
    ]);
    assert_eq!(a.code, 0, "{}", a.stderr);
    let export = |fmt: &str, extra: &[&str]| {
        let mut args = vec![
            "msn",
            "lib",
            "export",
            lib.to_str().unwrap(),
            "--format",
            fmt,
        ];
        args.extend_from_slice(extra);
        let o = run(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        String::from_utf8(o.stdout).unwrap()
    };
    let (msp, mb) = (export("msp", &["--all"]), export("massbank", &["--all"]));
    assert!(
        mb.contains("MS_TYPE MS3") && mb.contains("precursor path 305@cid35 > 261@cid35"),
        "{mb}"
    );
    assert!(
        mb.contains("ACCESSION: MZLAB-STD-1-0001") && mb.contains("ION_MODE POSITIVE"),
        "{mb}"
    );
    let (a, _) = parse_all(Format::Msp, msp.as_bytes());
    let (b, _) = parse_all(Format::MassBank, mb.as_bytes());
    assert!(
        !a.is_empty() && a.len() == b.len(),
        "{} vs {}",
        a.len(),
        b.len()
    );
    for (x, y) in a.iter().zip(&b) {
        assert!((x.prec - y.prec).abs() < 1e-4 && x.pol == y.pol && x.mz.len() == y.mz.len());
        assert!(
            y.prec > 0.0,
            "a spectrum without a node still has its precursor from the path"
        );
    }
    assert!(!export("massbank", &[]).contains("MS_TYPE MS3"));
    assert_eq!(
        run(&[
            "msn",
            "lib",
            "export",
            lib.to_str().unwrap(),
            "--format",
            "x"
        ])
        .code,
        2
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn search_finds_the_entry_of_the_same_infusion_and_its_options_and_errors_work() {
    let d = dir("search");
    let (lib, graph) = (d.join("lib.json"), d.join("g.json"));
    let (l, gp, f) = (lib.to_str().unwrap(), graph.to_str().unwrap(), msn());
    let ion = ["--formula", "C14H15N3O5+"];
    let add = ["msn", "lib", "add", l, f.to_str().unwrap(), "--id", "STD-1"];
    assert_eq!(run(&[&add[..], &ion[..]].concat()).code, 0);
    let g = run(&[&["msn", "graph", f.to_str().unwrap()][..], &ion[..]].concat());
    std::fs::write(&graph, &g.stdout).unwrap();
    let o = run(&["msn", "lib", "search", l, gp]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(t.starts_with("{\"schema\":\"msn-search/1\""), "{t}");
    assert!(
        t.contains("\"id\":\"STD-1\"") && t.contains("\"analog\":null"),
        "{t}"
    );
    // the same graph is its own best candidate, written to a file with --out and cut by --top
    let out = d.join("r.json");
    let o = run(&[
        "msn",
        "lib",
        "search",
        l,
        gp,
        "--top",
        "0",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(std::fs::read_to_string(&out)
        .unwrap()
        .contains("\"candidates\":[]"));
    assert_eq!(run(&["msn", "lib", "search", l]).code, 2);
    assert_eq!(run(&["msn", "lib", "search", l, gp, "--ppm", "x"]).code, 2);
    // a window that matches nothing is refused, never an empty answer
    for bad in ["nan", "inf", "-5"] {
        let o = run(&["msn", "lib", "search", l, gp, "--ppm", bad]);
        assert_eq!(o.code, 2, "{bad}");
        assert!(o.stderr.contains("--ppm needs a number"), "{}", o.stderr);
    }
    assert_eq!(run(&["msn", "lib", "search", l, gp, "--nope"]).code, 2);
    let _ = std::fs::remove_dir_all(&d);
}

/// The Italian flags of `msn lib` are gone: each is a usage error (exit 2), and the help lists only the English ones.
#[test]
fn the_italian_flags_are_refused() {
    let d = dir("alias");
    let lib = d.join("lib.json");
    let (l, f) = (lib.to_str().unwrap(), msn());
    let add = run(&[
        "msn",
        "lib",
        "add",
        l,
        f.to_str().unwrap(),
        "--id",
        "STD-1",
        "--formula",
        "C14H15N3O5+",
    ]);
    assert_eq!(add.code, 0, "{}", add.stderr);
    let g = d.join("g.json");
    let graph = run(&[
        "msn",
        "graph",
        f.to_str().unwrap(),
        "--formula",
        "C14H15N3O5+",
    ]);
    std::fs::write(&g, &graph.stdout).unwrap();
    let gp = g.to_str().unwrap();
    for bad in [
        vec!["msn", "lib", "export", l, "--tutti"],
        vec!["msn", "lib", "export", l, "--pulito"],
        vec!["msn", "lib", "export", l, "--annota"],
        vec!["msn", "lib", "export", l, "--formato", "massbank"],
        vec!["msn", "lib", "search", l, gp, "--prove-min", "2"],
        vec![
            "msn",
            "lib",
            "add",
            l,
            f.to_str().unwrap(),
            "--attivazione",
            "cid",
        ],
        vec!["msn", "lib", "add", l, f.to_str().unwrap(), "--regole"],
    ] {
        assert_eq!(run(&bad).code, 2, "{bad:?}");
    }
    let ok = run(&["msn", "lib", "search", l, gp, "--min-evidence", "2"]);
    assert_eq!(ok.code, 0, "{}", ok.stderr);
    // `--min-evidence` is a flag of `search`: each subcommand prints its own help
    let h = String::from_utf8(run(&["msn", "lib", "search", "--help"]).stdout).unwrap();
    assert!(h.contains("--min-evidence N"));
    assert!(!h.contains("old names still accepted"));
    let h = String::from_utf8(run(&["msn", "lib", "add", "--help"]).stdout).unwrap();
    assert!(!h.contains("old names still accepted"));
    let _ = std::fs::remove_dir_all(&d);
}

/// `export --json` is one `msn-lib-export/1` document: the text inside it without `--out`, and the file named with it.
#[test]
fn export_json_is_one_document() {
    let d = dir("exjson");
    let lib = d.join("lib.json");
    let (l, f) = (lib.to_str().unwrap(), msn());
    let add = run(&[
        "msn",
        "lib",
        "add",
        l,
        f.to_str().unwrap(),
        "--id",
        "S",
        "--formula",
        "C14H15N3O5+",
    ]);
    assert_eq!(add.code, 0, "{}", add.stderr);
    let plain = String::from_utf8(run(&["msn", "lib", "export", l]).stdout).unwrap();
    let o = run(&["msn", "lib", "export", l, "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("msn-lib-export/1"));
    assert_eq!(v.get("text").unwrap().str(), Some(plain.as_str()));
    let out = d.join("lib.msp");
    let o = run(&[
        "msn",
        "lib",
        "export",
        l,
        "--json",
        "--out",
        out.to_str().unwrap(),
    ]);
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert!(v.get("text").is_none() && v.get("out").unwrap().str().is_some());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), plain);
}

/// `build --dry-run` writes nothing, says where it would write, and refuses a row without its ion or with a missing file.
#[test]
fn build_dry_run_checks_every_row_and_writes_nothing() {
    let d = dir("builddry");
    std::fs::copy(msn(), d.join("msn.mzML")).unwrap();
    let m = d.join("manifest.tsv");
    let head = "id\tneutral_formula\texpected_adduct\tfile\n";
    std::fs::write(&m, format!("{head}STD-1\tC14H14N3O5\t[M+H]+\tmsn.mzML\n")).unwrap();
    let o = run(&["msn", "lib", "build", m.to_str().unwrap(), "--dry-run"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = mzlab_core::json::parse(&o.stdout).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("msn-lib-op/1"));
    assert_eq!(v.get("dry_run").unwrap().bool(), Some(true));
    assert!(v
        .get("would_write")
        .unwrap()
        .str()
        .unwrap()
        .ends_with("manifest.json"));
    assert!(!d.join("manifest.json").exists());
    for (row, what) in [
        ("STD-1\tC14H14N3O5\t[M+H]+\tgone.mzML", "a missing file"),
        ("STD-1\t\t[M+H]+\tmsn.mzML", "no formula"),
        ("STD-1\tC14H14N3O5\t\tmsn.mzML", "no adduct"),
        ("STD-1\tC14Q14\t[M+H]+\tmsn.mzML", "a bad formula"),
        ("STD-1\tC14H14N3O5\t[M+X]+\tmsn.mzML", "a bad adduct"),
    ] {
        std::fs::write(&m, format!("{head}{row}\n")).unwrap();
        let o = run(&["msn", "lib", "build", m.to_str().unwrap(), "--dry-run"]);
        assert_ne!(o.code, 0, "{what}");
        assert!(
            String::from_utf8_lossy(&o.stdout).contains("\"schema\":\"error/1\""),
            "{what}"
        );
        assert!(!d.join("manifest.json").exists(), "{what}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_activation_that_no_spectrum_has_adds_nothing() {
    let d = dir("noact");
    let lib = d.join("lib.json");
    let (l, f) = (lib.to_str().unwrap(), msn());
    let o = run(&[
        "msn",
        "lib",
        "add",
        l,
        f.to_str().unwrap(),
        "--id",
        "STD-1",
        "--formula",
        "C14H15N3O5+",
        "--activation",
        "hdc",
    ]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stderr.contains("err.msnlib.noActivation"), "{}", o.stderr);
    assert!(!lib.exists());
    // a manifest says which row is the wrong one
    let manifest = d.join("m.tsv");
    let text = format!(
        "id\tneutral_formula\texpected_adduct\tfile\tactivation\nGOOD\tC14H15N3O5\t[M]+\t{0}\tcid\nBAD-ROW\tC14H15N3O5\t[M]+\t{0}\thdc\n",
        msn().display()
    );
    std::fs::write(&manifest, text).unwrap();
    let o = run(&["msn", "lib", "build", manifest.to_str().unwrap()]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    assert!(o.stderr.contains("BAD-ROW"), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(&d);
}
