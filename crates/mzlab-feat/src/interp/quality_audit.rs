//! Synthetic F1 report regressions for a fixed table.

use super::{quality_report, Observation, QualityReview, ST_TP, ST_UNEXPLAINED};
use crate::finder_base::series::{parent, Hyp};
use crate::interp::{filters::quality_traces, ms2link::LinkParams, Inputs};
use crate::quality::Q_SHAPE;
use crate::table::{Aligned, RowQ, ROLE_M};
use crate::tp::{ST_CONTROL, ST_PARENT};
use std::collections::{BTreeMap, BTreeSet};

fn audit_table() -> Aligned {
    let product = parent(r#"{"neutral":"C6H6O"}"#).unwrap();
    let mut table = Aligned::with_capacity(3, 5);
    table.mz = vec![
        product.mz - 16.0,
        product.mz,
        product.mz,
        product.mz + 1.0,
        product.mz + 2.0,
    ];
    table.rt = vec![1., 2., 3., 4., 5.];
    table.tp.status = vec![ST_PARENT, ST_CONTROL, ST_TP, ST_TP, ST_UNEXPLAINED];
    table.member_start = vec![0, 0, 0, 0, 1, 1];
    table.member_mz.push(product.mz);
    table.member_rt.push(4.);
    table.member_role.push(ROLE_M);
    for qreason in [0, 0, 0, Q_SHAPE, 0] {
        table.meta.push(&RowQ {
            qreason,
            ..RowQ::NONE
        });
    }
    table
}

fn report(table: &Aligned, observations: &BTreeMap<u32, Vec<Observation>>) -> Vec<QualityReview> {
    let hypothesis = Hyp {
        label: "synthetic".into(),
        formula: "C6H6O".into(),
        mz: table.mz[2],
        level: 1,
        sources: vec![],
        alternatives: vec![],
        provenance: String::new(),
        smiles: String::new(),
    };
    let input = Inputs {
        table,
        parent: &parent(r#"{"neutral":"C6H6"}"#).unwrap(),
        hyps: &[hypothesis],
        polarity: 1,
        link: &LinkParams::default(),
    };
    let report = quality_report(&input, observations, &BTreeSet::from([2, 3]), 0.1);
    let hidden = quality_traces(&input);
    if !table.meta.is_empty() && !table.tp.status.is_empty() {
        assert_eq!(hidden.len(), 1);
        assert_eq!(hidden[0], report[2].trace);
    }
    report
}

#[test]
fn joins_hidden_passing_and_negative_rows_by_id_without_changing_the_filter() {
    let detection = |file, minutes, reasons| Observation {
        file,
        experiment: 0,
        minutes,
        retention: 4.,
        reasons,
    };
    let table = audit_table();
    let mut cells = BTreeMap::from([
        (2, vec![detection(0, None, 0)]),
        (3, vec![detection(1, Some(1.), 0)]),
        (
            4,
            vec![
                detection(0, None, Q_SHAPE),
                detection(1, Some(1.), 0),
                detection(2, Some(2.), 0),
            ],
        ),
        (5, vec![]),
    ]);
    let rows = report(&table, &cells);
    assert_eq!(
        rows.iter().map(|r| r.trace.id).collect::<Vec<_>>(),
        [2, 3, 4, 5]
    );
    assert!(rows[0].negative && !rows[0].eligible);
    assert!(rows[0].support.as_ref().unwrap().supported_files.is_empty());
    assert_eq!(rows[0].trace.formulas, ["C6H6O"]);
    assert!(rows[1].negative && rows[1].eligible);
    assert_eq!(rows[1].stored_flags, Some(0));
    assert_eq!(rows[1].support.as_ref().unwrap().supported_files, [1]);
    assert!(rows[2].eligible && !rows[2].negative);
    let support = rows[2].support.as_ref().unwrap();
    assert!(support.aggregate_fails && support.distinct_times);
    assert_eq!(support.warnings[0].file, 0);
    assert_eq!(rows[2].trace.formulas, ["C6H6O"]);
    assert_eq!(rows[2].trace.member, Some((table.mz[2], ROLE_M)));
    assert_eq!(rows[2].stored_flags, Some(Q_SHAPE));
    assert!(rows[3].trace.formulas.is_empty() && rows[3].support.is_none());
    cells.get_mut(&4).unwrap().reverse();
    assert_eq!(rows, report(&table, &cells));
}

#[test]
fn missing_metadata_and_status_are_not_evidence() {
    let mut table = audit_table();
    table.meta = Default::default();
    let rows = report(&table, &BTreeMap::new());
    assert!(rows
        .iter()
        .all(|r| r.stored_flags.is_none() && r.support.is_none()));
    table.tp.status.clear();
    let negatives = report(&table, &BTreeMap::new());
    assert_eq!(negatives.len(), 2);
    assert!(negatives.iter().all(|r| r.negative && !r.eligible));
}
