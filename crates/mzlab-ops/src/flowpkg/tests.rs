//! `flowpkg/1` and the long files: round trip, refusals, units, quotes, empty cells and zeros. Invented values only.

use super::*;
use mzlab_core::zip::{unzip_stored, zip_stored};

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[],"steps":[]}"#;

const ATTRIB: &str = r#"{"schema":"attrib/1","files":[{"file":"a.mzML","file_uid":"f1"},{"file":"a.mzML","file_uid":"f2"},{"file":"b,\"1\".mzML","file_uid":"f3"}],
"rows":[{"id":1,"row_uid":"r1","level":"L2","name":"=cmd, \"x\"","alternatives":["Beta","-Gamma"],"mz":200.1,"rt":5.25,"adduct":"[M+H]+"},
{"id":2,"row_uid":"r1-2","level":null,"name":"Unknown","alternatives":[],"mz":300,"q3":120.5,"rt":6,"adduct":null}],
"measures":[{"id":1,"cells":[{"state":"detected","area":1500000,"height":10000,"apex":5.25,"width":0.1,"snr":12},{"state":"filled","area":0,"height":0,"apex":null,"width":null,"snr":null},{"state":"absent","area":null,"height":null,"apex":null,"width":null,"snr":null}]},
{"id":2,"cells":[{"state":"not acquired","area":null,"height":null,"apex":null,"width":null,"snr":null},{"state":"detected","area":0.5,"height":1,"apex":6,"width":0.2,"snr":null},{"state":"targeted","area":7,"height":2,"apex":6.01,"width":0.2,"snr":3}]}],
"decisions":{"decisions":[{"actor":"user","before":"L2","date":"2026-12-21","evidence":"e1","level":"L3","proposed":"L2","reason":"two\nlines","row_uid":"r1-2"}],"schema":"attrib-decisions/1"},
"keys":{"schema":"attrib-keys/1","rows":[{"id":1,"row_uid":"r1"},{"id":2,"row_uid":"r1-2"}]}}"#;

type Files = Vec<(String, Vec<u8>)>;

fn part(role: Role, name: &str, bytes: &[u8]) -> Part {
    Part {
        role,
        name: name.into(),
        bytes: bytes.to_vec(),
    }
}

fn prov() -> String {
    format!(
        r#"{{"schema":"prov/1","agent":{{"name":"mzLab","version":"0"}},"plan_sha256":"{}","entity":{{"file:b.mzML":{{"sha256":"bb","bytes":20,"type":"mzml"}},"file:a.mzML":{{"sha256":"aa","bytes":10,"type":"mzml"}},"file:s.json":{{"sha256":"cc","bytes":5,"type":"samples"}},"ali.table":{{"sha256":"dd","type":"table"}}}},"activity":{{}}}}"#,
        sha256_hex(PLAN.as_bytes())
    )
}

fn parts() -> Vec<Part> {
    vec![
        part(Role::Table, "ali.mzfeat", &[0, 1, 2, 255]),
        part(Role::Attrib, "ali.json", ATTRIB.as_bytes()),
        part(Role::Prov, "", prov().as_bytes()),
        part(Role::Plan, "", PLAN.as_bytes()),
        part(
            Role::Samples,
            "",
            br#"{"schema":"samples/1","columns":[],"samples":[]}"#,
        ),
        part(
            Role::Tags,
            "ali.json",
            br#"{"log":[],"schema":"tags/1","tags":{"2":["check"]}}"#,
        ),
        part(Role::Tp, "tp.json", b"{}"),
        part(Role::Output, "ms2.mgf", b"BEGIN IONS\nEND IONS\n"),
    ]
}

fn key(r: Result<impl Sized>) -> String {
    r.err().map(|e| e.key.to_string()).unwrap_or_default()
}

fn without(role: Role) -> Vec<Part> {
    parts().into_iter().filter(|p| p.role != role).collect()
}

fn with(role: Role, bytes: &[u8]) -> Vec<Part> {
    let mut v = parts();
    v.iter_mut().filter(|p| p.role == role).for_each(|p| {
        p.bytes = bytes.to_vec();
    });
    v
}

#[test]
fn a_package_opens_with_every_byte_and_writes_itself_again() {
    let zip = write(parts()).unwrap();
    let got = read(&zip).unwrap();
    assert_eq!(got.parts.len(), parts().len());
    for p in parts() {
        let back = got.parts.iter().find(|x| x.path() == p.path()).unwrap();
        assert_eq!((back.role, &back.bytes), (p.role, &p.bytes));
    }
    assert_eq!(write(got.parts).unwrap(), zip);
    // the order the caller lists the members in does not matter
    let mut other = parts();
    other.reverse();
    assert_eq!(write(other).unwrap(), zip);
}

#[test]
fn the_raw_files_are_linked_by_fingerprint_and_never_needed() {
    let p = read(&write(parts()).unwrap()).unwrap();
    let info = |have: &[&str]| {
        let have: Vec<String> = have.iter().map(|x| x.to_string()).collect();
        parse(p.info(&have).as_bytes()).unwrap()
    };
    let none = info(&[]);
    assert_eq!(none.get("traces").unwrap().str(), Some("none"));
    assert_eq!(none.get("decisions").unwrap().f64(), Some(1.0));
    let names: Vec<_> = none
        .get("inputs")
        .unwrap()
        .arr()
        .iter()
        .map(|i| i.get("name").unwrap().str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["a.mzML", "b.mzML", "s.json"]);
    // the sample table is an input but no trace waits for it
    assert_eq!(info(&["cc"]).get("traces").unwrap().str(), Some("none"));
    assert_eq!(info(&["aa"]).get("traces").unwrap().str(), Some("some"));
    assert_eq!(
        info(&["bb", "aa"]).get("traces").unwrap().str(),
        Some("all")
    );
}

#[test]
fn what_would_not_open_again_is_not_written() {
    for role in [Role::Plan, Role::Prov, Role::Table] {
        assert_eq!(key(write(without(role))), "err.pack.flowMissing");
    }
    assert_eq!(
        key(write(with(Role::Plan, br#"{"format":"mzflow/2"}"#))),
        "err.pack.flowPlan"
    );
    assert_eq!(
        key(write(with(Role::Samples, b"[]"))),
        "err.pack.flowMember"
    );
    let lost = ATTRIB.replace(
        r#""reason":"two\nlines","row_uid":"r1-2""#,
        r#""reason":"","row_uid":"r9""#,
    );
    assert_eq!(
        key(write(with(Role::Attrib, lost.as_bytes()))),
        "err.pack.flowDecision"
    );
    assert_eq!(key(write(with(Role::Tags, b"{}"))), "err.pack.flowMember");
    let mut stray = parts();
    stray.push(part(Role::Tags, "gap.json", br#"{"schema":"tags/1"}"#));
    assert_eq!(key(write(stray)), "err.pack.flowMissing");
    let mut twice = parts();
    twice.push(part(Role::Table, "ALI.mzfeat", b"x"));
    assert_eq!(key(write(twice)), "err.pack.duplicate");
    let mut out = parts();
    out.push(part(Role::Output, "../x", b"x"));
    assert_eq!(key(write(out)), "err.pack.path");
}

#[test]
fn a_damaged_or_later_package_is_refused() {
    let good = unzip_stored(&write(parts()).unwrap()).unwrap();
    let again = |edit: &dyn Fn(&mut Files)| {
        let mut f = good.clone();
        edit(&mut f);
        let l: Vec<(&str, &[u8])> = f.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
        key(read(&zip_stored(&l).unwrap()))
    };
    assert_eq!(again(&|_| {}), "");
    assert_eq!(again(&|f| f[1].1.push(b' ')), "err.pack.flowHash");
    assert_eq!(
        again(&|f| {
            f.pop();
        }),
        "err.pack.flowHash"
    );
    assert_eq!(
        again(&|f| f.push(("x".into(), vec![]))),
        "err.pack.flowRead"
    );
    assert_eq!(
        again(&|f| {
            f.remove(0);
        }),
        "err.pack.flowRead"
    );
    let later = |f: &mut Files| {
        let t = String::from_utf8(f[0].1.clone()).unwrap();
        f[0].1 = t.replace("flowpkg/1", "flowpkg/2").into_bytes();
    };
    assert_eq!(again(&later), "error.newerFormat");
    assert_eq!(key(read(b"not a zip")), "err.pack.flowRead");
}

#[test]
fn the_wide_matrix_tells_an_empty_cell_from_a_zero() {
    let t = long::write(ATTRIB.as_bytes(), "areas", false).unwrap();
    assert_eq!(
        t,
        "row_id,row_uid,mz,q3,rt_min,level,name,a.mzML [f1] area_counts_s,a.mzML [f2] area_counts_s,\"b,\"\"1\"\".mzML area_counts_s\"\n\
         1,r1,200.1,,5.25,L2,\"'=cmd, \"\"x\"\"\",1500000,0,\n\
         2,r1-2,300,120.5,6,,Unknown,,0.5,7\n"
    );
}

#[test]
fn the_long_files_have_one_line_per_cell_candidate_and_decision() {
    let file = |k: &str| long::write(ATTRIB.as_bytes(), k, true).unwrap();
    let cells = file("cells");
    assert_eq!(cells.lines().count(), 1 + 6);
    assert!(cells.contains("1\tr1\t200.1\t\t5.25\ta.mzML\tf2\tfilled\t0\t0\t\t\t\n"));
    assert!(cells.contains("2\tr1-2\t300\t120.5\t6\ta.mzML\tf1\tnot acquired\t\t\t\t\t\n"));
    // a comma is no separator here, a quote still needs quotes; the row nobody named has no candidate
    assert_eq!(
        file("candidates"),
        "row_id\trow_uid\tmz\tq3\trt_min\trank\tlevel\tadduct\tname\n\
         1\tr1\t200.1\t\t5.25\t1\tL2\t[M+H]+\t\"'=cmd, \"\"x\"\"\"\n\
         1\tr1\t200.1\t\t5.25\t2\t\t[M+H]+\tBeta\n\
         1\tr1\t200.1\t\t5.25\t3\t\t[M+H]+\t'-Gamma\n"
    );
    assert!(
        file("decisions").ends_with("2\tr1-2\tL2\tL2\tL3\t\"two\nlines\"\t2026-12-21\tuser\te1\n")
    );
    assert_eq!(
        file("fbmn"),
        "row ID\tFEATURE_ID\tSCANS\trow_uid\n1\t1\t1\tr1\n2\t2\t2\tr1-2\n"
    );
}

#[test]
fn a_wrong_kind_or_document_is_an_error() {
    let write = |t: &str, k: &str| key(long::write(t.as_bytes(), k, false));
    assert_eq!(write(ATTRIB, "peaks"), "err.pack.flowKind");
    assert_eq!(write("{}", "cells"), "err.pack.flowMember");
    let cut = ATTRIB.replace(r#""measures":[{"id":1"#, r#""measures":[{"id":3"#);
    assert_eq!(write(&cut, "cells"), "err.pack.flowMember");
}

#[test]
fn the_route_of_the_site_and_the_app_is_the_same_code() {
    let paths: Vec<String> = parts().iter().map(Part::path).collect();
    let all = parts();
    let files: Vec<(&str, &[u8])> = paths
        .iter()
        .map(String::as_str)
        .zip(all.iter().map(|p| p.bytes.as_slice()))
        .collect();
    let zip = route("write", "{}", &mzlab_core::zip::pack(&files)).unwrap();
    assert_eq!(zip, write(parts()).unwrap());
    let packed = route("read", "{}", &zip).unwrap();
    assert_eq!(route("write", "{}", &packed).unwrap(), zip);
    let info = route("info", r#"{"have":["aa"]}"#, &zip).unwrap();
    assert_eq!(info, read(&zip).unwrap().info(&["aa".into()]).into_bytes());
    let long = route("long", r#"{"kind":"cells","tab":true}"#, ATTRIB.as_bytes()).unwrap();
    assert_eq!(
        long,
        long::write(ATTRIB.as_bytes(), "cells", true)
            .unwrap()
            .into_bytes()
    );
    let stray = mzlab_core::zip::pack(&[("notes.txt", b"x")]);
    assert_eq!(key(route("write", "{}", &stray)), "err.pack.path");
    assert_eq!(key(route("list", "{}", &zip)), "err.run.input");
}

/// The files of a run folder that made `ali.mzfeat`, then `gap.mzfeat`; `more` adds or replaces files.
fn run(more: &[(&str, &str)]) -> Files {
    let sha = |b: &str| sha256_hex(b.as_bytes());
    let entity = |key: &str, name: &str, kind: &str, b: &str| {
        let sha = sha(b);
        format!(r#""{key}":{{"label":"{name}","sha256":"{sha}","type":"{kind}"}}"#)
    };
    let annot = r#"{"format":"annot/1","rows":[]}"#;
    let list = r#"{"schema":"samples/1","columns":[],"samples":[]}"#;
    let entities = [
        entity("file:a.mzML", "a.mzML", "mzml", "scans"),
        entity("file:samples.json", "samples.json", "samples", list),
        entity("det.features", "det.mzfeatf", "peaks", "peaks"),
        entity("ali.table", "ali.mzfeat", "table", "first"),
        entity("gap.table", "gap.mzfeat", "table", "second"),
        entity("lev.annotations", "lev.json", "annot", annot),
        entity("mrk.table", "mrk.json", "table", "{}"),
    ];
    let prov = format!(
        r#"{{"schema":"prov/1","plan_sha256":"{}","entity":{{{}}}}}"#,
        sha(PLAN),
        entities.join(",")
    );
    let report = r#"{"schema":"run-report/2","steps":[{"instance":"ali","status":"ok"},{"instance":"mrk","status":"error","error_key":"err.cli.out"}]}"#;
    let mut files: Files = [
        ("plan.json", PLAN),
        ("prov.json", &prov),
        ("report.json", report),
        ("../samples.json", list),
        ("det.mzfeatf", "peaks"),
        ("ali.mzfeat", "first"),
        ("gap.mzfeat", "second"),
        ("lev.json", annot),
        ("mrk.json", "{}"),
    ]
    .iter()
    .map(|(n, b)| (n.to_string(), b.as_bytes().to_vec()))
    .collect();
    for (n, b) in more {
        files.retain(|f| f.0 != *n);
        files.push((n.to_string(), b.as_bytes().to_vec()));
    }
    files
}

/// Saves `files` with a table engine that notes what it is asked and answers `ATTRIB`, or a document that sets `dropped(request)` decisions aside.
fn saved(files: &Files, dropped: fn(&str) -> usize) -> (Result<Vec<u8>>, Vec<String>) {
    let list: Vec<(&str, &[u8])> = files.iter().map(|f| (f.0.as_str(), &f.1[..])).collect();
    let mut asked = Vec::new();
    let mut build = |table: &[u8], samples: Option<&str>, request: &str| {
        assert!(samples.is_some_and(|s| s.contains("samples/1")));
        asked.push(format!("{} {request}", String::from_utf8_lossy(table)));
        let notice = vec![r#"{"code":"decision.dropped"}"#; dropped(request)].join(",");
        Ok(ATTRIB.replacen('{', &format!(r#"{{"notices":[{notice}],"#), 1))
    };
    let out = folder::save(&mzlab_core::zip::pack(&list), &mut build);
    (out, asked)
}

#[test]
fn a_run_folder_gives_the_members_the_record_names_and_the_table_to_show() {
    let (zip, asked) = saved(&run(&[]), |_| 0);
    let got = read(&zip.unwrap()).unwrap();
    let paths: Vec<String> = got.parts.iter().map(Part::path).collect();
    let want = [
        "attrib/gap.json",
        "outputs/lev.json",
        "outputs/mrk.json",
        "plan.json",
        "prov.json",
        "report.json",
        "samples.json",
        "tables/ali.mzfeat",
        "tables/gap.mzfeat",
    ];
    assert_eq!(paths, want);
    assert_eq!(asked.len(), 1);
    assert!(asked[0].starts_with("second {") && asked[0].contains("annot/1"));
    let info = got.info(&[]);
    let end = r#""traces":"none","shown":"attrib/gap.json","problem":{"instance":"mrk","error_key":"err.cli.out"}}"#;
    assert!(info.trim_end().ends_with(end), "{info}");
    // a table with decisions of its own has its attribution too, without the names the run gave to the last one
    let own = [
        ("ali.attrib.json", "{}"),
        ("gap.tags.json", r#"{"schema":"tags/1"}"#),
        ("gap.hits.json", r#"{"format":"candidates/1"}"#),
    ];
    let (zip, asked) = saved(&run(&own), |_| 0);
    let got = read(&zip.unwrap()).unwrap();
    assert!(got.parts.iter().any(|p| p.path() == "attrib/ali.json"));
    for (role, name) in [("tags", "gap.tags.json"), ("hits", "gap.hits.json")] {
        assert!(got
            .parts
            .iter()
            .any(|p| p.path() == format!("{role}/gap.json")));
        assert!(folder::unfold(&got).unwrap().iter().any(|f| f.0 == name));
    }
    assert!(asked[0].starts_with("first {") && !asked[0].contains("annot/1"));
}

#[test]
fn the_molecule_of_the_run_goes_in_and_comes_back_beside_its_tables() {
    let molecule = r#"{"name":"Alpha","formula":"C2H6O","smiles":"CCO"}"#;
    let entity = format!(
        r#""entity":{{"file:parent.json":{{"label":"parent.json","sha256":"{}","type":"structure"}},"#,
        sha256_hex(molecule.as_bytes())
    );
    let mut files = run(&[("../parent.json", molecule)]);
    let prov = files.iter_mut().find(|f| f.0 == "prov.json").unwrap();
    prov.1 = String::from_utf8(prov.1.clone())
        .unwrap()
        .replacen(r#""entity":{"#, &entity, 1)
        .into_bytes();
    let zip = saved(&files, |_| 0).0.unwrap();
    let again = folder::unfold(&read(&zip).unwrap()).unwrap();
    let back = again.iter().find(|f| f.0 == "parent.json").unwrap();
    assert_eq!(back.1, molecule.as_bytes());
    assert_eq!(saved(&again, |_| 0).0.unwrap(), zip);
    // the molecule of another run does not go in
    files
        .iter_mut()
        .find(|f| f.0 == "../parent.json")
        .unwrap()
        .1 = b"{}".to_vec();
    let got = read(&saved(&files, |_| 0).0.unwrap()).unwrap();
    assert!(got.parts.iter().all(|p| p.name != "parent.json"));
}

#[test]
fn a_changed_file_and_samples_of_another_run_do_not_go_in() {
    let (zip, _) = saved(&run(&[("ali.mzfeat", "other")]), |_| 0);
    assert_eq!(key(zip), "err.pack.flowChanged");
    let mut files = run(&[]);
    files.retain(|f| f.0 != "prov.json");
    assert_eq!(key(saved(&files, |_| 0).0), "err.cli.file");
}

#[test]
fn decisions_made_without_the_names_of_the_run_are_kept() {
    let named = |r: &str| usize::from(r.contains("annot/1"));
    let (zip, asked) = saved(&run(&[("gap.attrib.json", "{}")]), named);
    assert_eq!(asked.len(), 2);
    let got = read(&zip.unwrap()).unwrap();
    let doc = got.parts.iter().find(|p| p.role == Role::Attrib).unwrap();
    assert!(!String::from_utf8_lossy(&doc.bytes).contains("decision.dropped"));
}

#[test]
fn a_package_gives_the_run_folder_back_and_the_names_of_the_run_stay_with_their_step() {
    let rivals = ATTRIB.replacen(
        '{',
        r#"{"evidence":[{"id":1,"rivals":[{"name":"Beta"}]}],"#,
        1,
    );
    for (doc, names) in [(ATTRIB, true), (&rivals, false)] {
        let got = read(&write(with(Role::Attrib, doc.as_bytes())).unwrap()).unwrap();
        let files = folder::unfold(&got).unwrap();
        let find = |n: &str| files.iter().find(|f| f.0 == n).map(|f| f.1.clone());
        assert_eq!(find("ali.mzfeat").unwrap(), [0, 1, 2, 255]);
        assert!(String::from_utf8(find("ali.attrib.json").unwrap())
            .unwrap()
            .contains("r1-2"));
        assert!(find("ali.tags.json").is_some() && find("samples.json").is_some());
        assert_eq!(find("ali.identities.json").is_some(), names);
    }
}

#[test]
fn grouped_stereoisomers_reference_scope_and_analyst_provenance_round_trip() {
    let candidates = concat!(
        r#"{"format":"candidates/1","step":"spectra.match@1","algorithm":"modified_cosine","hits":["#,
        r#"{"query":"1","id":"ACC-R","name":"Iso-R","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"C[C@H](O)C(=O)O","formula":"C6H12O3","score":0.91,"reference":{"id":"ACC-R","name":"Iso-R","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"C[C@H](O)C(=O)O","formula":"C6H12O3","adduct":"[M+H]+","connectivity_key":"ABCDEFGHIJKLMN"},"evidence_scope":{"supported_resolution":"connectivity","stereochemistry":"unconfirmed","basis":"exact_ms2","has_full_inchikey":true,"has_smiles":true}},"#,
        r#"{"query":"1","id":"ACC-S","name":"Iso-S","inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N","smiles":"C[C@@H](O)C(=O)O","formula":"C6H12O3","score":0.89,"reference":{"id":"ACC-S","name":"Iso-S","inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N","smiles":"C[C@@H](O)C(=O)O","formula":"C6H12O3","adduct":"[M+H]+","connectivity_key":"ABCDEFGHIJKLMN"},"evidence_scope":{"supported_resolution":"connectivity","stereochemistry":"unconfirmed","basis":"exact_ms2","has_full_inchikey":true,"has_smiles":true}},"#,
        r#"{"query":"2","id":"ACC-A","name":"Parent-Ref","inchikey":"OPQRSTUVWXYZAB-RRRRRRRRRR-N","smiles":"C[C@H](N)C(=O)O","formula":"C5H11NO2","score":0.78,"reference":{"id":"ACC-A","name":"Parent-Ref","inchikey":"OPQRSTUVWXYZAB-RRRRRRRRRR-N","smiles":"C[C@H](N)C(=O)O","formula":"C5H11NO2","adduct":"[M+H]+","connectivity_key":"OPQRSTUVWXYZAB"},"evidence_scope":{"supported_resolution":"analog","stereochemistry":"unconfirmed","basis":"analog_ms2","has_full_inchikey":true,"has_smiles":true}},"#,
        r#"{"query":"3","id":"ACC-X","name":"Bad-Key","inchikey":"ABCDEFGHIJKLMN-","smiles":"","formula":"C6H12O3","score":0.62,"reference":{"id":"ACC-X","name":"Bad-Key","inchikey":"ABCDEFGHIJKLMN-","smiles":"","formula":"C6H12O3","adduct":"[M+H]+","connectivity_key":null},"evidence_scope":{"supported_resolution":"candidate","stereochemistry":"unconfirmed","basis":"exact_ms2","has_full_inchikey":false,"has_smiles":false}}"#,
        r#"]}"#,
    );
    let libmatch = concat!(
        r#"{"schema":"libmatch/1","compounds":[{"inchikey14":"ABCDEFGHIJKLMN","name":"Iso-R","smiles":"","spectra":["#,
        r#"{"inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","name":"Iso-R","smiles":"C[C@H](O)C(=O)O"},"#,
        r#"{"inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N","name":"Iso-S","smiles":"C[C@@H](O)C(=O)O"}"#,
        r#"]}]}"#,
    );
    let mut ps = parts();
    ps.push(part(Role::Hits, "ali.json", candidates.as_bytes()));
    ps.push(part(Role::Output, "match.json", libmatch.as_bytes()));
    let zip = write(ps).unwrap();
    let reopened = read(&zip).unwrap();
    // Re-packing the reopened parts produces byte-identical package output.
    assert_eq!(write(reopened.parts.clone()).unwrap(), zip);

    let hits = reopened
        .parts
        .iter()
        .find(|p| p.path() == "hits/ali.json")
        .unwrap();
    assert_eq!(hits.bytes, candidates.as_bytes());
    let lm = reopened
        .parts
        .iter()
        .find(|p| p.path() == "outputs/match.json")
        .unwrap();
    assert_eq!(lm.bytes, libmatch.as_bytes());

    let files = folder::unfold(&reopened).unwrap();
    let find = |n: &str| files.iter().find(|f| f.0 == n).map(|f| f.1.as_slice());
    assert_eq!(find("ali.hits.json"), Some(candidates.as_bytes()));
    assert_eq!(find("match.json"), Some(libmatch.as_bytes()));

    let cands_csv = long::write(ATTRIB.as_bytes(), "candidates", false).unwrap();
    assert!(cands_csv.contains("Beta") && cands_csv.contains("-Gamma"));
    let decs_csv = long::write(ATTRIB.as_bytes(), "decisions", false).unwrap();
    assert!(decs_csv.contains("user") && decs_csv.contains("r1-2") && decs_csv.contains("e1"));
}
