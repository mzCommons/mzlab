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
    let steps: Vec<f64> = (0..9).map(|k| 0.8 + 0.05 * f64::from(k)).collect();
    ions(&steps, &[(1.0, scale, 0.05, 3.0)], plain)
}

/// The ions of m/z 241.3 `(mobility, height, sigma, retention time)` on the ramp `steps`.
fn ions(steps: &[f64], ions: &[(f64, f64, f64, f64)], plain: bool) -> Vec<u8> {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let n = 120;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let of = |m: f64, (at, scale, sigma, apex): &(f64, f64, f64, f64)| {
            let y = scale * (-0.5 * ((rt - apex) / 0.07).powi(2)).exp() + 10.0;
            y * (-0.5 * ((m - at) / sigma).powi(2)).exp()
        };
        let part = |m: f64| ions.iter().map(|i| of(m, i)).sum::<f64>().round();
        let extra = SpectrumExtra {
            frame: (!plain).then(|| Frame {
                mz: vec![241.3; steps.len()],
                intensity: steps
                    .iter()
                    .map(|m| part(*m) as f32)
                    .collect::<Vec<f32>>()
                    .into(),
                mobility: steps.iter().map(|m| *m as f32).collect::<Vec<f32>>().into(),
                array: 0,
                curve: None,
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
    series(tag, mzml(1e6, plain), mzml(3e6, plain))
}

fn series(tag: &str, a: Vec<u8>, b: Vec<u8>) -> (PathBuf, impl Fn(&str) -> String) {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_tmob_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = vec![("a.mzML".to_string(), a), ("b.mzML".to_string(), b)];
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

/// Two isomers, at 0.95 and at 1.05, in `a`; only the first in `b`, where the ion is lower.
fn isomers(tag: &str) -> (PathBuf, impl Fn(&str) -> String) {
    let steps: Vec<f64> = (0..200).map(|k| 0.9 + 0.001 * f64::from(k)).collect();
    let a = [(0.95, 3e6, 0.008, 3.0), (1.05, 1e6, 0.008, 3.05)];
    let b = [(0.95, 1e6, 0.008, 3.0)];
    series(tag, ions(&steps, &a, false), ions(&steps, &b, false))
}

fn table(path: &str) -> mzlab_feat::table::Aligned {
    let bytes = std::fs::read(path).unwrap();
    mzlab_feat::store::read_table(&bytes).unwrap().0
}

#[test]
fn two_isomers_become_two_rows_that_add_up_to_the_old_one() {
    let (_, p) = isomers("split");
    let (t, a, b, n) = (p("t.mzfeat"), p("a.mzML"), p("b.mzML"), p("n.mzfeat"));
    let dry = json(&run(&[
        "table",
        "mobility",
        &t,
        &a,
        &b,
        "--isomers",
        &n,
        "--dry-run",
    ]));
    assert!(!std::path::Path::new(&n).exists());
    let doc = json(&run(&["table", "mobility", &t, &a, &b, "--isomers", &n]));
    assert_eq!(dry, doc);
    assert_eq!(doc["split"], serde_json::json!({"1": [1, 2]}));
    assert_eq!(doc["whole"], serde_json::json!([]));
    let mob = |id: &str| doc["rows"][id]["mob"].as_f64().unwrap();
    assert!((mob("1") - 0.95).abs() < 0.002 && (mob("2") - 1.05).abs() < 0.002);
    let (old, new) = (table(&t), table(&n));
    assert_eq!((old.len(), new.len()), (1, 2));
    // file a: three parts to one, and the later peak of the second isomer
    let part = new.area[0] / old.area[0];
    assert!((part - 0.75).abs() < 0.01, "{part}");
    for k in 0..2 {
        let sum = new.area[k] + new.area[2 + k];
        assert!((sum / old.area[k] - 1.0).abs() < 1e-9);
    }
    assert!(new.apex_rt[2] > new.apex_rt[0]);
    // the band stays in the table: read again, each row has its own top
    let again = json(&run(&["table", "mobility", &n, &a, &b]));
    assert_eq!(again["rows"]["1"]["mob"], doc["rows"]["1"]["mob"]);
    assert_eq!(again["rows"]["2"]["mob"], doc["rows"]["2"]["mob"]);
    let m = p("m.mzfeat");
    let twice = json(&run(&["table", "mobility", &n, &a, &b, "--isomers", &m]));
    assert_eq!(twice["split"], serde_json::json!({}));
    assert_eq!(std::fs::read(&m).unwrap(), std::fs::read(&n).unwrap());
    // the CSV is that of the new table
    let o = run(&[
        "table",
        "mobility",
        &t,
        &a,
        &b,
        "--isomers",
        &n,
        "--format",
        "csv",
    ]);
    assert_eq!(String::from_utf8(o.stdout).unwrap().lines().count(), 3);
}

#[test]
fn a_row_stays_whole_when_a_file_does_not_say_its_shares() {
    let (_, p) = isomers("whole");
    let (t, a, n) = (p("t.mzfeat"), p("a.mzML"), p("n.mzfeat"));
    let doc = json(&run(&["table", "mobility", &t, &a, "--isomers", &n]));
    assert_eq!(doc["whole"], serde_json::json!([1]));
    assert_eq!(std::fs::read(&t).unwrap(), std::fs::read(&n).unwrap());
    // one ion: the same bytes
    let (_, p) = case("one", false);
    let (t, a, b, n) = (p("t.mzfeat"), p("a.mzML"), p("b.mzML"), p("n.mzfeat"));
    let doc = json(&run(&["table", "mobility", &t, &a, &b, "--isomers", &n]));
    assert_eq!(doc["split"], serde_json::json!({}));
    assert_eq!(std::fs::read(&t).unwrap(), std::fs::read(&n).unwrap());
    for more in [
        &["--isomers", t.as_str()][..],
        &["--isomers", &n, "--out", &n],
        &["--isomers", &n, "--set", "valley=2"],
        &["--set", "top=0.2"],
        &["--dry-run"],
    ] {
        let o = run(&[&["table", "mobility", &t, &a, &b], more].concat());
        assert_eq!(o.code, 2, "{more:?} {}", o.stderr);
    }
}
