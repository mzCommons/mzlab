//! `table.halogen@1` on a synthetic high-resolution table (invented masses): a Cl2 compound with its M+2 and M+4, a Br compound, a row whose +2 step has
//! the wrong ratio and one whose +2 row does not follow it over the files, a CF2 series of five and a CH2 series of four. Groups and series come with
//! their numbers, nothing leaves the table, the text is the same bytes on every call and the parameters change what is searched.

use mzlab_core::json::{parse, Value};
use mzlab_feat::halogen::{halogen_text, pattern};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const LEVELS: [[f64; 5]; 2] = [[1.0, 2.0, 3.0, 4.0, 5.0], [5.0, 1.0, 4.0, 2.0, 3.0]];
const CL: f64 = 1.99705;
const BR: f64 = 1.997953;
const CF2: f64 = 49.996806;
const CH2: f64 = 14.01565;

/// (m/z, RT, profile, share of the profile).
fn rows() -> Vec<(f64, f64, usize, f64)> {
    let mut v = vec![
        // Cl2: M, M+2 at 0.64, M+4 at 0.10
        (301.0123, 5.0, 0, 1.0),
        (301.0123 + CL, 5.0, 0, 0.64),
        (301.0123 + 2.0 * CL, 5.0, 0, 0.102),
        // Br: M and M+2 at 0.97
        (215.9876, 3.0, 0, 1.0),
        (215.9876 + BR, 3.0, 0, 0.97),
        // +2 row at the wrong ratio (0.15): fits no count
        (450.2222, 7.0, 0, 1.0),
        (450.2222 + CL, 7.0, 0, 0.15),
        // +2 row with the other profile: not isotopes
        (180.1111, 8.0, 0, 1.0),
        (180.1111 + CL, 8.0, 1, 0.32),
    ];
    // CF2 series of five, RT rising by 0.6 min
    v.extend((0..5).map(|k| (613.0 + CF2 * k as f64, 2.0 + 0.6 * k as f64, 1, 0.5)));
    // CH2 series of four
    v.extend((0..4).map(|k| (120.05 + CH2 * k as f64, 9.0 + 0.4 * k as f64, 0, 0.5)));
    v
}

fn table(files: usize) -> Vec<u8> {
    let rows = rows();
    let mut t = Aligned::with_capacity(files, rows.len());
    for (mz, rt, c, share) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for f in 0..files {
            let h = 1e5 * LEVELS[c][f % 5] * share;
            t.area.push(h * 6.0);
            t.height.push(h as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.08);
            t.state.push(CELL_DETECTED);
        }
    }
    let origin = Origin {
        inputs: (0..files)
            .map(|k| (format!("c{k}.mzML"), format!("{k:02x}").repeat(32)))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn p(k: &str, v: Value) -> (String, Value) {
    (k.to_string(), v)
}

fn run(files: usize, params: &[(String, Value)]) -> Value {
    parse(halogen_text(params, &table(files)).unwrap().as_bytes()).unwrap()
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).unwrap().arr()
}

fn n(v: &Value, k: &str) -> f64 {
    v.get(k).unwrap().f64().unwrap()
}

#[test]
fn the_pattern_is_the_binomial_one() {
    let near = |a: f64, b: f64| assert!((a - b).abs() < 5e-4, "{a} vs {b}");
    near(pattern(1, 0)[0], 0.3198);
    near(pattern(2, 0)[0], 0.6396);
    near(pattern(2, 0)[1], 0.1023);
    near(pattern(0, 1)[0], 0.9728);
    near(pattern(0, 2)[0], 1.9456);
    near(pattern(0, 2)[1], 0.9464);
    assert_eq!(pattern(1, 0)[1], 0.0);
}

#[test]
fn chlorine_and_bromine_groups_come_with_their_evidence() {
    let v = run(5, &[]);
    let g = list(&v, "groups");
    assert_eq!(g.len(), 2, "{g:?}");
    let cl = &g[1];
    assert_eq!(cl.get("call").unwrap().str(), Some("Cl2"));
    assert_eq!(cl.get("confidence").unwrap().str(), Some("high"));
    assert_eq!(cl.get("tested").unwrap().bool(), Some(true));
    let m = list(cl, "members");
    assert_eq!(m.len(), 2);
    assert_eq!(n(&m[0], "iso"), 2.0);
    assert_eq!(n(&m[1], "iso"), 4.0);
    let r = m[0].get("ratio").unwrap();
    assert!((n(r, "median") - 0.64).abs() < 1e-3);
    assert!(n(&m[0], "r") > 0.99 && n(&m[0], "n_files") == 5.0);
    assert!(n(&m[0], "ppm").abs() < 1.0);
    let br = &g[0];
    assert_eq!(br.get("call").unwrap().str(), Some("Br"));
    assert_eq!(list(br, "members").len(), 1);
    // every reading that fits is listed, the best first
    assert!(n(br.get("fit").unwrap(), "error") < 0.05);
}

#[test]
fn a_wrong_ratio_or_a_row_that_does_not_follow_is_rejected_with_its_reason() {
    let v = run(5, &[]);
    let rej = list(&v, "rejected");
    let reasons: Vec<&str> = rej
        .iter()
        .map(|r| r.get("reason").unwrap().str().unwrap())
        .collect();
    assert!(
        reasons.contains(&"ratio") && reasons.contains(&"correlation"),
        "{reasons:?}"
    );
    assert_eq!(n(v.get("counts").unwrap(), "rejected"), rej.len() as f64);
    assert_eq!(n(&v, "rows"), rows().len() as f64);
}

#[test]
fn series_carry_their_steps_and_a_rising_retention_time() {
    let v = run(5, &[]);
    let s = list(&v, "series");
    assert_eq!(s.len(), 2, "{s:?}");
    let cf2 = s
        .iter()
        .find(|x| x.get("unit").unwrap().str() == Some("CF2"))
        .unwrap();
    assert_eq!(n(cf2, "n"), 5.0);
    assert!((n(cf2, "rt_step_median") - 0.6).abs() < 1e-3);
    let m = list(cf2, "members");
    assert!(m.windows(2).all(|w| n(&w[1], "rt") > n(&w[0], "rt")));
    assert!(m.iter().skip(1).all(|x| n(x, "ppm").abs() < 1.0));
    let ch2 = s
        .iter()
        .find(|x| x.get("unit").unwrap().str() == Some("CH2"))
        .unwrap();
    assert_eq!(n(ch2, "n"), 4.0);
}

#[test]
fn the_parameters_choose_what_is_searched() {
    let only = run(5, &[p("series", Value::Str("CF2".into()))]);
    assert_eq!(list(&only, "series").len(), 1);
    let none = run(
        5,
        &[
            p("groups", Value::Bool(false)),
            p("series", Value::Str("off".into())),
        ],
    );
    assert!(list(&none, "groups").is_empty() && list(&none, "series").is_empty());
    let long = run(5, &[p("min_members", Value::Num(5.0))]);
    let c = long.get("counts").unwrap();
    assert_eq!(n(c, "series"), 1.0);
    assert_eq!(n(c, "short_chains"), 1.0);
    let wide = run(5, &[p("rt_max_step", Value::Num(0.5))]);
    assert!(list(&wide, "series")
        .iter()
        .all(|x| x.get("unit").unwrap().str() == Some("CH2")));
}

#[test]
fn one_file_cannot_test_the_correlation_so_the_group_is_low_confidence() {
    let v = run(1, &[]);
    let g = list(&v, "groups");
    assert!(!g.is_empty());
    assert!(g
        .iter()
        .all(|x| x.get("confidence").unwrap().str() == Some("low")));
    assert!(g
        .iter()
        .all(|x| x.get("tested").unwrap().bool() == Some(false)));
}

#[test]
fn an_unknown_series_is_refused_and_the_text_is_stable() {
    let bad = halogen_text(&[p("series", Value::Str("PEG".into()))], &table(5));
    assert_eq!(bad.unwrap_err().key, "err.stat.kmd.unit");
    assert_eq!(
        halogen_text(&[], &table(5)).unwrap(),
        halogen_text(&[], &table(5)).unwrap()
    );
}
