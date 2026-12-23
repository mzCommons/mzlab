//! Plans of `spectra.match` beyond the first algorithms (unit-resolution window, decoys on an `.mzlib`, name filter) on the synthetic fixtures of `flow_ident_tests`.

use crate::flow_ident_tests::{fixture, hits, mix_fixture, plan, run};

/// Unit-resolution query: the precursor is 0.3 Da off the library one, so the ppm window finds nothing and `precursor_da` finds Alpha, with the error in ppm.
#[test]
fn precursor_da_matches_a_unit_resolution_query() {
    let dir = fixture("lr");
    let mgf = std::fs::read_to_string(dir.join("q.mgf")).unwrap();
    std::fs::write(
        dir.join("q.mgf"),
        mgf.replace("PEPMASS=300.1235", "PEPMASS=300.4"),
    )
    .unwrap();
    for alg in ["spectral_entropy", "cosine"] {
        run(&dir, alg, r#"{"tol_da":0.5}"#);
        assert!(!hits(&dir).get("hits").unwrap().arr().iter().any(|x| x
            .get("query")
            .unwrap()
            .str()
            == Some("q0")));
        run(&dir, alg, r#"{"tol_da":0.5,"precursor_da":0.5}"#);
        let h = hits(&dir);
        let best = h
            .get("hits")
            .unwrap()
            .arr()
            .iter()
            .find(|x| x.get("query").unwrap().str() == Some("q0"))
            .unwrap();
        assert_eq!(best.get("name").unwrap().str(), Some("Alpha"), "{alg}");
        let ppm = best.get("mass_ppm").unwrap().f64().unwrap();
        assert!(
            (ppm - (300.4 - 300.1234) / 300.1234 * 1e6).abs() < 1.0,
            "{alg} {ppm}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A query that carries the note of the unit-resolution MGF takes the Da windows (fragment 0.5, precursor 0.7) when the plan writes none; the same query without the note keeps ppm.
#[test]
fn a_unit_resolution_query_follows_its_resolution_by_default() {
    let dir = fixture("lrdef");
    let mgf = std::fs::read_to_string(dir.join("q.mgf"))
        .unwrap()
        .replace("PEPMASS=300.1235", "PEPMASS=300.4");
    let found = |dir: &std::path::Path| {
        hits(dir).get("hits").unwrap().arr().iter().any(|x| {
            x.get("query").unwrap().str() == Some("q0")
                && x.get("name").unwrap().str() == Some("Alpha")
        })
    };
    std::fs::write(dir.join("q.mgf"), &mgf).unwrap();
    run(&dir, "spectral_entropy", "{}");
    assert!(!found(&dir), "no note: the 10 ppm window stays");
    std::fs::write(
        dir.join("q.mgf"),
        format!("# unit resolution, tolerance 0.5 Da\n{mgf}"),
    )
    .unwrap();
    run(&dir, "spectral_entropy", "{}");
    assert!(found(&dir), "the note: 0.7 Da around the precursor");
    run(&dir, "spectral_entropy", r#"{"precursor_da":0.1}"#);
    assert!(!found(&dir), "a window the plan writes is kept");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `.mzlib` library takes decoys too: it is read back to spectra, so the q-values exist and no decoy is listed.
#[test]
fn decoys_work_on_an_mzlib_library() {
    use mzlab_lib::build::{build_in_memory, BuildOpts};
    let dir = mix_fixture("mzlib");
    let msp = std::fs::read(dir.join("lib.msp")).unwrap();
    let targets = crate::flow_match::read_spectra(("lib.msp", &msp)).unwrap();
    std::fs::write(
        dir.join("lib.mzlib"),
        build_in_memory(&targets, BuildOpts::default()).unwrap().0,
    )
    .unwrap();
    let on = |lib: &str| {
        let p = plan("spectral_entropy", r#"{"decoys":"spectrum"}"#).replace("lib.msp", lib);
        crate::flow::run_plan(p.as_bytes(), &dir, &dir.join("work"), 1, None).unwrap();
        std::fs::read_to_string(dir.join("work/m.json")).unwrap()
    };
    let (text, packed) = (on("lib.msp"), on("lib.mzlib"));
    assert!(
        packed.contains("\"fdr_note\"") && packed.contains("\"decoy_q\":0"),
        "{}",
        &packed[..300.min(packed.len())]
    );
    assert!(!packed.contains("DECOY:"));
    // same library, same decoys: the same candidates (scores may differ in the last digits by the quantisation of the file)
    assert_eq!(
        text.matches("\"query\":").count(),
        packed.matches("\"query\":").count()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `name_contains` keeps only the library entries whose name has the text, in any case.
#[test]
fn name_contains_filters_the_candidates() {
    let dir = fixture("name");
    run(
        &dir,
        "cosine",
        r#"{"precursor_da":150,"tol_da":0.5,"top_n":10}"#,
    );
    let names = |h: &mzlab_core::json::Value| -> Vec<String> {
        h.get("hits")
            .unwrap()
            .arr()
            .iter()
            .map(|x| x.get("name").unwrap().str().unwrap().to_string())
            .collect()
    };
    assert!(names(&hits(&dir)).len() > 1);
    run(
        &dir,
        "cosine",
        r#"{"precursor_da":150,"tol_da":0.5,"top_n":10,"name_contains":"ALPH"}"#,
    );
    let only = names(&hits(&dir));
    assert!(
        !only.is_empty() && only.iter().all(|n| n == "Alpha"),
        "{only:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `adduct_contains`, `instrument_contains` and `ce_contains` keep only the library entries whose field has the text, in any case; they combine with each other.
#[test]
fn metadata_filters_keep_the_matching_entries() {
    let dir = fixture("meta");
    let msp = std::fs::read_to_string(dir.join("lib.msp")).unwrap();
    // Alpha gets an instrument and a collision energy, Beta another adduct, instrument and energy
    let (alpha, rest) = msp.split_once("Name: Beta\n").unwrap();
    let alpha = alpha.replace(
        "Name: Alpha\n",
        "Name: Alpha\nInstrument_type: Orbitrap\nCollision_energy: 30 HCD\n",
    );
    let rest = rest.replacen(
        "Precursor_type: [M+H]+",
        "Precursor_type: [M+Na]+\nInstrument_type: QTOF\nCollision_energy: 20",
        1,
    );
    let msp = format!("{alpha}Name: Beta\n{rest}");
    std::fs::write(dir.join("lib.msp"), msp).unwrap();
    let names = |extra: &str| -> Vec<String> {
        let p = format!(r#"{{"precursor_da":150,"tol_da":0.5,"top_n":10{extra}}}"#);
        run(&dir, "cosine", &p);
        let mut n: Vec<String> = hits(&dir)
            .get("hits")
            .unwrap()
            .arr()
            .iter()
            .map(|x| x.get("name").unwrap().str().unwrap().to_string())
            .collect();
        n.sort();
        n.dedup();
        n
    };
    assert!(names("").len() >= 3);
    assert_eq!(names(r#","adduct_contains":"[m+NA]""#), ["Beta"]);
    assert_eq!(names(r#","instrument_contains":"orbi""#), ["Alpha"]);
    assert_eq!(names(r#","ce_contains":"HCD""#), ["Alpha"]);
    assert!(names(r#","instrument_contains":"orbi","adduct_contains":"na""#).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `rt_tol` drops the library entries whose retention time is farther than the tolerance from the query's; entries without one stay, and `rt_delta_min` is written when both are known.
#[test]
fn rt_tol_excludes_entries_by_retention_time() {
    let dir = fixture("rt");
    let msp = std::fs::read_to_string(dir.join("lib.msp")).unwrap();
    let msp = msp
        .replace("Name: Alpha\n", "Name: Alpha\nRT: 5.0\n")
        .replace("Name: Beta\n", "Name: Beta\nRT: 9.0\n");
    std::fs::write(dir.join("lib.msp"), msp).unwrap();
    let mgf = std::fs::read_to_string(dir.join("q.mgf")).unwrap();
    std::fs::write(
        dir.join("q.mgf"),
        mgf.replacen("BEGIN IONS\n", "BEGIN IONS\nRTINSECONDS=306\n", 1),
    )
    .unwrap();
    let run_rt = |extra: &str| {
        run(
            &dir,
            "cosine",
            &format!(r#"{{"precursor_da":150,"tol_da":0.5,"top_n":10{extra}}}"#),
        );
        let h = hits(&dir);
        let mut v: Vec<(String, Option<f64>)> = h
            .get("hits")
            .unwrap()
            .arr()
            .iter()
            .filter(|x| x.get("query").unwrap().str() == Some("q0"))
            .map(|x| {
                (
                    x.get("name").unwrap().str().unwrap().to_string(),
                    x.get("rt_delta_min").and_then(|d| d.f64()),
                )
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    let off = run_rt("");
    assert_eq!(off.len(), 3);
    assert!(off
        .iter()
        .any(|(n, d)| n == "Beta" && d.is_some_and(|d| (d + 3.9).abs() < 1e-9)));
    let on = run_rt(r#","rt_tol":0.5"#);
    let names: Vec<&str> = on.iter().map(|(n, _)| n.as_str()).collect();
    // Alpha is 0.1 min away, Beta 3.9 min away, Gamma has no retention time
    assert_eq!(names, ["Alpha", "Gamma"], "{on:?}");
    assert!(
        (on[0].1.unwrap() - 0.1).abs() < 1e-9 && on[1].1.is_none(),
        "{on:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `matched_peaks` lists the pairs behind each score: as many as `shared`, within the fragment tolerance (or the precursor shift for the shifted ones), by query m/z.
#[test]
fn matched_peaks_list_the_pairs_behind_the_score() {
    let dir = fixture("peaks");
    for alg in ["spectral_entropy", "cosine", "modified_cosine"] {
        run(
            &dir,
            alg,
            r#"{"precursor_da":150,"tol_da":0.5,"top_n":10,"matched_peaks":true}"#,
        );
        let h = hits(&dir);
        let all = h.get("hits").unwrap().arr();
        assert!(!all.is_empty(), "{alg}");
        for x in all {
            let peaks = x.get("matched_peaks").unwrap().arr();
            assert_eq!(
                peaks.len() as i64,
                x.get("shared").unwrap().f64().unwrap() as i64,
                "{alg}"
            );
            let mut last = f64::MIN;
            for p in peaks {
                let (q, l) = (
                    p.get("query_mz").unwrap().f64().unwrap(),
                    p.get("library_mz").unwrap().f64().unwrap(),
                );
                let shifted = p.get("shifted").unwrap().bool().unwrap();
                // unshifted pairs sit within the tolerance; a shifted one is the same fragment moved by the precursor difference
                assert!(shifted || (q - l).abs() <= 0.5 + 1e-6, "{alg} {q} {l}");
                assert!(q >= last, "{alg} not by query m/z");
                last = q;
            }
        }
    }
    run(&dir, "cosine", r#"{"precursor_da":150,"tol_da":0.5}"#);
    assert!(hits(&dir)
        .get("hits")
        .unwrap()
        .arr()
        .iter()
        .all(|x| x.get("matched_peaks").is_none()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tree`: a graph `msn-graph/1` against an `msn-lib/1` library gives the `msn-search/1` text of `mzlab-cli msn lib search`, byte for byte.
#[test]
fn tree_writes_the_search_of_the_msn_library() {
    let dir = std::env::temp_dir().join(format!("mzlab_match_tree_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mzml = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/ref/msntree_rotta/msn.mzML");
    let cli = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let (lib, graph) = (dir.join("lib.json"), dir.join("g.json"));
    let (l, f) = (lib.to_str().unwrap(), mzml.to_str().unwrap());
    let ion = ["--formula", "C14H15N3O5+"];
    let add = ["msn", "lib", "add", l, f, "--id", "STD-1"];
    assert_eq!(cli(&[&add[..], &ion[..]].concat()).code, 0);
    let g = cli(&[&["msn", "graph", f][..], &ion[..]].concat());
    std::fs::write(&graph, &g.stdout).unwrap();
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let direct = cli(&["msn", "lib", "search", l, graph.to_str().unwrap()]);
    let p = r#"{"format":"mzflow/2","inputs":[{"name":"g.json","type":"report"},{"name":"lib.json","type":"library"}],"steps":[
        {"id":"m","step":"spectra.match@1","in":{"query":"file:g.json","library":"file:lib.json"},"algorithm":"tree","params":{"precursor_ppm":10,"tol_da":0.01,"top_n":10}}]}"#;
    let (run, prov) =
        crate::flow::run_plan(p.as_bytes(), &dir, &dir.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let made = std::fs::read(dir.join("work/m.json")).unwrap();
    assert_eq!(made, direct.stdout);
    assert!(String::from_utf8(made)
        .unwrap()
        .contains("\"id\":\"STD-1\""));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `tol_da` of 0 is the same window for `tree` as for the other algorithms on a query that is not unit resolution (the help of the parameter names one number).
#[test]
fn a_window_of_zero_is_one_number_for_every_algorithm() {
    assert_eq!(
        mzlab_core::msngraph::STEP_TOL_DA,
        mzlab_lib::flowmatch::resolution::HR_FRAG_DA
    );
}

/// `tree_output=candidates` writes the `candidates/1` of the other algorithms; `name_contains` and `precursor_da` apply to the tree too.
#[test]
fn tree_candidates_carry_the_scores_apart_and_obey_the_filters() {
    let dir = std::env::temp_dir().join(format!("mzlab_match_tree_c_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let mzml = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/ref/msntree_rotta/msn.mzML");
    let cli = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let (lib, graph) = (dir.join("lib.json"), dir.join("g.json"));
    let (l, f) = (lib.to_str().unwrap(), mzml.to_str().unwrap());
    let ion = ["--formula", "C14H15N3O5+"];
    let add = ["msn", "lib", "add", l, f, "--id", "STD-1"];
    assert_eq!(cli(&[&add[..], &ion[..]].concat()).code, 0);
    std::fs::write(
        &graph,
        &cli(&[&["msn", "graph", f][..], &ion[..]].concat()).stdout,
    )
    .unwrap();
    let run = |params: &str| {
        let p = format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"g.json","type":"report"}},{{"name":"lib.json","type":"library"}}],"steps":[
            {{"id":"m","step":"spectra.match@1","in":{{"query":"file:g.json","library":"file:lib.json"}},"algorithm":"tree","params":{params}}}]}}"#
        );
        let (_, prov) =
            crate::flow::run_plan(p.as_bytes(), &dir, &dir.join("work"), 1, None).unwrap();
        assert!(!prov.contains("\"error\""), "{prov}");
        std::fs::read_to_string(dir.join("work/m.json")).unwrap()
    };
    let out = run(r#"{"tree_output":"candidates","tol_da":0.01}"#);
    assert!(out.starts_with("{\"format\":\"candidates/1\""), "{out}");
    assert!(
        out.contains("\"id\":\"STD-1\"") && out.contains("\"tree\":{\"ion\""),
        "{out}"
    );
    assert!(out.contains("\"algorithm\":\"tree\""), "{out}");
    // a name that no entry has leaves no hit
    assert!(run(r#"{"tree_output":"candidates","name_contains":"zzz"}"#).contains("\"hits\":[]"));
    assert!(run(r#"{"tree_output":"candidates","name_contains":"std-1"}"#).contains("STD-1"));
    // the entry is the unknown itself, so a window in Da cannot drop it: the window echoed by msn-search/1 shows the conversion
    let narrow = run(r#"{"precursor_da":0.5}"#);
    assert!(
        narrow.contains("STD-1") && !narrow.contains("\"precursor_ppm\":10,"),
        "{narrow}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tol_ppm` replaces `tol_da`: q0 is within 13 ppm of Alpha on every fragment, so 30 ppm gives the score of the Da window and 1 ppm pairs nothing.
#[test]
fn tol_ppm_replaces_the_fragment_window_in_da() {
    let dir = fixture("ppm");
    let score = |params: &str| -> Option<(f64, usize)> {
        run(&dir, "spectral_entropy", params);
        let h = hits(&dir);

        h.get("hits")
            .unwrap()
            .arr()
            .iter()
            .find(|x| x.get("query").unwrap().str() == Some("q0"))
            .map(|b| {
                assert_eq!(b.get("name").unwrap().str(), Some("Alpha"));
                (
                    b.get("score").unwrap().f64().unwrap(),
                    b.get("shared").unwrap().f64().unwrap() as usize,
                )
            })
    };
    let da = score(r#"{"tol_da":0.01}"#).unwrap();
    assert_eq!(score(r#"{"tol_da":0.01,"tol_ppm":30}"#), Some(da));
    // tol_da is ignored once tol_ppm is set
    assert_eq!(score(r#"{"tol_da":0.0001,"tol_ppm":30}"#), Some(da));
    assert_eq!(score(r#"{"tol_da":0.01,"tol_ppm":1}"#), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// With a ppm fragment tolerance the modified cosine pairs the peaks in ppm, so the list of `matched_peaks` is the one `shared` counts (it was paired in Da, with `tol_da`).
#[test]
fn modified_cosine_lists_the_pairs_of_the_ppm_tolerance() {
    let dir = fixture("peaks_ppm");
    // the query peaks are 1-2 mDa off the library ones: inside 50 ppm, outside 0.5 mDa
    run(
        &dir,
        "modified_cosine",
        r#"{"precursor_da":150,"tol_da":0.0005,"tol_ppm":50,"top_n":10,"matched_peaks":true}"#,
    );
    let h = hits(&dir);
    let alpha = h
        .get("hits")
        .unwrap()
        .arr()
        .iter()
        .find(|x| x.get("name").unwrap().str() == Some("Alpha"))
        .unwrap();
    assert_eq!(alpha.get("shared").unwrap().f64(), Some(5.0));
    assert_eq!(alpha.get("matched_peaks").unwrap().arr().len(), 5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The q-value is read on the window of the candidates: a query inside `exact_ppm` but outside `precursor_ppm` still gets the q-value of its best candidate.
#[test]
fn the_q_value_follows_the_exact_window_of_the_modified_cosine() {
    let dir = fixture("fdr_exact");
    let mgf = std::fs::read_to_string(dir.join("q.mgf")).unwrap();
    // 30 ppm from Alpha
    std::fs::write(
        dir.join("q.mgf"),
        mgf.replace("PEPMASS=300.1235", "PEPMASS=300.1324"),
    )
    .unwrap();
    run(
        &dir,
        "modified_cosine",
        r#"{"tol_da":0.5,"decoys":"spectrum","top_n":10,"exact_ppm":50}"#,
    );
    let h = hits(&dir);
    let alpha = h
        .get("hits")
        .unwrap()
        .arr()
        .iter()
        .find(|x| {
            x.get("query").unwrap().str() == Some("q0")
                && x.get("name").unwrap().str() == Some("Alpha")
        })
        .unwrap();
    assert!(alpha.get("decoy_q").unwrap().f64().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `spectra.match` takes several library files as one set (FLOW-LIBSET): an entry held by two files is one candidate that names the other file in `also_in`, an empty
/// file changes nothing, and a corrupt `.mzlib` stops the step with a library error instead of dropping the file in silence.
#[test]
fn spectra_match_searches_several_libraries_as_one_set() {
    let dir = fixture("set");
    let alpha = "Name: Alpha\nPrecursorMZ: 300.1234\nPrecursor_type: [M+H]+\nIon_mode: Positive\nFormula: C10H10O\nNum Peaks: 5\n100.05 400\n120.08 1000\n150.1 700\n180.12 300\n210.15 500\n\n";
    std::fs::write(dir.join("lib2.msp"), alpha).unwrap();
    std::fs::write(dir.join("empty.msp"), "").unwrap();
    std::fs::write(dir.join("bad.mzlib"), b"MZLBnot a library").unwrap();
    let run_with = |libs: &str, extra: &str| {
        let plan = format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"q.mgf","type":"spectra"}},{{"name":"lib.msp","type":"library"}},{{"name":"lib2.msp","type":"library"}},{{"name":"empty.msp","type":"library"}},{{"name":"bad.mzlib","type":"library"}}],"steps":[
            {{"id":"m","step":"spectra.match@1","in":{{"query":"file:q.mgf","library":[{libs}]}},"algorithm":"spectral_entropy","params":{{{extra}}}}}]}}"#
        );
        crate::flow::run_plan(plan.as_bytes(), &dir, &dir.join("work"), 1, None)
    };
    let alpha_of = |dir: &std::path::Path| {
        let h = crate::flow_ident_tests::hits(dir);
        h.get("hits")
            .unwrap()
            .arr()
            .iter()
            .find(|x| x.get("query").and_then(|q| q.str()) == Some("q0"))
            .cloned()
            .unwrap()
    };
    run_with(r#""file:lib.msp""#, "").unwrap();
    let one = alpha_of(&dir);
    assert!(one.get("also_in").is_none());
    for (libs, first, second) in [
        (r#""file:lib.msp","file:lib2.msp""#, "lib.msp", "lib2.msp"),
        (r#""file:lib2.msp","file:lib.msp""#, "lib2.msp", "lib.msp"),
    ] {
        run_with(libs, "").unwrap();
        let h = alpha_of(&dir);
        assert_eq!(h.get("name").unwrap().str(), Some("Alpha"), "{libs}");
        assert_eq!(h.get("library_file").and_then(|x| x.str()), Some(first));
        let also: Vec<_> = h
            .get("also_in")
            .unwrap()
            .arr()
            .iter()
            .filter_map(|x| x.str())
            .collect();
        assert_eq!(also, [second], "{libs}");
        assert_eq!(
            h.get("score").unwrap().f64(),
            one.get("score").unwrap().f64()
        );
    }
    run_with(r#""file:lib.msp","file:empty.msp""#, "").unwrap();
    assert_eq!(
        alpha_of(&dir).get("score").unwrap().f64(),
        one.get("score").unwrap().f64()
    );
    let bad = run_with(r#""file:lib.msp","file:bad.mzlib""#, "");
    // the corrupt file is named in the error of the step: the other libraries are not searched alone in its place
    assert!(bad.map_or(true, |(_, prov)| prov.contains("\"error\"")));
    let _ = std::fs::remove_dir_all(&dir);
}
