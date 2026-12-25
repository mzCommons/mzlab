//! `trace_fondo` against the values `fondo.js` gave on synthetic traces before the arithmetic moved to Rust
//! (tests/golden/fondo_trace.json, made by running the former JS: 4 traces, 12 background cases, 4 front detections, 3 SNIP windows).
#[path = "shared/nums.rs"]
mod nums;

use mzlab_core::trace_fondo::{apply, front, snip_baseline, Fondo, Stat};
use nums::nums;
use serde_json::Value;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

type Trace = (Vec<f64>, Vec<f64>);

fn load() -> (Value, Vec<Trace>) {
    let g: Value = serde_json::from_str(include_str!("golden/fondo_trace.json")).unwrap();
    let t = g["traces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let y = nums(&t["y"]);
            let dt = t["dt"].as_f64().unwrap();
            ((0..y.len()).map(|i| i as f64 * dt).collect(), y)
        })
        .collect();
    (g, t)
}

fn pair(v: &Value) -> (f64, f64) {
    let a = nums(v);
    (a[0], a[1])
}

fn spec(fo: &Value) -> Option<Fondo> {
    match fo["mode"].as_str().unwrap() {
        "auto" => Some(Fondo::Auto {
            w: fo["w"].as_f64().unwrap(),
            zd: fo["zd"].as_f64(),
        }),
        "tract" => {
            let ib = &fo["ib"];
            let stat = match ib["mode"].as_str().unwrap() {
                "mean" => Stat::Mean,
                "median" => Stat::Median,
                _ => Stat::Line,
            };
            Some(Fondo::Tract {
                stat,
                a: pair(&ib["a"]),
                b: ib["b"].as_array().map(|_| pair(&ib["b"])),
            })
        }
        _ => None,
    }
}

#[test]
fn corrections_equal_the_page_values() {
    let (g, t) = load();
    let (mut some, mut none) = (0, 0);
    for (i, c) in g["cases"].as_array().unwrap().iter().enumerate() {
        let (x, y) = &t[c["t"].as_u64().unwrap() as usize];
        let got = spec(&c["fo"]).and_then(|f| apply(x, y, &f));
        match (&c["r"], got) {
            (Value::Null, None) => none += 1,
            (r, Some(got)) => {
                let want = nums(&r["y"]);
                assert_eq!(want.len(), got.y.len(), "case {i}");
                for (k, (a, b)) in want.iter().zip(&got.y).enumerate() {
                    assert!(close(*b, *a), "case {i} point {k}: {b} vs {a}");
                }
                if let Some(l) = r["lvl"].as_f64() {
                    assert!(close(got.levels.unwrap().0, l), "case {i} level");
                }
                if let Some(l) = r["lvl2"].as_f64() {
                    assert!(close(got.levels.unwrap().1.unwrap(), l), "case {i} level 2");
                }
                if !r["bl"].is_null() {
                    let (lo, hi) = got.baseline.unwrap();
                    assert!(
                        close(lo, r["bl"]["min"].as_f64().unwrap())
                            && close(hi, r["bl"]["max"].as_f64().unwrap()),
                        "case {i} baseline"
                    );
                }
                some += 1;
            }
            (r, None) => panic!(
                "case {i}: engine gave nothing, page gave {}",
                r["y"].as_array().map_or(0, |a| a.len())
            ),
        }
    }
    assert!(some >= 10 && none >= 2, "{some} corrected, {none} none");
}

#[test]
fn front_equals_the_page_values() {
    let (g, t) = load();
    for f in g["fronts"].as_array().unwrap() {
        let (x, y) = &t[f["t"].as_u64().unwrap() as usize];
        assert_eq!(front(x, y), f["e"].as_f64(), "trace {}", f["t"]);
    }
}

#[test]
fn snip_equals_the_page_values() {
    let (g, t) = load();
    for s in g["snip"].as_array().unwrap() {
        let want = nums(&s["y"]);
        let got = snip_baseline(&t[0].1, s["w"].as_u64().unwrap() as usize);
        assert!(
            want.iter().zip(&got).all(|(a, b)| close(*b, *a)),
            "w {}",
            s["w"]
        );
    }
}
