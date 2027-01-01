//! The groups of the table of the products on invented rows: peaks with one formula are one group with all their times, and no row is lost.

use super::*;
use crate::aligned::{CELL_ABSENT, CELL_DETECTED};
use crate::samples::Sample;
use mzlab_core::json::{parse, Value};

fn sample(name: &str, kind: &str, minutes: Option<f64>) -> Sample {
    Sample {
        file: name.into(),
        sha256: String::new(),
        kind: kind.into(),
        time_min: minutes,
        replicate: 1,
        group: String::new(),
        condition: String::new(),
        conc: None,
        unit: None,
        order: 0,
        istd: false,
        note: String::new(),
        reinjection: false,
        sample_id: String::new(),
        series: String::new(),
        blank_kind: None,
    }
}

fn candidate(f: &str) -> FitCandidate {
    FitCandidate {
        neutral_formula: f.into(),
        ion_formula: format!("{f}H"),
        ppm: 0.5,
        element_fit: 1.0,
        ms2_explained: None,
        isotope_fit: None,
        total: 1.0,
        ranked: None,
    }
}

/// The parent, three products (two peaks of one formula, one of another) and a row that stays unexplained, over a t0 and two treated files.
fn table() -> Aligned {
    let (mz, rt) = (
        [301.2, 317.2, 317.2, 333.2, 340.2],
        [5.0, 3.0, 4.0, 2.0, 6.0],
    );
    let areas = [
        [9e6, 5e6, 2e6],
        [0.0, 1e5, 4e5],
        [0.0, 3e5, 1e5],
        [0.0, 2e5, 8e5],
        [0.0, 1e5, 1e5],
    ];
    let mut a = Aligned::with_capacity(3, 5);
    for r in 0..5 {
        a.mz.push(mz[r]);
        a.rt.push(rt[r]);
        for v in areas[r] {
            a.area.push(v);
            a.height.push((v / 10.0) as f32);
            a.apex_rt.push(rt[r] as f32);
            a.width.push(0.1);
            a.state
                .push(if v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    a.tp = TpBlock {
        status: vec![ST_PARENT, ST_TP, ST_TP, ST_TP, ST_UNEXPLAINED],
        notes: vec![0; 5],
        via: vec![0; 5],
        kinship: vec![0; 5],
        parent_row: 0,
        fit_candidates: vec![
            (1, vec![candidate("C10H12O3")]),
            (2, vec![candidate("C10H12O3"), candidate("C9H8O4")]),
            (3, vec![candidate("C10H14O2")]),
            (4, vec![candidate("C10H12O3")]),
        ],
        ..TpBlock::default()
    };
    a
}

fn files() -> Vec<Sample> {
    vec![
        sample("t0.mzML", "t0", None),
        sample("a.mzML", "sample", Some(10.0)),
        sample("b.mzML", "sample", Some(30.0)),
    ]
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).unwrap().f64().unwrap()
}

#[test]
fn peaks_of_one_formula_are_one_group_with_all_their_times_and_no_row_is_lost() {
    let a = table();
    let doc = parse(table_json(&a, &files(), None).unwrap().as_bytes()).unwrap();
    let rows = doc.get("rows").unwrap().arr();
    // the parent, three products and the unexplained row are all still there
    assert_eq!(rows.len(), 5);
    let of = |i: usize| num(&rows[i], "formula_group") as u32;
    assert_eq!([of(0), of(1), of(2), of(3), of(4)], [0, 1, 1, 2, 0]);
    let groups = doc.get("formula_groups").unwrap().arr();
    assert_eq!(groups.len(), 2);
    let g = &groups[0];
    assert_eq!(g.get("formula").unwrap().str(), Some("C10H12O3"));
    assert_eq!(g.get("rows").unwrap().arr().len(), 2);
    let rts: Vec<f64> = g
        .get("rt")
        .unwrap()
        .arr()
        .iter()
        .map(|x| x.f64().unwrap())
        .collect();
    assert_eq!(rts, [3.0, 4.0]);
    // the areas of the members stay in their rows, which a consumer adds by time: 4e5 and 5e5 at the two treated times
    let at = |i: usize, k: usize| rows[i].get("series").unwrap().arr()[k].f64().unwrap();
    let sum: Vec<f64> = (0..2).map(|k| at(1, k) + at(2, k)).collect();
    assert_eq!(sum, [4e5, 5e5]);
}

#[test]
fn a_view_with_chosen_rows_groups_only_those_rows() {
    let a = table();
    let doc = parse(table_json(&a, &files(), Some(&[2, 3])).unwrap().as_bytes()).unwrap();
    let groups = doc.get("formula_groups").unwrap().arr();
    assert_eq!(groups.len(), 2);
    assert!(groups
        .iter()
        .all(|g| g.get("rows").unwrap().arr().len() == 1));
}

#[test]
fn a_table_without_the_block_has_no_groups() {
    let mut a = table();
    a.tp = TpBlock::default();
    let doc = parse(table_json(&a, &files(), Some(&[0, 1])).unwrap().as_bytes()).unwrap();
    assert!(doc.get("formula_groups").is_none());
    assert!(doc.get("rows").unwrap().arr()[0]
        .get("formula_group")
        .is_none());
}
