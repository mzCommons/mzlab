//! `table.background@1` in a plan: a `.mzfeat` written by the real store on invented rows placed on ions of the built-in lists, with and without its samples
//! (`samples/1`), gives the text of the engine called by hand; a polarity outside the choice is refused by the plan check; a second run writes the same bytes.

use std::path::Path;

use mzlab_core::json::Value;
use mzlab_core::samples::{self as core_samples, Sample};
use mzlab_feat::background::{background_text_ms2, Ms2};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const NAMES: [&str; 3] = ["blank.mzML", "s1.mzML", "s2.mzML"];

/// Rows: diethyl phthalate [M+H]+ 3 ppm high, caffeine [M+H]+, and an m/z that no list has; areas of the blank and two samples.
fn table() -> Vec<u8> {
    let rows = [
        (195.08765 * (1.0 - 3e-6), [0.0, 9e6, 8e6]),
        (223.09649 * (1.0 + 3e-6), [1e5, 1.5e5, 1.2e5]),
        (301.1234, [0.0, 2e6, 2e6]),
    ];
    let mut t = Aligned::with_capacity(3, rows.len());
    for (i, (mz, areas)) in rows.iter().enumerate() {
        t.mz.push(*mz);
        t.rt.push(2.0 + i as f64);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: NAMES
            .iter()
            .map(|n| (n.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn samples() -> String {
    let c: Vec<Sample> = NAMES
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut c = Sample::new(n, &format!("{i:064x}"), i as u32 + 1);
            if i == 0 {
                c.kind = "blank".into();
            }
            c
        })
        .collect();
    core_samples::to_json(&c)
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_background_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    std::fs::write(d.join("samples.json"), samples()).unwrap();
    d
}

fn plan(samples: bool, params: &str) -> String {
    let (input, wire) = if samples {
        (
            r#",{"name":"samples.json","type":"samples"}"#,
            r#","samples":"file:samples.json""#,
        )
    } else {
        ("", "")
    };
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}}{input}],"steps":[
        {{"id":"b","step":"table.background@1","in":{{"table":"file:table.mzfeat"{wire}}},"params":{params}}}]}}"#
    )
}

fn run(d: &Path, with_samples: bool, params: &str) -> Result<String, String> {
    let (run, prov) = crate::flow::run_plan(
        plan(with_samples, params).as_bytes(),
        d,
        &d.join("work"),
        1,
        None,
    )
    .map_err(|e| e.key.to_string())?;
    if !run.skipped.is_empty() || prov.contains("\"error\"") {
        return Err(prov);
    }
    Ok(std::fs::read_to_string(d.join("work").join("b.json")).unwrap())
}

fn by_hand(params: &[(&str, Value)], with_samples: bool) -> String {
    let p: Vec<(String, Value)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let s = if with_samples {
        samples().into_bytes()
    } else {
        Vec::new()
    };
    background_text_ms2(
        &p,
        &table(),
        &s,
        include_bytes!("../../../mzlab/web/contaminanti.json"),
        None,
        &[],
    )
    .unwrap()
}

#[test]
fn the_plan_gives_the_engine_text_and_the_same_bytes_twice() {
    let d = dir("default");
    let got = run(&d, true, "{}").unwrap();
    assert_eq!(got, by_hand(&[], true));
    assert!(got.contains("\"bg_level\":\"mass+blank\""), "{got}");
    assert!(got.contains("\"bg_level\":\"mass\""), "{got}");
    assert_eq!(got, run(&d, true, "{}").unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_samples_port_is_optional_and_the_parameters_reach_the_engine() {
    let d = dir("params");
    let plain = run(&d, false, "{}").unwrap();
    assert_eq!(plain, by_hand(&[], false));
    assert!(plain.contains("\"blank_files\":false"), "{plain}");
    let neg = run(&d, false, r#"{"polarity":"neg","ppm":2.5}"#).unwrap();
    assert_eq!(
        neg,
        by_hand(
            &[
                ("polarity", Value::Str("neg".into())),
                ("ppm", Value::Num(2.5))
            ],
            false
        )
    );
    // the polarity reaches the engine: the negative lists see fewer of these positive-mode rows (diethyl phthalate [M+H]+ is isobaric with the computed [M+HCOO]- of PEG n=3, so one row still matches)
    assert!(plain.contains("\"matched\":2"), "{plain}");
    assert!(
        neg.contains("\"polarity\":-1") && neg.contains("\"matched\":1"),
        "{neg}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_polarity_outside_the_choice_is_refused_by_the_check() {
    let d = dir("bad");
    assert_eq!(
        run(&d, false, r#"{"polarity":"both"}"#).unwrap_err(),
        "err.flow.check"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// Hits for the ids 1..9 (all in the invented set, scored by entropy) and the set itself, written next to the table.
fn write_ms2(d: &Path) -> (String, String) {
    let items: Vec<String> = (1..10)
        .map(|i| format!(r#"{{"query":"{i}","name":"Invented","inchikey":"AAAAAAAAAAAAAA-UHFFFAOYSA-N","score":0.9,"shared":5}}"#))
        .collect();
    let hits = format!(
        r#"{{"format":"candidates/1","algorithm":"spectral_entropy","hits":[{}]}}"#,
        items.join(",")
    );
    let keys =
        r#"{"format":"contaminants/1","entries":[["AAAAAAAAAAAAAA",["environment"]]]}"#.to_string();
    std::fs::write(d.join("hits.json"), &hits).unwrap();
    std::fs::write(d.join("keys.json"), &keys).unwrap();
    (hits, keys)
}

fn plan_ms2(wire: &str) -> String {
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}},{{"name":"hits.json","type":"candidates"}},{{"name":"keys.json","type":"report"}}],"steps":[
        {{"id":"b","step":"table.background@1","in":{{"table":"file:table.mzfeat"{wire}}}}}]}}"#
    )
}

fn run_ms2(d: &Path, wire: &str) -> Result<String, String> {
    let (run, prov) = crate::flow::run_plan(plan_ms2(wire).as_bytes(), d, &d.join("work"), 1, None)
        .map_err(|e| e.key.to_string())?;
    if !run.skipped.is_empty() || prov.contains("\"error\"") {
        return Err(prov);
    }
    Ok(std::fs::read_to_string(d.join("work").join("b.json")).unwrap())
}

#[test]
fn the_hits_and_the_keys_give_the_spectrum_evidence_of_the_engine() {
    let d = dir("ms2");
    let (hits, keys) = write_ms2(&d);
    let both = r#","hits":"file:hits.json","keys":"file:keys.json""#;
    let got = run_ms2(&d, both).unwrap();
    let ms2 = Ms2::of(hits.as_bytes(), keys.as_bytes()).unwrap();
    let by_hand = background_text_ms2(
        &[],
        &table(),
        &[],
        include_bytes!("../../../mzlab/web/contaminanti.json"),
        ms2,
        &[],
    )
    .unwrap();
    assert_eq!(got, by_hand);
    assert!(got.contains("\"bg_level\":\"mass+spectrum\""), "{got}");
    assert_eq!(got, run_ms2(&d, both).unwrap());
    // one without the other is refused, never a silent plain run
    assert!(run_ms2(&d, r#","hits":"file:hits.json""#)
        .unwrap_err()
        .contains("err.flow.port.missing"));
    assert!(run_ms2(&d, r#","keys":"file:keys.json""#)
        .unwrap_err()
        .contains("err.flow.port.missing"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_levels_port_gives_the_identity_of_the_engine() {
    let d = dir("levels");
    let levels = r#"{"format":"annot/1","rows":[{"id":"1","level":"2a","name":"Inventol"},{"id":"2","level":"2a","name":"Inventone"}]}"#;
    std::fs::write(d.join("levels.json"), levels).unwrap();
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"table.mzfeat","type":"table"},{"name":"levels.json","type":"annot"}],"steps":[
        {"id":"b","step":"table.background@1","in":{"table":"file:table.mzfeat","levels":"file:levels.json"}}]}"#;
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    let (run, prov) = crate::flow::run_plan(plan.as_bytes(), &d, &d.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let got = std::fs::read_to_string(d.join("work").join("b.json")).unwrap();
    let lists = include_bytes!("../../../mzlab/web/contaminanti.json");
    let by_hand = background_text_ms2(&[], &table(), &[], lists, None, levels.as_bytes()).unwrap();
    assert_eq!(got, by_hand);
    assert!(got.contains("\"bg_identity\":\"Invento"), "{got}");
    let _ = std::fs::remove_dir_all(&d);
}
