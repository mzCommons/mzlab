//! `flow report --lib` on a run of the synthetic identity series: what changes with the library, the folder and the package alike, and the run left as it was.
//! Skipped without python3 and numpy (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::collections::BTreeMap;
use std::path::Path;

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::Error;
use mzlab_core::json::{parse, Value};
use mzlab_core::zip::pack;
use mzlab_feat::store::Slice;

use crate::flow_link_tests::{fixture, hypotheses, series};
use crate::flow_tablematch_tests::{plan, NAMES};

const MATCH: &str = r#",{"id":"tm","step":"table.match@1","in":{"table":"gap.table","samples":"file:samples.json","index":["idx.index"],"library":"file:lib.mgf"},"params":{"tol_da":0.02,"precursor_ppm":10,"top_n":5,"min_shared":1,"min_score":0.5}},
{"id":"lev","step":"annot.level@1","in":{"candidates":["tm.hits"]}}"#;

fn cli(args: &[&str]) -> crate::Outcome {
    let all: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    crate::execute(&all)
}

fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Every file of the run with its SHA-256.
fn state(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(state(&p));
        } else {
            out.insert(text(&p).into(), sha256_hex(&std::fs::read(&p).unwrap()));
        }
    }
    out
}

/// The MGF of the rows of the table, as the search of the run made it.
fn rows_of(input: &Path, run: &Path, params: &[(String, Value)]) -> String {
    let table = std::fs::read(run.join("gap.mzfeat")).unwrap();
    let samples = std::fs::read(input.join("samples.json")).unwrap();
    mzlab_ops::run::table::rows_mgf::rows_mgf(
        &mut Slice(&table),
        table.len() as u64,
        &samples,
        params,
        &sha256_hex(&table),
        |k| match NAMES.get(k) {
            Some(n) => crate::flow_base::open(&run.join(format!("idx-{n}.mzidx"))),
            None => Err(Error::new("err.flow.tablematch.files")),
        },
    )
    .unwrap()
}

/// The records of a library made of those spectra, named after the rows.
fn library(input: &Path, run: &Path) -> Vec<String> {
    let blocks = rows_of(input, run, &[]).replace("ACCESSION=", "NAME=Self");
    let blocks = blocks.split_inclusive("END IONS\n");
    let blocks = blocks.map(|b| b.trim_start().to_string());
    blocks.filter(|b| b.contains("NAME=Self")).collect()
}

fn members(doc: &Value) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for row in doc.get("rows").unwrap().arr() {
        let c = row.get("comparison").unwrap();
        for m in c.get("candidates").map_or(&[][..], Value::arr) {
            let m = m.get("membership").and_then(Value::str).unwrap();
            *out.entry(m.to_string()).or_insert(0) += 1;
        }
    }
    out
}

fn word<'a>(v: &'a Value, path: &[&str]) -> &'a str {
    let at = path.iter().try_fold(v, |v, k| v.get(k));
    at.and_then(Value::str).unwrap_or("")
}

/// Where the document says what was searched.
fn tail(text: &str) -> &str {
    &text[text.find("\"search\"").unwrap_or(0)..]
}

struct Case {
    input: std::path::PathBuf,
    run: std::path::PathBuf,
    blocks: Vec<String>,
}

/// The plan with `spectra.centroid` before the index, as the automatic one is.
fn with_centroids(plan: &str) -> String {
    let index = r#"{"id":"idx","step":"index.mzidx@1","in":{"source":"#;
    let end = plan.find(index).unwrap() + index.len();
    let files = &plan[end..end + plan[end..].find(']').unwrap() + 1];
    let cen = format!(r#"{{"id":"cen","step":"spectra.centroid@1","in":{{"source":{files}}}}},"#);
    let after = format!("{cen}{index}[\"cen.mzml\"]");
    plan.replace(&format!("{index}{files}"), &after)
}

/// A finished run with a library made of its own spectra.
fn finished(out: &Path, centroids: bool) -> Case {
    let (input, run) = (fixture(out, "", &hypotheses()), out.join("done"));
    std::fs::write(input.join("lib.mgf"), "BEGIN IONS\nEND IONS\n").unwrap();
    let steps = |extra: &str| {
        let plan = match centroids {
            true => with_centroids(&plan(extra)),
            false => plan(extra),
        };
        std::fs::write(input.join("plan.json"), plan).unwrap();
        let (p, i, o) = (input.join("plan.json"), text(&input), text(&run));
        let done = cli(&["flow", "run", text(&p), "--in", i, "--out", o]);
        assert_eq!(done.code, 0, "{}", done.stderr);
    };
    steps("");
    let blocks = library(&input, &run);
    assert!(blocks.len() > 2, "the series has no MS2 for the table");
    std::fs::write(input.join("lib.mgf"), blocks.concat()).unwrap();
    steps(MATCH);
    Case { input, run, blocks }
}

#[test]
fn a_new_library_is_compared_and_the_run_is_left_as_it_was() {
    let Some(out) = series("libs") else { return };
    let Case { input, run, blocks } = finished(&out, false);
    let before = state(&run);
    let ask = |target: &Path, library: &str, more: &[&str]| {
        let new = out.join("new.mgf");
        std::fs::write(&new, library).unwrap();
        let mut args = vec!["flow", "report", text(target), "--lib", text(&new)];
        args.extend(["--in", text(&input)]);
        args.extend(more);
        let done = cli(&args);
        assert_eq!(done.code, 0, "{}", done.stderr);
        String::from_utf8(done.stdout).unwrap()
    };
    let mut other = blocks.clone();
    other.reverse();
    let same = parse(ask(&run, &other.concat(), &[]).as_bytes()).unwrap();
    assert_eq!(members(&same).keys().collect::<Vec<_>>(), ["stable"]);
    assert_eq!(word(&same, &["search", "baseline"]), "archived");

    // the last record withdrawn, the first one twice
    let mut changed = blocks.clone();
    changed.pop();
    changed.push(blocks[0].replace("NAME=Self", "NAME=Twin"));
    let raw = ask(&run, &changed.concat(), &[]);
    let doc = parse(raw.as_bytes()).unwrap();
    let found = members(&doc);
    assert_eq!((found["gained"], found["lost"]), (1, 1), "{found:?}");
    let old = std::fs::read(input.join("lib.mgf")).unwrap();
    assert_eq!(word(&doc, &["library_before"]), sha256_hex(&old));
    let print = sha256_hex(changed.concat().as_bytes());
    assert_eq!(word(&doc, &["library_after"]), print);

    let saved = out.join("run.flowpkg");
    let samples = input.join("samples.json");
    let list = ["--samples", text(&samples), "--out", text(&saved)];
    let done = cli(&[&["flow", "save", text(&run)], &list[..]].concat());
    assert_eq!(done.code, 0, "{}", done.stderr);
    let kept = std::fs::read(&saved).unwrap();
    let packed = ask(&saved, &changed.concat(), &[]);
    assert!(packed == raw, "{:.300}\n{:.300}", tail(&packed), tail(&raw));
    assert_eq!(std::fs::read(&saved).unwrap(), kept);
    let lib = input.join("lib.mgf");
    let given = ask(&run, &changed.concat(), &["--old-lib", text(&lib)]);
    assert!(given == raw, "the archived hits stay the baseline");

    // without the raw files a package has no spectra, and says so
    let new = out.join("new.mgf");
    let done = cli(&["flow", "report", text(&saved), "--lib", text(&new)]);
    let doc = parse(&done.stdout).unwrap();
    assert_eq!(done.code, 0);
    assert_eq!(word(&doc, &["reason"]), "missing_source_spectrum");
    assert!(done.stderr.contains("--in"), "{}", done.stderr);

    packed_is_the_same(&input, &run, &changed.concat(), &raw);
    assert_eq!(state(&run), before, "the run is only read");
    let inside = run.join("revision.json");
    let inside = ["--lib", text(&new), "--out", text(&inside)];
    let done = cli(&[&["flow", "report", text(&run)], &inside[..]].concat());
    assert_eq!((done.code, state(&run)), (2, before));
    let _ = std::fs::remove_dir_all(&out);
}

/// The index of such a run names the centroid copy it was made from, so the raw file alone does not give its bytes.
#[test]
fn a_package_of_the_automatic_plan_is_compared_from_its_raw_files() {
    let Some(out) = series("libs-cen") else {
        return;
    };
    let Case { input, run, blocks } = finished(&out, true);
    let saved = out.join("run.flowpkg");
    let samples = input.join("samples.json");
    let list = ["--samples", text(&samples), "--out", text(&saved)];
    let done = cli(&[&["flow", "save", text(&run)], &list[..]].concat());
    assert_eq!(done.code, 0, "{}", done.stderr);
    let new = out.join("new.mgf");
    std::fs::write(&new, blocks[1..].concat()).unwrap();
    let ask = |target: &Path| {
        let args = ["flow", "report", text(target), "--lib", text(&new)];
        let done = cli(&[&args[..], &["--in", text(&input)]].concat());
        assert_eq!(done.code, 0, "{}", done.stderr);
        String::from_utf8(done.stdout).unwrap()
    };
    let packed = ask(&saved);
    let doc = parse(packed.as_bytes()).unwrap();
    assert_eq!(
        members(&doc).get("lost"),
        Some(&1),
        "{:.300}",
        tail(&packed)
    );
    assert!(packed == ask(&run));
    let _ = std::fs::remove_dir_all(&out);
}

/// The buffer the site and the app send gives the document of the command.
fn packed_is_the_same(input: &Path, run: &Path, library: &str, expected: &str) {
    let (parts, _) =
        super::super::flow_package_cmd::gather(run, Some(&input.join("samples.json"))).unwrap();
    let bytes = |path: &str| {
        parts
            .iter()
            .find(|p| p.path() == path)
            .unwrap()
            .bytes
            .clone()
    };
    let (prov, attrib) = (bytes("prov.json"), bytes("attrib/gap.json"));
    let doc = parse(&prov).unwrap();
    let activity = doc.get("activity").and_then(|a| a.get("tm")).unwrap();
    let rows = rows_of(input, run, activity.get("params").unwrap().entries());
    let (hits, levels) = (
        std::fs::read(run.join("tm.json")).unwrap(),
        std::fs::read(run.join("lev.json")).unwrap(),
    );
    let body = pack(&[
        ("prov.json", &prov),
        ("attrib.json", &attrib),
        ("run/tm.json", &hits),
        ("run/lev.json", &levels),
        ("rows.mgf", rows.as_bytes()),
        ("new/new.mgf", library.as_bytes()),
    ]);
    let text = mzlab_feat::flow_reports::search::revise_packed(&body).unwrap();
    assert!(text + "\n" == expected);

    // what the page asks for first: every member of the package, then the spectra
    let named: Vec<_> = parts
        .iter()
        .map(|p| (format!("run/{}", p.path()), &p.bytes[..]))
        .collect();
    let mut all: Vec<(&str, &[u8])> = named.iter().map(|p| (p.0.as_str(), p.1)).collect();
    all.push(("prov.json", &prov));
    let all = pack(&all);
    let needs = mzlab_feat::flow_reports::search::needs_packed(&all).unwrap();
    let needs = parse(needs.as_bytes()).unwrap();
    let one = needs.get("searches").and_then(|s| s.at(0)).unwrap();
    assert_eq!(word(one, &["instance"]), "tm");
    assert_eq!(word(one, &["attrib"]), "attrib/gap.json");
    assert_eq!(word(one, &["rows", "table"]), "tables/gap.mzfeat");
    assert_eq!(word(one, &["rows", "samples"]), "samples.json");
    let indexes = one.get("rows").and_then(|r| r.get("indexes")).unwrap();
    let names = indexes.arr().iter().map(|i| word(i, &["name"]).to_string());
    assert_eq!(
        names.collect::<Vec<_>>(),
        NAMES.map(|n| format!("{n}.mzML"))
    );
    let near = super::given(&[run.to_str().unwrap()]).unwrap();
    assert!(super::packed_rows(&all, "tm", &near).unwrap() == rows);
    assert_eq!(super::packed_rows(&all, "tm", &[]).unwrap(), "");
    assert_eq!(super::packed_rows(&all, "lev", &near).unwrap(), "");
}
