//! `mzlab-cli table mobility` on an invented series: the rows get the apex that `trace mobility` gives, the CSV gets the columns, and what is missing is said.
use std::path::PathBuf;

use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Frame, Header, MzmlWriter, SpectrumExtra};

use crate::execute;
use crate::tests::page_table;

fn run(args: &[&str]) -> crate::Outcome {
    let words = args.iter().map(|s| (*s).to_string());
    execute(&words.collect::<Vec<_>>())
}

/// One ion at m/z 241.3 with its peak at 3 min, on a ramp of nine steps with the apex at 1.0; `scale` is the height, `plain` leaves the mobility out.
fn mzml(scale: f64, plain: bool) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let n = 120;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let y = scale * (-0.5 * ((rt - 3.0) / 0.07).powi(2)).exp() + 10.0;
        let steps: Vec<f64> = (0..9).map(|k| 0.8 + 0.05 * f64::from(k)).collect();
        let part = |m: f64| (y * (-0.5 * ((m - 1.0) / 0.05).powi(2)).exp()).round();
        let extra = SpectrumExtra {
            frame: (!plain).then(|| Frame {
                mz: vec![241.3; 9],
                intensity: steps
                    .iter()
                    .map(|m| part(*m) as f32)
                    .collect::<Vec<f32>>()
                    .into(),
                mobility: steps.iter().map(|m| *m as f32).collect::<Vec<f32>>().into(),
                array: 0,
            }),
            ..SpectrumExtra::default()
        };
        let total: f64 = steps.iter().map(|m| f64::from(part(*m) as f32)).sum();
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: 1,
            mz: vec![241.3],
            intensity: vec![total as f32],
            ..Spectrum::default()
        };
        w.spectrum_with(&s, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// `a.mzML` (small) and `b.mzML` (tall) with their table `t.mzfeat`.
fn case(tag: &str, plain: bool) -> (PathBuf, impl Fn(&str) -> String) {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_tmob_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = vec![
        ("a.mzML".to_string(), mzml(1e6, plain)),
        ("b.mzML".to_string(), mzml(3e6, plain)),
    ];
    for (n, b) in &files {
        std::fs::write(dir.join(n), b).unwrap();
    }
    std::fs::write(dir.join("t.mzfeat"), page_table(&files, "").0).unwrap();
    let at = dir.clone();
    (dir, move |f: &str| {
        at.join(f).to_string_lossy().into_owned()
    })
}

fn json(o: &crate::Outcome) -> serde_json::Value {
    assert_eq!(o.code, 0, "{}", o.stderr);
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
fn a_row_has_the_apex_of_its_mobilogram() {
    let (_, p) = case("apex", false);
    let (t, a, b) = (p("t.mzfeat"), p("a.mzML"), p("b.mzML"));
    let v = json(&run(&["table", "mobility", &t, &a, &b]));
    assert_eq!(
        (&v["schema"], &v["unit"]),
        (&"row-mobility/1".into(), &"k0".into())
    );
    assert_eq!(v["rows"].as_object().unwrap().len(), 1);
    let r = &v["rows"]["1"];
    // the taller file, and no charge in the table: no CCS and the reason
    assert_eq!((&r["file"], &r["mob"]), (&1.into(), &1.into()));
    assert_eq!(
        (&r["ccs"], &r["why"]),
        (&serde_json::Value::Null, &"charge".into())
    );
    let one = json(&run(&[
        "trace", "mobility", &b, "--mz", "241.3", "--rt", "2.9,3.1", "--set", "z=1",
    ]));
    let with = json(&run(&["table", "mobility", &t, &a, &b, "--set", "z=1"]));
    assert_eq!(with["rows"]["1"]["ccs"], one["apex"]["ccs"]);
    assert_eq!(
        (&with["z"], &with["rows"]["1"]["z"]),
        (&1.into(), &1.into())
    );
}

#[test]
fn the_csv_is_the_table_with_three_more_columns() {
    let (_, p) = case("csv", false);
    let (t, a, b) = (p("t.mzfeat"), p("a.mzML"), p("b.mzML"));
    let o = run(&[
        "table", "mobility", &t, &a, &b, "--format", "csv", "--set", "z=1",
    ]);
    let c = String::from_utf8(o.stdout).unwrap();
    let lines: Vec<&str> = c.lines().collect();
    assert!(lines[0].starts_with("id,mz,rt,"), "{c}");
    assert!(lines[0].ends_with(",mobility_k0,mobility_width,ccs"), "{c}");
    assert!(lines[1].starts_with("1,241.3,"), "{c}");
}

#[test]
fn what_is_missing_is_said() {
    let (_, p) = case("missing", false);
    let (t, a, b) = (p("t.mzfeat"), p("a.mzML"), p("b.mzML"));
    // the row is tallest in the file that was not given
    let o = run(&["table", "mobility", &t, &a]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    for (args, code) in [
        (vec![t.as_str()], 2),
        (vec![&t, "c.mzML"], 2),
        (vec![&t, &a, &a], 2),
        (vec![&t, &b, "--set", "gas=xenon"], 2),
        (vec![&t, &b, "--set", "z=0"], 2),
        (vec!["/nonexistent/t.mzfeat", &b], 4),
    ] {
        let o = run(&[&["table", "mobility"][..], &args].concat());
        assert_eq!(o.code, code, "{args:?} {}", o.stderr);
    }
    let (_, p) = case("plain", true);
    let o = run(&[
        "table",
        "mobility",
        &p("t.mzfeat"),
        &p("a.mzML"),
        &p("b.mzML"),
    ]);
    assert_eq!(o.code, 1, "{}", o.stderr);
}
