//! `molecules/1`: the CSV and canonical JSON round trips, one error per wrong row, the search (mass in ppm, formula, text), the levels, the catalogue (written
//! back to the same bytes; the catalogue is in `molecules_catalogue.rs`) and the parity of the search with the frozen answers of the former Tabui name box (`tests/data/name_box_gold.json`, written once; the script and the page are gone).
//! The molecules of the tests are invented.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use mzlab_core::json::{parse, Value};
use mzlab_core::molecules::{
    digest, from_csv, from_json, merge, route, search, table, to_csv, to_json, Molecule,
};

const LOOSE: &str = "\
name;molecular_formula;inchikey;synonyms;charge;prop:rt[min];prop:rt:source;prop:logp[1];prop:logp:source
Exampline;c10h15no;ABCDEFGHIJKLMN-OPQRSTUVWX-Y;Exampline HCl|exampline|Ex-1;;4.25;method A;1.8;calculated
\"Provolone B\";C12H20N2O3;;\"B, Provolone\";;;;;
Cationina;C8H12N;AAAAAAAAAAAAAA-BBBBBBBBBB-C;;1;;;;
";

fn ms(csv: &str) -> Vec<Molecule> {
    from_csv(csv, "user", None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn sorted_by_id(mut v: Vec<Molecule>) -> Vec<Molecule> {
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// The archive of the engine is one for the whole process: the tests that load it take turns.
static ARCHIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn csv_json_csv_is_the_same_bytes() {
    let canonical = to_csv(&sorted_by_id(ms(LOOSE)));
    let first = ms(&canonical);
    assert_eq!(to_csv(&first), canonical);
    let json = to_json(&first);
    let back = from_json(json.as_bytes()).unwrap();
    assert_eq!(to_json(&back), json);
    assert_eq!(to_csv(&back), canonical);
    assert_eq!(digest(&back), digest(&first));
    // the ids: the InChIKey when there is one, else 12 hex of the SHA-256 of the record at birth, and they never change
    let ids: Vec<&str> = back.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids[0], "ik:AAAAAAAAAAAAAA-BBBBBBBBBB-C");
    assert!(ids[2].starts_with("u:") && ids[2].len() == 14, "{ids:?}");
    let mut renamed = back.clone();
    renamed[2].name = "Provolone C".into();
    assert_eq!(
        from_json(to_json(&renamed).as_bytes()).unwrap()[2].id,
        ids[2]
    );
}

#[test]
fn mixed_columns_give_the_same_json() {
    let a = to_json(&ms(LOOSE));
    let shuffled = "\
inchikey;prop:logp:source;name;prop:rt:source;charge;synonyms;prop:logp[1];molecular_formula;prop:rt[min]
ABCDEFGHIJKLMN-OPQRSTUVWX-Y;calculated;Exampline;method A;;exampline|Ex-1|Exampline HCl;1.8;C10H15NO;4.25
;;Provolone B;;;B, Provolone;;C12H20N2O3;
AAAAAAAAAAAAAA-BBBBBBBBBB-C;;Cationina;;1;;;C8H12N;
";
    assert_eq!(to_json(&ms(shuffled)), a);
    // the other delimiters, comments and empty lines
    let tabs = "# list\n\nname\tmolecular_formula\nExampline\tC10H15NO\n";
    assert_eq!(ms(tabs)[0].formula, "C10H15NO");
}

#[test]
fn mass_is_computed_with_the_electron() {
    let v = ms(LOOSE);
    let (neutral, cation) = (&v[0], &v[2]);
    assert!((neutral.mass - 165.115364).abs() < 1e-5, "{}", neutral.mass);
    // C8H12N: 12 C, 12 H, 1 N, less one electron
    let m = 8.0 * 12.0 + 12.0 * 1.00782503223 + 14.00307400443 - 0.000548579909;
    assert!((cation.mass - m).abs() < 1e-6);
}

#[test]
fn one_error_for_every_wrong_row() {
    let bad = "\
name;molecular_formula;monoisotopic_mass;inchikey;id;charge;prop:rt[min];prop:rt:source
;C2H6O;;;;;;
Ok one;C2H6O;;;;;;
Formula;Xx9;;;;;;
Mass;C2H6O;47.5;;;;;
Key;C2H6O;;not-a-key;;;;
Same id;C2H6O;;;u:0123456789ab;;;
Same id too;C3H8O;;;u:0123456789ab;;;
Charge;C2H6O;;;;1.5;;
Source;C2H6O;;;;;3.5;
";
    let errs = from_csv(bad, "user", None).unwrap_err();
    let got: Vec<(usize, &str)> = errs.iter().map(|e| (e.line, e.key)).collect();
    assert_eq!(
        got,
        vec![
            (2, "error.molecules.noName"),
            (4, "error.molecules.badFormula"),
            (5, "error.molecules.massMismatch"),
            (6, "error.molecules.badInchikey"),
            (8, "error.molecules.dupId"),
            (9, "error.molecules.badCharge"),
            (10, "error.molecules.badProperty"),
        ]
    );
    let json = route("validate", &format!("{{\"csv\":{}}}", quoted(bad))).unwrap();
    assert!(json.contains("error.molecules.noName"));
    assert_eq!(
        from_csv("name;nope\nx;y\n", "user", None).unwrap_err()[0].key,
        "error.molecules.badColumn"
    );
    assert_eq!(
        from_csv("name\nx\n", "user", None).unwrap_err()[0].key,
        "error.molecules.noColumn"
    );
}

fn quoted(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
    )
}

const SEARCH: &str = "\
name;synonyms;molecular_formula;inchikey
Exampline;Ex-1|Provola;C10H15NO;AAAAAAAAAAAAAA-AAAAAAAAAA-A
Examplinol;;C10H15NO2;AAAAAAAAAAAAAA-AAAAAAAAAA-B
Alfa Exampline;;C11H17NO;AAAAAAAAAAAAAA-AAAAAAAAAA-C
Anti-exampline;;C12H19NO;AAAAAAAAAAAAAA-AAAAAAAAAA-D
Parexampline;;C13H21NO;AAAAAAAAAAAAAA-AAAAAAAAAA-E
Lattosio;;C12H22O11;AAAAAAAAAAAAAA-AAAAAAAAAA-F
";

fn names(ms: &[Molecule], hits: &[(usize, f64)]) -> Vec<String> {
    hits.iter().map(|h| ms[h.0].name.clone()).collect()
}

#[test]
fn search_by_text_formula_and_mass() {
    let v = ms(SEARCH);
    // equal, starts with, starts a word (after a space or a hyphen), contains
    let t = search(&v, "exampline", 8, 10.0);
    assert_eq!(
        names(&v, &t),
        [
            "Exampline",
            "Alfa Exampline",
            "Anti-exampline",
            "Parexampline"
        ]
    );
    assert_eq!(
        t.iter().map(|h| h.1).collect::<Vec<_>>(),
        [0.0, 2.0, 2.0, 3.0]
    );
    // a synonym counts, a prefix of "Exampline" also matches "Examplinol" (same score, the shorter name first)
    assert_eq!(names(&v, &search(&v, "ex-1", 8, 10.0)), ["Exampline"]);
    assert_eq!(
        names(&v, &search(&v, "examplin", 2, 10.0)),
        ["Exampline", "Examplinol"]
    );
    assert!(search(&v, "e", 8, 10.0).is_empty());
    // a formula (any order of writing) comes first
    assert_eq!(names(&v, &search(&v, "c12h22o11", 8, 10.0)), ["Lattosio"]);
    assert_eq!(
        names(&v, &search(&v, "H19NOC12", 8, 10.0)),
        ["Anti-exampline"]
    );
    // the mass: 9.99 ppm in, 10.01 ppm out, nearest first
    let m = v[0].mass;
    assert_eq!(
        search(&v, &format!("{}", m * (1.0 + 9.99e-6)), 8, 10.0).len(),
        1
    );
    assert!(search(&v, &format!("{}", m * (1.0 + 10.01e-6)), 8, 10.0).is_empty());
    assert_eq!(
        search(&v, &format!("{}", m * (1.0 + 10.01e-6)), 8, 20.0)[0].0,
        0
    );
}

#[test]
fn levels_replace_by_id_and_come_back() {
    let _g = ARCHIVE.lock().unwrap_or_else(|e| e.into_inner());
    let cat = from_csv(SEARCH, "catalog", None).unwrap();
    let mut mine = cat[1].clone();
    mine.name = "Examplinol mio".into();
    mine.origin.kind = "user".into();
    let all = merge(&cat, &[mine.clone()]);
    assert_eq!(all.len(), cat.len());
    assert_eq!(all[1].name, "Examplinol mio");
    // an imported copy does not beat the user one, in any order
    let mut imported = mine.clone();
    imported.name = "Examplinol importato".into();
    imported.origin.kind = "imported".into();
    assert_eq!(
        merge(&cat, &[mine.clone(), imported.clone()])[1].name,
        "Examplinol mio"
    );
    assert_eq!(merge(&cat, &[imported, mine])[1].name, "Examplinol mio");
    // taking the copy away brings the catalogue record back
    assert_eq!(merge(&cat, &[])[1].name, "Examplinol");
    // the same through the bindings
    let doc = route(
        "to_json",
        "{\"schema\":\"molecules/1\",\"molecules\":[{\"name\":\"Nuova\",\"formula\":\"CH4\"}]}",
    )
    .unwrap();
    let loaded = route(
        "load",
        &format!(
            "{{\"catalog\":{},\"user\":{}}}",
            quoted(SEARCH),
            quoted(&doc)
        ),
    )
    .unwrap();
    assert!(
        loaded.contains("\"total\":7") && loaded.contains("\"others\":1"),
        "{loaded}"
    );
    assert!(route("search", "{\"q\":\"nuova\"}")
        .unwrap()
        .contains("\"name\":\"Nuova\""));
    let id = route("search", "{\"q\":\"lattosio\"}").unwrap();
    let id = parse(id.as_bytes())
        .unwrap()
        .at(0)
        .and_then(|h| h.get("id"))
        .and_then(Value::str)
        .unwrap()
        .to_string();
    assert!(route("get", &format!("{{\"id\":\"{id}\"}}"))
        .unwrap()
        .contains("\"formula\":\"C12H22O11\""));
    assert_eq!(route("get", "{\"id\":\"ik:none\"}").unwrap(), "null");
    route("load", "{\"user\":null}").unwrap();
    assert!(route("search", "{\"q\":\"nuova\"}").unwrap() == "[]");
}

/// The queries of the frozen answers: prefixes of 2, 3 and 5 characters of every name of Tabui, then 100 inner pieces.
fn queries(tabui: &[&Molecule]) -> Vec<String> {
    let mut names: Vec<&str> = Vec::new();
    for m in tabui {
        names.push(&m.name);
        if m.origin.catalog.len() == 1 {
            names.extend(m.synonyms.iter().map(String::as_str));
        }
    }
    let mut out: Vec<String> = Vec::new();
    for n in &names {
        for k in [2, 3, 5] {
            let c: Vec<char> = n.chars().collect();
            let p: String = c.iter().take(k).collect();
            if c.len() >= k && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    for i in 0..100usize {
        let mut j = (i * 37 + 11) % names.len();
        while names[j].chars().count() < 8 {
            j = (j + 1) % names.len();
        }
        let c: Vec<char> = names[j].chars().collect();
        let (len, start) = (3 + i % 3, 1 + (i * 7) % (c.len() - (3 + i % 3) - 1));
        out.push(c[start..start + len].iter().collect());
    }
    out
}

/// A cell of a `;` CSV, quoted when it needs it.
fn cell(s: &str) -> String {
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The 625 compounds of the Tabui list (`TP_Mine/data/composti.csv`, in its order); the 43 that are also in the HRMS list (same InChIKey) carry both tags.
fn old_tabui_compounds() -> Vec<Molecule> {
    let read = |p: &str| table(&std::fs::read_to_string(root().join(p)).unwrap());
    let hrms: Vec<String> = read("tests/data/liste/sostanze_hrms.csv")
        .iter()
        .skip(1)
        .map(|(_, r)| r[9].clone())
        .collect();
    let mut csv = String::from("name;synonyms;molecular_formula;smiles;inchikey;catalog\n");
    for (_, r) in read("TP_Mine/data/composti.csv").iter().skip(1) {
        let names: Vec<&str> = r[0].split(';').map(str::trim).collect();
        let tags = if hrms.contains(&r[4]) {
            "tabui|hrms"
        } else {
            "tabui"
        };
        csv += &format!(
            "{};{};{};{};{};{tags}\n",
            cell(names[0]),
            cell(&names[1..].join("|")),
            r[1],
            cell(&r[3]),
            r[4]
        );
    }
    from_csv(&csv, "catalog", None).unwrap_or_else(|e| panic!("{:?}", &e[..e.len().min(3)]))
}

#[test]
fn search_gives_what_the_name_box_of_tabui_gave() {
    let tabui = old_tabui_compounds();
    let common: Vec<usize> = (0..tabui.len())
        .filter(|&k| tabui[k].origin.catalog.len() == 2)
        .collect();
    let gold = std::fs::read_to_string(root().join("tests/data/name_box_gold.json")).unwrap();
    let gold = parse(gold.as_bytes()).unwrap();
    let expected = gold.get("results").unwrap().arr();
    let qs = queries(&tabui.iter().collect::<Vec<_>>());
    assert_eq!(qs.len(), expected.len());
    assert_eq!(
        gold.get("rows").and_then(Value::f64),
        Some(tabui.len() as f64)
    );
    let (mut diff, mut numeric, mut extra) = (Vec::new(), 0, 0);
    for (q, e) in qs.iter().zip(expected) {
        // a number is a mass now: the old box searched it as text (a CAS number begun)
        if q.parse::<f64>().is_ok() {
            numeric += 1;
            continue;
        }
        let want: Vec<usize> = e
            .arr()
            .iter()
            .filter_map(|x| x.f64())
            .map(|x| x as usize)
            .collect();
        let whole: Vec<usize> = search(&tabui, q, usize::MAX, 10.0)
            .iter()
            .map(|h| h.0)
            .collect();
        // the 43 molecules of the two lists carry the names of the second one too: they may be found (or ranked) by those, but nothing else changes
        let (old_rest, new_rest): (Vec<usize>, Vec<usize>) = (
            want.iter()
                .copied()
                .filter(|k| !common.contains(k))
                .collect(),
            whole
                .iter()
                .copied()
                .filter(|k| !common.contains(k))
                .collect(),
        );
        let lost: Vec<&usize> = want
            .iter()
            .filter(|k| common.contains(k) && !whole.contains(k))
            .collect();
        extra += whole
            .iter()
            .filter(|k| common.contains(k) && !want.contains(k))
            .count();
        // without a molecule of the two lists in the way, the box gave these 8 and so does the search
        if !whole.iter().any(|k| common.contains(k)) {
            let top: Vec<usize> = search(&tabui, q, 8, 10.0).iter().map(|h| h.0).collect();
            assert_eq!(top, want[..want.len().min(8)], "{q:?}");
        }
        if old_rest != new_rest || !lost.is_empty() {
            diff.push(format!(
                "{q:?}: {} -> {} hits, lost {lost:?}",
                want.len(),
                whole.len()
            ));
        }
    }
    println!(
        "{} queries, {numeric} numeric, {extra} extra hits of the common molecules",
        qs.len()
    );
    assert!(
        diff.is_empty(),
        "{} of {} queries differ:\n{}",
        diff.len(),
        qs.len(),
        diff.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// A suspect list (`name;formula;mass;comment`) is imported as a collection named like the file; a row with a mass but no formula is a mass-only entry, and a
/// row with neither is refused with its row error.
#[test]
fn a_suspect_list_becomes_a_collection() {
    let dir = root().join("tests/dati");
    let csv = std::fs::read_to_string(dir.join("sospetti_sintetici.csv")).unwrap();
    let want = parse(&std::fs::read(dir.join("sospetti_sintetici_attesi.json")).unwrap()).unwrap();
    let coll = want.get("collection").unwrap().str().unwrap();
    let ask = |csv: &str| {
        let body = format!(
            "{{\"csv\":{},\"file\":\"x.csv\",\"collection\":\"{coll}\"}}",
            quoted(csv)
        );
        parse(route("from_csv", &body).unwrap().as_bytes()).unwrap()
    };
    let ok = ask(&csv);
    let got = ok.get("molecules").unwrap().arr();
    let exp = want.get("molecules").unwrap().arr();
    assert_eq!(got.len(), exp.len());
    // the answer is ordered by id, so every expected record is looked up by name
    for x in exp {
        let name = x.get("name").unwrap().str();
        let g = got
            .iter()
            .find(|g| g.get("name").unwrap().str() == name)
            .unwrap();
        for k in ["formula", "notes"] {
            assert_eq!(g.get(k).unwrap().str(), x.get(k).unwrap().str(), "{k}");
        }
        assert_eq!(g.get("collections").unwrap().arr()[0].str(), Some(coll));
        // the mass of a mass-only entry is the one of the file; with a formula it is computed
        if x.get("formula").unwrap().str() == Some("") {
            assert_eq!(g.get("mass").unwrap().f64(), x.get("mass").unwrap().f64());
        }
    }
    let none = ask(&format!("{csv}Senzanulla;;;no formula\n"));
    let e = &none.get("errors").unwrap().arr()[0];
    assert_eq!(e.get("line").unwrap().f64(), Some(6.0));
    assert_eq!(
        e.get("key").unwrap().str(),
        Some("error.molecules.badFormula")
    );
    // a mass-only entry goes through the canonical JSON and the search by mass
    let _g = ARCHIVE.lock().unwrap_or_else(|e| e.into_inner());
    let json = to_json(&from_csv(&csv, "user", None).unwrap());
    let back = from_json(json.as_bytes()).unwrap();
    assert_eq!(to_json(&back), json);
    let hits = search(&back, "234.1012", 8, 5.0);
    assert_eq!(back[hits[0].0].name, "Provolone B");
}

#[test]
fn a_document_without_the_molecules_list_is_a_bad_document() {
    let e = mzlab_core::molecules::from_json(br#"{"schema":"molecules/1"}"#).unwrap_err();
    assert_eq!(
        (e.len(), e[0].key, e[0].line),
        (1, "error.molecules.badJson", 0)
    );
}

/// `to_csv` puts a `'` before a text that a spreadsheet would run as a formula; `from_csv` takes it off.
#[test]
fn a_text_that_starts_like_a_formula_survives_the_csv() {
    let csv = "name;molecular_formula;notes\n=A1;C6H6;-20 C, dark\n'quoted';C7H8;+x\n";
    let first = from_csv(csv, "user", None).unwrap();
    let text = to_csv(&first);
    assert!(
        text.contains(";'=A1;") && text.contains(";'-20 C, dark;"),
        "{text}"
    );
    let back = from_csv(&text, "user", None).unwrap();
    let seen: Vec<_> = back
        .iter()
        .map(|m| (m.name.as_str(), m.notes.as_str()))
        .collect();
    assert_eq!(seen, [("=A1", "-20 C, dark"), ("'quoted'", "+x")]);
}
