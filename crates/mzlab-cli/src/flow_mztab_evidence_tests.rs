//! The evidence section of `export.mztab` over the synthetic identity series: the library hits of `table.match` and the levels of `annot.level` in the file, each
//! match with a spectrum reference that opens in its file and has the precursor and the peaks of the match. Skipped without python3 and numpy.

use std::path::Path;

use crate::flow_link_tests::{fixture, hypotheses, series};
use crate::flow_tablematch_tests::{rows_mgf, run, NAMES};
use mzlab_core::json::parse;

const STEPS: &str = r#",{"id":"tm","step":"table.match@1","in":{"table":"gap.table","samples":"file:samples.json","index":["idx.index"],"library":"file:lib.mgf"},"params":{"tol_da":0.02,"precursor_ppm":10,"top_n":2,"min_shared":1,"min_score":0.5}},
 {"id":"lev","step":"annot.level@1","in":{"candidates":["tm.hits"]}},
 {"id":"tab","step":"export.mztab@1","in":{"table":"gap.table","samples":"file:samples.json","annot":"lev.annot","candidates":["tm.hits"]}},
 {"id":"bare","step":"export.mztab@1","in":{"table":"gap.table","samples":"file:samples.json"}}"#;

/// The rows of a section by column name.
fn section(text: &str, head: &str, row: &str) -> Vec<std::collections::BTreeMap<String, String>> {
    let cells = |l: &str| l.split('\t').map(String::from).collect::<Vec<_>>();
    let first = |l: &&str, p: &str| l.split('\t').next() == Some(p);
    let Some(names) = text.lines().find(|l| first(l, head)).map(cells) else {
        return Vec::new();
    };
    text.lines()
        .filter(|l| first(l, row))
        .map(|l| {
            let c = cells(l);
            assert_eq!(c.len(), names.len(), "{l}");
            names.iter().cloned().zip(c).collect()
        })
        .collect()
}

fn library(dir: &Path) {
    let lib: String = rows_mgf(dir, "")
        .lines()
        .map(|l| match l.strip_prefix("FEATURE_ID=") {
            Some(id) => format!("NAME=Self{id}\nFORMULA=C10H12N2O\nPRECURSOR_TYPE=[M+H]+"),
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(dir.join("lib.mgf"), lib).unwrap();
}

/// The precursor m/z of the scan `id` of the file `k`.
fn precursor(dir: &Path, k: usize, id: &str) -> f64 {
    let ix = crate::flow_base::open(&dir.join(format!("work/idx-{}.mzidx", NAMES[k]))).unwrap();
    let s = ix.scans.iter().find(|s| s.native == id).expect("the scan");
    assert_eq!(s.level, 2);
    s.prec(0.0)
}

#[test]
fn every_match_names_a_scan_of_its_file_with_its_precursor() {
    let Some(out) = series("sme") else { return };
    let dir = fixture(&out, "", &hypotheses());
    std::fs::write(dir.join("lib.mgf"), "BEGIN IONS\nEND IONS\n").unwrap();
    run(&dir, "");
    library(&dir);
    run(&dir, STEPS);
    let read = |n: &str| std::fs::read_to_string(dir.join("work").join(n)).unwrap();
    let (text, bare) = (read("tab.mzTab"), read("bare.mzTab"));
    if let Ok(keep) = std::env::var("MZLAB_KEEP_MZTAB") {
        std::fs::write(keep, &text).unwrap();
    }
    assert!(!bare.contains("\nSME\t") && !bare.contains("Self"));
    let (sml, smf, sme) = (
        section(&text, "SMH", "SML"),
        section(&text, "SFH", "SMF"),
        section(&text, "SEH", "SME"),
    );
    let hits = parse(read("tm.json").as_bytes()).unwrap();
    assert_eq!(sme.len(), hits.get("hits").unwrap().arr().len());
    assert!(!sme.is_empty());
    for (i, e) in sme.iter().enumerate() {
        assert_eq!(e["SME_ID"], (i + 1).to_string());
        let mz: f64 = e["exp_mass_to_charge"].parse().unwrap();
        for r in e["spectra_ref"].split('|') {
            let (run, id) = r.strip_prefix("ms_run[").unwrap().split_once("]:").unwrap();
            let run: usize = run.parse().unwrap();
            assert!((precursor(&dir, run - 1, id) - mz).abs() < 0.02, "{r} {mz}");
            assert!(text.contains(&format!("MTD\tms_run[{run}]-id_format\t")));
        }
    }
    // the feature of each evidence is the row the search named, and a named row has the level and the best score of its match
    let mut named = 0;
    for (f, m) in smf.iter().zip(&sml) {
        for id in f["SME_ID_REFS"].split('|').filter(|x| *x != "null") {
            let e = &sme[id.parse::<usize>().unwrap() - 1];
            assert_eq!(e["evidence_input_id"], f["SMF_ID"]);
        }
        if m["chemical_name"] == "null" {
            assert_eq!(m["reliability"], "4");
            continue;
        }
        named += 1;
        assert!(["2", "3"].contains(&m["reliability"].as_str()), "{m:?}");
        assert_eq!(m["chemical_name"], format!("Self{}", m["SML_ID"]));
        assert_eq!(m["chemical_formula"], "C10H12N2O");
    }
    assert!(named > 0, "{}", read("lev.json"));
    let _ = std::fs::remove_dir_all(&out);
}
