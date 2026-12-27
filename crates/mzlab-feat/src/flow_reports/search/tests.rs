//! A run of invented spectra searched again: the baseline, the changes of each kind, the review, and what stops the comparison.

use super::*;
use mzlab_core::json::Value;

const ION: &str = "BEGIN IONS\nPEPMASS=300.1\nCHARGE=1+\nIONMODE=Positive\n";
const PEAKS: [&str; 3] = [
    "50.5 100\n80.5 60\n120.5 40\n",
    "61.5 100\n91.5 70\n133.5 30\n",
    "50.5 100\n80.5 60\n121.9 40\n",
];

fn record(name: &str, peaks: usize) -> String {
    let head = ION.replace(
        "IONS\n",
        &format!("IONS\nNAME={name}\nSPECTRUMID=R{name}\n"),
    );
    format!("{head}{}END IONS\n", PEAKS[peaks])
}

/// Rows 1 and 2 have a spectrum, row 3 has none.
fn query() -> String {
    let one = |id: usize, peaks: usize| {
        let head = ION.replace("IONS\n", &format!("IONS\nACCESSION={id}\n"));
        format!("{head}{}END IONS\n", PEAKS[peaks])
    };
    one(1, 0) + &one(2, 1)
}

fn params(top: usize) -> Vec<(String, Value)> {
    let list = [
        ("tol_da", 0.02),
        ("precursor_ppm", 10.0),
        ("min_shared", 1.0),
        ("min_score", 0.2),
    ];
    let mut p: Vec<_> = list.map(|(k, v)| (k.to_string(), Value::Num(v))).into();
    p.push(("top_n".into(), Value::Num(top as f64)));
    p
}

/// A run of `table.match` and `annot.level` with this library.
struct Run {
    query: String,
    library: String,
    hits: String,
    annot: String,
    prov: Value,
    attrib: Value,
}

fn run(library: &str, top: usize) -> Run {
    let (query, p) = (query(), params(top));
    let job = MatchJob {
        step: "table.match",
        algorithm: Some("spectral_entropy"),
        params: &p,
    };
    let hits = match_text_set(
        &job,
        ("rows.mgf", query.as_bytes()),
        &[("lib.mgf", library.as_bytes())],
    )
    .unwrap();
    let annot = crate::flow_level::level_text(&[hits.as_bytes()], &[]).unwrap();
    let entity = |ty: &str, name: &str, b: &str| {
        format!(
            r#"{{"sha256":"{}","bytes":{},"type":"{ty}","label":"{name}"}}"#,
            sha256_hex(b.as_bytes()),
            b.len()
        )
    };
    let prov = format!(
        r#"{{"schema":"prov/1","agent":{{"name":"mzLab","version":"{}","platform":"native"}},"entity":{{
        "gap.table":{},"file:lib.mgf":{},"tm.hits":{},"lev.annot":{}}},"activity":{{
        "tm":{{"step":"table.match@1","algorithm":"spectral_entropy@1","params":{},"used":["gap.table","file:lib.mgf"],"generated":["tm.hits"]}},
        "lev":{{"step":"annot.level@1","params":{{}},"used":["tm.hits"],"generated":["lev.annot"]}}}}}}"#,
        env!("CARGO_PKG_VERSION"),
        entity("table", "gap.mzfeat", "table"),
        entity("library", "lib.mgf", library),
        entity("candidates", "tm.json", &hits),
        entity("annot", "lev.json", &annot),
        value_text(&Value::Obj(p)),
    );
    let row = |n: usize| format!(r#"{{"id":{n},"row_uid":"u{n}","evidence":"e{n}"}}"#);
    let attrib = format!(
        r#"{{"rows":[{},{},{}],"decisions":{{"schema":"attrib-decisions/1","decisions":[
        {{"row_uid":"u1","evidence":"e1","level":"L1"}},{{"row_uid":"u2","evidence":"e2","level":"L2"}}]}}}}"#,
        row(1),
        row(2),
        row(3)
    );
    let read = |t: &str| mzlab_core::json::parse(t.as_bytes()).unwrap();
    Run {
        prov: read(&prov),
        attrib: read(&attrib),
        query,
        library: library.into(),
        hits,
        annot,
    }
}

impl Run {
    fn revise(&self, new: &str, old: Option<&str>) -> Value {
        let files = [self.hits.as_bytes(), self.annot.as_bytes()];
        let a = Archive {
            prov: &self.prov,
            attrib: &self.attrib,
            files: &files,
            rows: Some(self.query.as_bytes()),
        };
        let old: Vec<Named> = old.iter().map(|t| ("lib.mgf", t.as_bytes())).collect();
        revise(&a, None, &[("new.mgf", new.as_bytes())], &old).unwrap()
    }

    fn set(&mut self, from: &str, to: &str) {
        let t = value_text(&self.prov);
        assert!(t.contains(from), "{from}");
        self.prov = mzlab_core::json::parse(t.replace(from, to).as_bytes()).unwrap();
    }
}

fn at<'a>(mut v: &'a Value, path: &str) -> &'a Value {
    for p in path.split('.') {
        v = v
            .get(p)
            .or_else(|| v.at(p.parse().ok()?))
            .unwrap_or(&Value::Null);
    }
    v
}

fn word_at<'a>(v: &'a Value, path: &str) -> &'a str {
    at(v, path).str().unwrap_or("")
}

/// `key:membership` of the candidates of a row.
fn members(doc: &Value, row: usize) -> Vec<String> {
    let all = at(doc, &format!("rows.{row}.comparison.candidates"));
    all.arr()
        .iter()
        .map(|c| format!("{}:{}", word(c, "key"), word(c, "membership")))
        .collect()
}

fn library() -> String {
    record("Alpha", 0) + &record("Beta", 1)
}

#[test]
fn the_same_library_in_another_order_changes_nothing_and_keeps_the_reviews() {
    let r = run(&library(), 5);
    let doc = r.revise(&(record("Beta", 1) + &record("Alpha", 0)), None);
    assert_eq!(word(&doc, "status"), "partial", "row 3 has no spectrum");
    assert_eq!(word_at(&doc, "search.baseline"), "archived");
    assert_eq!(
        word(&doc, "library_before"),
        sha256_hex(r.library.as_bytes())
    );
    assert_ne!(word(&doc, "library_after"), word(&doc, "library_before"));
    for (row, level) in [(0, "L1"), (1, "L2")] {
        assert!(members(&doc, row).iter().all(|m| m.ends_with(":stable")));
        let c = at(&doc, &format!("rows.{row}.comparison"));
        assert_eq!(word_at(c, "review_after.level"), level);
        assert_eq!(at(c, "evidence_changed"), &Value::Bool(false));
    }
    assert_eq!(
        word_at(&doc, "rows.2.comparison.reason"),
        "missing_source_spectrum"
    );
}

#[test]
fn a_new_tie_a_withdrawn_hit_and_a_changed_record_are_told_apart() {
    let r = run(&library(), 5);
    let doc = r.revise(&(library() + &record("Twin", 0)), None);
    assert_eq!(members(&doc, 0), ["name:alpha:stable", "name:twin:gained"]);
    let c = at(&doc, "rows.0.comparison");
    assert_eq!(at(c, "newly_ambiguous"), &Value::Bool(true));
    assert_eq!(at(c, "review_after"), &Value::Null);
    assert_eq!(word_at(c, "review_before.level"), "L1");
    assert_eq!(
        word_at(&doc, "rows.1.comparison.review_after.level"),
        "L2",
        "the other row is untouched"
    );

    let doc = r.revise(&record("Alpha", 0), None);
    assert_eq!(members(&doc, 1), ["name:beta:lost"]);
    assert_eq!(
        at(&doc, "rows.1.comparison.review_invalidated"),
        &Value::Bool(true)
    );
    assert_ne!(
        word_at(&doc, "rows.1.comparison.level_after"),
        word_at(&doc, "rows.1.comparison.level_before")
    );

    let doc = r.revise(&(record("Alpha", 2) + &record("Beta", 1)), None);
    assert_eq!(members(&doc, 0), ["name:alpha:stable"]);
    let hit = at(&doc, "rows.0.comparison.candidates.0");
    assert_eq!(at(hit, "score_changed"), &Value::Bool(true));
    assert_eq!(at(hit, "evidence_changed"), &Value::Bool(true));
}

#[test]
fn a_hit_pushed_out_of_a_short_list_is_not_lost() {
    let r = run(&record("Alpha", 2), 1);
    let doc = r.revise(&(record("Alpha", 2) + &record("Better", 0)), None);
    assert_eq!(
        members(&doc, 0),
        ["name:alpha:rank_changed", "name:better:gained"]
    );
}

#[test]
fn hits_of_another_version_need_the_old_library() {
    let mut r = run(&library(), 5);
    let version = format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION"));
    r.set(&version, "\"version\":\"0.0.1\"");
    let new = library() + &record("Twin", 0);
    assert_eq!(
        word(&r.revise(&new, None), "reason"),
        "baseline_not_verified"
    );
    assert_eq!(
        word(&r.revise(&new, Some(&new)), "reason"),
        "not_the_library_of_the_run"
    );
    let doc = r.revise(&new, Some(&library()));
    assert_eq!(word_at(&doc, "search.baseline"), "searched");
    assert_eq!(members(&doc, 0), ["name:alpha:stable", "name:twin:gained"]);
    assert_eq!(word_at(&doc, "rows.1.comparison.review_after.level"), "L2");
}

#[test]
fn a_review_made_on_hits_the_old_library_no_longer_gives_is_set_aside() {
    let mut r = run(&library(), 5);
    let shown = r.hits.clone();
    r.hits = r.hits.replacen("\"shared\":3", "\"shared\":2", 1);
    r.set(
        &sha256_hex(shown.as_bytes()),
        &sha256_hex(r.hits.as_bytes()),
    );
    let version = format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION"));
    r.set(&version, "\"version\":\"0.0.1\"");
    let doc = r.revise(&library(), Some(&library()));
    assert_eq!(members(&doc, 0), ["name:alpha:stable"]);
    assert_eq!(
        at(&doc, "rows.0.comparison.review_invalidated"),
        &Value::Bool(true)
    );
    assert_eq!(
        at(&doc, "rows.1.comparison.review_invalidated"),
        &Value::Bool(false)
    );
}

#[test]
fn levels_that_do_not_come_out_again_are_no_baseline() {
    let mut r = run(&library(), 5);
    let shown = r.annot.clone();
    r.annot = r.annot.replacen("\"level\":\"", "\"level\":\"9", 1);
    r.set(
        &sha256_hex(shown.as_bytes()),
        &sha256_hex(r.annot.as_bytes()),
    );
    assert_eq!(
        word(&r.revise(&library(), None), "reason"),
        "baseline_not_verified"
    );
}

#[test]
fn what_the_archive_lacks_is_said() {
    let r = run(&library(), 5);
    let ask = |files: &[&[u8]], rows: Option<&[u8]>, step| {
        let a = Archive {
            prov: &r.prov,
            attrib: &r.attrib,
            files,
            rows,
        };
        let doc = revise(&a, step, &[("new.mgf", r.library.as_bytes())], &[]).unwrap();
        word(&doc, "reason").to_string()
    };
    let (all, rows) = (
        [r.hits.as_bytes(), r.annot.as_bytes()],
        Some(r.query.as_bytes()),
    );
    assert_eq!(ask(&all, rows, Some("tm")), "");
    assert_eq!(ask(&all, rows, Some("other")), "no_library_search");
    assert_eq!(ask(&all[1..], rows, None), "missing_archived_hits");
    assert_eq!(ask(&all, None, None), "missing_source_spectrum");
    let changed = r.hits.replace("Alpha", "Omega");
    assert_eq!(
        ask(&[changed.as_bytes(), all[1]], rows, None),
        "missing_archived_hits"
    );
}

#[test]
fn the_packed_form_gives_the_same_text() {
    let r = run(&library(), 5);
    let new = record("Alpha", 0);
    let (prov, attrib) = (value_text(&r.prov), value_text(&r.attrib));
    let parts: Vec<(&str, &[u8])> = vec![
        ("prov.json", prov.as_bytes()),
        ("attrib.json", attrib.as_bytes()),
        ("run/tm.json", r.hits.as_bytes()),
        ("run/lev.json", r.annot.as_bytes()),
        ("rows.mgf", r.query.as_bytes()),
        ("step", b"tm"),
        ("new/new.mgf", new.as_bytes()),
        ("old/lib.mgf", r.library.as_bytes()),
    ];
    let pack = mzlab_core::zip::pack;
    let text = revise_packed(&pack(&parts)).unwrap();
    assert_eq!(text, value_text(&r.revise(&new, None)));
    // `tests/test_flow_library_wasm.py` gives the same buffer to the `.wasm`
    if let Some(dir) = std::env::var_os("FLOW_LIBRARY_PARITY").map(std::path::PathBuf::from) {
        std::fs::write(dir.join("body"), pack(&parts)).unwrap();
        std::fs::write(dir.join("expected"), &text).unwrap();
    }
    assert!(revise_packed(&pack(&parts[..6])).is_err(), "no new library");
    assert!(revise_packed(b"bad").is_err());
}

#[test]
fn side_keeps_distinct_stereoisomers_asymmetric_keys_and_scope_metadata() {
    let hits = concat!(
        r#"{"format":"candidates/1","hits":["#,
        r#"{"query":"1","id":"ACC-R","name":"Iso","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"C[C@H](O)C(=O)O","score":0.91,"reference":{"id":"ACC-R","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N"},"evidence_scope":{"supported_resolution":"connectivity","stereochemistry":"unconfirmed"}},"#,
        r#"{"query":"1","id":"ACC-S","name":"Iso","inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N","smiles":"C[C@@H](O)C(=O)O","score":0.89,"reference":{"id":"ACC-S","inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N"},"evidence_scope":{"supported_resolution":"connectivity","stereochemistry":"unconfirmed"}},"#,
        r#"{"query":"1","id":"ACC-CONN","name":"Iso","inchikey":"ABCDEFGHIJKLMN","smiles":"","score":0.85},"#,
        r#"{"query":"1","id":"ACC-NAME","name":"Iso","inchikey":"","smiles":"","score":0.80},"#,
        r#"{"query":"1","id":"ACC-BAD","name":"BadKey","inchikey":"NOT-AN-INCHIKEY-123","smiles":"","score":0.70}"#,
        r#"]}"#,
    );
    let found = side::compounds(hits, &side::Found::new()).unwrap();
    let list = side::of(&found, "1");
    assert_eq!(list.len(), 5, "distinct references must not collapse");
    let cands = side::candidates(list);
    let arr = cands.arr();
    let keys: Vec<&str> = arr.iter().map(|c| word(c, "key")).collect();
    assert_eq!(
        keys,
        [
            "ABCDEFGHIJKLMN-RRRRRRRRRR-N",
            "ABCDEFGHIJKLMN-SSSSSSSSSS-N",
            "ABCDEFGHIJKLMN",
            "name:iso",
            "name:badkey",
        ]
    );
    assert_eq!(word(&arr[0], "inchikey"), "ABCDEFGHIJKLMN-RRRRRRRRRR-N");
    assert_eq!(word(&arr[0], "smiles"), "C[C@H](O)C(=O)O");
    assert_eq!(
        word(at(&arr[0], "evidence_scope"), "stereochemistry"),
        "unconfirmed"
    );
    assert_eq!(word(at(&arr[0], "reference"), "id"), "ACC-R");
    assert_eq!(
        word(&arr[4], "inchikey"),
        "NOT-AN-INCHIKEY-123",
        "raw identifier preserved unchanged"
    );
}

#[test]
fn side_disambiguates_same_inchikey_with_conflicting_smiles() {
    let hits = concat!(
        r#"{"format":"candidates/1","hits":["#,
        r#"{"query":"1","id":"ACC-1","name":"Conflict","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"C[C@H](O)C(=O)O","score":0.9},"#,
        r#"{"query":"1","id":"ACC-2","name":"Conflict","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"C[C@@H](O)C(=O)O","score":0.8}"#,
        r#"]}"#,
    );
    let found = side::compounds(hits, &side::Found::new()).unwrap();
    let cands = side::candidates(side::of(&found, "1"));
    assert_eq!(cands.arr().len(), 2);
    assert_ne!(word(&cands.arr()[0], "key"), word(&cands.arr()[1], "key"));
}

#[test]
fn cross_revision_reserves_known_keys_on_replacement_and_both_insertion_orders() {
    let hit_a = r#"{"query":"1","id":"ACC-R","name":"Iso","inchikey":"ABCDEFGHIJKLMN","smiles":"C[C@H](O)C(=O)O","score":0.9}"#;
    let hit_b = r#"{"query":"1","id":"ACC-S","name":"Iso","inchikey":"ABCDEFGHIJKLMN","smiles":"C[C@@H](O)C(=O)O","score":0.95}"#;
    let hit_bare = r#"{"query":"1","id":"ACC-U","name":"Iso","inchikey":"ABCDEFGHIJKLMN","smiles":"","score":0.8}"#;
    let wrap = |items: &[&str]| {
        format!(
            r#"{{"format":"candidates/1","hits":[{}]}}"#,
            items.join(",")
        )
    };
    let keys_of = |items: &[&str], known: &side::Found| -> Vec<String> {
        let found = side::compounds(&wrap(items), known).unwrap();
        let cands = side::candidates(side::of(&found, "1"));
        cands
            .arr()
            .iter()
            .map(|c| word(c, "key").to_string())
            .collect()
    };

    let rev1 = side::compounds(&wrap(&[hit_a]), &side::Found::new()).unwrap();
    assert_eq!(keys_of(&[hit_a], &side::Found::new()), ["ABCDEFGHIJKLMN"]);

    // Replacement: only B must never steal A's reserved key K.
    assert_eq!(
        keys_of(&[hit_b], &rev1),
        ["ABCDEFGHIJKLMN|C[C@@H](O)C(=O)O"]
    );
    // Bare K without SMILES must not match A or steal K.
    assert_eq!(keys_of(&[hit_bare], &rev1), ["ABCDEFGHIJKLMN|ACC-U"]);
    // Insertion with B preceding A: A retains K and B gets its own disambiguated key.
    assert_eq!(
        keys_of(&[hit_b, hit_a], &rev1),
        ["ABCDEFGHIJKLMN|C[C@@H](O)C(=O)O", "ABCDEFGHIJKLMN"]
    );
    // Insertion with A preceding B: A retains K and B gets its own disambiguated key.
    assert_eq!(
        keys_of(&[hit_a, hit_b], &rev1),
        ["ABCDEFGHIJKLMN", "ABCDEFGHIJKLMN|C[C@@H](O)C(=O)O"]
    );
}
