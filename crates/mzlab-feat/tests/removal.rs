//! `table.removal`: invented areas in two reactors, the ratios of the issue (100, 80, 40 give 20 %, 50 % and 60 %) and the cases that give none.

use mzlab_core::json::{parse, Value};
use mzlab_feat::flow_removal::{removal_csv, removal_text};

const FILES: [(&str, &str, &str, f64); 7] = [
    // file, reactor, phase, irradiation minutes
    ("r1_start", "r1", "initial", 0.0),
    ("r1_dark", "r1", "adsorbed", 0.0),
    ("r1_light", "r1", "light", 30.0),
    ("r2_light", "r2", "light", 30.0),
    ("r2_dark", "r2", "adsorbed", 0.0),
    ("r2_start", "r2", "initial", 0.0),
    ("loose", "", "light", 30.0),
];

fn samples() -> Vec<u8> {
    let rows: Vec<String> = FILES
        .iter()
        .map(|(file, reactor, phase, minutes)| {
            format!(
                r#"{{"file":"{file}","sha256":"","injection_order":1,"kind":"sample","time":null,"time_unit":"min","time_confirmed":false,"series":"","replicate":1,"concentration":null,"istd":false,"note":"","compound":"","reactor_id":"{reactor}","phase":"{phase}","phase_confirmed":true,"irradiation_time":{minutes},"irradiation_time_unit":"min"}}"#
            )
        })
        .collect();
    format!(r#"{{"schema":"samples/1","samples":[{}]}}"#, rows.join(",")).into_bytes()
}

/// One feature per line of `areas`, the files in the order of `FILES`.
fn table(areas: &[[f64; 7]]) -> Vec<u8> {
    let mut t = String::from("id,mz,rt");
    for f in FILES {
        t += &format!(",datafile:{}:area", f.0);
    }
    for (i, row) in areas.iter().enumerate() {
        t += &format!("\n{},100.0,1.0", i + 1);
        for a in row {
            t += &format!(",{a}");
        }
    }
    (t + "\n").into_bytes()
}

fn percent(doc: &Value, row: usize, file: &str, ratio: &str) -> Option<f64> {
    let rows = doc.get("rows").unwrap().arr();
    let seen = rows[row].get("observations").unwrap().arr();
    let o = seen
        .iter()
        .find(|o| o.get("file").and_then(Value::str) == Some(file))
        .unwrap();
    o.get(ratio)?.get("percent")?.f64()
}

#[test]
fn each_reactor_is_compared_with_its_own_baselines() {
    let t = table(&[
        [100.0, 80.0, 40.0, 40.0, 80.0, 100.0, 5.0],
        // dark-only loss, no initial area in r2, nothing left in r1 after light
        [100.0, 50.0, 0.0, 30.0, 60.0, 0.0, 5.0],
    ]);
    let text = removal_text("t.csv", &t, &samples(), "area").unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    for r in ["r1", "r2"] {
        let (dark, light) = (format!("{r}_dark"), format!("{r}_light"));
        assert_eq!(percent(&doc, 0, &dark, "apparent_adsorption"), Some(20.0));
        assert_eq!(percent(&doc, 0, &light, "light_removal"), Some(50.0));
        assert_eq!(percent(&doc, 0, &light, "total_removal"), Some(60.0));
    }
    assert_eq!(
        percent(&doc, 1, "r1_dark", "apparent_adsorption"),
        Some(50.0)
    );
    // an area of zero is no measure: no ratio from it or to it
    assert_eq!(percent(&doc, 1, "r1_light", "light_removal"), None);
    assert_eq!(percent(&doc, 1, "r2_dark", "apparent_adsorption"), None);
    assert_eq!(percent(&doc, 1, "r2_light", "total_removal"), None);
    assert_eq!(percent(&doc, 1, "r2_light", "light_removal"), Some(50.0));
    let left = doc.get("excluded").unwrap().arr();
    assert_eq!(left.len(), 1);
    assert_eq!(
        left[0].get("reason").and_then(Value::str),
        Some("no_reactor")
    );
    let sheet = removal_csv(&text).unwrap();
    assert_eq!(sheet.lines().count(), 1 + 2 * 6, "{sheet}");
}

#[test]
fn samples_without_a_confirmed_phase_give_no_report() {
    let none = String::from_utf8(samples())
        .unwrap()
        .replace("\"phase_confirmed\":true", "\"phase_confirmed\":false");
    let t = table(&[[1.0; 7]]);
    let e = removal_text("t.csv", &t, none.as_bytes(), "area").unwrap_err();
    assert_eq!(e.key, "err.compare.input");
}
