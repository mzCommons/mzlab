//! `table products` on a table with the block of `tp.link` (invented rows, two series): the bytes are those of the engine function the app calls, the ratio
//! follows from the times and the areas, `--out` writes the same bytes, and the exit codes 1, 2 and 4 hold.

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{propose, to_json};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};
use mzlab_ops::run::table::core;

use crate::execute;

const TIMES: [f64; 4] = [10.0, 20.0, 40.0, 80.0];
const SERIES: [(&str, f64); 2] = [("Fe", 0.04), ("Cu", 0.02)];

fn table(block: bool) -> (Vec<u8>, Vec<u8>) {
    let mut names = Vec::new();
    let mut rows = [Vec::new(), Vec::new()];
    for (series, k) in SERIES {
        for (i, t) in TIMES.iter().enumerate() {
            names.push(format!("X_{series}_t{t:03}min.mzML"));
            rows[0].push(1e7 * (-k * t).exp());
            // a maximum at 20 min with Fe, at the last time with Cu
            let up = [3e5, 6e5, 4e5, 1e5];
            rows[1].push(if series == "Fe" { up[i] } else { 1e4 * t });
        }
    }
    let mut a = Aligned::with_capacity(names.len(), rows.len());
    for (areas, (mz, rt)) in rows.iter().zip([(301.2, 5.0), (317.2, 4.0)]) {
        a.mz.push(mz);
        a.rt.push(rt);
        for v in areas {
            a.area.push(*v);
            a.height.push((v / 10.0) as f32);
            a.apex_rt.push(rt as f32);
            a.width.push(0.1);
            a.state
                .push(if *v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    if block {
        a.tp = TpBlock {
            status: vec![ST_PARENT, ST_TP],
            notes: vec![0; 2],
            via: vec![0; 2],
            kinship: vec![0; 2],
            parent_row: 0,
            ..TpBlock::default()
        };
    }
    let inputs = names.iter().map(|n| (n.clone(), String::new())).collect();
    let origin = Origin {
        inputs,
        ..Origin::default()
    };
    let files: Vec<_> = names
        .into_iter()
        .map(|n| (n, String::new(), String::new()))
        .collect();
    (
        write_table(&a, &Recipe::default(), &origin),
        to_json(&propose(&files)).into_bytes(),
    )
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_products_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (t, s) = table(true);
    std::fs::write(d.join("t.mzfeat"), t).unwrap();
    std::fs::write(d.join("samples.json"), s).unwrap();
    std::fs::write(d.join("plain.mzfeat"), table(false).0).unwrap();
    d
}

fn run(args: &[&str]) -> (u8, String, String) {
    let all: Vec<String> = ["table", "products"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    let o = execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

#[test]
fn the_products_are_the_bytes_of_the_engine_with_the_maximum_over_the_half_life() {
    let d = dir("bytes");
    let p = |f: &str| d.join(f).to_string_lossy().into_owned();
    let (t, s) = table(true);
    let s = String::from_utf8(s).unwrap();
    let want =
        core::tp_table_cond_json(&mut Slice(&t), t.len() as u64, &s, "", &s, "").unwrap() + "\n";
    let (code, out, err) = run(&[&p("t.mzfeat"), "--samples", &p("samples.json"), "--json"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, want.as_str(), ""));
    // the route of the browser, which has no conditions to show, reads the maximum in each series too
    let plain = parse(
        core::tp_table_json(&mut Slice(&t), t.len() as u64, &s, "")
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let ratio = |v: &Value| {
        v.get("rows").unwrap().arr()[1]
            .get("tmax_over_half_life")
            .cloned()
    };
    assert_eq!(ratio(&plain), ratio(&parse(want.as_bytes()).unwrap()));
    // the times and the series of the names give the same table, and say so
    let (code, same, err) = run(&[&p("t.mzfeat")]);
    assert_eq!((code, same.as_str()), (0, want.as_str()));
    assert!(err.starts_with("note.table.products.samples:"), "{err}");
    let (code, none, _) = run(&[
        &p("t.mzfeat"),
        "--samples",
        &p("samples.json"),
        "--out",
        &p("o.json"),
    ]);
    assert_eq!((code, none.as_str()), (0, ""));
    assert_eq!(std::fs::read_to_string(d.join("o.json")).unwrap(), want);

    let v = parse(want.as_bytes()).unwrap();
    let r = v.get("rows").unwrap().arr()[1]
        .get("tmax_over_half_life")
        .unwrap();
    let ln2 = std::f64::consts::LN_2;
    for (x, (id, k, t_max, rising)) in r
        .get("series")
        .unwrap()
        .arr()
        .iter()
        .zip([("X_Fe", 0.04, 20.0, false), ("X_Cu", 0.02, 80.0, true)])
    {
        let n = |key: &str| x.get(key).unwrap().f64().unwrap();
        assert_eq!(x.get("id").unwrap().str(), Some(id));
        assert_eq!(x.get("still_rising").unwrap().bool(), Some(rising));
        assert_eq!(n("t_max"), t_max);
        assert!((n("value") - t_max * k / ln2).abs() < 1e-3, "{id}");
    }
    assert_eq!(r.get("n_still_rising").and_then(Value::f64), Some(1.0));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_table_without_products_a_missing_file_and_two_tables_have_their_exit_codes() {
    let d = dir("codes");
    let p = |f: &str| d.join(f).to_string_lossy().into_owned();
    let (code, out, err) = run(&[&p("plain.mzfeat")]);
    assert_eq!((code, out.contains("error.tpNoBlock")), (1, true), "{err}");
    assert_eq!(run(&[&p("ghost.mzfeat")]).0, 4);
    assert_eq!(run(&[]).0, 2);
    assert_eq!(run(&[&p("t.mzfeat"), &p("t.mzfeat")]).0, 2);
    assert_eq!(run(&["--help"]).0, 0);
    std::fs::remove_dir_all(&d).unwrap();
}
