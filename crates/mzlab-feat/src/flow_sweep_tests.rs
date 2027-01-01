//! The comparison of the trials: one feature is one line, the counts of what is shared, a product in some trials only, and a trial without a table.

use super::*;
use mzlab_core::flow::sweep::{trials, vary};
use mzlab_core::json::{parse, Value};

fn at(mz: f64, rt: f64, role: &str) -> Point {
    Point {
        mz,
        rt,
        role: role.into(),
        area: Some(mz * 10.0),
        ..Point::default()
    }
}

fn group(tables: Vec<Option<Vec<Point>>>, unit: bool) -> Group {
    let done = tables.iter().map(|t| Done {
        state: if t.is_some() { "complete" } else { "failed" }.into(),
        error_key: String::new(),
    });
    Group {
        id: "g1".into(),
        files: 3,
        unit,
        done: done.collect(),
        tables,
    }
}

#[test]
fn a_feature_near_in_mz_and_time_is_one_line() {
    let t = [
        Some(vec![at(200.0, 5.0, ""), at(300.0, 6.0, "")]),
        Some(vec![
            at(200.0008, 5.1, ""),
            at(300.01, 6.0, ""),
            at(200.0, 9.0, ""),
        ]),
    ];
    let hr = compare(&t, false, Near::default());
    let want = Shared {
        total: 4,
        in_all: 1,
        in_one: 3,
    };
    assert_eq!(hr.shared(false), want);
    assert_eq!((hr.only(0, false), hr.only(1, false)), (1, 2));
    let lr = compare(&t, true, Near::default());
    assert_eq!(
        lr.shared(false),
        Shared {
            total: 3,
            in_all: 2,
            in_one: 1
        }
    );
}

#[test]
fn the_nearest_row_wins_and_a_transition_needs_both_masses() {
    let t = [
        Some(vec![at(200.0, 5.0, "")]),
        Some(vec![at(200.0009, 5.0, ""), at(200.0001, 5.0, "")]),
    ];
    let c = compare(&t, false, Near::default());
    let both = c.features.iter().find(|f| f.rows[0].is_some()).unwrap();
    assert_eq!(both.rows[1], Some(1));
    let mrm = |q3| Point {
        q3: Some(q3),
        ..at(200.0, 5.0, "")
    };
    let t = [Some(vec![mrm(80.0)]), Some(vec![mrm(120.0)])];
    assert_eq!(compare(&t, true, Near::default()).shared(false).total, 2);
    let signed = [1, -1].map(|polarity| {
        Some(vec![Point {
            polarity,
            ..mrm(t[0].as_ref().unwrap()[0].q3.unwrap())
        }])
    });
    assert_eq!(
        compare(&signed, true, Near::default()).shared(false).total,
        2
    );
}

#[test]
fn the_document_and_the_tables_say_what_each_trial_has() {
    let v = [vary("det.x=1,2,auto").unwrap()];
    let list = trials(&v, false, 10).unwrap();
    let mut named = at(200.0, 5.0, "product");
    named.name = "A, B".into();
    let tables = vec![
        Some(vec![named, at(250.0, 5.5, "")]),
        Some(vec![at(200.0, 5.0, "")]),
        None,
    ];
    let groups = [group(tables, false)];
    let s = Sweep {
        code: 1,
        one_at_a_time: false,
        vary: &v,
        trials: &list,
        codes: &[0, 0, 1],
        groups: &groups,
        work: (30, 20),
        near: Near::default(),
    };
    let w = s.finish();
    let d = parse(w.json.as_bytes()).unwrap();
    let g = d.get("groups").unwrap().at(0).unwrap();
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::f64);
    assert_eq!(n(g, "tables"), Some(2.0));
    assert_eq!(n(g.get("features").unwrap(), "in_all"), Some(1.0));
    let products = g.get("products").unwrap();
    assert_eq!(
        (
            n(products, "total"),
            n(products, "in_all"),
            n(products, "in_one")
        ),
        (Some(1.0), Some(0.0), Some(1.0))
    );
    let of = |t: usize| {
        d.get("trials")
            .unwrap()
            .at(t)
            .unwrap()
            .get("groups")
            .unwrap()
            .at(0)
            .unwrap()
    };
    assert_eq!(
        (
            n(of(0), "only_here"),
            n(of(0), "products_only_here"),
            n(of(0), "named")
        ),
        (Some(1.0), Some(1.0), Some(1.0))
    );
    assert_eq!(n(of(2), "features"), None);
    let file = |name: &str| &w.files.iter().find(|f| f.0 == name).unwrap().1;
    assert_eq!(
        file("compare/g1.csv"),
        "mz,rt,name,formula,role,found_in,product_in,area:det.x=1,area:det.x=2,area:base,role:det.x=1,role:det.x=2,role:base\n\
         200,5,\"A, B\",,product,2,1,2000,2000,,product,,\n250,5.5,,,,1,0,2500,,,,,\n"
    );
    assert_eq!(
        file("sweep.csv"),
        "trial,det.x,group,state,features,products,named,ms2,only_here,products_only_here\n\
         det.x=1,1,g1,complete,2,1,1,0,1,1\ndet.x=2,2,g1,complete,1,0,0,0,0,0\nbase,auto,g1,failed,,,,,,\n"
    );
    assert!(
        w.text.contains("3 trials, 30 steps, 20 different"),
        "{}",
        w.text
    );
}

#[test]
fn one_trial_or_none_has_nothing_only_here() {
    let one = [Some(vec![at(200.0, 5.0, "")])];
    let c = compare(&one, false, Near::default());
    assert_eq!(c.only(0, false), 0);
    let twice = [one[0].clone(), None, one[0].clone()];
    let c = compare(&twice, false, Near::default());
    assert_eq!([0, 1, 2].map(|t| c.same_as(t)), [None, None, Some(0)]);
    assert_eq!(
        compare(&[None, None], false, Near::default()).shared(false),
        Shared::default()
    );
}
