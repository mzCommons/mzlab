//! `mzlab-cli msn rules`: a synthetic MassBank record through the command, the strata, the decoys and the sums. Synthetic spectra only.

use super::sum::summed;
use crate::execute;
use mzlab_core::json::parse;

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// A MassBank record of a synthetic acetanilide-like standard: the precursor and the loss of ketene.
fn registry(id: &str, instrument: &str, mode: &str, addotto: &str, smiles: &str) -> String {
    format!(
        "ACCESSION: {id}\nRECORD_TITLE: synthetic\nLICENSE: CC0\nCH$FORMULA: C8H9NO\nCH$SMILES: {smiles}\nAC$INSTRUMENT_TYPE: {instrument}\n\
         AC$MASS_SPECTROMETRY: MS_TYPE MS2\nAC$MASS_SPECTROMETRY: ION_MODE POSITIVE\nAC$MASS_SPECTROMETRY: FRAGMENTATION_MODE {mode}\n\
         AC$MASS_SPECTROMETRY: COLLISION_ENERGY 35 (nominal)\nMS$FOCUSED_ION: PRECURSOR_M/Z 136.0757\nMS$FOCUSED_ION: PRECURSOR_TYPE {addotto}\n\
         PK$PEAK: m/z int. rel.int.\n  94.0651 1000 999\n  136.0757 60 60\n//\n"
    )
}

fn write_outputs(name: &str, text: &str) -> String {
    let d = std::env::temp_dir().join(format!("mzlab_msn_rules_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(name);
    std::fs::write(&p, text).unwrap();
    p.to_str().unwrap().to_string()
}

fn rows(o: &crate::Outcome) -> Vec<mzlab_core::json::Value> {
    // the contract: `schema` is the first key and the document ends with exactly one newline (the `skipped` records included)
    assert!(o.stdout.starts_with(b"{\"schema\":\"msn-rules/1\","));
    assert!(o.stdout.ends_with(b"}\n") && !o.stdout.ends_with(b"\n\n"));
    let doc = parse(&o.stdout).unwrap();
    assert_eq!(doc.get("schema").and_then(|s| s.str()), Some("msn-rules/1"));
    doc.get("records").unwrap().arr().to_vec()
}

/// The record lines of a test as one `msn-rules/1` document.
fn doc(lines: &str) -> Vec<(String, String)> {
    let records: Vec<&str> = lines.lines().filter(|l| !l.is_empty()).collect();
    vec![(
        "test.json".to_string(),
        format!(
            "{{\"schema\":\"msn-rules/1\",\"records\":[{}]}}",
            records.join(",")
        ),
    )]
}

#[test]
fn a_record_gives_a_line_of_numbers_with_the_rule_that_explains_the_loss() {
    let f = write_outputs(
        "a.txt",
        &registry("SYN-A", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1"),
    );
    let o = run(&["msn", "rules", &f, "--rules"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let l = &rows(&o)[0];
    assert_eq!(l.get("layer").unwrap().str(), Some("hcd"));
    let v = l.get("v").unwrap();
    let n = |k: &str| v.get(k).unwrap().f64().unwrap();
    // one fragment peak (the precursor is not counted), explained by the sub-formula and by a rule of the structure
    assert_eq!((n("n"), n("a"), n("c")), (1.0, 1.0, 1.0));
    assert_eq!(n("ic"), 100.0);
    assert_eq!(
        v.get("r").unwrap().get("loss_c2h2o_acetyl").unwrap().f64(),
        Some(1.0)
    );
}

#[test]
fn the_stratum_comes_from_the_instrument_and_the_mode() {
    let cases = [
        ("LC-ESI-ITFT", "CID", "cid_trappola"),
        ("LC-ESI-ITFT", "HCD", "hcd"),
        ("LC-ESI-QTOF", "CID", "qtof"),
        ("LC-ESI-QQ", "CID", "fascio"),
    ];
    for (k, (strumento, modo, expected)) in cases.iter().enumerate() {
        let f = write_outputs(
            &format!("s{k}.txt"),
            &registry(
                &format!("SYN-S{k}"),
                strumento,
                modo,
                "[M+H]+",
                "CC(=O)Nc1ccccc1",
            ),
        );
        let l = rows(&run(&["msn", "rules", &f])).remove(0);
        assert_eq!(
            l.get("layer").unwrap().str(),
            Some(*expected),
            "{strumento} {modo}"
        );
        assert!(
            l.get("v").unwrap().get("c").is_none(),
            "without --rules only (a)"
        );
    }
}

#[test]
fn a_record_that_cannot_be_judged_says_why() {
    let without = registry("SYN-N", "LC-ESI-QFT", "HCD", "[M+H]+", "N/A");
    let aduct = registry(
        "SYN-D",
        "LC-ESI-QFT",
        "HCD",
        "[M+H-H2O]+",
        "CC(=O)Nc1ccccc1",
    );
    let mode = registry("SYN-M", "LC-ESI-QFT", "ETD", "[M+H]+", "CC(=O)Nc1ccccc1");
    for (t, reason) in [(without, "smiles"), (aduct, "ion"), (mode, "activation")] {
        let f = write_outputs("x.txt", &t);
        let l = rows(&run(&["msn", "rules", &f])).remove(0);
        assert_eq!(l.get("skipped").unwrap().str(), Some(reason));
    }
}

#[test]
fn the_decoys_explain_less_and_the_same_seed_gives_the_same_lines() {
    let a = write_outputs(
        "d1.txt",
        &registry("SYN-D1", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1"),
    );
    let b = write_outputs(
        "d2.txt",
        &registry("SYN-D2", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1O")
            .replace("C8H9NO", "C8H9NO2"),
    );
    let args = ["msn", "rules", &a, "--rules", "--decoy", "5"];
    let (x, y) = (run(&args), run(&args));
    assert_eq!(x.stdout, y.stdout);
    let l = &rows(&run(&["msn", "rules", &a, "--rules", "--decoy", "5"]))[0];
    // the losses shifted by 13.7 mDa fall out of every window: nothing is explained
    let dl = l.get("dl").unwrap();
    assert_eq!(dl.get("a").unwrap().f64(), Some(0.0));
    assert_eq!(dl.get("c").unwrap().f64(), Some(0.0));
    // a lone record has no other spectrum of its nominal precursor
    assert!(l.get("dp").is_none());
    // two records with the same nominal precursor but another structure give each other the spectrum
    let l2 = rows(&run(&["msn", "rules", &a, &b, "--rules", "--decoy", "5"]));
    assert!(l2.iter().all(|l| l.get("dp").is_some()));
    // the same compound at another energy (same neutral formula) is not a decoy
    let a2 = write_outputs(
        "d3.txt",
        &registry("SYN-D3", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1"),
    );
    let l3 = rows(&run(&["msn", "rules", &a, &a2, "--rules", "--decoy", "5"]));
    assert!(l3.iter().all(|l| l.get("dp").is_none()));
}

#[test]
fn a_nominal_mass_record_is_counted_apart() {
    let m = |a: f64| {
        format!("{{\"n\":2,\"it\":100,\"a\":1,\"ia\":{a},\"b\":0,\"ib\":0,\"c\":0,\"ic\":0,\"r\":{{}}}}")
    };
    let t = format!(
        "{{\"id\":\"N\",\"layer\":\"fascio\",\"pol\":1,\"v\":{}}}\n{{\"id\":\"H\",\"layer\":\"fascio\",\"pol\":1,\"v\":{}}}\n",
        m(20.0),
        m(90.0)
    );
    let s = parse(summed(&doc(&t)).unwrap().as_bytes()).unwrap();
    let st = &s.get("layers").unwrap().arr()[0];
    assert_eq!(st.get("nominal").unwrap().f64(), Some(1.0));
    assert_eq!(st.get("records").unwrap().f64(), Some(1.0));
}

#[test]
fn the_sum_applies_the_thresholds_of_the_protocol() {
    let m = |c: f64, r: &str| {
        format!("{{\"n\":2,\"it\":100,\"a\":2,\"ia\":100,\"b\":0,\"ib\":0,\"c\":1,\"ic\":{c},\"r\":{{{r}}}}}")
    };
    let mut t = String::new();
    // 25 records: the rule `loss_c2h2o_acetyl` fires in the true ones; the spectrum decoy explains nothing, the losses decoy fires it in 10 of them
    for k in 0..25 {
        let dl = if k < 10 {
            m(60.0, "\"loss_c2h2o_acetyl\":1")
        } else {
            m(0.0, "")
        };
        t += &format!(
            "{{\"id\":\"R{k}\",\"layer\":\"hcd\",\"pol\":1,\"v\":{},\"dp\":{},\"dl\":{dl}}}\n",
            m(80.0, "\"loss_c2h2o_acetyl\":1"),
            m(0.0, ""),
        );
    }
    t += "{\"id\":\"X\",\"skipped\":\"smiles\"}\n";
    let s = parse(summed(&doc(&t)).unwrap().as_bytes()).unwrap();
    assert_eq!(
        s.get("skipped").unwrap().get("smiles").unwrap().f64(),
        Some(1.0)
    );
    let st = &s.get("layers").unwrap().arr()[0];
    assert_eq!(st.get("records").unwrap().f64(), Some(25.0));
    assert_eq!(
        st.get("coverage").unwrap().get("c").unwrap().f64(),
        Some(0.8)
    );
    let dl = st.get("decoy").unwrap().get("dl").unwrap();
    assert_eq!(
        dl.get("difference").unwrap().f64(),
        Some(0.8 - 0.6 * 10.0 / 25.0)
    );
    // dp and dl are both far enough (0.8 and 0.56 above) from the true ones
    assert_eq!(st.get("coverage_threshold").unwrap().bool(), Some(true));
    let r = &st.get("rules").unwrap().arr()[0];
    assert_eq!(r.get("real").unwrap().f64(), Some(25.0));
    // 10 of 25 = 0.4 > 0.30 with 25 applications (at least 20): priority 3
    assert_eq!(r.get("rate").unwrap().f64(), Some(0.4));
    assert_eq!(r.get("outcome").unwrap().str(), Some("priority_3"));
}

#[test]
fn a_rule_with_fewer_than_twenty_applications_is_not_measured() {
    let m = "{\"n\":1,\"it\":10,\"a\":1,\"ia\":10,\"b\":0,\"ib\":0,\"c\":1,\"ic\":10,\"r\":{\"loss_c2h2o_acetyl\":1}}";
    let t =
        format!("{{\"id\":\"R\",\"layer\":\"cid_trappola\",\"pol\":-1,\"v\":{m},\"dl\":{m}}}\n");
    let s = parse(summed(&doc(&t)).unwrap().as_bytes()).unwrap();
    let st = &s.get("layers").unwrap().arr()[0];
    assert_eq!(
        st.get("rules").unwrap().arr()[0]
            .get("outcome")
            .unwrap()
            .str(),
        Some("not_measured")
    );
    assert_eq!(st.get("coverage_threshold").unwrap().bool(), Some(false));
}

/// The Italian flags and the subcommand `somma` are gone: usage errors (exit 2); the English ones work.
#[test]
fn the_italian_names_are_refused() {
    let f = write_outputs(
        "al.txt",
        &registry("SYN-AL", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1"),
    );
    let list = write_outputs("al.lst", &format!("{f}\n"));
    let lines = run(&["msn", "rules", &f, "--rules"]);
    let lf = write_outputs(
        "al.lines",
        &String::from_utf8(lines.stdout.clone()).unwrap(),
    );
    for ok in [
        vec!["msn", "rules", &f, "--rules"],
        vec!["msn", "rules", &f, "--activation", "cid"],
        vec!["msn", "rules", "--list", &list, "--rules"],
        vec!["msn", "rules", "sum", &lf],
    ] {
        let o = run(&ok);
        assert_eq!(o.code, 0, "{ok:?}: {}", o.stderr);
        assert!(!o.stdout.is_empty(), "{ok:?}");
    }
    for bad in [
        vec!["msn", "rules", &f, "--regole"],
        vec!["msn", "rules", &f, "--attivazione", "cid"],
        vec!["msn", "rules", "--lista", &list, "--rules"],
    ] {
        assert_eq!(run(&bad).code, 2, "{bad:?}");
    }
    // `somma` is no longer the sum command: it is read as an input path
    assert_ne!(
        run(&["msn", "rules", "somma", &lf]).stdout,
        run(&["msn", "rules", "sum", &lf]).stdout
    );
    let h = String::from_utf8(run(&["msn", "rules", "--help"]).stdout).unwrap();
    assert!(h.contains("--activation A") && h.contains("msn rules sum"));
    assert!(!h.contains("old names still accepted"));
}

/// A file that is not an `msn-rules/1` document (not JSON, or JSON of another schema) is one input error that names the file (exit 4).
#[test]
fn the_sum_names_the_file_that_is_not_a_rules_document() {
    for (name, text) in [
        ("not-json.txt", "records\n"),
        (
            "other.json",
            "{\"schema\":\"msn-summary/1\",\"records\":[]}",
        ),
    ] {
        let f = write_outputs(name, text);
        let o = run(&["msn", "rules", "sum", &f]);
        assert_eq!(o.code, 4, "{name}: {}", o.stderr);
        let e = parse(&o.stdout).unwrap();
        assert_eq!(e.get("schema").and_then(|x| x.str()), Some("error/1"));
        assert_eq!(
            e.get("error_key").and_then(|x| x.str()),
            Some("err.msn.rules.document"),
            "{name}"
        );
        assert_eq!(
            e.get("params")
                .and_then(|p| p.get("path"))
                .and_then(|x| x.str()),
            Some(f.as_str())
        );
        assert!(o.stderr.contains(&f), "{}", o.stderr);
    }
}

#[test]
fn groups_gives_the_rules_of_each_loss_with_what_the_structure_says() {
    let f = write_outputs(
        "g.txt",
        &registry("SYN-G", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1"),
    );
    let o = run(&["msn", "rules", &f, "--groups"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let g = rows(&o)[0]
        .get("groups")
        .unwrap()
        .get("arcs")
        .unwrap()
        .arr()
        .to_vec();
    // one fragment, the loss of ketene: a cited rule names it, the structure holds its groups, no other ion points to them
    assert_eq!(g.len(), 1, "{}", String::from_utf8_lossy(&o.stdout));
    let rule = &g[0].get("rules").unwrap().arr()[0];
    assert_eq!(rule.get("id").unwrap().str(), Some("loss_c2h2o_acetyl"));
    assert_eq!(rule.get("s").unwrap().str(), Some("c"));
    let groups = g[0].get("groups").unwrap().arr();
    assert!(groups
        .iter()
        .any(|x| x.get("g").unwrap().str() == Some("amide")
            && x.get("in").unwrap().bool() == Some(true)
            && x.get("k").unwrap().f64() == Some(0.0)));
    // without the flag the line keeps its keys
    let o = run(&["msn", "rules", &f]);
    assert!(rows(&o)[0].get("groups").is_none());
}

/// One `--smiles` would replace the structure of every record, and a mistyped activation would skip them all.
#[test]
fn a_structure_for_many_records_and_an_unknown_activation_are_refused() {
    let t = registry("SYN-B", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1");
    let (f, g) = (write_outputs("b1.txt", &t), write_outputs("b2.txt", &t));
    let two = run(&["msn", "rules", &f, &g, "--smiles", "CCCCCCCC"]);
    assert_eq!(two.code, 2, "{}", two.stderr);
    assert!(two.stderr.contains("one record"), "{}", two.stderr);
    assert!(!String::from_utf8_lossy(&two.stdout).contains("msn-rules/1"));
    let one = run(&["msn", "rules", &f, "--smiles", "CCCCCCCC"]);
    assert_eq!(one.code, 0, "{}", one.stderr);
    let typo = run(&["msn", "rules", &f, "--activation", "hdc"]);
    assert_eq!(typo.code, 2, "{}", typo.stderr);
    assert!(typo.stderr.contains("cid or hcd"), "{}", typo.stderr);
}

/// Every spectrum of a library file has its own line, each with its own text; one the command cannot judge is listed too.
#[test]
fn a_file_with_several_records_gives_a_line_for_each() {
    let msp = |name: &str, smiles: &str| {
        format!(
            "Name: {name}\nFormula: C8H9NO\nPrecursor_type: [M+H]+\nPrecursorMZ: 136.0757\nIon_mode: P\nInstrument_type: LC-ESI-QFT\n\
             {smiles}Num Peaks: 2\n94.0651 999\n136.0757 300\n"
        )
    };
    let own = "SMILES: CC(=O)Nc1ccccc1\n";
    // a blank line after the first record, only the next `Name:` after the second
    let text = msp("a", own) + "\n" + &msp("b", "SMILES: CCCCCCCC\n") + &msp("c", "");
    let f = write_outputs("three.msp", &text);
    let o = run(&["msn", "rules", &f, "--activation", "hcd", "--rules"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let l = rows(&o);
    let text_of = |i: usize, k: &str| l[i].get(k).and_then(|v| v.str()).map(String::from);
    let explained = |i: usize| l[i].get("v").unwrap().get("c").unwrap().f64().unwrap();
    assert_eq!(l.len(), 3);
    assert_eq!(text_of(0, "id").as_deref(), Some("three.msp#1"));
    assert_eq!(text_of(1, "id").as_deref(), Some("three.msp#2"));
    assert_eq!((explained(0), explained(1)), (1.0, 0.0));
    assert!(text_of(2, "id").unwrap().ends_with("three.msp#3"));
    assert_eq!(text_of(2, "skipped").as_deref(), Some("smiles"));
    // MassBank records one after the other: each keeps its own mode and accession
    let two = registry("SYN-1", "LC-ESI-QFT", "HCD", "[M+H]+", "CC(=O)Nc1ccccc1")
        + &registry("SYN-2", "LC-ESI-QFT", "ETD", "[M+H]+", "CC(=O)Nc1ccccc1");
    let g = write_outputs("two.txt", &two);
    let l = rows(&run(&["msn", "rules", &g]));
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].get("id").and_then(|v| v.str()), Some("SYN-1"));
    assert_eq!(
        l[1].get("skipped").and_then(|v| v.str()),
        Some("activation")
    );
    // one --smiles cannot stand for the structures of a file with several records
    assert_eq!(run(&["msn", "rules", &g, "--smiles", "CCO"]).code, 2);
}

#[test]
fn the_records_of_a_long_file_are_listed_in_file_order() {
    let one = "Name: x\nFormula: C8H9NO\nPrecursor_type: [M+H]+\nPrecursorMZ: 136.0757\nIon_mode: P\nInstrument_type: LC-ESI-QFT\n\
               SMILES: CC(=O)Nc1ccccc1\nNum Peaks: 1\n94.0651 999\n\n";
    let f = write_outputs("long.msp", &one.repeat(11));
    let l = rows(&run(&["msn", "rules", &f, "--activation", "hcd"]));
    let ids: Vec<&str> = l
        .iter()
        .filter_map(|r| r.get("id").and_then(|v| v.str()))
        .collect();
    let want: Vec<String> = (1..=11).map(|k| format!("long.msp#{k}")).collect();
    assert_eq!(ids, want);
}
