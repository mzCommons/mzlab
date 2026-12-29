//! Homologous series of any repeating unit, by the two steps that search them (`table.kmd@1`, `table.halogen@1`) on one synthetic table (invented masses): a
//! C3H4O2 series of five, a C2H4O series of six with one member missing, a second C2H4O series in the same mass-defect window, a doubly charged
//! series and random ions. The four units that were there before keep their bytes.

use mzlab_core::budget::sha256_hex;
use mzlab_core::json::{parse, Value};
use mzlab_feat::flow_stat::kmd_text;
use mzlab_feat::halogen::halogen_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const C2H4O: f64 = 44.026_215;
const C3H4O2: f64 = 72.021_129;
const CF2: f64 = 49.996_806;
const CH2: f64 = 14.015_65;

type Rows = Vec<(f64, f64)>;

fn series(start: f64, unit: f64, members: &[usize], rt: f64) -> Rows {
    let at = |&k: &usize| (start + unit * k as f64, rt + 0.5 * k as f64);
    members.iter().map(at).collect()
}

/// Ions with no relation: a fixed linear congruential sequence of m/z (mass defect of an organic ion) and RT.
fn random(n: usize) -> Rows {
    let mut x: u64 = 20_261;
    let mut next = || {
        x = (x * 1_103_515_245 + 12_345) % (1 << 31);
        x as f64 / (1_u64 << 31) as f64
    };
    (0..n)
        .map(|_| {
            let nominal = (120.0 + 700.0 * next()).floor();
            (nominal + 0.6 * next(), 1.0 + 18.0 * next())
        })
        .collect()
}

const LACTIC: std::ops::Range<usize> = 0..5;
const PEG: std::ops::Range<usize> = 5..10;
const PEG2: std::ops::Range<usize> = 10..14;

fn rows() -> Rows {
    let mut v = series(163.0601, C3H4O2, &[0, 1, 2, 3, 4], 2.0);
    v.extend(series(217.1046, C2H4O, &[0, 1, 2, 4, 5], 3.0));
    // seven Kendrick units higher: the same KMD, another remainder
    v.extend(series(
        217.1046 + 7.0 * C2H4O / 44.0,
        C2H4O,
        &[0, 1, 2, 3],
        5.0,
    ));
    v.extend(random(60));
    v
}

fn table(rows: &Rows) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, rows.len());
    for &(mz, rt) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        t.area.push(6e5);
        t.height.push(1e5);
        t.apex_rt.push(rt as f32);
        t.width.push(0.08);
        t.state.push(CELL_DETECTED);
    }
    let origin = Origin {
        inputs: vec![("a.mzML".to_string(), "00".repeat(32))],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

type Params<'a> = &'a [(&'a str, Value)];
type Step = fn(&[(String, Value)], &[u8]) -> mzlab_core::error::Result<String>;

fn text(f: Step, params: Params, rows: &Rows) -> String {
    let p: Vec<(String, Value)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    f(&p, &table(rows)).unwrap()
}

fn s(v: &str) -> Value {
    Value::Str(v.to_string())
}

fn index(v: &Value) -> usize {
    v.f64().unwrap() as usize
}

/// The members of every series of a list, as row numbers in ascending order of the first.
fn members(list: &Value, row: fn(&Value) -> usize) -> Vec<Vec<usize>> {
    let of = |x: &Value| x.get("members").unwrap().arr().iter().map(row).collect();
    let mut v: Vec<Vec<usize>> = list.arr().iter().map(of).collect();
    v.sort();
    v
}

fn by_kmd(params: Params, rows: &Rows) -> Vec<Vec<usize>> {
    let v = parse(text(kmd_text, params, rows).as_bytes()).unwrap();
    members(v.get("series").unwrap(), index)
}

fn by_halogen(params: Params, rows: &Rows) -> Vec<Vec<usize>> {
    let v = parse(text(halogen_text, params, rows).as_bytes()).unwrap();
    members(v.get("series").unwrap(), |m| {
        index(m.get("id").unwrap()) - 1
    })
}

#[test]
fn both_steps_find_the_same_series_of_a_formula_and_no_random_ion() {
    let r = rows();
    for (unit, want) in [
        ("C3H4O2", vec![LACTIC.collect::<Vec<_>>()]),
        ("C2H4O", vec![PEG.collect(), PEG2.collect()]),
        ("C10H8O4", vec![]),
    ] {
        assert_eq!(by_kmd(&[("unit", s(unit))], &r), want, "kmd {unit}");
        assert_eq!(
            by_halogen(&[("series", s(unit))], &r),
            want,
            "halogen {unit}"
        );
    }
}

#[test]
fn a_missing_member_is_told_by_the_steps() {
    let v = parse(text(kmd_text, &[("unit", s("C2H4O"))], &rows()).as_bytes()).unwrap();
    let peg = &v.get("series").unwrap().arr();
    let peg = peg
        .iter()
        .find(|x| x.get("members").unwrap().arr().len() == 5);
    let steps = peg.unwrap().get("steps").unwrap().arr();
    assert_eq!(steps.iter().map(index).collect::<Vec<_>>(), [1, 1, 2, 1]);
    // with no missing member allowed the chain of table.halogen ends at the gap
    let strict = [("series", s("C2H4O")), ("max_missing", Value::Num(0.0))];
    assert_eq!(
        by_halogen(&strict, &rows()),
        [vec![5, 6, 7], PEG2.collect::<Vec<_>>()]
    );
}

#[test]
fn all_tries_the_common_units_and_lists_each_series_once() {
    let mut r = rows();
    let first = r.len();
    r.extend(series(413.001, CF2, &[0, 1, 2, 3, 4], 6.0));
    let cf2: Vec<usize> = (first..first + 5).collect();
    let v = parse(text(kmd_text, &[("unit", s("all"))], &r).as_bytes()).unwrap();
    let mut told = 0;
    for u in v.get("units").unwrap().arr() {
        let want: Vec<Vec<usize>> = match u.get("id").and_then(Value::str).unwrap() {
            "CF2" => vec![cf2.clone()],
            "C3H4O2" => vec![LACTIC.collect()],
            "C2H4O" => vec![PEG.collect(), PEG2.collect()],
            _ => vec![],
        };
        assert_eq!(members(u.get("series").unwrap(), index), want);
        told += index(u.get("contained").unwrap());
    }
    assert_eq!(
        told, 1,
        "every second member of the CF2 series, read as C2F4"
    );
    assert_eq!(
        by_halogen(&[("series", s("all"))], &r),
        [LACTIC.collect(), PEG.collect(), PEG2.collect(), cf2]
    );
}

#[test]
fn a_series_belongs_to_its_charge() {
    // [M+z]: the doubly charged ions are half a unit apart
    let mut r = series(301.1502, CF2, &[0, 1, 2, 3], 2.0);
    r.extend(series(422.2071, CF2 / 2.0, &[0, 1, 2, 3, 4], 8.0));
    let (one, two): (Vec<usize>, Vec<usize>) = ((0..4).collect(), (4..9).collect());
    let z = |n: f64| Value::Num(n);
    let kmd = |n| by_kmd(&[("unit", s("CF2")), ("charge", z(n))], &r);
    let hal = |n| by_halogen(&[("series", s("CF2")), ("series_charge", z(n))], &r);
    // at charge 1 every second doubly charged ion is a unit apart: three rows make a candidate
    assert_eq!(kmd(1.0), [one.clone(), vec![4, 6, 8]]);
    assert_eq!(hal(1.0), kmd(1.0));
    assert_eq!(kmd(2.0), [two.clone()]);
    assert_eq!(hal(2.0), [two]);
    let gap = [
        ("series", s("CF2")),
        ("series_charge", z(2.0)),
        ("max_missing", z(1.0)),
    ];
    assert_eq!(by_halogen(&gap, &r), hal(2.0), "the charge 1 rows stay out");
}

#[test]
fn a_text_that_is_no_unit_is_an_error_that_repeats_it() {
    for (f, name) in [(kmd_text as Step, "unit"), (halogen_text, "series")] {
        for bad in ["PEG", "", "C2H4O?", "h2o"] {
            let e = f(&[(name.to_string(), s(bad))], &table(&rows())).unwrap_err();
            assert_eq!(e.key, "err.stat.kmd.unit", "{name} {bad}");
            assert!(
                e.params.contains(&("unit", bad.to_string())),
                "{name} {bad}"
            );
        }
    }
}

/// SHA-256 of the texts of the engine of 1.4.1, before the unit became a formula.
#[test]
fn the_units_of_before_keep_their_bytes() {
    let mut r = rows();
    r.extend(series(413.001, CF2, &[0, 1, 2, 3, 4], 6.0));
    r.extend(series(155.0703, CH2, &[0, 1, 2, 3], 7.0));
    r.extend(series(369.0101, 65.991_721, &[0, 1, 2], 9.0));
    let mut got = Vec::new();
    for unit in ["CF2", "CF2O", "C2F4", "CH2"] {
        got.push(sha256_hex(
            text(kmd_text, &[("unit", s(unit))], &r).as_bytes(),
        ));
    }
    got.push(sha256_hex(text(kmd_text, &[], &r).as_bytes()));
    for unit in ["both", "CH2", "CF2", "off"] {
        got.push(sha256_hex(
            text(halogen_text, &[("series", s(unit))], &r).as_bytes(),
        ));
    }
    let want: Vec<&str> = include_str!("data/series_units_before.txt")
        .lines()
        .collect();
    assert_eq!(got, want);
}
