//! `samples/1`: the table of the names, the same minutes and roles as `project::guess_sample` on the generated names of `project_parity`,
//! the findings of `validate`, the indices of `per_tp`, the canonical JSON and its schema.

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

use mzlab_core::project::guess_sample;
use mzlab_core::samples::{self, from_json, per_tp, propose, to_json, validate, Sample};
use serde_json::Value;

fn one(name: &str, kind: &str) -> Sample {
    propose(&[(name.to_string(), "ab".to_string(), kind.to_string())]).remove(0)
}

fn many(names: &[&str]) -> Vec<Sample> {
    let v: Vec<(String, String, String)> = names
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    propose(&v)
}

/// (name, kind of the file, role, time as written, unit, minutes, replicate)
type Row = (
    &'static str,
    &'static str,
    &'static str,
    Option<f64>,
    &'static str,
    Option<f64>,
    u32,
);
#[rustfmt::skip]
const ROWS: [Row; 47] = [
        ("t0.mzML", "", "t0", Some(0.0), "min", Some(0.0), 1),
    ("t5.mzML", "", "sample", Some(5.0), "min", Some(5.0), 1),
    ("X_TiO2_t000min.mzML", "", "t0", Some(0.0), "min", Some(0.0), 1),
    ("X_TiO2_t005min.mzML", "", "sample", Some(5.0), "min", Some(5.0), 1),
    ("S_t5", "", "sample", Some(5.0), "min", Some(5.0), 1),
    ("S-t5", "", "sample", Some(5.0), "min", Some(5.0), 1),
    ("S-t30 (2).mzML", "", "sample", Some(30.0), "min", Some(30.0), 2),
    ("X_TiO2_t120min_(3)", "", "sample", Some(120.0), "min", Some(120.0), 3),
    ("S_30min", "", "sample", Some(30.0), "min", Some(30.0), 1),
    ("S_120min.raw", "", "sample", Some(120.0), "min", Some(120.0), 1),
    ("S_72h", "", "sample", Some(72.0), "h", Some(4320.0), 1),
    ("S_2d", "", "sample", Some(2.0), "d", Some(2880.0), 1),
    ("S_1,5h", "", "sample", Some(1.5), "h", Some(90.0), 1),
    ("S_2 ore", "", "sample", Some(2.0), "h", Some(120.0), 1),
    ("S_4gg", "", "sample", Some(4.0), "d", Some(5760.0), 1),
    ("S_90 s", "", "sample", Some(90.0), "s", Some(1.5), 1),
    ("S_90s.mzML", "", "sample", Some(90.0), "s", Some(1.5), 1),
    ("S_t7.5", "", "sample", Some(7.5), "min", Some(7.5), 1),
    ("X25ppm_t10", "", "sample", Some(10.0), "min", Some(10.0), 1),
    ("blank.mzML", "", "blank", None, "min", None, 1),
    ("blk_2", "", "blank", None, "min", None, 1),
    ("blank_t30", "", "blank", None, "min", None, 1),
    ("bianco_solv", "", "blank", None, "min", None, 1),
    ("X_blank_proc", "", "blank", None, "min", None, 1),
    ("X_dark-adsorption", "", "dark", None, "min", None, 1),
    ("X_buio_t30", "", "dark", Some(30.0), "min", Some(30.0), 1),
    ("X_adsorption", "", "dark", None, "min", None, 1),
    ("X_infusion", "", "infusion", None, "min", None, 1),
    ("X_infusione", "", "infusion", None, "min", None, 1),
    ("X_standard_direct-infusion_MSn", "", "infusion", None, "min", None, 1),
    ("X_FIA_1", "", "infusion", None, "min", None, 1),
    ("X_parent", "msn", "infusion", None, "min", None, 1),
    ("std_5ppm", "", "std", None, "min", None, 1),
    ("cal_10ppm", "", "calibration", None, "min", None, 1),
    ("QC_1", "", "qc", None, "min", None, 1),
    ("x", "", "sample", None, "min", None, 1),
    // an index or a replicate before or after the time is not the time: the last number with a unit is
    ("Run_phot_24h", "", "sample", Some(24.0), "h", Some(1440.0), 1),
    ("Smp_01_30h", "", "sample", Some(30.0), "h", Some(1800.0), 1),
    ("Smp_01_60h", "", "sample", Some(60.0), "h", Some(3600.0), 1),
    ("Smp_2_65h", "", "sample", Some(65.0), "h", Some(3900.0), 1),
    ("Mix_01_7h (2)", "", "sample", Some(7.0), "h", Some(420.0), 2),
    ("Mix_01_7h_2", "", "sample", Some(7.0), "h", Some(420.0), 1),
    ("Mix_02_24h", "", "sample", Some(24.0), "h", Some(1440.0), 1),
    ("Smp_01_30h_2", "", "sample", Some(30.0), "h", Some(1800.0), 1),
    ("Smp_30h_01", "", "sample", Some(30.0), "h", Some(1800.0), 1),
    ("Run_5", "", "sample", None, "min", None, 1),
    ("t10", "", "sample", Some(10.0), "min", Some(10.0), 1),
];

#[test]
fn table_of_the_names() {
    for (name, kind, role, time, unit, minutes, rep) in ROWS {
        let c = one(name, kind);
        let got = (
            c.kind.as_str(),
            c.time,
            c.time_unit.as_str(),
            c.time_min,
            c.replicate,
        );
        assert_eq!(got, (role, time, unit, minutes, rep), "{name}");
        assert!(!c.time_confirmed, "{name}");
    }
    assert_eq!(one("std_5ppm", "").conc, Some(5.0));
    assert_eq!(one("std_5ppm", "").unit.as_deref(), Some("ppm"));
    assert_eq!(one("X25ppm_t10", "").conc, None);
    assert_eq!(one("blank", "").blank_kind, None);
    assert_eq!(
        one("bianco_solv", "").blank_kind.as_deref(),
        Some("solvent")
    );
    assert_eq!(
        one("X_blank_proc", "").blank_kind.as_deref(),
        Some("procedure")
    );
}

#[test]
fn series_from_the_prefix() {
    let s = |cs: Vec<Sample>| cs.into_iter().map(|c| c.series).collect::<Vec<_>>();
    assert_eq!(
        s(many(&[
            "X_TiO2_t000min",
            "X_TiO2_t005min",
            "X_dark-adsorption"
        ])),
        ["", "", ""]
    );
    assert_eq!(s(many(&["t0", "S-t5", "S-t30 (2)"])), ["", "", ""]);
    let got = s(many(&["A_t0", "A_t5", "B_t0", "B_t5", "A_dark", "blank"]));
    assert_eq!(got, ["A", "A", "B", "B", "A", ""]);
    let cs = many(&["S-t30", "S-t30 (2)", "S-t60"]);
    assert_eq!(
        cs.iter().map(|c| c.replicate).collect::<Vec<_>>(),
        [1, 2, 1]
    );
}

/// The names of `tools/project_reference.py` (the parity table of `guess_sample`), all of them.
fn generated() -> Vec<String> {
    let heads = [
        "",
        "s_",
        "Sample-",
        "std_",
        "STD",
        "stds ",
        "calib_",
        "standard-",
        "cal",
        "taratura_",
        "curva ",
        "blank",
        "BLK_",
        "bianco_",
        "mrm-",
        "full_",
        "x",
    ];
    let cores = [
        "t0",
        "t7.5",
        "t30",
        "t7,5",
        "5",
        "0.5",
        "10",
        "120min",
        "2h",
        "1d",
        "3days",
        "3day",
        "2 ore",
        "4gg",
        "1giorno",
        "2giorni",
        "30 min",
        "7_2ppm",
        "5ppm",
        "0.5ppm",
        "10mgL",
        "5_ug-L",
        "2 mg/L",
        "3p5ppb",
        "1ng/mL",
        "1,5 ppt",
        "5 g/l",
        "2mg/l-1",
        "4 mgml",
        "9µg/L",
        "8μg/l",
        "1d2",
        "t5m",
        "5ms",
        "20 xyz",
        "",
        "12",
        "3.",
        "3,",
        "01_30h",
        "2_65h",
        "01_7h (2)",
    ];
    let tails = [
        "", "_1", "-2", " rep", "_t3", "ppm", "_A", "5", "mgL", "_24h",
    ];
    let exts = ["", ".mzML", ".MZML", ".raw", ".d", ".wiff"];
    let mut out = vec![];
    for h in heads {
        for c in cores {
            for t in tails {
                out.extend(exts.iter().map(|e| format!("{h}{c}{t}{e}")));
            }
        }
    }
    out
}

#[test]
fn same_roles_and_minutes_as_guess_sample() {
    let names = generated();
    assert!(names.len() > 30000);
    for n in &names {
        let (_, time, typ) = guess_sample(n);
        let c = one(n, "");
        let family = match c.kind.as_str() {
            "blank" => "blank",
            "std" | "calibration" => "standard",
            _ => "sample",
        };
        assert_eq!((family, c.time_min), (typ, time), "{n:?}");
    }
}

fn confirmed(mut cs: Vec<Sample>) -> Vec<Sample> {
    cs.iter_mut().for_each(|c| c.time_confirmed = true);
    cs
}

fn codes(cs: &[Sample]) -> Vec<(&'static str, Option<usize>, String)> {
    validate(cs)
        .into_iter()
        .map(|a| (a.code, a.file, a.series))
        .collect()
}

#[test]
fn findings() {
    let names = [
        "X_TiO2_t000min",
        "X_TiO2_t005min",
        "X_TiO2_t030min",
        "X_dark-adsorption",
        "X_standard_direct-infusion_MSn",
    ];
    let got = codes(&many(&names));
    assert!(got.contains(&("timeUnconfirmed", Some(1), String::new())));
    assert!(got.contains(&("noBlank", None, String::new())));
    assert!(!got
        .iter()
        .any(|g| g.0 == "noT0" || g.0 == "noDark" || g.0 == "noInfusion"));
    let ok = confirmed(many(&names));
    assert_eq!(codes(&ok), [("noBlank", None, String::new())]);
    assert!(samples::validate_json(&validate(&ok)).ends_with("\"blocking\":false}"));
    assert_eq!(
        codes(&confirmed(many(&["x", "t0"])))[0],
        ("timeMissing", Some(0), String::new())
    );
    let mut t0 = confirmed(many(&["t0", "t5", "t10"]));
    t0[0].set_time(Some(5.0), "min");
    t0[0].kind = "t0".into();
    assert!(codes(&t0).contains(&("t0WithTime", Some(0), String::new())));
    let only = |v: Vec<Sample>| codes(&v).into_iter().map(|c| c.0).collect::<Vec<_>>();
    assert_eq!(only(many(&["blank"])), ["noTreated", "noInfusion"]);
    assert_eq!(
        only(many(&["std_5ppm"])),
        ["noTreated", "noControls", "noInfusion"]
    );
    assert_eq!(
        only(confirmed(many(&["t5", "t10"]))),
        ["noControls", "noInfusion"]
    );
    assert_eq!(
        only(confirmed(many(&["t0", "t5", "blank", "X_dark"]))),
        ["onePoint", "noInfusion"]
    );
    assert_eq!(
        only(confirmed(many(&[
            "t0", "S-t5", "S-t5 (2)", "S-t10", "blank", "X_dark"
        ]))),
        ["replicates", "noInfusion"]
    );
}

#[test]
fn findings_by_series() {
    let cs = confirmed(many(&[
        "A_t0", "A_t5", "A_t10", "B_t5", "B_t10", "blank", "A_dark",
    ]));
    let got = codes(&cs);
    assert!(got.contains(&("noT0", None, "B".into())));
    assert!(got.contains(&("noDark", None, "B".into())));
    assert!(!got
        .iter()
        .any(|g| g.0 == "noControls" || (g.2 == "A" && g.0 != "noInfusion")));
}

#[test]
fn indices_for_the_tp_path() {
    let cs = confirmed(many(&[
        "X_t000min",
        "X_t005min",
        "X_t030min",
        "blank",
        "X_dark-adsorption",
        "X_infusion",
        "std_5ppm",
        "QC_1",
        "x",
    ]));
    let p = per_tp(&cs);
    assert_eq!(
        (p.t0, p.treated, p.blank, p.dark),
        (vec![0], vec![1, 2], vec![3], vec![4])
    );
    assert_eq!(
        (p.infusion, p.std, p.qc, p.untimed),
        (vec![5], vec![6], vec![7], vec![8])
    );
    let n = None;
    assert_eq!(
        p.minutes,
        [Some(0.0), Some(5.0), Some(30.0), n, n, n, n, n, n]
    );
    let j = samples::route("per_tp", &to_json(&cs)).unwrap();
    assert!(
        j.ends_with("\"minutes\":[0,5,30,null,null,null,null,null,null]}"),
        "{j}"
    );
}

/// The few keywords of JSON Schema that `docs/schemi/samples-1.json` uses.
pub(crate) fn fits(v: &Value, s: &Value) -> bool {
    let ty = |t: &str| match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        _ => false,
    };
    let checks = [
        s.get("type").is_none_or(|t| {
            t.as_str().map_or_else(
                || {
                    t.as_array()
                        .unwrap()
                        .iter()
                        .any(|x| ty(x.as_str().unwrap()))
                },
                ty,
            )
        }),
        s.get("const").is_none_or(|c| c == v),
        s.get("enum")
            .is_none_or(|e| e.as_array().unwrap().contains(v)),
        s.get("minimum")
            .is_none_or(|m| v.as_f64().unwrap() >= m.as_f64().unwrap()),
        s.get("required").is_none_or(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .all(|k| v.get(k.as_str().unwrap()).is_some())
        }),
        s.get("properties").is_none_or(|p| {
            p.as_object()
                .unwrap()
                .iter()
                .all(|(k, ps)| v.get(k).is_none_or(|x| fits(x, ps)))
        }),
        s.get("items")
            .is_none_or(|i| v.as_array().unwrap().iter().all(|x| fits(x, i))),
    ];
    checks.iter().all(|c| *c)
}

#[test]
fn canonical_json_and_schema() {
    let mut cs = many(&[
        "X_TiO2_t000min",
        "X_TiO2_t005min",
        "bianco_solv",
        "X_dark",
        "X_infusion",
        "std_5ppm",
        "QC_1",
        "S_90 s",
    ]);
    cs[4].compound = "C13H24N4O3S".into();
    let j = to_json(&cs);
    assert_eq!(from_json(j.as_bytes()).unwrap(), cs);
    assert_eq!(samples::digest(&cs).len(), 64);
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/schemi/samples-1.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let doc: Value = serde_json::from_str(&j).unwrap();
    assert!(fits(&doc, &schema));
    let from = j.find("\"samples\":[{").unwrap();
    let first = &j[from..from + j[from..].find("\"time_unit\"").unwrap() + "\"time_unit\"".len()];
    let mut keys: Vec<&str> = first
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|k| doc["samples"][0].get(*k).is_some())
        .collect();
    keys.dedup();
    assert!(
        keys.windows(2).all(|w| w[0] < w[1]) && keys.len() == 25,
        "{keys:?}"
    );
    let mut bad = doc.clone();
    bad["samples"][0]["kind"] = "control".into();
    assert!(!fits(&bad, &schema));
    assert!(from_json(bad.to_string().as_bytes()).is_err());
    let input =
        r#"{"files":[{"name":"t0","sha256":"ab"},{"name":"X_parent","sha256":"cd","kind":"msn"}]}"#;
    let p = from_json(samples::route("propose", input).unwrap().as_bytes()).unwrap();
    assert_eq!((p[0].kind.as_str(), p[1].kind.as_str()), ("t0", "infusion"));
    assert!(samples::route("validate", &j)
        .unwrap()
        .contains("\"code\":\"timeUnconfirmed\""));
    assert_eq!(samples::route("canonical", &j).unwrap(), j);
    assert_eq!(
        samples::route("digest", &j).unwrap(),
        samples::digest(&from_json(j.as_bytes()).unwrap())
    );
    assert_eq!(
        samples::route("nope", "{}").unwrap_err().key,
        "error.badSamples"
    );
}

#[path = "samples3/mod.rs"]
mod samples3;

#[test]
fn a_blank_injected_twice_in_one_container_stays_a_blank() {
    // two samples of one name take the name and the number of their container: its words are not the sample's
    let cs = many(&[
        "MQ (Batch 5ppm T30 _1).mzML",
        "MQ (Batch 5ppm T30 _7).mzML",
        "S1 (Batch 5ppm T30 _2).mzML",
    ]);
    let got: Vec<_> = cs
        .iter()
        .map(|c| (c.kind.as_str(), c.conc, c.time))
        .collect();
    assert_eq!(
        got,
        [
            ("blank", None, None),
            ("blank", None, None),
            ("sample", None, None)
        ]
    );
}

#[test]
fn alone_reads_each_name_without_the_others() {
    let ask = |more: &str| {
        let files = ["C0_Lamp", "C2_Lamp", "C5_Lamp"].map(|n| format!("{{\"name\":\"{n}\"}}"));
        let doc = format!("{{\"files\":[{}]{more}}}", files.join(","));
        let list = samples::from_json(samples::route("propose", &doc).unwrap().as_bytes()).unwrap();
        list.iter().map(|s| s.time_min).collect::<Vec<_>>()
    };
    assert_eq!(ask(""), [Some(0.0), Some(2.0), Some(5.0)]);
    assert_eq!(ask(",\"alone\":true"), [None; 3]);
}
